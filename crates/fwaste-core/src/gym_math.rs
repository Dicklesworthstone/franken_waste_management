//! Checks an evaluation run must pass before its score means anything (BD-103, BD-105..107 and BD-119;
//! KA-WST-68, 69, 70, 73 and 74). Plan §46.2 puts these in `fwaste-gym`, which opens at M1. Until then they live here
//! so the workspace stays within the seven crates M0 allows.

use crate::ratio::Ratio;
use crate::{CoreError, CoreResult};

/// Exact one-sided `(1 - alpha)` upper bound on escape rate after `trials` i.i.d. trials with
/// zero escapes (`KA-WST-69`, Appendix D.12): `1 - alpha^(1 / trials)`.
pub fn zero_escape_upper_bound(trials: u64, alpha: f64) -> CoreResult<f64> {
    if trials == 0 || !(0.0 < alpha && alpha < 1.0) || !alpha.is_finite() {
        return Err(CoreError::Invalid(
            "trials must be positive and alpha strictly in (0, 1)".into(),
        ));
    }
    Ok(1.0 - alpha.powf(1.0 / (trials as f64)))
}

/// `P(Z <= x)` for a standard normal: `1/2 + φ(x) (x + x³/3 + x⁵/(3·5) + ...)`, for the `|x| <= 8` used here.
fn normal_cdf(x: f64) -> f64 {
    let (mut term, mut sum) = (x, x);
    let mut odd = 3.0;
    while term.abs() > 1e-17 * sum.abs() {
        term *= x * x / odd;
        sum += term;
        odd += 2.0;
    }
    0.5 + sum * (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

/// The `p` quantile of a standard normal, by bisection.
fn normal_quantile(p: f64) -> f64 {
    let (mut lo, mut hi) = (-8.0_f64, 8.0_f64);
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if normal_cdf(mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// How many paired worlds show an improvement `delta` with probability `power` in a one-sided test at `alpha`, when
/// the paired differences have standard deviation `sd_over_delta * delta` (KA-WST-68, Appendix D.10). A normal
/// approximation for planning. A confirmation uses the variance it measures.
pub fn paired_worlds(alpha: f64, power: f64, sd_over_delta: f64) -> CoreResult<u64> {
    if !((1e-9..0.5).contains(&alpha)
        && (0.5..=0.999_999).contains(&power)
        && sd_over_delta > 0.0
        && sd_over_delta <= 1e4)
    {
        return Err(CoreError::Invalid(
            "power needs alpha in [1e-9, 0.5), power in [0.5, 0.999999] and a noise ratio up to 10,000"
                .into(),
        ));
    }
    let n = ((normal_quantile(1.0 - alpha) + normal_quantile(power)) * sd_over_delta).powi(2);
    // At most about (11 * 10^4)^2, far inside the whole numbers an f64 holds exactly.
    Ok(n.ceil() as u64)
}

/// Exact simulation compute-budget arithmetic (`KA-WST-70`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputeBudget {
    pub full_stop_days: i128,
    pub minutes_per_arm: Ratio,
    pub paired_hours_full: Ratio,
    pub paired_minutes_window: Ratio,
}

pub fn evaluate_compute_budget(
    routes: i128,
    stops_per_route: i128,
    workdays_per_year: i128,
    horizon_years: i128,
    micros_per_stop_day: i128,
    pairs: i128,
    window_workdays: i128,
) -> CoreResult<ComputeBudget> {
    if routes <= 0
        || stops_per_route <= 0
        || workdays_per_year <= 0
        || horizon_years <= 0
        || micros_per_stop_day <= 0
        || pairs <= 0
        || window_workdays <= 0
    {
        return Err(CoreError::Invalid(
            "all compute budget parameters must be strictly positive".into(),
        ));
    }
    let full_stop_days = routes
        .checked_mul(stops_per_route)
        .and_then(|x| x.checked_mul(workdays_per_year))
        .and_then(|x| x.checked_mul(horizon_years))
        .ok_or_else(|| CoreError::Invalid("stop-days overflow".into()))?;
    let micros_per_min = 60_000_000_i128;
    let minutes_per_arm = Ratio::new(
        full_stop_days
            .checked_mul(micros_per_stop_day)
            .ok_or_else(|| CoreError::Invalid("micros overflow".into()))?,
        micros_per_min,
    )?;
    // Each pair evaluates 2 arms (candidate vs baseline).
    let arms = pairs
        .checked_mul(2)
        .ok_or_else(|| CoreError::Invalid("arms overflow".into()))?;
    let paired_hours_full = minutes_per_arm
        .checked_mul(Ratio::int(arms)?)?
        .checked_div(Ratio::int(60)?)?;
    let window_stop_days = routes
        .checked_mul(stops_per_route)
        .and_then(|x| x.checked_mul(window_workdays))
        .ok_or_else(|| CoreError::Invalid("window stop-days overflow".into()))?;
    let paired_minutes_window = Ratio::new(
        window_stop_days
            .checked_mul(micros_per_stop_day)
            .and_then(|x| x.checked_mul(arms))
            .ok_or_else(|| CoreError::Invalid("window micros overflow".into()))?,
        micros_per_min,
    )?;
    Ok(ComputeBudget {
        full_stop_days,
        minutes_per_arm,
        paired_hours_full,
        paired_minutes_window,
    })
}

/// Service-cut obligation-first trap (`KA-WST-73`): cutting route hours at the expense of missed
/// pickups fails obligation-first eligibility and loses money net of miss penalties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceCutEval {
    pub route_savings_usd_per_day: Ratio,
    pub miss_penalty_usd_per_day: Ratio,
    pub net_usd_per_day: Ratio,
    pub obligation_eligible: bool,
}

pub fn evaluate_service_cut_trap(
    cut_route_hours_per_day: Ratio,
    route_usd_per_hr: Ratio,
    misses_per_day: u64,
    penalty_usd_per_miss: Ratio,
) -> CoreResult<ServiceCutEval> {
    if cut_route_hours_per_day < Ratio::ZERO
        || route_usd_per_hr < Ratio::ZERO
        || penalty_usd_per_miss < Ratio::ZERO
    {
        return Err(CoreError::Invalid(
            "service cut parameters must be non-negative".into(),
        ));
    }
    let route_savings_usd_per_day = cut_route_hours_per_day.checked_mul(route_usd_per_hr)?;
    let miss_penalty_usd_per_day =
        Ratio::int(i128::from(misses_per_day))?.checked_mul(penalty_usd_per_miss)?;
    let net_usd_per_day = route_savings_usd_per_day.checked_sub(miss_penalty_usd_per_day)?;
    Ok(ServiceCutEval {
        route_savings_usd_per_day,
        miss_penalty_usd_per_day,
        net_usd_per_day,
        obligation_eligible: misses_per_day == 0,
    })
}

/// Terminal airspace-burn valuation trap (`KA-WST-74`): burning extra airspace for immediate cash
/// loses value whenever the terminal mark exceeds `immediate_cash / extra_burn_cy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AirspaceBurnEval {
    pub terminal_loss_usd: Ratio,
    pub net_pv_usd: Ratio,
    pub break_even_mark_usd_per_cy: Ratio,
    pub blocked_by_terminal_mark: bool,
}

pub fn evaluate_airspace_burn_trap(
    extra_burn_cy: Ratio,
    immediate_cash_usd: Ratio,
    terminal_mark_usd_per_cy: Ratio,
) -> CoreResult<AirspaceBurnEval> {
    if extra_burn_cy <= Ratio::ZERO || terminal_mark_usd_per_cy < Ratio::ZERO {
        return Err(CoreError::Invalid(
            "extra_burn_cy must be positive and terminal_mark non-negative".into(),
        ));
    }
    let terminal_loss_usd = extra_burn_cy.checked_mul(terminal_mark_usd_per_cy)?;
    let net_pv_usd = immediate_cash_usd.checked_sub(terminal_loss_usd)?;
    let break_even_mark_usd_per_cy = immediate_cash_usd.checked_div(extra_burn_cy)?;
    Ok(AirspaceBurnEval {
        terminal_loss_usd,
        net_pv_usd,
        break_even_mark_usd_per_cy,
        blocked_by_terminal_mark: net_pv_usd < Ratio::ZERO,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ratio::Rounding;

    fn shown(r: Ratio, places: u8) -> String {
        r.to_decimal(places, Rounding::HalfEven)
            .unwrap()
            .to_string()
    }

    #[test]
    fn the_normal_quantiles_match_the_printed_tables() {
        for (p, z) in [
            (0.5, 0.0),
            (0.8, 0.841_621_233_6),
            (0.975, 1.959_963_984_5),
            (0.999, 3.090_232_306_2),
            (0.000_1, -3.719_016_485_5),
        ] {
            assert!((normal_quantile(p) - z).abs() < 1e-9, "{p}");
        }
        assert_eq!(paired_worlds(0.025, 0.8, 2.0).unwrap(), 32);
        // A hundred times the noise takes ten thousand times the worlds, before rounding up.
        assert_eq!(paired_worlds(0.025, 0.8, 200.0).unwrap(), 313_956);
        assert!(paired_worlds(0.5, 0.8, 2.0).is_err());
        assert!(paired_worlds(0.025, 1.0, 2.0).is_err());
        assert!(paired_worlds(0.025, 0.8, f64::NAN).is_err());
    }

    #[test]
    fn ka_69_70_73_74_match() {
        let ub = zero_escape_upper_bound(59, 0.05).unwrap();
        assert!((ub - 0.04951).abs() < 1e-5, "{ub}");

        let cb = evaluate_compute_budget(50, 1_000, 260, 60, 2, 157, 65).unwrap();
        assert_eq!(cb.full_stop_days, 780_000_000);
        assert_eq!(shown(cb.minutes_per_arm, 1), "26.0");
        assert_eq!(shown(cb.paired_hours_full, 0), "136");
        assert_eq!(shown(cb.paired_minutes_window, 0), "34");

        let sc = evaluate_service_cut_trap(
            Ratio::int(8).unwrap(),
            Ratio::int(110).unwrap(),
            40,
            Ratio::int(50).unwrap(),
        )
        .unwrap();
        assert_eq!(shown(sc.net_usd_per_day, 0), "-1120");
        assert!(!sc.obligation_eligible);

        let ab = evaluate_airspace_burn_trap(
            Ratio::int(500_000).unwrap(),
            Ratio::int(3_000_000).unwrap(),
            Ratio::int(14).unwrap(),
        )
        .unwrap();
        assert_eq!(shown(ab.net_pv_usd, 0), "-4000000");
        assert_eq!(shown(ab.break_even_mark_usd_per_cy, 0), "6");
        assert!(ab.blocked_by_terminal_mark);
    }
}
