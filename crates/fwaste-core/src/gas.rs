//! Landfill gas and leachate arithmetic (BD-085, BD-086; ADR-LFG-02, ADR-LEACH-01; KA-WST-09..13): first-order decay,
//! the methane a waste can yield, what a gas plant earns when the decay parameters are in dispute, rain that becomes
//! leachate and the head it builds on a liner. Plan §46.2 puts these in `fwaste-disposal`, which opens at M1. Until
//! then they live here so the workspace stays within the seven crates M0 allows.

use crate::ratio::Ratio;
use crate::{CoreError, CoreResult};

/// Cubic feet in a cubic meter, from the international foot.
const FT3_PER_M3: f64 = 1.0 / (0.3048 * 0.3048 * 0.3048);
const MINUTES_PER_YEAR: f64 = 525_600.0;

fn positive(values: &[f64], what: &str) -> CoreResult<()> {
    if values.iter().all(|v| v.is_finite() && *v > 0.0) {
        Ok(())
    } else {
        Err(CoreError::Invalid(format!(
            "{what} must be finite and positive"
        )))
    }
}

// ------------------------------------------------------------------------------------ KA-WST-09

/// A first-order decay parameter set. The Clean Air Act's defaults and the inventory's are two of them, and neither
/// is a measurement of a site.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decay {
    /// Methane potential, m³ CH4 per Mg of waste.
    pub l0_m3_per_mg: f64,
    /// Decay rate per year.
    pub k_per_yr: f64,
}

impl Decay {
    pub fn new(l0_m3_per_mg: f64, k_per_yr: f64) -> CoreResult<Decay> {
        positive(
            &[l0_m3_per_mg, k_per_yr],
            "methane potential and decay rate",
        )?;
        Ok(Decay {
            l0_m3_per_mg,
            k_per_yr,
        })
    }

    /// m³ CH4/yr from one load of waste `age_yr` after it was placed: `k L0 M e^(-k t)`.
    pub fn cohort(self, mass_mg: f64, age_yr: f64) -> CoreResult<f64> {
        positive(&[mass_mg], "waste mass")?;
        if !(age_yr >= 0.0 && age_yr.is_finite()) {
            return Err(CoreError::Invalid("a load's age cannot be negative".into()));
        }
        Ok(self.k_per_yr * self.l0_m3_per_mg * mass_mg * (-self.k_per_yr * age_yr).exp())
    }

    /// m³ CH4/yr after `years` of steady intake: `L0 R (1 - e^(-k T))`, every cohort's rate added up.
    pub fn steady_intake(self, intake_mg_per_yr: f64, years: f64) -> CoreResult<f64> {
        positive(&[intake_mg_per_yr, years], "intake and years of filling")?;
        Ok(self.l0_m3_per_mg * intake_mg_per_yr * -(-self.k_per_yr * years).exp_m1())
    }
}

// ------------------------------------------------------------------------------------ KA-WST-10

/// The most methane a waste can yield, kg CH4/Mg: `DOC · DOCf · MCF · F · 16/12` (Appendix D.4). `DOCf` is an
/// assumption, so an observation above this opens an inconsistency; it does not break physics.
pub fn methane_potential_bound(
    doc: Ratio,
    doc_f: Ratio,
    mcf: Ratio,
    methane_fraction: Ratio,
) -> CoreResult<Ratio> {
    let mut bound = Ratio::new(16_000, 12)?;
    for share in [doc, doc_f, mcf, methane_fraction] {
        if share <= Ratio::ZERO || share > Ratio::ONE {
            return Err(CoreError::Invalid("each fraction must be in (0, 1]".into()));
        }
        bound = bound.checked_mul(share)?;
    }
    Ok(bound)
}

// ------------------------------------------------------------------------------------ KA-WST-11

/// MMBtu/yr collected from `ch4_m3_per_yr` generated.
pub fn collected_mmbtu(
    ch4_m3_per_yr: f64,
    btu_per_scf: f64,
    collection_efficiency: f64,
) -> CoreResult<f64> {
    positive(
        &[ch4_m3_per_yr, btu_per_scf, collection_efficiency],
        "generation, heating value and collection efficiency",
    )?;
    if collection_efficiency > 1.0 {
        return Err(CoreError::Invalid(
            "a system cannot collect more gas than the waste makes".into(),
        ));
    }
    Ok(ch4_m3_per_yr * FT3_PER_M3 * btu_per_scf * collection_efficiency / 1e6)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasPlant {
    /// Inlet capacity in scfm of landfill gas, not of methane.
    pub scfm: f64,
    pub capex_usd: f64,
}

impl GasPlant {
    /// The most the plant can take in a year, running every minute.
    pub fn capacity_mmbtu(self, methane_fraction: f64, btu_per_scf: f64) -> CoreResult<f64> {
        positive(
            &[self.scfm, self.capex_usd, methane_fraction, btu_per_scf],
            "plant size, cost, methane fraction and heating value",
        )?;
        if methane_fraction > 1.0 {
            return Err(CoreError::Invalid("methane fraction exceeds one".into()));
        }
        Ok(self.scfm * methane_fraction * btu_per_scf * MINUTES_PER_YEAR / 1e6)
    }

    /// Sales capped at the plant's capacity, over an annuity, less its cost.
    pub fn npv_usd(
        self,
        available_mmbtu: f64,
        capacity_mmbtu: f64,
        usd_per_mmbtu: f64,
        annuity: f64,
    ) -> CoreResult<f64> {
        positive(
            &[available_mmbtu, capacity_mmbtu, usd_per_mmbtu, annuity],
            "gas, capacity, price and annuity",
        )?;
        Ok(available_mmbtu.min(capacity_mmbtu) * usd_per_mmbtu * annuity - self.capex_usd)
    }
}

/// Each option's largest regret over the states, and the option whose largest regret is least. `payoffs[option][state]`.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimaxRegret {
    pub worst_regret: Vec<f64>,
    /// `None` when two options tie, rather than whichever came first.
    pub choice: Option<usize>,
}

pub fn minimax_regret(payoffs: &[Vec<f64>]) -> CoreResult<MinimaxRegret> {
    let states = payoffs.first().map_or(0, Vec::len);
    if payoffs.len() < 2
        || states == 0
        || payoffs
            .iter()
            .any(|row| row.len() != states || row.iter().any(|v| !v.is_finite()))
    {
        return Err(CoreError::Invalid(
            "regret needs two or more options with a finite payoff in every state".into(),
        ));
    }
    let best = |state: usize| {
        payoffs
            .iter()
            .map(|row| row[state])
            .fold(f64::MIN, f64::max)
    };
    let worst_regret: Vec<f64> = payoffs
        .iter()
        .map(|row| (0..states).map(|s| best(s) - row[s]).fold(0.0, f64::max))
        .collect();
    let least = worst_regret.iter().copied().fold(f64::MAX, f64::min);
    let mut at_least = worst_regret
        .iter()
        .enumerate()
        .filter(|(_, r)| **r == least)
        .map(|(i, _)| i);
    let choice = at_least.next().filter(|_| at_least.next().is_none());
    Ok(MinimaxRegret {
        worst_regret,
        choice,
    })
}

// ------------------------------------------------------------------------------------ KA-WST-12

/// Gallons a year that `share` of the rain on an area sends to the leachate system. An acre is 43,560 ft² and a
/// gallon 231 in³.
pub fn rain_to_leachate_gal(
    rain_in_per_yr: Ratio,
    acres: Ratio,
    share: Ratio,
) -> CoreResult<Ratio> {
    if rain_in_per_yr.is_negative()
        || acres <= Ratio::ZERO
        || share.is_negative()
        || share > Ratio::ONE
    {
        return Err(CoreError::Invalid(
            "rain cannot be negative, the area must be positive and the share in [0, 1]".into(),
        ));
    }
    Ok(rain_in_per_yr
        .checked_mul(acres)?
        .checked_mul(share)?
        .checked_mul(Ratio::new(43_560 * 144, 231)?)?)
}

// ------------------------------------------------------------------------------------ KA-WST-13

/// The deepest liquid on a sloping liner, in meters, by Giroud's unmodified equation: inflow `q` drains through a
/// layer of conductivity `k` along `length_m`. A screen: it knows nothing of pipes, mounding or clogging over time.
pub fn liner_head_m(
    length_m: f64,
    slope_tan: f64,
    inflow_m_per_s: f64,
    conductivity_m_per_s: f64,
) -> CoreResult<f64> {
    positive(
        &[length_m, slope_tan, inflow_m_per_s, conductivity_m_per_s],
        "drainage length, slope, inflow and conductivity",
    )?;
    let cosine = 1.0 / (1.0 + slope_tan * slope_tan).sqrt();
    let steeper = (slope_tan * slope_tan + 4.0 * inflow_m_per_s / conductivity_m_per_s).sqrt();
    Ok(length_m * (steeper - slope_tan) / (2.0 * cosine))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, relative: f64) -> bool {
        (a - b).abs() <= relative * b.abs()
    }

    #[test]
    fn steady_intake_is_its_cohorts_added_up_and_a_cohort_yields_its_potential() {
        let decay = Decay::new(100.0, 0.04).unwrap();
        // 20 years of intake in daily loads, each at the age it has reached.
        let days = 20 * 365;
        let day = 20.0 / f64::from(days);
        let added: f64 = (0..days)
            .map(|d| {
                decay
                    .cohort(500_000.0 * day, (f64::from(d) + 0.5) * day)
                    .unwrap()
            })
            .sum();
        assert!(close(
            decay.steady_intake(500_000.0, 20.0).unwrap(),
            added,
            1e-6
        ));
        // Over 600 years one load gives all but e^-24 of L0 M.
        let steps = 60_000;
        let total: f64 = (0..steps)
            .map(|i| decay.cohort(1_000.0, (f64::from(i) + 0.5) * 0.01).unwrap() * 0.01)
            .sum();
        assert!(close(total, 100.0 * 1_000.0, 1e-6));
        assert!(Decay::new(100.0, 0.0).is_err());
        assert!(decay.cohort(1.0, -1.0).is_err());
    }

    #[test]
    fn a_plant_sells_no_more_than_it_can_take() {
        let plant = GasPlant {
            scfm: 1_000.0,
            capex_usd: 1e6,
        };
        let capacity = plant.capacity_mmbtu(0.5, 1_000.0).unwrap();
        assert!(close(capacity, 262_800.0, 1e-12));
        let at = |gas| plant.npv_usd(gas, capacity, 1.0, 10.0).unwrap();
        assert_eq!(at(capacity * 3.0), at(capacity));
        assert!(at(capacity / 2.0) < at(capacity));
        assert!(collected_mmbtu(1.0, 1_000.0, 1.01).is_err());
    }

    #[test]
    fn regret_picks_the_hedge_and_reports_a_tie_as_no_choice() {
        let hedge = minimax_regret(&[vec![10.0, 0.0], vec![0.0, 10.0], vec![7.0, 7.0]]).unwrap();
        assert_eq!(hedge.worst_regret, [10.0, 10.0, 3.0]);
        assert_eq!(hedge.choice, Some(2));
        let tie = minimax_regret(&[vec![1.0, 0.0], vec![0.0, 1.0]]).unwrap();
        assert_eq!(tie.choice, None);
        assert!(minimax_regret(&[vec![1.0]]).is_err());
        assert!(minimax_regret(&[vec![1.0], vec![1.0, 2.0]]).is_err());
    }

    #[test]
    fn an_inch_on_an_acre_is_27_154_gallons() {
        let one = Ratio::ONE;
        let gallons = rain_to_leachate_gal(one, one, one).unwrap();
        assert_eq!(gallons, Ratio::new(190_080, 7).unwrap());
        assert!(rain_to_leachate_gal(one, one, Ratio::int(2).unwrap()).is_err());
    }

    #[test]
    fn head_on_a_liner_tends_to_the_steep_and_the_flat_limits() {
        // Free drainage: inflow over conductivity times length over sine.
        let steep = liner_head_m(30.0, 0.5, 1e-9, 1e-2).unwrap();
        let sine = 0.5 / 1.25_f64.sqrt();
        assert!(close(steep, 30.0 * 1e-7 / sine, 1e-5));
        // A nearly flat liner: length times the root of inflow over conductivity.
        let flat = liner_head_m(30.0, 1e-9, 1e-8, 1e-4).unwrap();
        assert!(close(flat, 30.0 * 1e-2, 1e-6));
        // Clogging by a thousand raises it.
        assert!(
            liner_head_m(30.0, 0.02, 1e-8, 1e-5).unwrap()
                > liner_head_m(30.0, 0.02, 1e-8, 1e-2).unwrap()
        );
    }

    #[test]
    fn the_methane_bound_refuses_a_share_above_one() {
        let half = Ratio::new(1, 2).unwrap();
        let bound = methane_potential_bound(half, half, Ratio::ONE, half).unwrap();
        assert_eq!(bound, Ratio::new(500, 3).unwrap());
        assert!(methane_potential_bound(half, half, Ratio::int(2).unwrap(), half).is_err());
    }
}
