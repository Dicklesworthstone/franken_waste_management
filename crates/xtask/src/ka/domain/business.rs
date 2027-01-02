//! Trucks, contracts, markets and the covenant: KA-WST-31, 35, 36, 39, 46..48, 51..53 and 57. The sizing and survey
//! cases 67, 68 and 75 are here too.
use super::{Fixture, input, number, shown};
use fwaste_core::collect::{TruckCosts, economic_life};
use fwaste_core::disposal::{m3_per_cy, plant_residual, stale_capacity_error, survey_error_volume};
use fwaste_core::gym_math::paired_worlds;
use fwaste_core::market::{
    AccountCosts, assurance_value, bank_airspace, churn_profit, indexed_margins,
    internalization_benefit, leverage_covenant, reprice, value_per_cy,
};
use fwaste_core::units::{CustodyMass, SourceQuantity};
use fwaste_core::{CoreError, CoreResult, Ratio};
use serde_json::{Value, json};

/// A fraction shown as a percentage.
fn percent(value: Ratio, places: u8) -> CoreResult<String> {
    shown(value.checked_mul(Ratio::int(100)?)?, places)
}

pub(super) fn truck_life(f: Fixture<'_>) -> CoreResult<Value> {
    // Both optima are well inside this, so a longer search finds nothing better.
    const LONGEST: u32 = 30;
    let costs = TruckCosts {
        purchase_usd: number(f, "purchase_usd")?,
        resale_start: number(f, "resale_start")?,
        resale_keep: number(f, "resale_keep")?,
        upkeep_usd: number(f, "upkeep_usd")?,
        upkeep_growth_usd: number(f, "upkeep_growth_usd")?,
        downtime_usd: number(f, "downtime_usd")?,
        downtime_power: number(f, "downtime_power")?,
    };
    let rate = number(f, "discount_rate")?;
    let all = economic_life(costs, rate, LONGEST)?;
    let ignoring = TruckCosts {
        downtime_usd: 0.0,
        ..costs
    };
    let without = economic_life(ignoring, rate, LONGEST)?;
    Ok(json!({
        "years": all.years.to_string(),
        "usd_per_yr": format!("{:.0}", all.usd_per_yr),
        "years_ignoring_downtime": without.years.to_string(),
        "usd_per_yr_ignoring_downtime": format!("{:.0}", without.usd_per_yr),
    }))
}

pub(super) fn assurance(f: Fixture<'_>) -> CoreResult<Value> {
    let case = |flagged, collected| {
        assurance_value(
            input(f, "revenue_usd")?,
            input(f, flagged)?,
            input(f, collected)?,
            input(f, "setup_usd")?,
            input(f, "annual_usd")?,
        )
    };
    let few = case("few_flagged", "few_collected")?;
    let many = case("many_flagged", "many_collected")?;
    Ok(json!({
        "few_first_year_usd": shown(few.first_year_usd, 0)?,
        "few_later_year_usd": shown(few.later_year_usd, 0)?,
        "many_first_year_usd": shown(many.first_year_usd, 0)?,
        "many_later_year_usd": shown(many.later_year_usd, 0)?,
    }))
}

pub(super) fn price_rise(f: Fixture<'_>) -> CoreResult<Value> {
    let change = reprice(
        number(f, "accounts")?,
        input(f, "usd_per_month")?,
        input(f, "price_rise")?,
        input(f, "churn")?,
    )?;
    Ok(json!({
        "before_usd_per_yr": shown(change.before_usd_per_yr, 0)?,
        "after_usd_per_yr": shown(change.after_usd_per_yr, 0)?,
        "change_pct": percent(change.change, 2)?,
    }))
}

/// The cases print results and not costs. $60 an account-month, $220,000 a route and five routes come from solving
/// KA-WST-51's three results, and they give KA-WST-52's three exactly.
pub(super) fn price_rise_profit(f: Fixture<'_>) -> CoreResult<Value> {
    let accounts = number(f, "accounts")?;
    let change = reprice(
        accounts,
        input(f, "usd_per_month")?,
        input(f, "price_rise")?,
        input(f, "churn")?,
    )?;
    let costs = AccountCosts {
        account_usd_per_month: input(f, "account_usd_per_month")?,
        route_usd_per_yr: input(f, "route_usd_per_yr")?,
        routes: number(f, "routes")?,
    };
    let profit = churn_profit(accounts, change, costs)?;
    Ok(json!({
        "after_usd_per_yr": shown(change.after_usd_per_yr, 0)?,
        "scattered_usd": shown(profit.scattered_usd, 0)?,
        "concentrated_usd": shown(profit.concentrated_usd, 0)?,
        "average_cost_usd": shown(profit.average_cost_usd, 0)?,
    }))
}

pub(super) fn plant_balance(f: Fixture<'_>) -> CoreResult<Value> {
    let mass = |key, unit| -> CoreResult<CustodyMass> {
        SourceQuantity::parse(f.try_input(key)?, unit)?.custody()
    };
    let residual = plant_residual(
        &[
            mass("inbound_1_lb", "lb")?,
            mass("inbound_2_lb", "lb")?,
            mass("inbound_3_lb", "lb")?,
        ],
        mass("bales_lb", "lb")?,
        mass("residue_kg", "kg")?,
        mass("stock_growth_lb", "lb")?,
    )?;
    Ok(json!({"residual_ug": residual.ug().to_string()}))
}

pub(super) fn own_landfill(f: Fixture<'_>) -> CoreResult<Value> {
    let airspace = input(f, "airspace_usd_per_st")?;
    let saved = internalization_benefit(
        input(f, "tip_avoided_usd_per_st")?,
        input(f, "operating_usd_per_st")?,
        input(f, "cell_and_closure_usd_per_st")?,
        airspace,
    )?;
    // The same airspace by the yard it fills.
    let yard = value_per_cy(airspace, Ratio::ZERO, input(f, "auf_st_per_cy")?)?;
    Ok(json!({
        "benefit_usd_per_st": shown(saved, 0)?,
        "airspace_usd_per_cy": shown(yard, 2)?,
    }))
}

pub(super) fn whose_tons(f: Fixture<'_>) -> CoreResult<Value> {
    let cost = input(f, "cost_usd_per_st")?;
    let worth = |price, auf| value_per_cy(input(f, price)?, cost, input(f, auf)?);
    let own = worth("own_usd_per_st", "msw_st_per_cy")?;
    let third_party = worth("third_party_usd_per_st", "msw_st_per_cy")?;
    let special = worth("special_usd_per_st", "special_st_per_cy")?;
    Ok(json!({
        "own_usd_per_cy": shown(own, 2)?,
        "third_party_usd_per_cy": shown(third_party, 2)?,
        "internalizing_cost_usd_per_cy": shown(third_party.checked_sub(own)?, 2)?,
        "special_usd_per_cy": shown(special, 2)?,
        "own_before_special": (own > special).to_string(),
    }))
}

pub(super) fn bank_or_use(f: Fixture<'_>) -> CoreResult<Value> {
    let wait = |key| {
        bank_airspace(
            number(f, "now_usd_per_cy")?,
            number(f, "later_usd_per_cy")?,
            number(f, key)?,
            number(f, "discount_rate")?,
        )
    };
    let (short, long) = (wait("short_wait_yr")?, wait("long_wait_yr")?);
    Ok(json!({
        "short_wait_usd_per_cy": format!("{:.2}", short.later_value_today_usd),
        "bank_short_wait": short.bank.to_string(),
        "long_wait_usd_per_cy": format!("{:.2}", long.later_value_today_usd),
        "bank_long_wait": long.bank.to_string(),
        "threshold_yr": format!("{:.2}", short.threshold_yr),
    }))
}

pub(super) fn index_drift(f: Fixture<'_>) -> CoreResult<Value> {
    let margins = indexed_margins(
        input(f, "revenue_usd")?,
        input(f, "cost_usd")?,
        input(f, "index")?,
        input(f, "own_cost_growth")?,
        3,
    )?;
    let mut out = json!({});
    for (year, margin) in margins.into_iter().enumerate() {
        out[format!("margin_pct_yr{}", year + 1)] = json!(percent(margin, 2)?);
    }
    Ok(out)
}

pub(super) fn covenant(f: Fixture<'_>) -> CoreResult<Value> {
    let with = |charges| {
        leverage_covenant(
            input(f, "debt_usd")?,
            input(f, "ebitda_usd")?,
            charges,
            input(f, "limit")?,
        )
    };
    let gaap = with(input(f, "accretion_usd")?)?;
    let ifrs = with(Ratio::ZERO)?;
    Ok(json!({
        "us_gaap_multiple": shown(gaap.multiple, 4)?,
        "us_gaap_within_limit": gaap.within_limit.to_string(),
        "us_gaap_shortfall_usd": shown(gaap.shortfall_usd, 0)?,
        "ifrs_multiple": shown(ifrs.multiple, 2)?,
        "ifrs_within_limit": ifrs.within_limit.to_string(),
    }))
}

pub(super) fn survey_share(f: Fixture<'_>) -> CoreResult<Value> {
    let volume = survey_error_volume(input(f, "vertical_error_cm")?, input(f, "area_acres")?)?;
    Ok(json!({
        "volume_m3": shown(volume.checked_mul(m3_per_cy()?)?, 1)?,
        "volume_cy": shown(volume, 0)?,
        "pct_of_a_year": percent(volume.checked_div(input(f, "annual_cy")?)?, 2)?,
    }))
}

pub(super) fn paired_power(f: Fixture<'_>) -> CoreResult<Value> {
    let power = number(f, "power")?;
    let noise: [f64; 2] = [number(f, "low_noise")?, number(f, "high_noise")?];
    let family: f64 = number(f, "family_alpha")?;
    let divided = |key| -> CoreResult<f64> {
        let endpoints: f64 = number(f, key)?;
        if endpoints < 1.0 {
            return Err(CoreError::Invalid("a family has at least one test".into()));
        }
        Ok(family / endpoints)
    };
    let mut out = json!({});
    for (name, alpha) in [
        ("single", number(f, "single_alpha")?),
        ("few", divided("few_tests")?),
        ("many", divided("many_tests")?),
    ] {
        for (level, ratio) in ["low", "high"].into_iter().zip(noise) {
            let worlds = paired_worlds(alpha, power, ratio)?;
            out[format!("{name}_{level}_noise")] = json!(worlds.to_string());
        }
    }
    Ok(out)
}

pub(super) fn stale_figure(f: Fixture<'_>) -> CoreResult<Value> {
    let off = |life| {
        stale_capacity_error(
            input(f, "years_without_data")?,
            input(f, "intake_rel_sd")?,
            input(f, life)?,
        )
    };
    Ok(json!({
        "short_life_error_pct": percent(off("short_life_yr")?, 1)?,
        "long_life_error_pct": percent(off("long_life_yr")?, 1)?,
    }))
}
