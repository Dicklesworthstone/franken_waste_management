//! KA-26..29 and KA-49. Recompute the published screens. Keep a
//! mathematical queue control separate from permission to rely on it.
use super::{Fixture, Refusal, Register, answer, inconsistent, input, shown};
use fwaste_core::transfer::queue::{Band, SingleBay, replay};
use fwaste_core::transfer::{CollectionTrip, Fee, Transfer};
use fwaste_core::units::{MassUnit, SourceQuantity};
use fwaste_core::{CoreError, CoreResult, Ratio, RefCode};
use serde_json::{Value, json};

pub const TRANSFER_IDS: [&str; 5] = [
    "KA-WST-26",
    "KA-WST-27",
    "KA-WST-28",
    "KA-WST-29",
    "KA-WST-49",
];

impl Register {
    pub fn transfer_answers(
        &self,
        requested: Option<(&str, Option<u32>)>,
    ) -> Result<Vec<Value>, Refusal> {
        let evaluate = |id: &str, requested: Option<u32>| {
            let (revision, units, fields) = match id {
                "KA-WST-26" => (1, "USD, min", 14),
                "KA-WST-27" => (1, "t, USD, min", 17),
                "KA-WST-28" => (1, "trucks/h, min, USD/h, USD/yr", 10),
                "KA-WST-29" => (1, "arrivals/h, min", 5),
                "KA-WST-49" => (2, "USD/h, st, USD/st, min", 8),
                _ => return Err(inconsistent(format!("{id} is not a transfer case"))),
            };
            let f = self.fixture(id, requested.unwrap_or(revision))?;
            let row = self.row(id).expect("fixture belongs to a row");
            let module = if id == "KA-WST-49" {
                "fwaste-gym::market"
            } else {
                "fwaste-disposal::transfer"
            };
            if f.revision != revision
                || f.inputs.len() != fields
                || row.module.as_deref() != Some(module)
                || row.milestone.as_deref() != Some("M1")
                || row.active().units.as_deref() != Some(units)
            {
                return Err(inconsistent(format!(
                    "unsupported revision, assignment, units or inputs for {id}"
                )));
            }
            match id {
                "KA-WST-26" => cost(f, MassUnit::St),
                "KA-WST-27" => cost(f, MassUnit::T),
                "KA-WST-28" => burst(f),
                "KA-WST-29" => variability(f),
                _ => limits(f),
            }
            .map_err(|error| match error {
                CoreError::Refused(reason) => reason,
                other => inconsistent(format!("invalid {id} fixture: {other}")),
            })
        };
        match requested {
            Some((id, rev)) => Ok(vec![evaluate(id, rev)?]),
            None => TRANSFER_IDS.iter().map(|id| evaluate(id, None)).collect(),
        }
    }
}

fn cost(f: Fixture<'_>, per: MassUnit) -> CoreResult<Value> {
    if f.try_input("basis")? != per.symbol() || f.try_input("terms")? != "assumed_hourly_no_minimum"
    {
        return Err(inconsistent("unexpected E118 mass basis or haul assumption").into());
    }
    let mass = |key: &str| SourceQuantity::parse(f.try_input(key)?, per.symbol())?.custody();
    let fee = |key: &str| -> CoreResult<Fee> {
        Ok(Fee {
            usd: input(f, key)?,
            per,
        })
    };
    let truck = CollectionTrip {
        payload: mass("truck_payload")?,
        usd_per_hour: input(f, "truck_usd_hour")?,
        direct_minutes: input(f, "direct_min")?,
        gate: fee("direct_gate")?,
    };
    let station = Transfer {
        local_minutes: input(f, "local_min")?,
        wait_minutes: input(f, "wait_min")?,
        handling: fee("handling")?,
        destination: fee("destination_fee")?,
        trailer_payload: mass("trailer_payload")?,
        round_trip_minutes: input(f, "round_trip_min")?,
        assumed_hourly_usd: Some(input(f, "haul_usd_hour")?),
        remaining_intake: mass("intake_left")?,
    };
    let screen = station.screen(truck)?;
    let c = screen.comparison;
    let mut actual = json!({"transfer_usd":shown(c.transfer_usd,4)?,"break_even_min":shown(c.break_even_minutes,3)?});
    let mut exact = json!({"screen":screen,"cash_saving_usd":null});
    if f.id == "KA-WST-26" {
        actual["direct_usd"] = json!(shown(c.direct_usd, 4)?);
        actual["advantage_usd"] = json!(shown(c.transfer_advantage_usd, 4)?);
    } else {
        // The 45-minute reversal in §20 uses *no* queue. KA-27's
        // 15-minute queue applies to the separate cost above.
        let shorter = CollectionTrip {
            direct_minutes: input(f, "compare_min")?,
            ..truck
        };
        for (label, payload, scale) in [
            ("full", station.trailer_payload, 4),
            ("middle", mass("middle_payload")?, 4),
            ("partial", mass("partial_payload")?, 2),
        ] {
            let other = Transfer {
                trailer_payload: payload,
                wait_minutes: Ratio::ZERO,
                ..station
            }
            .screen(shorter)?;
            actual[format!("{label}_haul_usd")] = json!(shown(other.line_haul_usd, scale)?);
            if label != "middle" {
                actual[format!("unqueued_{label}_margin_usd")] =
                    json!(shown(other.comparison.transfer_advantage_usd, 2)?);
            }
            exact["unqueued"][label] = json!(other);
        }
    }
    answer(f, actual, exact)
}

fn diagnostic(model: SingleBay, supported: bool) -> CoreResult<(Ratio, Value)> {
    let control = model.diagnostic()?;
    let wait = control.formula_wait_min;
    let use_check = match model.stationary_wait_min() {
        Ok(t) if supported && t == wait => json!({"wait_min":t}),
        Err(CoreError::Refused(r)) if !supported && r.code == RefCode::Ref152 => {
            json!({"wait_min":null,"refusal":r.code.code(),"exit":r.exit(),"next_action":r.next()})
        }
        Err(other) => return Err(other),
        Ok(_) => return Err(inconsistent("unexpected stationary wait admission").into()),
    };
    Ok((wait, json!({"diagnostic":control,"stationary":use_check})))
}

fn burst(f: Fixture<'_>) -> CoreResult<Value> {
    let service = Ratio::int(60)?.checked_div(input(f, "service_per_hour")?)?;
    let band = |key: &str| -> CoreResult<Band> {
        let arrivals = f
            .try_input(key)?
            .parse()
            .map_err(|_| inconsistent("expected whole trucks"))?;
        Ok(Band {
            minutes: input(f, "band_min")?,
            arrivals,
        })
    };
    let tail = Band {
        minutes: input(f, "tail_min")?,
        arrivals: 0,
    };
    let peak = replay(
        &[band("early_trucks")?, band("later_trucks")?, tail],
        1,
        service,
    )?;
    let shifted = replay(
        &[band("staggered_early")?, band("staggered_later")?, tail],
        1,
        service,
    )?;
    let gross = peak.gross_time_usd(shifted, input(f, "truck_usd_hour")?, input(f, "days")?)?;
    let (wait, mm1) = diagnostic(
        SingleBay {
            arrivals_per_hour: peak.mean_per_hour,
            mean_service_min: service,
            service_cv: input(f, "mm1_cv")?,
            peak_factor: peak
                .peak_factor
                .ok_or_else(|| inconsistent("missing peak hour"))?,
        },
        false,
    )?;
    answer(
        f,
        json!({"average_min":shown(peak.fluid.average_min,0)?,"maximum_min":shown(peak.fluid.maximum_min,0)?,
        "gross_year_usd":shown(gross,0)?,"stationary_at_mean_min":shown(wait,2)?}),
        json!({"peak":peak,"staggered":shifted,"gross_year_usd":gross,"cash_saving_usd":null,"mm1":mm1}),
    )
}

fn variability(f: Fixture<'_>) -> CoreResult<Value> {
    let base = SingleBay {
        arrivals_per_hour: input(f, "base_per_hour")?,
        mean_service_min: input(f, "mean_service_min")?,
        service_cv: input(f, "service_cv")?,
        peak_factor: input(f, "flat_factor")?,
    };
    let (low, a) = diagnostic(base, true)?;
    let (high, b) = diagnostic(
        SingleBay {
            arrivals_per_hour: input(f, "busy_per_hour")?,
            ..base
        },
        false,
    )?;
    answer(
        f,
        json!({"base_wait_min":shown(low,4)?,"busy_wait_min":shown(high,4)?}),
        json!({"base":a,"busy":b}),
    )
}

fn limits(f: Fixture<'_>) -> CoreResult<Value> {
    // Revision 2 restates all fees in short tons. This exercise quotes
    // its own alternative to four places. Never round KA-26 to get here.
    let per = MassUnit::St;
    let gate = Fee {
        usd: input(f, "direct_gate_usd_st")?,
        per,
    };
    let alternative = Fee {
        usd: input(f, "available_usd_st")?,
        per,
    };
    let payload = SourceQuantity::parse(f.try_input("truck_st")?, per.symbol())?.custody()?;
    let mut actual = json!({});
    let mut exact = json!({});
    for label in ["near", "middle", "reference", "far"] {
        let truck = CollectionTrip {
            payload,
            usd_per_hour: input(f, "truck_usd_hour")?,
            direct_minutes: input(f, &format!("{label}_min"))?,
            gate,
        };
        let terms = truck.against(Some(alternative))?;
        actual[format!("{label}_limit")] = json!(shown(terms.limit_gate_usd, 2)?);
        if label == "reference" {
            actual["break_even_min"] = json!(shown(terms.break_even_minutes, 2)?);
        }
        exact[label] = json!(terms);
    }
    answer(f, actual, exact)
}
