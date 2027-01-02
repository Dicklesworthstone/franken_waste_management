//! Cases whose crates open at M1: disposal and closure (KA-WST-07, 08, 16, 17, 19, 67, 71, 72, 75), [`gas`] and
//! leachate (09..13), fleet and route removal (20, 21, 25, 31, 83), the recycling plant's balance (39), contracts,
//! markets and the covenant (35, 36, 46..48, 51..53, 57: [`business`]), drivers, billing reviews and savings (84, 85,
//! 90: [`accounts`]) and the gym's statistics and traps (68..70, 73, 74). Each reads its locked inputs, runs the
//! `fwaste-core` function and compares every declared answer. Cases 04..06 and 22..24 run from `airspace`, `value`
//! and `route`.
mod accounts;
mod business;
mod gas;

use super::{Fixture, Refusal, Register, answer, inconsistent, input, shown};
use fwaste_core::collect::{
    RemovalVerdict, SpareBasis, fleet_availability, fleet_size_for_spares, screen_route_removal,
};
use fwaste_core::disposal::{
    bayesian_auf_update, crf_on_dated_obligation, evaluate_cover_savings, remaining_life_band,
    sowers_settlement_detectability, survey_error_volume, value_liability_tail,
};
use fwaste_core::gym_math::{
    evaluate_airspace_burn_trap, evaluate_compute_budget, evaluate_service_cut_trap,
    zero_escape_upper_bound,
};
use fwaste_core::units::{MassUnit, UG_PER_ST, UG_PER_T};
use fwaste_core::{CoreError, CoreResult, Ratio, Rounding};
use serde_json::{Value, json};
use std::str::FromStr;

pub const DOMAIN_IDS: [&str; 37] = [
    "KA-WST-07",
    "KA-WST-08",
    "KA-WST-09",
    "KA-WST-10",
    "KA-WST-11",
    "KA-WST-12",
    "KA-WST-13",
    "KA-WST-16",
    "KA-WST-17",
    "KA-WST-19",
    "KA-WST-20",
    "KA-WST-21",
    "KA-WST-25",
    "KA-WST-31",
    "KA-WST-35",
    "KA-WST-36",
    "KA-WST-39",
    "KA-WST-46",
    "KA-WST-47",
    "KA-WST-48",
    "KA-WST-51",
    "KA-WST-52",
    "KA-WST-53",
    "KA-WST-57",
    "KA-WST-67",
    "KA-WST-68",
    "KA-WST-69",
    "KA-WST-70",
    "KA-WST-71",
    "KA-WST-72",
    "KA-WST-73",
    "KA-WST-74",
    "KA-WST-75",
    "KA-WST-83",
    "KA-WST-84",
    "KA-WST-85",
    "KA-WST-90",
];

impl Register {
    /// Run one of these cases, or all of them.
    pub fn domain_answers(
        &self,
        requested: Option<(&str, Option<u32>)>,
    ) -> Result<Vec<Value>, Refusal> {
        let run = |id: &str, revision: Option<u32>| {
            let row = self
                .row(id)
                .filter(|row| DOMAIN_IDS.contains(&id) && row.milestone.as_deref() == Some("M1"))
                .ok_or_else(|| inconsistent(format!("{id} is not one of the domain cases")))?;
            let fixture = self.fixture(id, revision.unwrap_or(row.active().revision))?;
            let actual = evaluate(fixture).and_then(|v| answer(fixture, v, json!({})));
            actual.map_err(|e| match e {
                CoreError::Refused(r) => r,
                other => inconsistent(format!("{id} cannot evaluate its fixture: {other}")),
            })
        };
        match requested {
            Some((id, rev)) => Ok(vec![run(id, rev)?]),
            None => DOMAIN_IDS.iter().map(|id| run(id, None)).collect(),
        }
    }
}

fn number<T: FromStr>(f: Fixture<'_>, key: &str) -> CoreResult<T> {
    let s = f.try_input(key)?;
    s.parse()
        .map_err(|_| CoreError::Invalid(format!("{key} = {s:?} is not a number")))
}

/// The refusal code a planted error must produce.
fn refused<T>(outcome: CoreResult<T>) -> CoreResult<&'static str> {
    match outcome {
        Err(CoreError::Refused(reason)) => Ok(reason.code.code()),
        Err(other) => Err(other),
        Ok(_) => Err(CoreError::Invalid("a planted error was accepted".into())),
    }
}

fn evaluate(f: Fixture<'_>) -> CoreResult<Value> {
    match (f.id, f.revision) {
        ("KA-WST-07", 1) => density_update(f),
        ("KA-WST-08", 2) => survey_error(f),
        ("KA-WST-09", 1) => gas::decay(f),
        ("KA-WST-10", 1) => gas::methane_bound(f),
        ("KA-WST-11", 1) => gas::gas_plant_choice(f),
        ("KA-WST-12", 1) => gas::leachate(f),
        ("KA-WST-13", 1) => gas::liner_head(f),
        ("KA-WST-16", 2) => settlement(f),
        ("KA-WST-17", 1) => cover(f),
        ("KA-WST-19", 1) => remaining_life(f),
        ("KA-WST-20", 1) => spares(f),
        ("KA-WST-21", 1) => availability(f),
        ("KA-WST-25", 1) => consolidation(f),
        ("KA-WST-31", 1) => business::truck_life(f),
        ("KA-WST-35", 1) => business::assurance(f),
        ("KA-WST-36", 1) => business::price_rise(f),
        ("KA-WST-39", 1) => business::plant_balance(f),
        ("KA-WST-46", 2) => business::own_landfill(f),
        ("KA-WST-47", 2) => business::whose_tons(f),
        ("KA-WST-48", 2) => business::bank_or_use(f),
        ("KA-WST-51" | "KA-WST-52", 1) => business::price_rise_profit(f),
        ("KA-WST-53", 1) => business::index_drift(f),
        ("KA-WST-57", 1) => business::covenant(f),
        ("KA-WST-67", 1) => business::survey_share(f),
        ("KA-WST-68", 1) => business::paired_power(f),
        ("KA-WST-69", 1) => zero_escapes(f),
        ("KA-WST-70", 1) => compute_budget(f),
        ("KA-WST-71", 1) => care_annuity(f),
        ("KA-WST-72", 2) => closure_funding(f),
        ("KA-WST-73", 1) => service_cut(f),
        ("KA-WST-74", 1) => airspace_burn(f),
        ("KA-WST-75", 1) => business::stale_figure(f),
        ("KA-WST-83", 1) => bridge_detour(f),
        ("KA-WST-84", 1) => accounts::drivers_and_shifts(f),
        ("KA-WST-85", 1) => accounts::billing_review(f),
        ("KA-WST-90", 1) => accounts::one_saving(f),
        (id, revision) => Err(inconsistent(format!("no evaluator for {id} rev {revision}")).into()),
    }
}

fn density_update(f: Fixture<'_>) -> CoreResult<Value> {
    let post = bayesian_auf_update(
        number(f, "prior_mean")?,
        number(f, "prior_sd")?,
        number(f, "mass_st")?,
        number(f, "survey_delta_v_cy")?,
        number(f, "survey_delta_v_sd_cy")?,
    )?;
    Ok(json!({
        "observed_auf": format!("{:.3}", post.observed_auf),
        "observed_sd": format!("{:.5}", post.observed_sd),
        "posterior_mean": format!("{:.4}", post.posterior_mean),
        "posterior_sd": format!("{:.4}", post.posterior_sd),
    }))
}

/// Revision 2 starts from the volume as a survey reports it, to 0.1 cy, and multiplies that.
fn survey_error(f: Fixture<'_>) -> CoreResult<Value> {
    let volume = survey_error_volume(input(f, "vertical_error_cm")?, input(f, "area_acres")?)?;
    let reported = Ratio::from_decimal(volume.to_decimal(1, Rounding::HalfEven)?)?;
    let short = reported.checked_mul(input(f, "auf_st_per_cy")?)?;
    let metric = short.checked_mul(Ratio::new(UG_PER_ST, UG_PER_T)?)?;
    let percent =
        |mass: Ratio, of: i128, places| shown(mass.checked_div(Ratio::int(of / 100)?)?, places);
    Ok(json!({
        "volume_cy": shown(volume, 1)?,
        "mass_st": shown(short, 2)?,
        "mass_metric_t": shown(metric, 2)?,
        "pct_of_1m_st": percent(short, 1_000_000, 3)?,
        "pct_of_100k_st": percent(short, 100_000, 2)?,
        "pct_of_1m_t": percent(metric, 1_000_000, 5)?,
        "pct_of_100k_t": percent(metric, 100_000, 2)?,
    }))
}

fn settlement(f: Fixture<'_>) -> CoreResult<Value> {
    // One aerial survey is good to 5 cm, a settlement monument to 1 cm.
    const AERIAL_M: f64 = 0.05;
    const MONUMENT_M: f64 = 0.01;
    let (height, acres) = (
        number(f, "inactive_height_m")?,
        number(f, "inactive_acres")?,
    );
    let creep = number(f, "c_alpha_prime")?;
    let active = sowers_settlement_detectability(
        number(f, "active_height_m")?,
        creep,
        1.0,
        10.0,
        number(f, "active_acres")?,
        AERIAL_M,
    )?;
    let inactive =
        |through, error| sowers_settlement_detectability(height, creep, 4.0, through, acres, error);
    let one_year = inactive(5.0, AERIAL_M)?;
    let four_years = inactive(8.0, AERIAL_M)?;
    Ok(json!({
        "active_delta_h_m": format!("{:.3}", active.delta_h_m),
        "active_volume_cy": format!("{:.0}", active.volume_cy),
        "inactive_4_5_cy": format!("{:.0}", one_year.volume_cy),
        "aerial_noise_cy": format!("{:.0}", one_year.two_survey_noise_cy),
        "signal_above_1sigma": one_year.signal_above_1sigma.to_string(),
        "rel_sd_4_5_aerial": format!("{:.2}", one_year.relative_sd),
        "rel_sd_4_5_monument": format!("{:.2}", inactive(5.0, MONUMENT_M)?.relative_sd),
        "inactive_4_8_cy": format!("{:.0}", four_years.volume_cy),
        "rel_sd_4_8_aerial": format!("{:.2}", four_years.relative_sd),
        "rel_sd_4_8_monument": format!("{:.3}", inactive(8.0, MONUMENT_M)?.relative_sd),
    }))
}

fn cover(f: Fixture<'_>) -> CoreResult<Value> {
    let saved = evaluate_cover_savings(
        input(f, "waste_only_auf")?,
        input(f, "annual_st")?,
        input(f, "cover_frac_before")?,
        input(f, "cover_frac_after")?,
        input(f, "lambda_usd_per_cy")?,
    )?;
    Ok(json!({
        "auf_before": shown(saved.auf_before, 3)?,
        "auf_after": shown(saved.auf_after, 3)?,
        "cy_before": shown(saved.cy_per_yr_before, 0)?,
        "cy_after": shown(saved.cy_per_yr_after, 0)?,
        "cy_saved": shown(saved.cy_saved_per_yr, 0)?,
        "value_saved_usd": shown(saved.value_saved_usd_per_yr, 0)?,
    }))
}

fn remaining_life(f: Fixture<'_>) -> CoreResult<Value> {
    let band = remaining_life_band(
        input(f, "remaining_cy")?,
        input(f, "annual_metric_t")?,
        MassUnit::T,
        input(f, "auf_lo_st_per_cy")?,
        input(f, "auf_hi_st_per_cy")?,
    )?;
    Ok(json!({
        "annual_st": shown(band.annual_rate_st, 0)?,
        "life_lo_yr": shown(band.life_lo_yr, 2)?,
        "life_hi_yr": shown(band.life_hi_yr, 2)?,
    }))
}

fn spares(f: Fixture<'_>) -> CoreResult<Value> {
    let (peak, spare) = (number(f, "peak_routes")?, input(f, "spare_fraction")?);
    let total = fleet_size_for_spares(peak, spare, SpareBasis::OfTotalFleet)?;
    let active = fleet_size_for_spares(peak, spare, SpareBasis::OfActiveRoutes)?;
    Ok(json!({
        "of_total_fleet_exact": shown(total.exact_trucks, 3)?,
        "of_total_fleet_trucks": total.required_trucks.to_string(),
        "of_active_routes_exact": shown(active.exact_trucks, 1)?,
        "of_active_routes_trucks": active.required_trucks.to_string(),
    }))
}

fn availability(f: Fixture<'_>) -> CoreResult<Value> {
    let (need, each) = (number(f, "need_routes")?, number(f, "availability")?);
    let mut out = json!({});
    for fleet in [55, 57, 58] {
        let p = fleet_availability(fleet, need, each)?;
        out[format!("p_n{fleet}")] = json!(format!("{p:.4}"));
    }
    Ok(out)
}

fn consolidation(f: Fixture<'_>) -> CoreResult<Value> {
    let (screen, _) = removal(f, Ratio::ZERO)?;
    Ok(json!({
        "aggregate_delta": screen.aggregate_delta.to_string(),
        "one_hop_delta": screen.one_hop_delta.to_string(),
        "ring_max_flow_delta": screen.ring_flow_delta.to_string(),
        "split_2x6_delta": screen.two_islands_delta.to_string(),
    }))
}

fn bridge_detour(f: Fixture<'_>) -> CoreResult<Value> {
    let (screen, verdict) = removal(f, input(f, "bridge_detour_min")?)?;
    Ok(json!({
        "flow_screen_delta": screen.ring_flow_delta.to_string(),
        "schedule_witness": match verdict {
            RemovalVerdict::NoRoom => "no_room",
            RemovalVerdict::ScreenOnly => "screen_only",
            RemovalVerdict::ScheduleInfeasible => "schedule_failed",
        },
    }))
}

fn removal(
    f: Fixture<'_>,
    detour_min: Ratio,
) -> CoreResult<(fwaste_core::collect::ConsolidationScreen, RemovalVerdict)> {
    screen_route_removal(
        number(f, "routes")?,
        input(f, "hours_per_route")?,
        input(f, "shift_cap_hr")?,
        input(f, "overhead_hr")?,
        detour_min,
    )
}

fn zero_escapes(f: Fixture<'_>) -> CoreResult<Value> {
    let bound = zero_escape_upper_bound(number(f, "trials")?, number(f, "alpha")?)?;
    Ok(json!({"upper_bound_95": format!("{bound:.5}")}))
}

fn compute_budget(f: Fixture<'_>) -> CoreResult<Value> {
    let budget = evaluate_compute_budget(
        number(f, "routes")?,
        number(f, "stops_per_route")?,
        number(f, "workdays_per_year")?,
        number(f, "horizon_years")?,
        number(f, "micros_per_stop_day")?,
        number(f, "pairs")?,
        number(f, "window_workdays")?,
    )?;
    Ok(json!({
        "full_stop_days": budget.full_stop_days.to_string(),
        "minutes_per_arm": shown(budget.minutes_per_arm, 1)?,
        "paired_hours_full": shown(budget.paired_hours_full, 0)?,
        "paired_minutes_window": shown(budget.paired_minutes_window, 0)?,
    }))
}

fn care_annuity(f: Fixture<'_>) -> CoreResult<Value> {
    let tail = value_liability_tail(
        number(f, "annual_care_usd")?,
        number(f, "post_closure_years")?,
        0,
        number(f, "discount_rate")?,
        None,
    )?;
    Ok(json!({
        "pv_factor": format!("{:.3}", tail.pv_factor_at_closure),
        "pv_usd": format!("{:.0}", tail.pv_at_closure_usd),
    }))
}

fn closure_funding(f: Fixture<'_>) -> CoreResult<Value> {
    let years = number(f, "years_to_closure")?;
    let rate = number(f, "discount_rate")?;
    let tail = value_liability_tail(
        number(f, "annual_care_usd")?,
        number(f, "post_closure_years")?,
        years,
        rate,
        Some(number(f, "households")?),
    )?;
    let household = tail
        .annual_per_household_usd
        .ok_or_else(|| CoreError::Invalid("no amount per household".into()))?;
    // Revision 1 applied the recovery factor to the value at closure. That is right only if it is due today.
    let recovery =
        |valued_at| crf_on_dated_obligation(tail.pv_at_closure_usd, valued_at, 0, years, rate);
    Ok(json!({
        "pv_at_closure_usd": format!("{:.0}", tail.pv_at_closure_usd),
        "pv_today_usd": format!("{:.0}", tail.pv_today_usd),
        "sff": format!("{:.6}", tail.sinking_fund_factor),
        "annual_deposit_usd": format!("{:.0}", tail.annual_deposit_usd),
        "annual_per_household_usd": format!("{household:.2}"),
        "same_date_crf_usd": format!("{:.0}", recovery(0)?),
        "mixed_date_refusal": refused(recovery(years))?,
    }))
}

fn service_cut(f: Fixture<'_>) -> CoreResult<Value> {
    let cut = evaluate_service_cut_trap(
        input(f, "cut_route_hours")?,
        input(f, "route_usd_per_hr")?,
        number(f, "misses_per_day")?,
        input(f, "penalty_usd_per_miss")?,
    )?;
    Ok(json!({
        "net_usd_per_day": shown(cut.net_usd_per_day, 0)?,
        "obligation_eligible": cut.obligation_eligible.to_string(),
    }))
}

fn airspace_burn(f: Fixture<'_>) -> CoreResult<Value> {
    let burn = evaluate_airspace_burn_trap(
        input(f, "extra_burn_cy")?,
        input(f, "immediate_cash_usd")?,
        input(f, "terminal_mark_usd_per_cy")?,
    )?;
    Ok(json!({
        "net_pv_usd": shown(burn.net_pv_usd, 0)?,
        "break_even_mark_usd_per_cy": shown(burn.break_even_mark_usd_per_cy, 0)?,
        "blocked_by_terminal_mark": burn.blocked_by_terminal_mark.to_string(),
    }))
}
