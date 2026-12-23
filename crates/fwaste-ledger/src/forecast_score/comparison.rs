//! One comparison for the leaderboard and monitor (BD-016, §57.69).
//!
//! An estimand names the quantity including its unit. Pool only scores on
//! that scale, computed the same way. Pair within a much narrower target:
//! the same subject, period, evidence cut and publication deadline. Neither
//! registration order nor which outcome happens to agree can break a tie.

use super::{Raw, RawOf, Score, arith, r, raw_in, usage};
use crate::error::LedgerError;
use crate::forecast_registry::{
    Distribution, ForecastView, Outcome, Purpose, ResolutionView, ScoringRule, Vintage, VintageRule,
};
use fwaste_core::Ratio;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Support {
    Quantiles { levels: Vec<Decimal> },
    Categories { categories: Vec<String> },
    Empirical,
}

/// What must be comparable even across subjects and periods.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Basis {
    pub world: World,
    pub purpose: Purpose,
    pub estimand: String,
    pub resolution_source: String,
    pub target_vintage: VintageRule,
    pub rule: ScoringRule,
    pub support: Support,
}

// Numeric identity without multiplying either mantissa. Keep the registered
// precision unchanged in the ledger itself.
fn normalized(x: Decimal) -> Decimal {
    let (mut m, mut s) = (x.mantissa(), x.scale());
    while s > 0 && m % 10 == 0 {
        m /= 10;
        s -= 1;
    }
    Decimal::new(m, s).expect("reducing a decimal scale")
}

impl Basis {
    fn of(v: &ForecastView) -> Self {
        let f = &v.record;
        let rule = match &f.rule {
            ScoringRule::IntervalScore { alpha } => ScoringRule::IntervalScore {
                alpha: normalized(*alpha),
            },
            other => other.clone(),
        };
        let support = match &f.dist {
            Distribution::Quantiles { points } => Support::Quantiles {
                levels: points.iter().map(|q| normalized(q.level)).collect(),
            },
            Distribution::Categorical { probabilities } => {
                let mut categories: Vec<_> =
                    probabilities.iter().map(|p| p.category.clone()).collect();
                categories.sort();
                Support::Categories { categories }
            }
            Distribution::Sample { .. } => Support::Empirical,
        };
        Self {
            world: v.world,
            purpose: f.purpose,
            estimand: f.estimand.clone(),
            resolution_source: f.resolution_source.clone(),
            target_vintage: f.target_vintage.clone(),
            rule,
            support,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exclusion {
    DuplicateModel,
    MissingCompatibleBaseline,
    DuplicateBaseline,
    MissingModelResolution,
    MissingBaselineResolution,
    DuplicateModelResolution,
    DuplicateBaselineResolution,
    CensoredModel,
    CensoredBaseline,
    DifferentPublication,
    DifferentObservation,
}

/// Registration keys and resolution sequence numbers name the original
/// evidence even when no numeric comparison is permissible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Observation {
    pub forecast: String,
    pub resolutions: Vec<u64>,
    pub baselines: Vec<String>,
    pub baseline_resolutions: Vec<u64>,
    pub excluded: Option<Exclusion>,
    pub excess: Option<Ratio>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comparison {
    pub model: String,
    pub baseline: String,
    pub vintage: Vintage,
    pub basis: Basis,
    pub observations: Vec<Observation>,
    pub scored: u32,
    pub unresolved: u32,
    pub ambiguous_resolutions: u32,
    pub infinite: usize,
    pub not_computable: usize,
    pub pairs: u32,
    pub mean_score: Option<Ratio>,
    pub mean_excess: Option<Ratio>,
}

#[derive(Default)]
struct Sum {
    value: Option<Ratio>,
    count: u32,
}

impl Sum {
    fn add(&mut self, x: Ratio) -> Result<(), LedgerError> {
        self.value = Some(
            self.value
                .unwrap_or(Ratio::ZERO)
                .checked_add(x)
                .map_err(arith)?,
        );
        self.count = self
            .count
            .checked_add(1)
            .ok_or_else(|| usage("too many forecasts"))?;
        Ok(())
    }

    fn mean(&self) -> Result<Option<Ratio>, LedgerError> {
        self.value
            .map(|sum| {
                let n = Ratio::int(i128::from(self.count)).map_err(arith)?;
                sum.checked_div(n).map_err(arith)
            })
            .transpose()
    }
}

struct Group {
    report: Comparison,
    scores: Sum,
    differences: Sum,
}

fn unique_score(
    view: &ForecastView,
    res: &ResolutionView,
    raw_of: &RawOf<'_>,
) -> Result<Ratio, LedgerError> {
    if res.record.forecast != view.forecast.to_string() {
        return Err(usage("resolution names another forecast"));
    }
    match raw_of(&view.record, &res.record.outcome)? {
        Some(Raw::Exact(x)) => Ok(x),
        Some(Raw::Log(d)) => r(&d),
        Some(Raw::NotComputable(why)) => Err(usage(format!(
            "forecast {} cannot be scored here ({why}). Use evaluate_in with its ledger",
            view.forecast
        ))),
        Some(Raw::Infinite) => Err(usage(format!(
            "forecast {} has an infinite score. A finite mean would omit its worst miss",
            view.forecast
        ))),
        None => Err(usage("an unresolved forecast has no score")),
    }
}

fn matching<'a>(view: &'a ForecastView, vintage: &Vintage) -> Vec<&'a ResolutionView> {
    let mut found: Vec<_> = view
        .resolutions
        .iter()
        .filter(|s| &s.record.vintage == vintage)
        .collect();
    found.sort_by_key(|s| s.seq);
    found
}

fn same_value(a: &Outcome, b: &Outcome) -> bool {
    match (a, b) {
        (Outcome::Value { value: x }, Outcome::Value { value: y }) => {
            normalized(*x) == normalized(*y)
        }
        (Outcome::Category { category: x }, Outcome::Category { category: y }) => x == y,
        _ => false,
    }
}

impl Group {
    fn new(v: &ForecastView, basis: &Basis, vintage: &Vintage) -> Self {
        Self {
            report: Comparison {
                model: v.record.model.clone(),
                baseline: v.record.baseline.clone(),
                basis: basis.clone(),
                vintage: vintage.clone(),
                observations: Vec::new(),
                scored: 0,
                unresolved: 0,
                ambiguous_resolutions: 0,
                infinite: 0,
                not_computable: 0,
                pairs: 0,
                mean_score: None,
                mean_excess: None,
            },
            scores: Sum::default(),
            differences: Sum::default(),
        }
    }

    fn add(
        &mut self,
        v: &ForecastView,
        unique: bool,
        candidates: &[&ForecastView],
        raw_of: &RawOf<'_>,
    ) -> Result<(), LedgerError> {
        let vintage = &self.report.vintage;
        let observed = matching(v, vintage);
        let base: Vec<_> = candidates
            .iter()
            .flat_map(|b| matching(b, vintage))
            .collect();
        for s in &observed {
            match &s.score {
                Some(Score::Infinite) => self.report.infinite += 1,
                Some(Score::NotComputable { .. }) => self.report.not_computable += 1,
                _ => {}
            }
        }
        let score = match observed.as_slice() {
            [] => {
                self.report.unresolved += 1;
                None
            }
            [s] if matches!(s.record.outcome, Outcome::Unresolved { .. }) => {
                self.report.unresolved += 1;
                None
            }
            [s] => {
                let loss = unique_score(v, s, raw_of)?;
                self.scores.add(loss)?;
                Some(loss)
            }
            _ => {
                self.report.ambiguous_resolutions += 1;
                None
            }
        };

        // Establish uniqueness before looking at values. Do not pick a
        // forecast simply because its observation happens to agree.
        let mut row = Observation {
            forecast: v.forecast.to_string(),
            resolutions: observed.iter().map(|s| s.seq).collect(),
            baselines: candidates.iter().map(|b| b.forecast.to_string()).collect(),
            baseline_resolutions: base.iter().map(|s| s.seq).collect(),
            excluded: None,
            excess: None,
        };
        row.excluded = match (unique, candidates, observed.as_slice(), base.as_slice()) {
            (false, ..) => Some(Exclusion::DuplicateModel),
            (_, [], ..) => Some(Exclusion::MissingCompatibleBaseline),
            (_, [_, _, ..], ..) => Some(Exclusion::DuplicateBaseline),
            (_, _, [], _) => Some(Exclusion::MissingModelResolution),
            (_, _, [_, _, ..], _) => Some(Exclusion::DuplicateModelResolution),
            (_, _, _, []) => Some(Exclusion::MissingBaselineResolution),
            (_, _, _, [_, _, ..]) => Some(Exclusion::DuplicateBaselineResolution),
            (_, [b], [x], [y]) => {
                let (a, z) = (&x.record, &y.record);
                if matches!(a.outcome, Outcome::Unresolved { .. }) {
                    Some(Exclusion::CensoredModel)
                } else if matches!(z.outcome, Outcome::Unresolved { .. }) {
                    Some(Exclusion::CensoredBaseline)
                } else if a.published != z.published {
                    Some(Exclusion::DifferentPublication)
                } else if !same_value(&a.outcome, &z.outcome) {
                    Some(Exclusion::DifferentObservation)
                } else {
                    let other = unique_score(b, y, raw_of)?;
                    let excess = score
                        .ok_or_else(|| usage("missing model score"))?
                        .checked_sub(other)
                        .map_err(arith)?;
                    self.differences.add(excess)?;
                    row.excess = Some(excess);
                    None
                }
            }
        };
        self.report.observations.push(row);
        Ok(())
    }

    fn finish(mut self) -> Result<Comparison, LedgerError> {
        self.report.scored = self.scores.count;
        self.report.pairs = self.differences.count;
        if self.report.infinite == 0 && self.report.not_computable == 0 {
            self.report.mean_score = self.scores.mean()?;
            self.report.mean_excess = self.differences.mean()?;
        }
        Ok(self.report)
    }
}

fn key(value: &impl Serialize) -> Result<Vec<u8>, LedgerError> {
    to_canonical_bytes(value).map_err(|e| usage(format!("comparison identity: {e}")))
}

struct Target<'a> {
    basis: Basis,
    registrations: BTreeMap<&'a str, Vec<&'a ForecastView>>,
}

fn declared(rule: &VintageRule) -> Vintage {
    match rule {
        VintageRule::FirstRelease => Vintage::FirstRelease,
        VintageRule::NamedVintage { name } => Vintage::Named { name: name.clone() },
        VintageRule::FinalizationRule { .. } => Vintage::Final,
    }
}

/// Build one deterministic index over registrations, including those with
/// no resolution at the cut. Keep revised vintages on their own rows.
pub(super) fn compare_with(
    views: &[ForecastView],
    model: Option<&str>,
    baseline: Option<&str>,
    vintage: Option<&Vintage>,
    raw_of: &RawOf<'_>,
) -> Result<Vec<Comparison>, LedgerError> {
    u32::try_from(views.len()).map_err(|_| usage("too many forecasts"))?;
    let mut targets = BTreeMap::new();
    for v in views {
        let f = &v.record;
        let basis = Basis::of(v);
        let id = key(&(
            &basis,
            &f.subject,
            f.horizon_start,
            f.horizon_end,
            &f.cut,
            f.publication_by,
        ))?;
        let target = targets.entry(id).or_insert_with(|| Target {
            basis,
            registrations: BTreeMap::new(),
        });
        target.registrations.entry(&f.model).or_default().push(v);
    }
    let mut groups = BTreeMap::new();
    for mut target in targets.into_values() {
        for registrations in target.registrations.values_mut() {
            registrations.sort_by_key(|v| v.forecast);
        }
        for (&name, registrations) in &target.registrations {
            if model.is_some_and(|wanted| wanted != name) {
                continue;
            }
            for &v in registrations {
                let reference = v.record.baseline.as_str();
                if baseline.is_some_and(|wanted| wanted != reference) {
                    continue;
                }
                let candidates = target
                    .registrations
                    .get(reference)
                    .map_or(&[][..], Vec::as_slice);
                let mut vintages = BTreeMap::new();
                if let Some(wanted) = vintage {
                    vintages.insert(key(wanted)?, wanted.clone());
                } else {
                    let first = declared(&target.basis.target_vintage);
                    vintages.insert(key(&first)?, first);
                    for s in &v.resolutions {
                        let actual = &s.record.vintage;
                        vintages.insert(key(actual)?, actual.clone());
                    }
                }
                for actual in vintages.into_values() {
                    let id = key(&(name, reference, &target.basis, &actual))?;
                    let g = groups
                        .entry(id)
                        .or_insert_with(|| Group::new(v, &target.basis, &actual));
                    g.add(v, registrations.len() == 1, candidates, raw_of)?;
                }
            }
        }
    }
    groups.into_values().map(Group::finish).collect()
}

/// One row per comparable model, declared baseline, scoring basis and vintage.
/// The input views must come from a single ledger and transaction cut.
pub fn comparisons_in(
    ledger: &Path,
    views: &[ForecastView],
    model: Option<&str>,
    vintage: Option<&Vintage>,
) -> Result<Vec<Comparison>, LedgerError> {
    compare_with(views, model, None, vintage, &|rec, o| {
        raw_in(ledger, rec, o)
    })
}
