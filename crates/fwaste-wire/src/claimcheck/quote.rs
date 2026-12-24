//! The E124 card has decimal display fields used by both the CLI and the browser. Bind each
//! one to an Exact quantity by its JSON Pointer within the card. Only this fixed schema can
//! declare a display. No pointer from the input is followed.

use crate::WireError;
use crate::exact::{Decimal, Exact};
use serde_json::{Map, Value, json};

pub(super) const CARD: &str = "special_waste_acceptance";

/// Build the claims for a new card, preserving its public display fields.
pub fn quote_claims(card: &Value) -> Result<Value, WireError> {
    collect(&mut card.clone())
}

/// Resolve a checked display to its claim before the ordinary walk. The walk still sees
/// every Exact, the complete claims, and every other field (including any plan or extension).
pub(super) fn resolve(card: &Value) -> Result<Value, WireError> {
    let mut view = card.clone();
    let expected = collect(&mut view)?;
    if view.get("quantity_claims") != Some(&expected) {
        return Err(WireError::invalid(
            "quote quantities differ from the display",
        ));
    }
    Ok(view)
}

/// Move just this scalar from the working copy into its claim. The last printed place
/// is the display quantum, including trailing zeros on money and rounded bounds.
fn quantity(
    card: &mut Value,
    group: &mut Map<String, Value>,
    path: &str,
    unit: &str,
    basis: &str,
) -> Result<(), WireError> {
    let Some(Value::String(text)) = card.pointer_mut(path).map(Value::take) else {
        return Err(WireError::invalid(format!("expected a decimal at {path}")));
    };
    let amount = Decimal::parse(&text)?;
    let quantum = Decimal::new(1, amount.scale())?;
    group.insert(
        path.to_owned(),
        json!(Exact::new(amount, quantum, unit, basis)?),
    );
    Ok(())
}

fn collect(card: &mut Value) -> Result<Value, WireError> {
    if card["card"] != CARD
        || !matches!(card["kind"].as_str(), Some("robust" | "indeterminate"))
        || card["basis"] != "ContributionPerCy"
        || card["lambda"]["certified"] != false
    {
        return Err(WireError::invalid(
            "expected a contribution quote with uncertified displacement",
        ));
    }
    // A profile identifier can consist solely of digits. Bind it to the named subject.
    let Value::String(id) = card["profile"].take() else {
        return Err(WireError::invalid("expected a profile identifier"));
    };
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(WireError::invalid("invalid quote profile identifier"));
    }
    let mut inputs = Map::new();
    let mut derived = Map::new();
    let mut display = Map::new();
    for (path, unit, basis) in [
        ("/inputs/tons_per_year", "st/yr", "as_received"),
        ("/inputs/years", "yr", "offer_term"),
        ("/inputs/price_per_st", "USD/st", "offer"),
        ("/inputs/variable_cost_per_st", "USD/st", "variable_cost"),
        ("/inputs/rate", "fraction", "annual_discount"),
        ("/inputs/auf_st_per_cy/lo", "st/cy", "placed"),
        ("/inputs/auf_st_per_cy/hi", "st/cy", "placed"),
        ("/inputs/life_years/lo", "yr", "remaining_life"),
        ("/inputs/life_years/hi", "yr", "remaining_life"),
        ("/lambda/per_cy", "USD/cy", "displaced_contribution"),
    ] {
        quantity(card, &mut inputs, path, unit, basis)?;
    }
    for (path, unit, basis) in [
        ("annuity_factor", "yr", "discounted_term"),
        ("airspace_cy", "cy", "placed"),
        ("offer_pv", "USD", "present_contribution"),
        ("displaced_value", "USD", "contribution_at_fill"),
        ("net_pv/worst", "USD", "present_contribution"),
        ("net_pv/best", "USD", "present_contribution"),
    ] {
        for end in ["lo", "hi"] {
            quantity(card, &mut derived, &format!("/{path}/{end}"), unit, basis)?;
        }
    }
    for key in [
        "robust_accept_price_per_st",
        "first_profitable_price_per_st",
        "never_accept_at_or_below_per_st",
    ] {
        if key == "never_accept_at_or_below_per_st" && card.get(key) == Some(&Value::Null) {
            continue;
        }
        quantity(card, &mut derived, &format!("/{key}"), "USD/st", "offer")?;
    }
    let Some(flips) = card["flips"].as_array().filter(|v| v.len() <= 2) else {
        return Err(WireError::invalid("expected at most two density endpoints"));
    };
    for i in 0..flips.len() {
        quantity(
            card,
            &mut inputs,
            &format!("/flips/{i}/auf_st_per_cy"),
            "st/cy",
            "placed",
        )?;
        quantity(
            card,
            &mut display,
            &format!("/flips/{i}/t_star_years"),
            "yr",
            "rounded_break_even",
        )?;
    }

    // Only the supplied scenario is observed. Nothing on this card establishes conditions at a site.
    let claim = |name: &str, evidence: Value, values: Map<String, Value>| {
        json!({
            "measurand": format!("quote.special.{name}"),
            "basis": {"price": "ContributionPerCy", "scope": "profile"},
            "evidence": evidence,
            "knowledge": {
                "availability": {"state": "observed"}, "freshness": {"state": "current"},
                "consistency": {"state": "consistent"}, "visibility": {"state": "visible"},
                "estimation": "estimated",
            },
            "values": values,
        })
    };
    let mut claims = json!({
        "subject": format!("profile:{id}"),
        "inputs": claim("inputs", json!({"class":"assumed","by":"quote.special","reason":"e124.profile"}), inputs),
        "derived": claim("derived", json!({"class":"derived","derivation":"e124.contribution"}), derived),
    });
    if !display.is_empty() {
        claims["display"] = claim(
            "display",
            json!({"class":"modelled_uncalibrated","model":"e124.rounded_flip"}),
            display,
        );
    }
    Ok(claims)
}
