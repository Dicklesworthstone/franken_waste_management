//! KA-WST-05 and 06. One synthetic year, three different denominators.
//! Compare the construction window without treating a site total as permission
//! to place waste (ADR-CELL-01/02). Rounding is confined to display assertions.

use super::{Fixture, Refusal, Register, inconsistent};
use fwaste_core::airspace::{Period, Span};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::units::{AufKind, UG_PER_ST, cm3_per_cy};
use fwaste_core::{CoreError, CoreResult};
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};

pub const AIRSPACE_IDS: [&str; 2] = ["KA-WST-05", "KA-WST-06"];

impl Register {
    fn airspace_fixture(&self, id: &str, revision: Option<u32>) -> Result<Fixture<'_>, Refusal> {
        let (rev, units) = match id {
            "KA-WST-05" => (4, "st, cy, st/cy, yr"),
            "KA-WST-06" => (1, "cy, months"),
            _ => return Err(inconsistent(format!("{id} is not an airspace case"))),
        };
        let f = self.fixture(id, revision.unwrap_or(rev))?;
        let row = self.row(id).expect("fixture belongs to a row");
        if f.revision != rev
            || row.module.as_deref() != Some("fwaste-disposal::{airspace,cell}")
            || row.milestone.as_deref() != Some("M1")
            || row.active().units.as_deref() != Some(units)
        {
            return Err(inconsistent(format!(
                "unsupported airspace assignment, revision or units for {id}"
            )));
        }
        Ok(f)
    }

    /// A request for the construction case also evaluates the locked survey
    /// it cites. Neither a stale revision nor a rounded factor can replace it.
    pub fn airspace_answers(
        &self,
        requested: Option<(&str, Option<u32>)>,
    ) -> Result<Vec<Value>, Refusal> {
        let selected = requested
            .map(|(id, revision)| self.airspace_fixture(id, revision))
            .transpose()?;
        let survey = self.airspace_fixture("KA-WST-05", None)?;
        let (period, site) = evaluate_survey(survey).map_err(failure)?;
        if selected.is_some_and(|f| f.id == survey.id) {
            return Ok(vec![site]);
        }
        let cell = self.airspace_fixture("KA-WST-06", None)?;
        if cell.try_input("basis")? != survey.id
            || cell.try_input("basis_revision")? != survey.revision.to_string()
        {
            return Err(inconsistent("KA-WST-06 needs the active KA-WST-05 survey"));
        }
        let window = evaluate_cell(cell, period).map_err(failure)?;
        Ok(if selected.is_some() {
            vec![window]
        } else {
            vec![site, window]
        })
    }
}

fn failure(error: CoreError) -> Refusal {
    match error {
        CoreError::Refused(r) => r,
        other => inconsistent(format!("invalid airspace fixture: {other}")),
    }
}

fn input(f: Fixture<'_>, name: &str) -> CoreResult<Ratio> {
    let value = Ratio::from_decimal(Decimal::parse(f.try_input(name)?)?)?;
    if value.is_negative() {
        return Err(CoreError::Invalid(format!("negative {name}")));
    }
    Ok(value)
}

fn point(value: Ratio) -> CoreResult<Span> {
    Span::new(value, value)
}

fn shown(value: Ratio, scale: u8) -> CoreResult<String> {
    Ok(value
        .to_decimal(scale, Rounding::HalfAwayFromZero)?
        .to_string())
}

fn answer(f: Fixture<'_>, actual: Value, exact: Value) -> CoreResult<Value> {
    f.check_values("answer", f.expected, &actual)?;
    Ok(json!({
        "id": f.id, "revision": f.revision, "inputs": f.inputs, "actual": actual, "exact": exact,
        "synthetic": true, "signed": false, "no_claim": NoClaimFlags::NONE
    }))
}

fn evaluate_survey(f: Fixture<'_>) -> CoreResult<(Period, Value)> {
    if f.inputs.len() != 5 {
        return Err(inconsistent("KA-WST-05 expects five survey inputs").into());
    }
    let mass = input(f, "annual_waste_st")?;
    let waste = mass.checked_div(input(f, "waste_density_st_per_cy")?)?;
    let cover = input(f, "cover_cy")?;
    let settled = input(f, "settlement_cy")?;
    let change = waste.checked_add(cover)?.checked_sub(settled)?;
    let cy = cm3_per_cy();
    let st = Ratio::int(UG_PER_ST)?;
    let period = Period {
        waste_mass: point(mass.checked_mul(st)?)?,
        adc_mass: Span::ZERO,
        waste: point(waste.checked_mul(cy)?)?,
        cover: point(cover.checked_mul(cy)?)?,
        settled: point(settled.checked_mul(cy)?)?,
        surveyed: point(change.checked_mul(cy)?)?,
    };
    let room = input(f, "site_cy")?;
    let mut actual = json!({});
    let mut exact = json!({});
    for kind in AufKind::ALL {
        let factor = period.auf(kind)?;
        let name = kind.name();
        let volume = factor.volume.lo().checked_div(cy)?;
        let rate = factor.factor.lo.checked_mul(cy)?.checked_div(st)?;
        let years = room.checked_div(volume)?;
        actual[format!("{name}_cy")] = json!(shown(volume, 2)?);
        let places = if kind == AufKind::Gross {
            actual["gross_st_per_cy_4dp"] = json!(shown(rate, 4)?);
            6
        } else {
            4
        };
        actual[format!("{name}_st_per_cy")] = json!(shown(rate, places)?);
        actual[format!("{name}_years")] = json!(shown(years, 2)?);
        exact[name] = json!({"annual_cy":volume, "st_per_cy":rate, "years":years});
    }
    Ok((period, answer(f, actual, exact)?))
}

fn evaluate_cell(f: Fixture<'_>, period: Period) -> CoreResult<Value> {
    if f.inputs.len() != 4 {
        return Err(
            inconsistent("KA-WST-06 expects the survey reference, room and lead time").into(),
        );
    }
    let room = input(f, "constructed_cy")?.checked_mul(cm3_per_cy())?;
    let lead = input(f, "lead_months")?;
    let mut actual = json!({});
    let mut exact = json!({});
    let (mut short, mut covered) = (false, false);
    for kind in AufKind::ALL {
        let name = kind.name();
        // Annual volume already includes exactly the cover and settlement
        // counted by this definition. Never add either a second time.
        let used = period.auf(kind)?.volume.lo();
        let months = room.checked_mul(Ratio::int(12)?)?.checked_div(used)?;
        let slack = months.checked_sub(lead)?;
        short |= slack.is_negative();
        covered |= !slack.is_negative();
        actual[format!("{name}_months")] = json!(shown(months, 2)?);
        actual[format!("{name}_slack_months")] = json!(shown(slack, 2)?);
        exact[name] = json!({"months":months, "slack_months":slack});
    }
    actual["timing"] = json!(if short && covered {
        "indeterminate"
    } else if short {
        "shortfall"
    } else {
        "covered"
    });
    let mut result = answer(f, actual, exact)?;
    if short && covered {
        result["next_check"] =
            json!("Resurvey the cell against the same benchmarks and check cover and settlement.");
    }
    Ok(result)
}
