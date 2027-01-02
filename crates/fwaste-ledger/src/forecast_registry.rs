//! The forecast registry (BD-016; plan §11, ADR-FCST-01 and 02, OPEN-FCST-1): register before resolve.
//!
//! A forecast is a `ForecastRegistration` effect whose payload is its canonical [`ForecastRecord`]; its
//! [`TimeWitness`] is that commit (journal position, state root, transaction time). A resolution is a `Resolution`
//! effect whose parent is the registration. Both are ordinary journal records, so exactly-once admission, crash
//! recovery, backups, `fwaste-verify bundle` and as-known-at reads apply to them unchanged. A forecast is frozen: its
//! record is the payload its key addresses, so a changed or recalibrated forecast is a new registration.
//!
//! Refusals:
//! - FWASTE-REF-206 (exit 3): a prospective forecast whose horizon has begun by the day it would be committed; a
//!   resolution whose data were published before the registration; a prospective claim for a backtest;
//! - FWASTE-REF-216 (exit 4): a public prospective claim whose witness is not anchored outside the ledger before the
//!   outcome. This is OPEN-FCST-1's default: the local chain serves Sim and backtests, and nothing public.
//!
//! Event time (the horizon), publication time, retrieval time and commit sequence are four separate stamps.
//!
//! Each resolution read by [`known_at`] carries its score ([`crate::forecast_score`], with the monitors of ADR-FCST-03).
//!
//! A sample forecast registers a digest, so its values are stored in the ledger's CAS first ([`store_sample`]).
//! Registration reads them back, re-hashes and counts them: a forecaster cannot register a sample's digest and then
//! withhold the values once the outcome turns against it, which would leave the forecast unscored and its monitor
//! blind.
//!
//! Censored outcomes and an external anchor are still open. Which anchor serves
//! `IndependentlyWitnessedBefore` is OPEN-FCST-1 (LEDGER lead, due M1), so the
//! registry itself never yields a witness stronger than `LocalSequence`.

use crate::cas::{Cas, CasRef};
use crate::digest::Digest;
use crate::error::LedgerError;
use crate::identity::{EffectKey, EffectKind, OccurrenceId, PayloadDigest, StateRoot};
use crate::journal::{self, CommitBody, Intent, Receipt, Writer};
use crate::retention::Retention;
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::Path;

/// The cell every registry effect is admitted under.
pub const CELL: &str = "forecast-registry";
const DAY: i64 = 86_400;

/// Whether a forecast may ever back a prospective claim. A backtest is registered after its outcome on purpose and
/// is labelled as such (ADR-FCST-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Prospective,
    Backtest,
}

/// The truth a forecast is scored against, named before resolution (ADR-FCST-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VintageRule {
    FirstRelease,
    NamedVintage { name: String },
    FinalizationRule { rule: String },
}

impl VintageRule {
    /// The observation this registration asks for. Later releases may be
    /// inspected separately, without resolving an earlier target by accident.
    pub fn declared(&self) -> Vintage {
        match self {
            Self::FirstRelease => Vintage::FirstRelease,
            Self::NamedVintage { name } => Vintage::Named { name: name.clone() },
            Self::FinalizationRule { .. } => Vintage::Final,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantilePoint {
    pub level: Decimal,
    pub value: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryProbability {
    pub category: String,
    pub p: Decimal,
}

/// The forecast distribution: quantiles, categorical probabilities, or the digest of a stored sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Distribution {
    Quantiles {
        points: Vec<QuantilePoint>,
    },
    Categorical {
        probabilities: Vec<CategoryProbability>,
    },
    Sample {
        digest: String,
        n: u64,
    },
}

/// CRPS for continuous outcomes, log or Brier for categorical ones (ADR-FCST-01). The plan's `alpha: f64` is an exact
/// decimal here, because exact values cross the wire as decimal strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoringRule {
    Crps,
    Log,
    Brier,
    IntervalScore { alpha: Decimal },
}

/// What is registered (ADR-FCST-01). Its canonical JSON is the registration's payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForecastRecord {
    pub estimand: String,
    pub subject: String,
    /// The outcome period (event time), `[horizon_start, horizon_end)`.
    pub horizon_start: Date,
    pub horizon_end: Date,
    /// The as-known-at evidence cut the inputs were read at: a ledger state root.
    pub cut: String,
    pub dist: Distribution,
    pub rule: ScoringRule,
    pub resolution_source: String,
    /// The declared resolution delay: the source publishes by this day, or the outcome is recorded as unresolved.
    pub publication_by: Date,
    pub target_vintage: VintageRule,
    pub model: String,
    /// The declared baseline the model's running score is compared with (ADR-FCST-03).
    pub baseline: String,
    pub purpose: Purpose,
}

fn usage(s: impl Into<String>) -> LedgerError {
    LedgerError::Usage(s.into())
}

fn is_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// `d` as an integer count of `10^-scale`, if it fits.
fn scaled(d: &Decimal, scale: u8) -> Option<i128> {
    let up = u32::from(scale.checked_sub(d.scale())?);
    d.mantissa().checked_mul(10i128.checked_pow(up)?)
}

fn cmp_dec(a: &Decimal, b: &Decimal) -> Option<Ordering> {
    let s = a.scale().max(b.scale());
    Some(scaled(a, s)?.cmp(&scaled(b, s)?))
}

fn strictly_between_0_and_1(d: &Decimal) -> bool {
    d.mantissa() > 0
        && scaled(&Decimal::new(1, 0).expect("1"), d.scale()).is_some_and(|one| d.mantissa() < one)
}

fn check_dist(dist: &Distribution) -> Result<(), LedgerError> {
    match dist {
        Distribution::Quantiles { points } => {
            if points.is_empty() {
                return Err(usage("a quantile forecast has at least one quantile"));
            }
            for p in points {
                if !strictly_between_0_and_1(&p.level) {
                    return Err(usage(format!(
                        "quantile level {} is not strictly between 0 and 1",
                        p.level
                    )));
                }
            }
            for w in points.windows(2) {
                if cmp_dec(&w[0].level, &w[1].level) != Some(Ordering::Less) {
                    return Err(usage(format!(
                        "quantile levels {} then {} do not increase",
                        w[0].level, w[1].level
                    )));
                }
                if !matches!(
                    cmp_dec(&w[0].value, &w[1].value),
                    Some(Ordering::Less | Ordering::Equal)
                ) {
                    return Err(usage(format!(
                        "quantile values {} then {} decrease (quantiles cross)",
                        w[0].value, w[1].value
                    )));
                }
            }
        }
        Distribution::Categorical { probabilities } => {
            if probabilities.len() < 2 {
                return Err(usage(
                    "a categorical forecast names at least two categories",
                ));
            }
            let mut seen = std::collections::BTreeSet::new();
            let scale = probabilities.iter().map(|c| c.p.scale()).max().unwrap_or(0);
            let mut sum: i128 = 0;
            for c in probabilities {
                if c.category.trim().is_empty() || !seen.insert(c.category.as_str()) {
                    return Err(usage(format!(
                        "category {:?} is empty or repeated",
                        c.category
                    )));
                }
                let p = scaled(&c.p, scale)
                    .ok_or_else(|| usage(format!("probability {} is too precise", c.p)))?;
                if p < 0 {
                    return Err(usage(format!(
                        "probability {} of {:?} is negative",
                        c.p, c.category
                    )));
                }
                sum = sum
                    .checked_add(p)
                    .ok_or_else(|| usage("probabilities overflow"))?;
            }
            let one = scaled(&Decimal::new(1, 0).expect("1"), scale)
                .ok_or_else(|| usage("probabilities are too precise"))?;
            if sum != one {
                return Err(usage(format!(
                    "probabilities sum to {}, not exactly 1",
                    Decimal::new(sum, scale).map_or_else(|_| sum.to_string(), |d| d.to_string())
                )));
            }
        }
        Distribution::Sample { digest, n } => {
            if !is_digest(digest) || *n == 0 {
                return Err(usage(
                    "a sample forecast names its sample's sha256 digest and a size of at least 1",
                ));
            }
        }
    }
    Ok(())
}

/// `1/2 · alpha` and `1 − 1/2 · alpha`, exactly.
fn central_levels(alpha: &Decimal) -> Option<(Decimal, Decimal)> {
    let s = alpha.scale().checked_add(1)?;
    let lo = alpha.mantissa().checked_mul(5)?;
    let one = 10i128.checked_pow(u32::from(s))?;
    Some((
        Decimal::new(lo, s).ok()?,
        Decimal::new(one.checked_sub(lo)?, s).ok()?,
    ))
}

fn check_rule(rule: &ScoringRule, dist: &Distribution) -> Result<(), LedgerError> {
    match (rule, dist) {
        (ScoringRule::Crps, Distribution::Quantiles { .. } | Distribution::Sample { .. }) => Ok(()),
        // A zero under the log rule is an infinite score if that category happens: no finite record of it exists, and
        // a monitor could only excuse it or refuse it. So a log-scored forecast gives every category some probability.
        (ScoringRule::Log, Distribution::Categorical { probabilities }) => {
            match probabilities.iter().find(|c| c.p.mantissa() == 0) {
                Some(c) => Err(usage(format!(
                    "a log-scored forecast gives every category a positive probability; {:?} has 0, an infinite score \
                     if it happens",
                    c.category
                ))),
                None => Ok(()),
            }
        }
        (ScoringRule::Brier, Distribution::Categorical { .. }) => Ok(()),
        (ScoringRule::IntervalScore { alpha }, Distribution::Quantiles { points }) => {
            if !strictly_between_0_and_1(alpha) {
                return Err(usage(format!(
                    "interval score alpha {alpha} is not strictly between 0 and 1"
                )));
            }
            let (lo, hi) = central_levels(alpha)
                .ok_or_else(|| usage(format!("alpha {alpha} is too precise")))?;
            for want in [lo, hi] {
                if !points
                    .iter()
                    .any(|p| cmp_dec(&p.level, &want) == Some(Ordering::Equal))
                {
                    return Err(usage(format!(
                        "the interval score at alpha {alpha} needs the quantile at level {want}"
                    )));
                }
            }
            Ok(())
        }
        (rule, dist) => Err(usage(format!(
            "scoring rule {rule:?} does not score a {} distribution (CRPS for continuous, log or Brier for categorical)",
            match dist {
                Distribution::Quantiles { .. } => "quantile",
                Distribution::Categorical { .. } => "categorical",
                Distribution::Sample { .. } => "sample",
            }
        ))),
    }
}

impl ForecastRecord {
    pub fn horizon(&self) -> Result<TimeInterval, LedgerError> {
        TimeInterval::new(self.horizon_start, self.horizon_end).map_err(|e| {
            usage(format!(
                "horizon [{}, {}): {e:?}",
                self.horizon_start, self.horizon_end
            ))
        })
    }

    /// Reject a record no forecast can be: an unnamed field, an empty horizon, a resolution declared before the
    /// outcome ends, crossing quantiles, probabilities that do not sum to exactly 1, or a rule that cannot score it.
    pub fn check(&self) -> Result<(), LedgerError> {
        for (name, v) in [
            ("estimand", &self.estimand),
            ("subject", &self.subject),
            ("resolution_source", &self.resolution_source),
            ("model", &self.model),
            ("baseline", &self.baseline),
        ] {
            if v.trim().is_empty() {
                return Err(usage(format!("{name} is empty")));
            }
        }
        if self.model == self.baseline {
            return Err(usage(
                "the baseline is the model itself; name a different baseline (ADR-FCST-03)",
            ));
        }
        self.horizon()?;
        if self.publication_by < self.horizon_end {
            return Err(usage(format!(
                "publication_by {} is before the horizon ends ({})",
                self.publication_by, self.horizon_end
            )));
        }
        if !is_digest(&self.cut) {
            return Err(usage(format!(
                "cut {:?} is not a state root (sha256:<hex>)",
                self.cut
            )));
        }
        match &self.target_vintage {
            VintageRule::NamedVintage { name: s } | VintageRule::FinalizationRule { rule: s }
                if s.trim().is_empty() =>
            {
                return Err(usage(
                    "the target vintage names its vintage or finalization rule",
                ));
            }
            _ => {}
        }
        check_dist(&self.dist)?;
        check_rule(&self.rule, &self.dist)
    }
}

/// An anchor outside the ledger. Which kind serves is OPEN-FCST-1; this names one and the instant it attests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorRef {
    pub scheme: String,
    pub reference: String,
    /// Unix seconds the anchor attests the registration existed by.
    pub at: i64,
}

/// How strongly a registration's time is witnessed (review A08). A local counter and hash chain prove order only
/// relative to their own checkpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WitnessStrength {
    LocalSequence,
    OperatorAttested { operator: String },
    IndependentlyWitnessedBefore { anchor: AnchorRef },
    MultiWitness { anchors: Vec<AnchorRef> },
}

/// When a forecast was registered, and how strongly that is witnessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeWitness {
    pub strength: WitnessStrength,
    pub seq: u64,
    pub root: StateRoot,
    /// The registration's transaction time, Unix seconds.
    pub tx_time: i64,
}

impl TimeWitness {
    /// Whether the witness is anchored outside the ledger strictly before `t` (Unix seconds). One independent anchor
    /// suffices; a multi-witness needs at least two anchors, all before `t`.
    pub fn anchored_before(&self, t: i64) -> bool {
        match &self.strength {
            WitnessStrength::IndependentlyWitnessedBefore { anchor } => anchor.at < t,
            WitnessStrength::MultiWitness { anchors } => {
                anchors.len() >= 2 && anchors.iter().all(|a| a.at < t)
            }
            WitnessStrength::LocalSequence | WitnessStrength::OperatorAttested { .. } => false,
        }
    }
}

/// A registration as committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    /// The forecast's id: its registration's effect key.
    pub forecast: EffectKey,
    pub receipt: Receipt,
    pub witness: TimeWitness,
}

fn civil(secs: i64) -> String {
    let days = secs.div_euclid(DAY);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let rem = secs.rem_euclid(DAY);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

fn ref206(cause: String) -> Refusal {
    Refusal::new(RefCode::Ref206, cause)
}

/// The committed record at `seq`, with its root.
fn record_at(ledger: &Path, seq: u64) -> Result<(CommitBody, StateRoot), LedgerError> {
    journal::records(ledger)?
        .into_iter()
        .find(|(b, _)| b.seq == seq)
        .ok_or_else(|| LedgerError::Io(format!("journal record {seq} is missing")))
}

fn local_witness(ledger: &Path, receipt: &Receipt) -> Result<TimeWitness, LedgerError> {
    let (body, root) = record_at(ledger, receipt.seq)?;
    Ok(TimeWitness {
        strength: WitnessStrength::LocalSequence,
        seq: body.seq,
        root,
        tx_time: body.tx_time,
    })
}

/// The CAS kind a forecast's sample is stored under.
pub const SAMPLE_KIND: &str = "forecast_sample";

/// A sample's canonical bytes: its values in draw order, as a canonical JSON array of decimal strings.
pub fn sample_bytes(values: &[Decimal]) -> Result<Vec<u8>, LedgerError> {
    if values.is_empty() {
        return Err(usage("a forecast sample holds at least one value"));
    }
    to_canonical_bytes(values).map_err(|e| usage(format!("forecast sample: {e:?}")))
}

/// The distribution that registers `values` as a sample: the CAS address of their canonical bytes, and their count.
pub fn sample_distribution(values: &[Decimal]) -> Result<Distribution, LedgerError> {
    let bytes = sample_bytes(values)?;
    Ok(Distribution::Sample {
        digest: Cas::address(SAMPLE_KIND, &bytes).digest.to_string(),
        n: values.len() as u64,
    })
}

/// Store a forecast's sample durably in the writer's CAS, before the forecast that names it registers, and return
/// the distribution that registers it.
pub fn store_sample(w: &Writer, values: &[Decimal]) -> Result<Distribution, LedgerError> {
    let bytes = sample_bytes(values)?;
    let stored = w.put_sample(&bytes)?;
    Ok(Distribution::Sample {
        digest: stored.digest.to_string(),
        n: values.len() as u64,
    })
}

/// The only indirect CAS reference in a forecast. Decode the authenticated record, never an
/// arbitrary payload containing a field named `digest`.
pub(crate) fn registration_sample(payload: &[u8]) -> Result<Option<(Digest, u64)>, LedgerError> {
    let record: ForecastRecord =
        from_canonical_json(payload).map_err(|e| usage(format!("forecast registration: {e}")))?;
    record.check()?;
    if let Distribution::Sample { digest, n } = record.dist {
        Ok(Some((Digest::parse(&digest).map_err(usage)?, n)))
    } else {
        Ok(None)
    }
}

/// A sample distribution's values, read back from the ledger's CAS and re-hashed. A sample that is missing, altered,
/// not an array of decimals or not the registered size is FWASTE-REF-530 (exit 8); one removed under retention is
/// FWASTE-REF-511.
pub fn read_sample(ledger: &Path, dist: &Distribution) -> Result<Vec<Decimal>, LedgerError> {
    let Distribution::Sample { digest, n } = dist else {
        return Err(usage("only a sample distribution has stored values"));
    };
    let d = Digest::parse(digest).map_err(usage)?;
    let retention = Retention::load(ledger).map_err(LedgerError::Io)?;
    read_draws(&Cas::at(ledger), &retention, d, *n)
}

pub(crate) fn read_draws(
    cas: &Cas,
    retention: &Retention,
    digest: Digest,
    n: u64,
) -> Result<Vec<Decimal>, LedgerError> {
    // The registered digest fixes the content; the length is read only so the CAS can compare it.
    let len = std::fs::metadata(cas.object_path(&digest)).map_or(0, |m| m.len());
    let r = CasRef {
        digest,
        kind: SAMPLE_KIND.to_string(),
        len,
    };
    let bytes = cas.get(&r, retention)?;
    let values: Vec<Decimal> = from_canonical_json(&bytes).map_err(|e| {
        LedgerError::refused(
            RefCode::Ref530,
            format!("sample {digest} is not a canonical array of decimals: {e:?}"),
        )
    })?;
    if n == 0 || values.len() as u64 != n {
        return Err(LedgerError::refused(
            RefCode::Ref530,
            format!(
                "sample {digest} holds {} values but was registered with {n}",
                values.len()
            ),
        ));
    }
    Ok(values)
}

/// A sample forecast registers only once its values are in the ledger's CAS and match its digest and size.
pub(crate) fn stored_for_registration(w: &Writer, payload: &[u8]) -> Result<(), LedgerError> {
    let Some((digest, n)) = registration_sample(payload)? else {
        return Ok(());
    };
    match read_draws(w.cas(), w.retention(), digest, n) {
        Ok(_) => Ok(()),
        Err(LedgerError::Refused(r)) if r.code == RefCode::Ref530 => Err(usage(format!(
            "a sample forecast registers only once its values are stored in this ledger's CAS (store_sample), so \
             they cannot be withheld when the outcome turns against it: {}",
            r.cause
        ))),
        Err(e) => Err(e),
    }
}

fn registration_intent<'a>(
    occurrence: OccurrenceId,
    world: World,
    rec: &ForecastRecord,
    payload: &'a [u8],
) -> Result<Intent<'a>, LedgerError> {
    Ok(Intent {
        occurrence,
        kind: EffectKind::ForecastRegistration,
        world,
        cell: CELL,
        payload,
        parents: &[],
        valid: rec.horizon()?,
        expected: None,
    })
}

/// Recover the original receipt and its local time witness together. A retry
/// after the horizon opens is a read, and must never re-register the forecast
/// with a later timestamp or replace an active writer's fencing token.
pub fn registration_retry(
    ledger: &Path,
    occurrence: OccurrenceId,
    world: World,
    rec: &ForecastRecord,
) -> Result<Option<Registered>, LedgerError> {
    rec.check()?;
    let payload = to_canonical_bytes(rec).map_err(|e| usage(format!("forecast record: {e:?}")))?;
    let intent = registration_intent(occurrence, world, rec, &payload)?;
    Ok(
        journal::committed_retry(ledger, &intent)?.map(|(receipt, tx_time)| Registered {
            forecast: receipt.key,
            receipt,
            witness: TimeWitness {
                strength: WitnessStrength::LocalSequence,
                seq: receipt.seq,
                root: receipt.root,
                tx_time,
            },
        }),
    )
}

/// Register `rec` (ADR-FCST-01). Mint `occurrence` once and reuse it on every retry: a retry of a committed
/// registration returns its receipt and witness unchanged, even after the horizon has begun.
///
/// A prospective forecast is refused with REF-206 unless its horizon starts after the day the commit will carry
/// (the writer never lets a commit's time step back, so that day may be later than `now`'s).
pub fn register(
    w: &mut Writer,
    occurrence: OccurrenceId,
    world: World,
    rec: &ForecastRecord,
    now: TxTime,
) -> Result<Registered, LedgerError> {
    register_with_draws(w, occurrence, world, rec, None, now)
}

/// Register a record and, when supplied, persist its exact draws before admitting the effect.
/// The digest and count are part of the reviewed record. A retry must never rewrite a sample
/// that has since expired or hide damage to a committed forecast.
pub fn register_with_draws(
    w: &mut Writer,
    occurrence: OccurrenceId,
    world: World,
    rec: &ForecastRecord,
    draws: Option<&[Decimal]>,
    now: TxTime,
) -> Result<Registered, LedgerError> {
    rec.check()?;
    let payload = to_canonical_bytes(rec).map_err(|e| usage(format!("forecast record: {e:?}")))?;
    let key = EffectKey {
        occurrence,
        payload: PayloadDigest::of(&payload),
    };
    let retry = w.committed(&key).is_some();
    if !retry && rec.purpose == Purpose::Prospective {
        let at = w.commit_time(now);
        if rec.horizon_start.days_since_epoch() <= at.div_euclid(DAY) {
            return Err(LedgerError::Refused(
                ref206(format!(
                    "the forecast's horizon starts {} but it would be registered at {}: the outcome period has begun",
                    rec.horizon_start,
                    civil(at)
                ))
                .with_evidence(format!("horizon [{}, {})", rec.horizon_start, rec.horizon_end))
                .with_evidence(format!("registration time {}", civil(at))),
            ));
        }
    }
    if let Some(values) = draws {
        if sample_distribution(values)? != rec.dist {
            return Err(usage(
                "the draws differ from the sample in the forecast record",
            ));
        }
        if !w.has_occurrence(occurrence) {
            store_sample(w, values)?;
        }
    }
    let it = registration_intent(occurrence, world, rec, &payload)?;
    let receipt = w.admit(&it, now)?;
    if retry {
        let prior = registration_retry(w.root(), occurrence, world, rec)?;
        return prior.filter(|r| r.receipt == receipt).ok_or_else(|| {
            LedgerError::refused(
                RefCode::Ref531,
                "the durable journal no longer confirms the writer's registration receipt",
            )
        });
    }
    let witness = local_witness(w.root(), &receipt)?;
    Ok(Registered {
        forecast: receipt.key,
        receipt,
        witness,
    })
}

/// Which release of the truth a resolution reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Vintage {
    FirstRelease,
    Named { name: String },
    Final,
}

/// The resolved outcome, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Value { value: Decimal },
    Category { category: String },
    Unresolved { reason: String },
}

/// A resolution of one forecast at one vintage. First-release and later-vintage resolutions are separate records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolutionRecord {
    /// The forecast's registration key.
    pub forecast: String,
    pub vintage: Vintage,
    pub outcome: Outcome,
    /// When the resolution data were published, Unix seconds.
    pub published: i64,
    /// When they were retrieved, Unix seconds.
    pub retrieved: i64,
}

/// The registration `key` names, with its record.
fn registration(
    ledger: &Path,
    key: &EffectKey,
) -> Result<(CommitBody, ForecastRecord), LedgerError> {
    let body = journal::records(ledger)?
        .into_iter()
        .map(|(b, _)| b)
        .find(|b| b.key() == *key && b.kind == EffectKind::ForecastRegistration)
        .ok_or_else(|| usage(format!("{key} is not a forecast registration")))?;
    let rec = read_payload::<ForecastRecord>(ledger, &body)?;
    Ok((body, rec))
}

fn read_payload<T: serde::de::DeserializeOwned>(
    ledger: &Path,
    body: &CommitBody,
) -> Result<T, LedgerError> {
    let retention = Retention::load(ledger).map_err(LedgerError::Io)?;
    let bytes = Cas::at(ledger).get(&body.payload, &retention)?;
    from_canonical_json(&bytes)
        .map_err(|e| LedgerError::Io(format!("payload {}: {e:?}", body.payload.digest)))
}

fn resolution_intent<'a>(
    occurrence: OccurrenceId,
    world: World,
    rec: &ForecastRecord,
    payload: &'a [u8],
    parent: &'a EffectKey,
) -> Result<Intent<'a>, LedgerError> {
    Ok(Intent {
        occurrence,
        kind: EffectKind::Resolution,
        world,
        cell: CELL,
        payload,
        parents: std::slice::from_ref(parent),
        valid: rec.horizon()?,
        expected: None,
    })
}

/// Recover only an exact resolution of this forecast. Changing its parent,
/// publication time, outcome or vintage requires a fresh occurrence.
pub fn resolution_retry(
    ledger: &Path,
    occurrence: OccurrenceId,
    forecast: &ForecastView,
    res: &ResolutionRecord,
) -> Result<Option<Receipt>, LedgerError> {
    if res.forecast != forecast.forecast.to_string() {
        return Err(usage("the resolution must name this forecast"));
    }
    let payload =
        to_canonical_bytes(res).map_err(|e| usage(format!("resolution record: {e:?}")))?;
    let intent = resolution_intent(
        occurrence,
        forecast.world,
        &forecast.record,
        &payload,
        &forecast.forecast,
    )?;
    Ok(journal::committed_retry(ledger, &intent)?.map(|(receipt, _)| receipt))
}

/// Record a resolution (ADR-FCST-02). Refused with REF-206 when the resolution data were published before the
/// forecast was registered.
pub fn resolve(
    w: &mut Writer,
    occurrence: OccurrenceId,
    world: World,
    res: &ResolutionRecord,
    now: TxTime,
) -> Result<Receipt, LedgerError> {
    let key = EffectKey::parse(&res.forecast)
        .map_err(|e| usage(format!("forecast {:?}: {e:?}", res.forecast)))?;
    let payload =
        to_canonical_bytes(res).map_err(|e| usage(format!("resolution record: {e:?}")))?;
    let (reg, rec) = registration(w.root(), &key)?;
    if reg.world != world {
        return Err(usage("resolve the forecast in its registration world"));
    }
    if res.retrieved < res.published {
        return Err(usage(format!(
            "retrieved at {} before it was published at {}",
            civil(res.retrieved),
            civil(res.published)
        )));
    }
    if res.published < reg.tx_time {
        return Err(LedgerError::Refused(
            ref206(format!(
                "the resolution data were published at {}, before the forecast was registered at {}",
                civil(res.published),
                civil(reg.tx_time)
            ))
            .with_evidence(format!("forecast {key} registered at seq {}", reg.seq)),
        ));
    }
    match (&res.outcome, &rec.dist) {
        (Outcome::Value { .. }, Distribution::Quantiles { .. } | Distribution::Sample { .. }) => {}
        (Outcome::Category { category }, Distribution::Categorical { probabilities }) => {
            if !probabilities.iter().any(|c| &c.category == category) {
                return Err(usage(format!(
                    "category {category:?} is not one the forecast named"
                )));
            }
        }
        (Outcome::Unresolved { reason }, _) if !reason.trim().is_empty() => {}
        (o, _) => {
            return Err(usage(format!(
                "outcome {o:?} does not resolve this forecast's distribution"
            )));
        }
    }
    if let Vintage::Named { name } = &res.vintage
        && name.trim().is_empty()
    {
        return Err(usage("a named vintage has a name"));
    }
    let it = resolution_intent(occurrence, world, &rec, &payload, &key)?;
    w.admit(&it, now)
}

/// One resolution as committed, with the forecast's score against it (`None` when unresolved).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionView {
    pub record: ResolutionRecord,
    pub seq: u64,
    pub tx_time: i64,
    pub score: Option<crate::forecast_score::Score>,
}

/// A registered forecast and its resolutions, as known at a cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForecastView {
    pub forecast: EffectKey,
    pub world: World,
    pub record: ForecastRecord,
    pub witness: TimeWitness,
    pub resolutions: Vec<ResolutionView>,
}

/// Every forecast registered at or before `cut`, with the resolutions committed at or before it. A resolution or
/// revision recorded after the cut never appears (INV-P13; GATE-DATA-02).
pub fn known_at(ledger: &Path, cut: TxTime) -> Result<Vec<ForecastView>, LedgerError> {
    known_at_with_root(ledger, cut).map(|(_, views)| views)
}

/// Return the root of the exact prefix used for these views. A second read to
/// discover the head could instead see another commit at the same timestamp.
pub fn known_at_with_root(
    ledger: &Path,
    cut: TxTime,
) -> Result<(StateRoot, Vec<ForecastView>), LedgerError> {
    let k = journal::as_known_at(ledger, cut)?;
    Ok((k.head, views_in_prefix(ledger, &k)?))
}

/// Materialize a prefix already checked by the journal. The caller can bind
/// other evidence to that same sequence even if another commit shares its cut.
pub(crate) fn views_in_prefix(
    ledger: &Path,
    k: &journal::KnownAt,
) -> Result<Vec<ForecastView>, LedgerError> {
    let cut = k.cut;
    let mut out: Vec<ForecastView> = Vec::new();
    for (b, root) in &k.records {
        match b.kind {
            EffectKind::ForecastRegistration => out.push(ForecastView {
                forecast: b.key(),
                world: b.world,
                record: read_payload(ledger, b)?,
                witness: TimeWitness {
                    strength: WitnessStrength::LocalSequence,
                    seq: b.seq,
                    root: *root,
                    tx_time: b.tx_time,
                },
                resolutions: Vec::new(),
            }),
            EffectKind::Resolution => {
                let record: ResolutionRecord = read_payload(ledger, b)?;
                // Sim can admit a whole future calendar. A historical read
                // must also respect the publication and retrieval clocks.
                if record.published > cut.unix_seconds() || record.retrieved > cut.unix_seconds() {
                    continue;
                }
                let parent = b.parents.first().copied();
                if let Some(f) = out.iter_mut().find(|f| Some(f.forecast) == parent) {
                    if b.world != f.world || record.forecast != f.forecast.to_string() {
                        return Err(usage("resolution does not match its parent and world"));
                    }
                    let score =
                        crate::forecast_score::score_in(ledger, &f.record, &record.outcome)?;
                    f.resolutions.push(ResolutionView {
                        record,
                        seq: b.seq,
                        tx_time: b.tx_time,
                        score,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Who a prospective claim is made to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// Internal use, Sim and backtest reports.
    Internal,
    /// Any claim made outside the operator: a disclosure, a filing, a published leaderboard.
    Public,
}

/// May `view` back a claim that it was made before its outcome? A backtest never may (REF-206). A public claim needs
/// a witness anchored outside the ledger before the horizon starts (REF-216; OPEN-FCST-1's default).
pub fn check_prospective_claim(view: &ForecastView, audience: Audience) -> Result<(), Refusal> {
    if view.record.purpose == Purpose::Backtest {
        return Err(ref206(format!(
            "forecast {} is a labelled backtest, registered after its outcome; it backs no prospective claim",
            view.forecast
        )));
    }
    let outcome = view.record.horizon_start.days_since_epoch() * DAY;
    if audience == Audience::Public && !view.witness.anchored_before(outcome) {
        return Err(Refusal::new(
            RefCode::Ref216,
            format!(
                "forecast {} is witnessed only by {:?}; a public prospective claim needs an external anchor before {}",
                view.forecast,
                view.witness.strength,
                civil(outcome)
            ),
        ));
    }
    Ok(())
}
