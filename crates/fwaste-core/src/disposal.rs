//! Disposal arithmetic beside [`crate::airspace`]: how well a survey pins down density and settlement, what less
//! cover saves, how long a site lasts over a density range, and what care after closure costs (BD-080..082 and
//! BD-087; KA-WST-07, 08, 16, 17, 19, 67, 71, 72 and 75). Plan §46.2 puts these in `fwaste-disposal`, which opens at
//! M1. Until then they live here so the workspace stays within the seven crates M0 allows.

use crate::ratio::Ratio;
use crate::refusal::{RefCode, Refusal};
use crate::units::{CustodyMass, MassUnit, UG_PER_ST};
use crate::{CoreError, CoreResult};

/// Exact cubic yards per `(meter * acre)` using international foot (`0.3048 m`),
/// `1 acre = 43,560 ft^2`, `1 cy = 27 ft^3`: `(43560 / 27) / 0.3048 = 1613.333... / 0.3048`.
pub fn cy_per_meter_acre() -> CoreResult<Ratio> {
    // 43560 / 27 = 4840 / 3; dividing by 3048/10000 gives 48_400_000 / 9_144.
    Ok(Ratio::new(48_400_000, 9_144)?)
}

// ------------------------------------------------------------------------------------ KA-WST-07

/// Conjugate Normal-Normal Bayesian AUF filter update (`BD-082`, `TS-4`, `KA-WST-07`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AufPosterior {
    pub observed_auf: f64,
    pub observed_sd: f64,
    pub posterior_mean: f64,
    pub posterior_sd: f64,
}

pub fn bayesian_auf_update(
    prior_mean: f64,
    prior_sd: f64,
    mass_st: f64,
    survey_delta_v_cy: f64,
    survey_delta_v_sd_cy: f64,
) -> CoreResult<AufPosterior> {
    if !(prior_mean > 0.0
        && prior_sd > 0.0
        && mass_st > 0.0
        && survey_delta_v_cy > 0.0
        && survey_delta_v_sd_cy > 0.0)
        || !prior_mean.is_finite()
        || !prior_sd.is_finite()
        || !mass_st.is_finite()
        || !survey_delta_v_cy.is_finite()
        || !survey_delta_v_sd_cy.is_finite()
    {
        return Err(CoreError::Invalid(
            "AUF filter inputs must be finite and strictly positive".into(),
        ));
    }
    let observed_auf = mass_st / survey_delta_v_cy;
    let observed_sd = observed_auf * (survey_delta_v_sd_cy / survey_delta_v_cy);
    let tau_prior = 1.0 / (prior_sd * prior_sd);
    let tau_obs = 1.0 / (observed_sd * observed_sd);
    let post_var = 1.0 / (tau_prior + tau_obs);
    let posterior_mean = post_var * (tau_prior * prior_mean + tau_obs * observed_auf);
    Ok(AufPosterior {
        observed_auf,
        observed_sd,
        posterior_mean,
        posterior_sd: post_var.sqrt(),
    })
}

// ------------------------------------------------------------------------------------ KA-WST-08

/// The volume a uniform elevation error hides over `area_acres` (KA-WST-08).
pub fn survey_error_volume(vertical_error_cm: Ratio, area_acres: Ratio) -> CoreResult<Ratio> {
    if vertical_error_cm <= Ratio::ZERO || area_acres <= Ratio::ZERO {
        return Err(CoreError::Invalid(
            "survey error and area must be positive".into(),
        ));
    }
    Ok(vertical_error_cm
        .checked_div(Ratio::int(100)?)?
        .checked_mul(area_acres)?
        .checked_mul(cy_per_meter_acre()?)?)
}

// ------------------------------------------------------------------------------------ KA-WST-39

/// The mass a recycling plant's own scales leave unexplained: what came in, less bales, residue and the growth of its
/// stock. Report it, whichever sign it has. Booking it as moisture needs a moisture claim (FWASTE-REF-108).
pub fn plant_residual(
    inbound: &[CustodyMass],
    bales: CustodyMass,
    residue: CustodyMass,
    stock_growth: CustodyMass,
) -> CoreResult<CustodyMass> {
    if inbound.is_empty()
        || inbound.iter().any(|m| m.ug() < 0)
        || bales.ug() < 0
        || residue.ug() < 0
    {
        return Err(CoreError::Invalid(
            "a plant balance needs an inbound load, and no weighed mass can be negative".into(),
        ));
    }
    inbound
        .iter()
        .try_fold(CustodyMass::ZERO, |sum, load| sum.checked_add(*load))?
        .checked_sub(bales)?
        .checked_sub(residue)?
        .checked_sub(stock_growth)
}

// ------------------------------------------------------------------------------- KA-WST-67 & 75

/// Cubic meters in a cubic yard, exactly: 0.9144³.
pub fn m3_per_cy() -> CoreResult<Ratio> {
    let yard = Ratio::new(9_144, 10_000)?;
    Ok(yard.checked_mul(yard)?.checked_mul(yard)?)
}

/// Relative error in remaining capacity when the last figure is `years_since` old and intake since is known only to a
/// relative `intake_sd`: the error in the unseen intake over what is left (KA-WST-75).
pub fn stale_capacity_error(
    years_since: Ratio,
    intake_sd: Ratio,
    life_yr: Ratio,
) -> CoreResult<Ratio> {
    if years_since.is_negative() || intake_sd.is_negative() || life_yr <= Ratio::ZERO {
        return Err(CoreError::Invalid(
            "the gap and the intake error cannot be negative and the life must be positive".into(),
        ));
    }
    Ok(years_since.checked_mul(intake_sd)?.checked_div(life_yr)?)
}

// ------------------------------------------------------------------------------------ KA-WST-16

/// Sowers secondary compression settlement vs 2-survey noise detectability (`KA-WST-16 rev 2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettlementDetectability {
    pub delta_h_m: f64,
    pub volume_cy: f64,
    pub two_survey_noise_cy: f64,
    pub relative_sd: f64,
    pub signal_above_1sigma: bool,
}

pub fn sowers_settlement_detectability(
    height_m: f64,
    c_alpha_prime: f64,
    t1_yr: f64,
    t2_yr: f64,
    area_acres: f64,
    single_survey_error_m: f64,
) -> CoreResult<SettlementDetectability> {
    if !(height_m > 0.0
        && c_alpha_prime > 0.0
        && t1_yr > 0.0
        && t2_yr > t1_yr
        && area_acres > 0.0
        && single_survey_error_m > 0.0)
    {
        return Err(CoreError::Invalid(
            "Sowers settlement inputs must be positive with t2 > t1".into(),
        ));
    }
    let cy_per_m_ac = (43_560.0 / 27.0) / 0.3048;
    let delta_h_m = height_m * c_alpha_prime * (t2_yr / t1_yr).log10();
    let volume_cy = delta_h_m * area_acres * cy_per_m_ac;
    let two_survey_noise_cy = 2.0_f64.sqrt() * single_survey_error_m * area_acres * cy_per_m_ac;
    let relative_sd = two_survey_noise_cy / volume_cy;
    Ok(SettlementDetectability {
        delta_h_m,
        volume_cy,
        two_survey_noise_cy,
        relative_sd,
        signal_above_1sigma: volume_cy > two_survey_noise_cy,
    })
}

// ------------------------------------------------------------------------------ KA-WST-17 & 19

/// Cover-fraction reduction savings (`KA-WST-17`): reducing cover share of gross volume from
/// `cover_frac_before` to `cover_frac_after` while holding `waste_only_auf` fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverSavings {
    pub auf_before: Ratio,
    pub auf_after: Ratio,
    pub cy_per_yr_before: Ratio,
    pub cy_per_yr_after: Ratio,
    pub cy_saved_per_yr: Ratio,
    pub value_saved_usd_per_yr: Ratio,
}

pub fn evaluate_cover_savings(
    waste_only_auf: Ratio,
    annual_tons_st: Ratio,
    cover_frac_before: Ratio,
    cover_frac_after: Ratio,
    lambda_usd_per_cy: Ratio,
) -> CoreResult<CoverSavings> {
    let one = Ratio::ONE;
    if waste_only_auf <= Ratio::ZERO
        || annual_tons_st <= Ratio::ZERO
        || cover_frac_before < Ratio::ZERO
        || cover_frac_before >= one
        || cover_frac_after < Ratio::ZERO
        || cover_frac_after >= one
        || lambda_usd_per_cy < Ratio::ZERO
    {
        return Err(CoreError::Invalid(
            "invalid cover-savings inputs: fractions must lie in [0, 1)".into(),
        ));
    }
    let auf_before = waste_only_auf.checked_mul(one.checked_sub(cover_frac_before)?)?;
    let auf_after = waste_only_auf.checked_mul(one.checked_sub(cover_frac_after)?)?;
    let cy_per_yr_before = annual_tons_st.checked_div(auf_before)?;
    let cy_per_yr_after = annual_tons_st.checked_div(auf_after)?;
    let cy_saved_per_yr = cy_per_yr_before.checked_sub(cy_per_yr_after)?;
    let value_saved_usd_per_yr = cy_saved_per_yr.checked_mul(lambda_usd_per_cy)?;
    Ok(CoverSavings {
        auf_before,
        auf_after,
        cy_per_yr_before,
        cy_per_yr_after,
        cy_saved_per_yr,
        value_saved_usd_per_yr,
    })
}

/// Remaining landfill life interval under an AUF interval (`KA-WST-19`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemainingLifeBand {
    pub annual_rate_st: Ratio,
    pub life_lo_yr: Ratio,
    pub life_hi_yr: Ratio,
}

pub fn remaining_life_band(
    remaining_cy: Ratio,
    annual_mass: Ratio,
    unit: MassUnit,
    auf_lo_st_per_cy: Ratio,
    auf_hi_st_per_cy: Ratio,
) -> CoreResult<RemainingLifeBand> {
    if remaining_cy <= Ratio::ZERO
        || annual_mass <= Ratio::ZERO
        || auf_lo_st_per_cy <= Ratio::ZERO
        || auf_hi_st_per_cy < auf_lo_st_per_cy
    {
        return Err(CoreError::Invalid(
            "remaining life requires positive capacity, rate and ordered positive AUF bounds"
                .into(),
        ));
    }
    let annual_rate_st = annual_mass.checked_mul(Ratio::new(unit.ug_per_unit(), UG_PER_ST)?)?;
    let life_lo_yr = remaining_cy
        .checked_mul(auf_lo_st_per_cy)?
        .checked_div(annual_rate_st)?;
    let life_hi_yr = remaining_cy
        .checked_mul(auf_hi_st_per_cy)?
        .checked_div(annual_rate_st)?;
    Ok(RemainingLifeBand {
        annual_rate_st,
        life_lo_yr,
        life_hi_yr,
    })
}

// ------------------------------------------------------------------ KA-WST-71 & 72 (GATE-CLOSE-01)

/// Closure and post-closure care liability tail (`BD-087`, `GATE-CLOSE-01`, `KA-WST-71`, `KA-WST-72 rev 2`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiabilityTailValuation {
    /// Present-value annuity factor at the closure date for `post_closure_years`.
    pub pv_factor_at_closure: f64,
    /// Present value of post-closure care measured at the closure year (`t = years_to_closure`).
    pub pv_at_closure_usd: f64,
    /// Present value of post-closure care discounted to today (`t = 0`).
    pub pv_today_usd: f64,
    /// Sinking-fund factor `SFF(years_to_closure, r)` accumulating to `pv_at_closure_usd`.
    pub sinking_fund_factor: f64,
    /// Capital-recovery factor `CRF(years_to_closure, r)` applied to `pv_today_usd`.
    pub capital_recovery_factor: f64,
    /// Level annual year-end deposit during `1..=years_to_closure` (`pv_at_closure * SFF == pv_today * CRF`).
    pub annual_deposit_usd: f64,
    /// Annual deposit per household when `households > 0`.
    pub annual_per_household_usd: Option<f64>,
}

/// Value a post-closure care stream and its level pre-closure funding schedule (`KA-WST-71`, `KA-WST-72 rev 2`).
///
/// - Valuation date is `t = 0`.
/// - Contributions occur at year-ends `1..=years_to_closure` (when `years_to_closure > 0`).
/// - Post-closure payments of `annual_care_usd` occur at year-ends
///   `(years_to_closure + 1)..=(years_to_closure + post_closure_years)`.
pub fn value_liability_tail(
    annual_care_usd: f64,
    post_closure_years: u32,
    years_to_closure: u32,
    discount_rate: f64,
    households: Option<u64>,
) -> CoreResult<LiabilityTailValuation> {
    if !(annual_care_usd > 0.0
        && annual_care_usd.is_finite()
        && post_closure_years > 0
        && discount_rate > 0.0
        && discount_rate.is_finite())
    {
        return Err(CoreError::Invalid(
            "liability tail requires positive annual care, post-closure horizon and discount rate"
                .into(),
        ));
    }
    if households == Some(0) {
        return Err(CoreError::Invalid(
            "households must be strictly positive".into(),
        ));
    }
    let one_plus_r = 1.0 + discount_rate;
    let pv_factor_at_closure = (1.0
        - one_plus_r.powi(-i32::try_from(post_closure_years).unwrap_or(i32::MAX)))
        / discount_rate;
    let pv_at_closure_usd = annual_care_usd * pv_factor_at_closure;
    let pv_today_usd = if years_to_closure == 0 {
        pv_at_closure_usd
    } else {
        pv_at_closure_usd / one_plus_r.powi(i32::try_from(years_to_closure).unwrap_or(i32::MAX))
    };
    let (sff, crf, annual_deposit_usd) = if years_to_closure == 0 {
        (1.0, 1.0, pv_today_usd)
    } else {
        let t = i32::try_from(years_to_closure).unwrap_or(i32::MAX);
        let growth = one_plus_r.powi(t);
        let sff = discount_rate / (growth - 1.0);
        let crf = discount_rate / (1.0 - one_plus_r.powi(-t));
        (sff, crf, pv_at_closure_usd * sff)
    };
    let annual_per_household_usd = households.map(|h| annual_deposit_usd / (h as f64));
    Ok(LiabilityTailValuation {
        pv_factor_at_closure,
        pv_at_closure_usd,
        pv_today_usd,
        sinking_fund_factor: sff,
        capital_recovery_factor: crf,
        annual_deposit_usd,
        annual_per_household_usd,
    })
}

/// Refuse applying `CRF` directly to a future closure-date PV as if it were located at `t = 0`
/// (`KA-WST-72 rev 2`, `FWASTE-REF-123` — values at different valuation dates cannot be mixed).
pub fn crf_on_dated_obligation(
    obligation_pv_usd: f64,
    obligation_valued_at_year: u32,
    funding_valued_at_year: u32,
    funding_years: u32,
    discount_rate: f64,
) -> CoreResult<f64> {
    if obligation_valued_at_year != funding_valued_at_year {
        return Err(Refusal::new(
            RefCode::Ref123,
            format!(
                "obligation is valued at year {obligation_valued_at_year}, not funding valuation year {funding_valued_at_year}; discount to one valuation date or use SFF"
            ),
        )
        .into());
    }
    if !(obligation_pv_usd > 0.0 && funding_years > 0 && discount_rate > 0.0) {
        return Err(CoreError::Invalid("invalid CRF funding parameters".into()));
    }
    let crf = discount_rate
        / (1.0 - (1.0 + discount_rate).powi(-i32::try_from(funding_years).unwrap_or(i32::MAX)));
    Ok(obligation_pv_usd * crf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() < tolerance
    }

    #[test]
    fn a_plant_balance_keeps_its_residual_whichever_sign_it_has() {
        let m = CustodyMass::from_ug;
        let left = |bales, growth| {
            plant_residual(&[m(70), m(30)], m(bales), m(10), m(growth))
                .unwrap()
                .ug()
        };
        assert_eq!(left(80, 5), 5);
        assert_eq!(left(95, 5), -10);
        // Stock drawn down is mass that came from somewhere.
        assert_eq!(left(95, -5), 0);
        assert!(plant_residual(&[], m(1), m(1), m(0)).is_err());
        assert!(plant_residual(&[m(-1)], m(1), m(1), m(0)).is_err());
    }

    #[test]
    fn a_figure_twice_as_old_is_twice_as_far_off() {
        let r = |n, d| Ratio::new(n, d).unwrap();
        let off = |gap, life| stale_capacity_error(r(gap, 1), r(1, 10), r(life, 1)).unwrap();
        assert_eq!(off(4, 8), r(1, 20));
        assert_eq!(off(8, 8), r(1, 10));
        assert!(off(0, 8).is_zero());
        assert!(stale_capacity_error(r(1, 1), r(1, 10), Ratio::ZERO).is_err());
        // A cubic yard is 27 cubic feet of 0.3048 m.
        assert_eq!(
            m3_per_cy().unwrap(),
            r(27 * 3_048 * 3_048 * 3_048, 1_000_000_000_000)
        );
    }

    #[test]
    fn a_survey_moves_the_density_toward_itself_by_its_precision() {
        // Equal precision: the posterior sits halfway and the variance halves.
        let even = bayesian_auf_update(0.5, 0.06, 600.0, 1_000.0, 100.0).unwrap();
        assert!(close(even.posterior_mean, 0.55, 1e-12));
        assert!(close(even.posterior_sd, 0.06 / 2.0_f64.sqrt(), 1e-12));
        assert!(bayesian_auf_update(0.5, 0.06, 600.0, 1_000.0, 0.0).is_err());
        assert!(bayesian_auf_update(0.5, f64::INFINITY, 600.0, 1_000.0, 1.0).is_err());
    }

    #[test]
    fn a_level_deposit_grows_into_the_obligation_at_closure() {
        let (rate, years) = (0.04, 20);
        let tail = value_liability_tail(250_000.0, 30, years, rate, None).unwrap();
        let mut fund = 0.0;
        for _ in 0..years {
            fund = fund * (1.0 + rate) + tail.annual_deposit_usd;
        }
        assert!(close(fund, tail.pv_at_closure_usd, 1e-4));
        // That fund then pays thirty year-end care bills and is spent.
        for _ in 0..30 {
            fund = fund * (1.0 + rate) - 250_000.0;
        }
        assert!(close(fund, 0.0, 1e-3));
        // Both funding formulas describe the same deposit.
        let recovery = tail.pv_today_usd * tail.capital_recovery_factor;
        assert!(close(recovery, tail.annual_deposit_usd, 1e-6));
    }

    #[test]
    fn a_value_at_closure_cannot_be_funded_as_if_it_were_due_today() {
        let code = crf_on_dated_obligation(4_323_008.33, 20, 0, 20, 0.04)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code;
        assert_eq!(code, RefCode::Ref123);
        assert!(crf_on_dated_obligation(4_323_008.33, 0, 0, 20, 0.04).is_ok());
    }

    #[test]
    fn remaining_life_converts_the_annual_mass_it_is_given() {
        let r = |n, d| Ratio::new(n, d).unwrap();
        let life =
            |mass, unit| remaining_life_band(r(1_000, 1), mass, unit, r(1, 2), r(3, 4)).unwrap();
        let short = life(r(100, 1), MassUnit::St);
        assert_eq!((short.life_lo_yr, short.life_hi_yr), (r(5, 1), r(15, 2)));
        // The same mass written in pounds gives the same life.
        assert_eq!(life(r(200_000, 1), MassUnit::Lb), short);
        assert!(life(r(100, 1), MassUnit::T).life_lo_yr < short.life_lo_yr);
    }
}
