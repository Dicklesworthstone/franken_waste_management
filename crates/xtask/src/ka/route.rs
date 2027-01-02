//! KA-WST-22..24. A variable lift fee, a capacity screen and a marginal
//! dump are separate questions. None supplies permission to dispatch.
use super::{Fixture, Refusal, Register, answer, inconsistent, input, shown};
use fwaste_core::route::{Binding, Truck};
use fwaste_core::units::{CustodyMass, MassUnit, SourceQuantity, UG_PER_LB, UG_PER_ST};
use fwaste_core::{CoreError, CoreResult, Ratio, Rounding};
use serde_json::{Value, json};

pub const ROUTE_IDS: [&str; 3] = ["KA-WST-22", "KA-WST-23", "KA-WST-24"];

impl Register {
    pub fn route_answers(
        &self,
        requested: Option<(&str, Option<u32>)>,
    ) -> Result<Vec<Value>, Refusal> {
        let evaluate = |id: &str, revision: Option<u32>| {
            let (units, fields) = match id {
                "KA-WST-22" => ("USD/h, USD/lift, t, USD/t, min, USD", 7),
                "KA-WST-23" => ("yd³, lb, lb/yd³, st, dumps", 7),
                "KA-WST-24" => ("st, min, USD/h, USD", 8),
                _ => return Err(inconsistent(format!("{id} is not a route case"))),
            };
            let f = self.fixture(id, revision.unwrap_or(1))?;
            let row = self.row(id).expect("fixture belongs to a row");
            if f.revision != 1
                || f.inputs.len() != fields
                || row.module.as_deref() != Some("fwaste-collect::{route,routeday}")
                || row.milestone.as_deref() != Some("M1")
                || row.active().units.as_deref() != Some(units)
            {
                return Err(inconsistent(format!(
                    "unsupported revision, assignment, units or inputs for {id}"
                )));
            }
            match id {
                "KA-WST-22" => contribution(f),
                "KA-WST-23" => payload(f),
                _ => dump(f),
            }
            .map_err(|error| match error {
                CoreError::Refused(reason) => reason,
                other => inconsistent(format!("invalid {id} fixture: {other}")),
            })
        };
        match requested {
            Some((id, rev)) => Ok(vec![evaluate(id, rev)?]),
            None => ROUTE_IDS.iter().map(|id| evaluate(id, None)).collect(),
        }
    }
}

fn mass(f: Fixture<'_>, key: &str, unit: &str) -> CoreResult<CustodyMass> {
    let amount = SourceQuantity::parse(f.try_input(key)?, unit)?.custody()?;
    if amount <= CustodyMass::ZERO {
        return Err(CoreError::Invalid(format!("expected positive {key}")));
    }
    Ok(amount)
}

fn per_minute(f: Fixture<'_>) -> CoreResult<Ratio> {
    Ok(input(f, "crew_usd_hour")?.checked_div(Ratio::int(60)?)?)
}

fn contribution(f: Fixture<'_>) -> CoreResult<Value> {
    // Revision 1 explicitly uses metric tonnes here. The commercial
    // dispatch in §57.65 separately uses 0.150 st and 60 USD/st.
    let lift = mass(f, "lift_t", "t")?;
    let disposal = lift
        .in_unit(MassUnit::T)?
        .checked_mul(input(f, "disposal_usd_t")?)?;
    let net = input(f, "fee_usd")?.checked_sub(disposal)?;
    let rate = per_minute(f)?;
    let pickup = input(f, "pickup_min")?;
    let mut actual = json!({});
    let mut exact = json!({"lift_ug":lift.ug().to_string(), "disposal_usd":disposal});
    for (key, minutes) in [
        ("same_address", pickup),
        ("detour", input(f, "detour_total_min")?),
        (
            "extra_dump",
            pickup.checked_add(input(f, "extra_dump_min")?)?,
        ),
    ] {
        let pay = minutes.checked_mul(rate)?;
        let margin = net.checked_sub(pay)?;
        actual[format!("{key}_usd")] = json!(shown(margin, 4)?);
        exact[key] = json!({"extra_minutes":minutes, "crew_usd":pay, "delta_usd":margin});
    }
    answer(f, actual, exact)
}

fn payload(f: Fixture<'_>) -> CoreResult<Value> {
    let gross = mass(f, "gross_lb", "lb")?;
    let tare = mass(f, "tare_lb", "lb")?;
    let total = mass(f, "stream_st", "st")?;
    let mut actual = json!({});
    let mut exact = json!({});
    for grade in ["light", "medium", "heavy"] {
        let density = input(f, &format!("{grade}_lb_cy"))?;
        let truck = Truck {
            legal: gross.checked_sub(tare)?,
            body_cy: input(f, "body_cy")?,
            in_truck_st_cy: density.checked_mul(Ratio::new(UG_PER_LB, UG_PER_ST)?)?,
        };
        let bound = truck.payload()?;
        let binding = match bound.binding() {
            Binding::Body => "V",
            Binding::Legal => "W",
            Binding::Both => "both",
        };
        actual[format!("{grade}_st")] = json!(shown(bound.limit_st(), 1)?);
        actual[format!("{grade}_limit")] = json!(binding);
        actual[format!("{grade}_dumps")] = json!(bound.minimum_dumps(total)?.to_string());
        exact[grade] = json!({"body_st":bound.body_st,"weight_st":bound.legal_st,"payload_st":bound.limit_st()});
    }
    answer(f, actual, exact)
}

/// Enclose the integral of the standard normal density from 0 to x
/// for the two locked examples. Integrating the alternating expansion
/// of exp(-t²/2) gives x Σ (-x²/2)^k / (k! (2k+1)). For |x| ≤ 2 its
/// terms decrease. Sums through k = 6 and 7 bracket the exact integral.
/// Keep outward bounds on both the integral and 1/sqrt(2π).
fn centered(x: Ratio) -> CoreResult<(Ratio, Ratio)> {
    let magnitude = if x.is_negative() { x.negated() } else { x };
    if magnitude > Ratio::int(2)? {
        return Err(inconsistent("route fixture outside the bounded normal calculation").into());
    }
    let z = magnitude
        .checked_mul(magnitude)?
        .checked_mul(Ratio::new(-1, 2)?)?;
    let mut term = magnitude;
    let mut upper = term;
    for k in 1..=6 {
        term = term.checked_mul(z)?.checked_div(Ratio::int(k)?)?;
        upper = upper.checked_add(term.checked_div(Ratio::int(2 * k + 1)?)?)?;
    }
    let lower = upper.checked_add(term.checked_mul(z)?.checked_div(Ratio::int(7 * 15)?)?)?;
    let bound = |value: Ratio, round, factor| -> CoreResult<Ratio> {
        Ok(Ratio::from_decimal(value.to_decimal(9, round)?)?
            .checked_mul(Ratio::new(factor, 1_000_000_000)?)?)
    };
    let lo = bound(lower, Rounding::Floor, 398_942_280)?;
    let hi = bound(upper, Rounding::Ceiling, 398_942_281)?;
    Ok(if x.is_negative() {
        (hi.negated(), lo.negated())
    } else {
        (lo, hi)
    })
}

/// Only P - w < load ≤ P changes the dump count at this boundary.
/// A load already over P cannot be charged for crossing it again.
fn crossing(left: Ratio, right: Ratio, mean: Ratio, sigma: Ratio) -> CoreResult<(Ratio, Ratio)> {
    if sigma.is_zero() {
        let extra = if left < mean && mean <= right {
            Ratio::ONE
        } else {
            Ratio::ZERO
        };
        return Ok((extra, extra));
    }
    let (a, b) = centered(left.checked_sub(mean)?.checked_div(sigma)?)?;
    let (c, d) = centered(right.checked_sub(mean)?.checked_div(sigma)?)?;
    Ok((
        c.checked_sub(b)?.max(Ratio::ZERO),
        d.checked_sub(a)?.min(Ratio::ONE),
    ))
}

fn dump(f: Fixture<'_>) -> CoreResult<Value> {
    let load = input(f, "payload_st")?;
    let lift = input(f, "lift_st")?;
    let start = load.checked_sub(lift)?;
    let trip = per_minute(f)?.checked_mul(input(f, "dump_min")?)?;
    let amortized = trip.checked_mul(lift)?.checked_div(load)?;
    let near = input(f, "near_mean_st")?;
    let daily = input(f, "daily_sigma_st")?;
    let mut actual = json!({"amortized_usd":shown(amortized,3)?});
    let mut detail =
        json!({"amortized_usd":amortized,"trip_usd":trip,"above_st":start,"through_st":load});
    for (name, mean, sigma) in [
        ("fixed", near, input(f, "fixed_sigma_st")?),
        ("near", near, daily),
        ("far", input(f, "far_mean_st")?, daily),
    ] {
        let (p_min, p_max) = crossing(start, load, mean, sigma)?;
        let lo = trip.checked_mul(p_min)?;
        let hi = trip.checked_mul(p_max)?;
        let price = shown(lo, 2)?;
        if price != shown(hi, 2)? {
            return Err(inconsistent(format!("bounds do not identify one cent for {name}")).into());
        }
        actual[format!("{name}_usd")] = json!(price);
        detail[name] = json!({"probability_bounds":[p_min,p_max], "usd_bounds":[lo,hi]});
    }
    answer(f, actual, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_left_endpoint_still_fits_and_the_right_one_already_fills_the_truck() {
        let left = Ratio::new(885, 100).unwrap();
        let right = Ratio::int(9).unwrap();
        for (counts, expected) in [(8849, 0), (8850, 0), (8851, 1), (9000, 1), (9001, 0)] {
            let fixed =
                crossing(left, right, Ratio::new(counts, 1000).unwrap(), Ratio::ZERO).unwrap();
            let p = Ratio::int(expected).unwrap();
            assert_eq!(fixed, (p, p));
        }
        assert!(centered(Ratio::new(201, 100).unwrap()).is_err());
    }
}
