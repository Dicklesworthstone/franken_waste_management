//! Proper scores and monitors for registered forecasts (BD-016; plan §11, ADR-FCST-01 and 03).
//!
//! A score is a pure function of the frozen [`ForecastRecord`] and one resolved [`Outcome`], so each vintage's
//! resolution has its own score and a later revision never rewrites an earlier one. Scores are negatively oriented:
//! lower is better.
//! - **CRPS** from quantiles: twice the mean quantile score over the registered levels,
//!   `(2/K) Σ (1{y < q_k} − τ_k)(q_k − y)`. This is the standard quantile approximation of CRPS. It is exact
//!   rational arithmetic, written to 18 decimal places half-even, and `exact` says whether rounding happened.
//! - **Brier**: `Σ_c (p_c − 1{c = y})²`, exact. An outcome outside the listed categories had probability 0.
//! - **Interval score** at α: `(u − l) + (2/α)(l − y)·1{y < l} + (2/α)(y − u)·1{y > u}`, with `l` and `u` the
//!   α/2 and 1 − α/2 quantiles; exact.
//! - **Log score**: `−ln p_y`. A logarithm has no exact decimal, so this one score is computed with deterministic
//!   integer arithmetic (18-digit fixed point) and written to 12 decimal places, half-even. It is reproducible bit
//!   for bit on every platform. An outcome given probability 0 has an infinite log score. Registration refuses a
//!   log-scored forecast with a zero probability, so a registered forecast never scores infinitely.
//! - **CRPS from a sample**: the CRPS of the sample's empirical distribution,
//!   `(1/n) Σ|x_i − y| − (1/(2n²)) Σ_i Σ_j |x_i − x_j|`, exact. [`score_in`] reads the values from the ledger's CAS
//!   and [`score_sample`] takes them; either way they must hash to the registered digest (FWASTE-REF-530 otherwise).
//!   [`score`] has no ledger, so a sample's score there is [`Score::NotComputable`].
//! - An unresolved outcome has no score.
//!
//! A [`Monitor`] (ADR-FCST-03) and the leaderboard use [`comparison`] to pair one registration on each side
//! on the same target, publication and observation. When the mean excess over at least `min_pairs` pairs is above the
//! threshold, callers must apply [`MonitorStatus::demote`] and widen intervals until recalibration
//! and a new registration. [`Monitor::evaluate_in`] scores sample forecasts from the ledger's CAS. [`Monitor::evaluate`]
//! has no ledger, so it refuses a pair it cannot score rather than leave it out.

use crate::error::LedgerError;
use crate::forecast_registry::{
    Distribution, ForecastRecord, ForecastView, Outcome, ScoringRule, Vintage,
};
use crate::forecast_registry::{read_sample, sample_distribution};
use fwaste_core::claim::{Estimation, KnowledgeStatus};
use fwaste_core::refusal::RefCode;
use fwaste_core::{Ratio, Rounding};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub mod comparison;
use comparison::Comparison;

/// The scale exact scores are written at.
pub const SCORE_SCALE: u8 = 18;
/// The scale the log score is written at.
pub const LOG_SCALE: u8 = 12;

/// A forecast's score against one resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Score {
    /// The score, lower is better. `exact` is false when it was rounded to its scale.
    Value { score: Decimal, exact: bool },
    /// The log score of an outcome the forecast gave probability 0.
    Infinite,
    /// A score that needs data not read here.
    NotComputable { reason: String },
}

fn usage(s: impl Into<String>) -> LedgerError {
    LedgerError::Usage(s.into())
}

fn arith(e: fwaste_core::ArithError) -> LedgerError {
    usage(format!("score arithmetic: {e:?}"))
}

fn r(d: &Decimal) -> Result<Ratio, LedgerError> {
    Ratio::from_decimal(*d).map_err(arith)
}

/// A score before it is written: exact, a log score already at its scale, infinite, or not computable.
enum Raw {
    Exact(Ratio),
    Log(Decimal),
    Infinite,
    NotComputable(String),
}

fn write(raw: Raw) -> Result<Score, LedgerError> {
    Ok(match raw {
        Raw::Exact(x) => {
            let score = x
                .to_decimal(SCORE_SCALE, Rounding::HalfEven)
                .map_err(arith)?;
            Score::Value {
                score,
                exact: r(&score)? == x,
            }
        }
        Raw::Log(score) => Score::Value {
            exact: score.mantissa() == 0,
            score,
        },
        Raw::Infinite => Score::Infinite,
        Raw::NotComputable(reason) => Score::NotComputable { reason },
    })
}

/// The score of a sample forecast `rec` against `outcome`, from the sample's values. They must be the registered
/// values, in draw order: they are re-hashed against the registered digest and counted (FWASTE-REF-530 otherwise).
/// `None` when the outcome is unresolved.
pub fn score_sample(
    rec: &ForecastRecord,
    outcome: &Outcome,
    values: &[Decimal],
) -> Result<Option<Score>, LedgerError> {
    raw_sample(rec, outcome, values)?.map(write).transpose()
}

/// The score of `rec` against `outcome`, reading a sample forecast's values from the CAS of the ledger at `ledger`.
pub fn score_in(
    ledger: &Path,
    rec: &ForecastRecord,
    outcome: &Outcome,
) -> Result<Option<Score>, LedgerError> {
    raw_in(ledger, rec, outcome)?.map(write).transpose()
}

fn raw_in(
    ledger: &Path,
    rec: &ForecastRecord,
    outcome: &Outcome,
) -> Result<Option<Raw>, LedgerError> {
    match (&rec.dist, outcome) {
        (_, Outcome::Unresolved { .. }) => Ok(None),
        (Distribution::Sample { .. }, _) => {
            raw_sample(rec, outcome, &read_sample(ledger, &rec.dist)?)
        }
        _ => raw(rec, outcome),
    }
}

fn raw_sample(
    rec: &ForecastRecord,
    outcome: &Outcome,
    values: &[Decimal],
) -> Result<Option<Raw>, LedgerError> {
    let Distribution::Sample { digest, n } = &rec.dist else {
        return Err(usage("not a sample forecast"));
    };
    let y = match (&rec.rule, outcome) {
        (_, Outcome::Unresolved { .. }) => return Ok(None),
        (ScoringRule::Crps, Outcome::Value { value }) => r(value)?,
        (rule, o) => {
            return Err(usage(format!(
                "a sample forecast is scored by CRPS against a value, not by {rule:?} against {o:?}"
            )));
        }
    };
    if sample_distribution(values)? != rec.dist {
        return Err(LedgerError::refused(
            RefCode::Ref530,
            format!(
                "the {} values given are not the registered sample {digest} of {n}",
                values.len()
            ),
        ));
    }
    Ok(Some(Raw::Exact(empirical_crps(values, y)?)))
}

/// The CRPS of the empirical distribution of `xs` at `y`, exact: `(1/n) Σ|x_i − y| − (1/(2n²)) Σ_i Σ_j |x_i − x_j|`.
/// Over the sorted values the double sum is `2 Σ_k (2k − n − 1) x_(k)`, k from 1, so the cost is n log n.
fn empirical_crps(xs: &[Decimal], y: Ratio) -> Result<Ratio, LedgerError> {
    let mut v = xs.iter().map(r).collect::<Result<Vec<_>, _>>()?;
    v.sort();
    let n = i128::try_from(v.len()).map_err(|_| usage("too many sample values"))?;
    let mut abs = Ratio::int(0).map_err(arith)?;
    let mut spread = Ratio::int(0).map_err(arith)?;
    for (k, x) in (1i128..).zip(&v) {
        let d = x.checked_sub(y).map_err(arith)?;
        abs = abs
            .checked_add(if d.is_negative() { d.negated() } else { d })
            .map_err(arith)?;
        let weight = Ratio::int(2 * k - n - 1).map_err(arith)?;
        spread = spread
            .checked_add(x.checked_mul(weight).map_err(arith)?)
            .map_err(arith)?;
    }
    let count = Ratio::int(n).map_err(arith)?;
    let squared = count.checked_mul(count).map_err(arith)?;
    abs.checked_div(count)
        .and_then(|a| a.checked_sub(spread.checked_div(squared)?))
        .map_err(arith)
}

/// The score of `rec` against `outcome`, under the rule it registered. `None` when the outcome is unresolved.
pub fn score(rec: &ForecastRecord, outcome: &Outcome) -> Result<Option<Score>, LedgerError> {
    raw(rec, outcome)?.map(write).transpose()
}

fn raw(rec: &ForecastRecord, outcome: &Outcome) -> Result<Option<Raw>, LedgerError> {
    let s = match (&rec.rule, &rec.dist, outcome) {
        (_, _, Outcome::Unresolved { .. }) => return Ok(None),
        (_, Distribution::Sample { n, .. }, Outcome::Value { .. }) => Raw::NotComputable(format!(
            "the {n} sample values are in the ledger's CAS, which score_in reads"
        )),
        (ScoringRule::Crps, Distribution::Quantiles { points }, Outcome::Value { value }) => {
            let y = r(value)?;
            let mut sum = Ratio::int(0).map_err(arith)?;
            for p in points {
                let q = r(&p.value)?;
                let tau = r(&p.level)?;
                let below = if y < q { Ratio::int(1) } else { Ratio::int(0) }.map_err(arith)?;
                let term = below
                    .checked_sub(tau)
                    .and_then(|a| a.checked_mul(q.checked_sub(y)?))
                    .map_err(arith)?;
                sum = sum.checked_add(term).map_err(arith)?;
            }
            let k = i128::try_from(points.len()).map_err(|_| usage("too many quantiles"))?;
            Raw::Exact(
                sum.checked_mul(Ratio::new(2, k).map_err(arith)?)
                    .map_err(arith)?,
            )
        }
        (
            ScoringRule::IntervalScore { alpha },
            Distribution::Quantiles { points },
            Outcome::Value { value },
        ) => {
            let a = r(alpha)?;
            let half = a
                .checked_div(Ratio::int(2).map_err(arith)?)
                .map_err(arith)?;
            let one = Ratio::int(1).map_err(arith)?;
            let upper_level = one.checked_sub(half).map_err(arith)?;
            let at = |level: Ratio| -> Result<Ratio, LedgerError> {
                for p in points {
                    if r(&p.level)? == level {
                        return r(&p.value);
                    }
                }
                Err(usage(format!(
                    "the interval score at alpha {alpha} needs the quantile at level {level}"
                )))
            };
            let (l, u) = (at(half)?, at(upper_level)?);
            let y = r(value)?;
            let two_over_alpha = Ratio::int(2)
                .and_then(|t| t.checked_div(a))
                .map_err(arith)?;
            let mut s = u.checked_sub(l).map_err(arith)?;
            if y < l {
                s = s
                    .checked_add(
                        two_over_alpha
                            .checked_mul(l.checked_sub(y).map_err(arith)?)
                            .map_err(arith)?,
                    )
                    .map_err(arith)?;
            }
            if y > u {
                s = s
                    .checked_add(
                        two_over_alpha
                            .checked_mul(y.checked_sub(u).map_err(arith)?)
                            .map_err(arith)?,
                    )
                    .map_err(arith)?;
            }
            Raw::Exact(s)
        }
        (
            ScoringRule::Brier,
            Distribution::Categorical { probabilities },
            Outcome::Category { category },
        ) => {
            let mut sum = Ratio::int(0).map_err(arith)?;
            let mut listed = false;
            for c in probabilities {
                let hit = c.category == *category;
                listed |= hit;
                let o = Ratio::int(i128::from(hit)).map_err(arith)?;
                let d = r(&c.p)?.checked_sub(o).map_err(arith)?;
                sum = sum
                    .checked_add(d.checked_mul(d).map_err(arith)?)
                    .map_err(arith)?;
            }
            if !listed {
                sum = sum
                    .checked_add(Ratio::int(1).map_err(arith)?)
                    .map_err(arith)?;
            }
            Raw::Exact(sum)
        }
        (
            ScoringRule::Log,
            Distribution::Categorical { probabilities },
            Outcome::Category { category },
        ) => match probabilities.iter().find(|c| c.category == *category) {
            Some(c) if r(&c.p)?.num() > 0 => Raw::Log(neg_ln(r(&c.p)?)?),
            _ => Raw::Infinite,
        },
        (rule, _, outcome) => {
            return Err(usage(format!(
                "rule {rule:?} cannot score outcome {outcome:?} against this distribution"
            )));
        }
    };
    Ok(Some(s))
}

// --------------------------------------------------------------------------------------------- fixed-point ln

/// 10^18, the fixed-point unit.
const ONE: i128 = 1_000_000_000_000_000_000;
/// ln 2 × 10^18, rounded (0.693147180559945309417…).
const LN2: i128 = 693_147_180_559_945_309;

/// ln m × 10^18 for an integer 1 ≤ m ≤ 10^19, by m = r·2^k with r in [1, 2) and ln r = 2·atanh((r − 1)/(r + 1)).
fn ln_int(m: i128) -> Result<i128, LedgerError> {
    if !(1..=10 * ONE).contains(&m) {
        return Err(usage(format!("ln of {m} is outside the fixed-point range")));
    }
    let k = 127 - m.leading_zeros() as i128; // 2^k ≤ m < 2^(k+1)
    // r = m / 2^k in fixed point; m · 10^18 ≤ 10^37 fits.
    let r = (m * ONE) >> k;
    let z = (r - ONE) * ONE / (r + ONE); // in [0, 1/3)
    let z2 = z * z / ONE;
    let (mut term, mut sum, mut n) = (z, 0i128, 1i128);
    while term != 0 {
        sum += term / n;
        term = term * z2 / ONE;
        n += 2;
    }
    Ok(k * LN2 + 2 * sum)
}

/// −ln p for a probability 0 < p ≤ 1, written to [`LOG_SCALE`] places half-even.
pub fn neg_ln(p: Ratio) -> Result<Decimal, LedgerError> {
    if p.num() <= 0 || p.num() > p.den() {
        return Err(usage(format!("{p} is not a probability in (0, 1]")));
    }
    let fixed = ln_int(p.den())? - ln_int(p.num())?;
    Ratio::new(fixed, ONE)
        .and_then(|x| x.to_decimal(LOG_SCALE, Rounding::HalfEven))
        .map_err(arith)
}

// --------------------------------------------------------------------------------------------------- monitors

/// A running comparison of a model with its declared baseline (ADR-FCST-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monitor {
    pub model: String,
    pub baseline: String,
    /// Which resolution is scored: first release, a named vintage, or final.
    pub vintage: Vintage,
    /// The fewest scored pairs that can breach.
    pub min_pairs: u32,
    /// The mean excess score (model − baseline) above which the monitor is breached.
    pub threshold: Decimal,
}

/// Where a monitor stands at a cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum MonitorStatus {
    /// Pairs exist on two or more incompatible scoring bases.
    Incomparable,
    /// Fewer than `min_pairs` scored pairs.
    Insufficient {
        pairs: u32,
    },
    Within {
        pairs: u32,
        mean_excess: Decimal,
    },
    /// The model's claims are demoted to `Estimated` until it is recalibrated and registered anew.
    Breached {
        pairs: u32,
        mean_excess: Decimal,
    },
}

/// The point-in-time score and the first time this declared comparison
/// breached. Register a new model identity after recalibration. A later
/// improvement under the same identity does not lift the earlier restriction.
#[derive(Debug)]
pub struct MonitorReview {
    pub current: MonitorStatus,
    pub comparisons: Vec<Comparison>,
    pub first_breach: Option<(i64, MonitorStatus)>,
}

impl MonitorStatus {
    /// On breach, downgrade Known to Estimated. Never promote Unknown or change other dimensions.
    pub fn demote(&self, k: &KnowledgeStatus) -> KnowledgeStatus {
        let mut k = k.clone();
        if matches!(self, MonitorStatus::Breached { .. }) && k.estimation == Estimation::Known {
            k.estimation = Estimation::Estimated;
        }
        k
    }
}

/// How to score a forecast with or without access to the stored samples.
type RawOf<'a> = dyn Fn(&ForecastRecord, &Outcome) -> Result<Option<Raw>, LedgerError> + 'a;

impl Monitor {
    /// Evaluate the declared comparison at one cut. Compare the unrounded
    /// mean with the threshold, writing a decimal only for the display.
    /// Samples require [Self::evaluate_in] to read the registered values.
    pub fn evaluate(&self, views: &[ForecastView]) -> Result<MonitorStatus, LedgerError> {
        self.evaluate_with(views, &raw).map(|(status, _)| status)
    }

    /// Score samples from their values in the ledger's CAS. An infinite
    /// score or a missing, expired or altered sample fails the comparison.
    pub fn evaluate_in(
        &self,
        ledger: &Path,
        views: &[ForecastView],
    ) -> Result<MonitorStatus, LedgerError> {
        self.report_in(ledger, views).map(|(status, _)| status)
    }

    /// Include the registration keys, resolution sequences and exclusion
    /// reasons used by the leaderboard for the same cut.
    pub fn report_in(
        &self,
        ledger: &Path,
        views: &[ForecastView],
    ) -> Result<(MonitorStatus, Vec<Comparison>), LedgerError> {
        self.evaluate_with(views, &|rec, o| raw_in(ledger, rec, o))
    }

    /// Use the complete views from one `known_at` read. The current status
    /// retains its usual meaning. The historical consequence is separate.
    pub fn review_in(
        &self,
        ledger: &Path,
        views: &[ForecastView],
    ) -> Result<MonitorReview, LedgerError> {
        let (current, comparisons) = self.report_in(ledger, views)?;
        let first_breach = comparison::first_breach(self, views, &|rec, o| raw_in(ledger, rec, o))?;
        Ok(MonitorReview {
            current,
            comparisons,
            first_breach,
        })
    }

    /// Evaluate the whole history on the selected registration's scoring
    /// basis. Keep every candidate on that basis, including duplicate and
    /// still unresolved baselines. Filtering only the final mean could hide
    /// a prior breach when two instruments resolved in the same second.
    pub fn review_basis_in(
        &self,
        ledger: &Path,
        mut views: Vec<ForecastView>,
        basis: &comparison::Basis,
    ) -> Result<MonitorReview, LedgerError> {
        views.retain(|v| comparison::Basis::of(v) == *basis);
        self.review_in(ledger, &views)
    }

    fn evaluate_with(
        &self,
        views: &[ForecastView],
        raw_of: &RawOf<'_>,
    ) -> Result<(MonitorStatus, Vec<Comparison>), LedgerError> {
        if self.model.trim().is_empty()
            || self.baseline.trim().is_empty()
            || self.model == self.baseline
        {
            return Err(usage("name a model and a distinct baseline"));
        }
        let groups = comparison::compare_with(
            views,
            Some(&self.model),
            Some(&self.baseline),
            Some(&self.vintage),
            raw_of,
        )?;
        if groups
            .iter()
            .any(|g| g.infinite > 0 || g.not_computable > 0)
        {
            return Err(usage(
                "an infinite score or missing sample prevents a finite comparison",
            ));
        }
        let mut eligible = groups.iter().filter(|g| g.pairs > 0);
        let status = match eligible.next() {
            None => MonitorStatus::Insufficient { pairs: 0 },
            Some(_) if eligible.next().is_some() => MonitorStatus::Incomparable,
            Some(g) => self.classify(g.pairs, g.mean_excess)?,
        };
        Ok((status, groups))
    }

    fn classify(&self, pairs: u32, mean: Option<Ratio>) -> Result<MonitorStatus, LedgerError> {
        if pairs < self.min_pairs {
            return Ok(MonitorStatus::Insufficient { pairs });
        }
        let mean = mean.ok_or_else(|| usage("missing paired mean"))?;
        let mean_excess = mean
            .to_decimal(SCORE_SCALE, Rounding::HalfEven)
            .map_err(arith)?;
        Ok(if mean > r(&self.threshold)? {
            MonitorStatus::Breached { pairs, mean_excess }
        } else {
            MonitorStatus::Within { pairs, mean_excess }
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Ratio {
        Ratio::from_decimal(Decimal::parse(s).unwrap()).unwrap()
    }

    #[test]
    fn neg_ln_matches_known_values_to_12_places() {
        for (prob, want) in [
            ("1", "0.000000000000"),
            ("0.5", "0.693147180560"),
            ("0.25", "1.386294361120"),
            ("0.1", "2.302585092994"),
            ("0.9", "0.105360515658"),
            ("0.3", "1.203972804326"),
            ("0.7", "0.356674943939"),
            ("0.05", "2.995732273554"),
            ("0.000000000000000001", "41.446531673893"),
        ] {
            assert_eq!(neg_ln(p(prob)).unwrap().to_string(), want, "-ln {prob}");
        }
        for bad in ["0", "1.5", "-0.5"] {
            assert!(neg_ln(p(bad)).is_err(), "{bad}");
        }
    }
}
