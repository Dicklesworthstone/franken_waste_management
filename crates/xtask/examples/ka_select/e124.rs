//! The CLI is an xtask dev-dependency. Keep this adapter here with the
//! selector, so the gate runner need not depend on the code it checks.
use fwaste_cli::special::{self, CardError};
use fwaste_core::{CoreError, CoreResult, Ratio, RefCode, Refusal, Rounding};
use fwaste_wire::exact::Decimal;
use serde_json::{Value, json};
use xtask::ka::{Fixture, Register, answer};

pub(super) const IDS: [&str; 5] = [
    "KA-WST-60",
    "KA-WST-61",
    "KA-WST-61b",
    "KA-WST-61c",
    "KA-WST-62",
];

fn invalid(why: impl Into<String>) -> Refusal {
    Refusal::new(RefCode::Ref541, why)
}

pub(super) fn run(reg: &Register, id: &str, requested: Option<u32>) -> Result<Value, Refusal> {
    let (revision, units, fields) = match id {
        "KA-WST-60" => (2, "st, st/cy, cy, USD/st, USD/cy, USD", 7),
        "KA-WST-61" => (2, "st/yr, USD/st, USD, yr, percent", 7),
        "KA-WST-61b" => (1, "yr, percent, USD", 11),
        "KA-WST-61c" => (1, "yr, percent, USD", 9),
        "KA-WST-62" => (2, "USD/st, st/cy, yr", 11),
        _ => return Err(invalid(format!("{id} is not an E124 case"))),
    };
    let f = reg.fixture(id, requested.unwrap_or(revision))?;
    let row = reg.row(id).expect("fixture belongs to a row");
    if f.revision != revision
        || f.inputs.len() != fields
        || row.module.as_deref() != Some("E124 card (lambda + cli)")
        || row.milestone.as_deref() != Some("M1")
        || row.active().units.as_deref() != Some(units)
    {
        return Err(invalid(format!(
            "unsupported revision, assignment, units or inputs for {id}"
        )));
    }
    // KA-61b/c and 62 vary life, rate or density from the same offer.
    // Check even the base rate and AUF that a sweep will override.
    if matches!(id, "KA-WST-61b" | "KA-WST-61c" | "KA-WST-62") {
        let base = reg.fixture("KA-WST-61", 2)?;
        for (key, value) in base.inputs {
            if f.try_input(key)? != value.as_str() {
                return Err(invalid(format!("{id} differs from KA-WST-61 on {key}")));
            }
        }
    }
    evaluate(f).map_err(|error| match error {
        CoreError::Refused(r) => r,
        other => invalid(format!("invalid {id} fixture: {other}")),
    })
}

// All ends of the outward-rounded intervals must agree at KA precision.
// In particular a zero rate or a point life admits only one displayed net.
fn amount(interval: &Value, places: u8) -> CoreResult<String> {
    let end = |key: &str| -> CoreResult<Ratio> {
        let text = interval[key]
            .as_str()
            .ok_or_else(|| invalid(format!("missing {key} in E124 interval")))?;
        Ok(Ratio::from_decimal(Decimal::parse(text)?)?)
    };
    let (lo, hi) = (end("lo")?, end("hi")?);
    let display = lo.to_decimal(places, Rounding::HalfAwayFromZero)?;
    if lo > hi || display != hi.to_decimal(places, Rounding::HalfAwayFromZero)? {
        return Err(invalid(format!(
            "ambiguous E124 amount at {places} places: {interval}"
        ))
        .into());
    }
    Ok(display.to_string())
}

fn net(card: &Value) -> CoreResult<String> {
    let worst = amount(&card["net_pv"]["worst"], 0)?;
    if worst != amount(&card["net_pv"]["best"], 0)? {
        return Err(invalid("expected one displayed E124 net value").into());
    }
    Ok(worst)
}

fn evaluate(f: Fixture<'_>) -> CoreResult<Value> {
    let auf = f.try_input("auf_st_per_cy")?;
    let rate = f.try_input("rate")?;
    let mut cards = json!({});
    let mut calculate =
        |key: &str, density: &str, discount: &str, life: Option<&str>| -> CoreResult<Value> {
            // The standard 8 to 20 year window brackets the base crossing.
            // A point-life scenario overrides *both* ends.
            let profile = json!({
                "format": special::FORMAT, "id": "ka-fixture", "determination": "ka-fixture",
                "displaced_basis": "contribution", "tons_per_year": f.try_input("tons_per_year")?,
                "years": f.try_input("years")?, "price_per_st": f.try_input("price_per_st")?,
                "variable_cost_per_st": f.try_input("variable_cost_per_st")?,
                "auf_st_per_cy":{"lo":density, "hi":density},
                "displaced_contribution_per_cy": f.try_input("displaced_contribution_per_cy")?,
                "rate": discount, "life_years":{"lo":life.unwrap_or("8"),"hi":life.unwrap_or("20")}
            });
            let (c, _) = special::parse_profile(profile.to_string().as_bytes())
                .and_then(|p| special::card(&p))
                .map_err(|error| match error {
                    CardError::Usage(why) => invalid(format!("invalid {} profile: {why}", f.id)),
                    CardError::Refused(r) => r,
                })?;
            cards[key] = c.clone();
            Ok(c)
        };
    let mut actual = json!({});
    match f.id {
        "KA-WST-60" => {
            let c = calculate("base", auf, rate, None)?;
            actual = json!({
                "airspace_cy":amount(&c["airspace_cy"],0)?,
                "offer":amount(&c["offer_pv"],0)?,
                "displaced_value":amount(&c["displaced_value"],0)?,
                "net":net(&c)?, "verdict":c["verdict"]
            });
        }
        "KA-WST-61" => {
            let c = calculate("base", auf, rate, None)?;
            let flip = &c["flips"][0];
            if flip["inside_life_set"] != true {
                return Err(
                    invalid("the E124 crossing must lie inside the base life window").into(),
                );
            }
            actual = json!({
                "annuity_factor":amount(&c["annuity_factor"],4)?,
                "offer_pv":amount(&c["offer_pv"],0)?,
                "t_star_years":flip["t_star_years"]
            });
        }
        "KA-WST-61b" => {
            for key in ["a", "b", "c", "d"] {
                let t = f.try_input(&format!("life_{key}"))?;
                let c = calculate(key, auf, rate, Some(t))?;
                actual[format!("net_life_{key}")] = json!(net(&c)?);
            }
        }
        "KA-WST-61c" => {
            for key in ["a", "b"] {
                let r = f.try_input(&format!("rate_{key}"))?;
                let c = calculate(key, auf, r, None)?;
                actual[format!("t_star_rate_{key}")] = c["flips"][0]["t_star_years"].clone();
            }
        }
        "KA-WST-62" => {
            let t = f.try_input("life")?;
            for key in ["a", "b", "c"] {
                let density = f.try_input(&format!("auf_{key}"))?;
                let c = calculate(key, density, rate, Some(t))?;
                actual[format!("price_auf_{key}")] = c["robust_accept_price_per_st"].clone();
            }
        }
        _ => return Err(invalid("unrecognized E124 case").into()),
    }
    answer(f, actual, json!({"cards":cards}))
}
