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
use fwaste_core::time::Date;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

mod history;
pub(super) use history::first_breach;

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

/// Numeric identity without multiplying either mantissa. Keep the registered
/// precision unchanged in the ledger itself.
pub fn normalized(x: Decimal) -> Decimal {
    let (mut m, mut s) = (x.mantissa(), x.scale());
    while s > 0 && m % 10 == 0 {
        m /= 10;
        s -= 1;
    }
    Decimal::new(m, s).expect("reducing a decimal scale")
}

impl Basis {
    /// The same scoring population as the leaderboard. Different subjects
    /// and periods can contribute pairs, different instruments cannot.
    pub fn of(v: &ForecastView) -> Self {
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

/// Both losses are for the same published outcome. Preserve the original
/// model-side decimal spelling and the exact inputs to the subtraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PairedLoss {
    pub published: i64,
    pub outcome: Outcome,
    pub model: Ratio,
    pub baseline: Ratio,
}

/// Name the site and period as well as the original evidence. Never imply
/// a comparison by reporting two losses from incompatible observations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Observation {
    pub forecast: String,
    pub subject: String,
    pub horizon_start: Date,
    pub horizon_end: Date,
    pub cut: String,
    pub publication_by: Date,
    pub resolutions: Vec<u64>,
    pub baselines: Vec<String>,
    pub baseline_resolutions: Vec<u64>,
    pub excluded: Option<Exclusion>,
    pub paired_loss: Option<PairedLoss>,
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
            subject: v.record.subject.clone(),
            horizon_start: v.record.horizon_start,
            horizon_end: v.record.horizon_end,
            cut: v.record.cut.clone(),
            publication_by: v.record.publication_by,
            resolutions: observed.iter().map(|s| s.seq).collect(),
            baselines: candidates.iter().map(|b| b.forecast.to_string()).collect(),
            baseline_resolutions: base.iter().map(|s| s.seq).collect(),
            excluded: None,
            paired_loss: None,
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
                    let model = score.ok_or_else(|| usage("missing model score"))?;
                    let baseline = unique_score(b, y, raw_of)?;
                    let excess = model.checked_sub(baseline).map_err(arith)?;
                    self.differences.add(excess)?;
                    row.paired_loss = Some(PairedLoss {
                        published: a.published,
                        outcome: a.outcome.clone(),
                        model,
                        baseline,
                    });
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

struct Pairing<'a> {
    model: &'a ForecastView,
    unique: bool,
    candidates: &'a [&'a ForecastView],
}

/// Collect the releases for one model, declared baseline and scoring basis
/// before scoring any of its registrations. A release can arrive on either
/// side of one target while other subjects or periods are still waiting.
#[derive(Default)]
struct Series<'a> {
    releases: BTreeMap<Vec<u8>, Group>,
    pairings: Vec<Pairing<'a>>,
}

/// Include registrations with no resolution. They still affect uniqueness.
fn indexed(views: &[ForecastView]) -> Result<BTreeMap<Vec<u8>, Target<'_>>, LedgerError> {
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
    Ok(targets)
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
    let mut targets = indexed(views)?;
    let mut series: BTreeMap<_, Series<'_>> = BTreeMap::new();
    for target in targets.values_mut() {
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
                let group = series
                    .entry(key(&(name, reference, &target.basis))?)
                    .or_default();
                let mut include = |actual: &Vintage| -> Result<(), LedgerError> {
                    group
                        .releases
                        .entry(key(actual)?)
                        .or_insert_with(|| Group::new(v, &target.basis, actual));
                    Ok(())
                };
                if let Some(wanted) = vintage {
                    include(wanted)?;
                } else {
                    include(&target.basis.target_vintage.declared())?;
                    for source in std::iter::once(v).chain(candidates.iter().copied()) {
                        for s in &source.resolutions {
                            include(&s.record.vintage)?;
                        }
                    }
                }
                group.pairings.push(Pairing {
                    model: v,
                    unique: registrations.len() == 1,
                    candidates,
                });
            }
        }
    }
    let mut reports = Vec::new();
    for group in series.into_values() {
        for mut release in group.releases.into_values() {
            for row in &group.pairings {
                release.add(row.model, row.unique, row.candidates, raw_of)?;
            }
            reports.push(release.finish()?);
        }
    }
    Ok(reports)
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
