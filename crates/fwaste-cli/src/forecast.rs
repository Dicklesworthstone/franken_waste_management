//! Forecast CLI verbs (`fwaste forecast show|monitor|register|score|leaderboard`, plan §11.3; BD-016):
//! reads, scoring, leaderboards, monitors, and plan-bound prospective registration & resolution over
//! [`fwaste_ledger::forecast_registry`] and [`fwaste_ledger::forecast_score`].
//!
//! - Reads (`show`, `monitor`, `leaderboard`) cut transaction time with `--as-known-at <t>` (INV-P13).
//! - Effects (`register`, and `score --commit`) are plan-bound: `--plan` validates the canonical record, checks
//!   horizon/publication order (`FWASTE-REF-206`), writes nothing to disk, and returns a deterministic `plan_digest`;
//!   `--commit <plan_digest>` verifies the digest and admits the effect into the `fwaste-ledger` journal via
//!   [`register`] / [`resolve`].

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TxTime};
use fwaste_core::{Ratio, Rounding};
use fwaste_ledger::forecast_registry::{
    Audience, Distribution, ForecastRecord, ForecastView, Outcome, Purpose, ResolutionRecord,
    ResolutionView, ScoringRule, TimeWitness, Vintage, WitnessStrength, check_prospective_claim,
    known_at, register as ledger_register, resolve as ledger_resolve,
};
use fwaste_ledger::forecast_score::{Monitor, MonitorStatus, SCORE_SCALE, Score, score_in};
use fwaste_ledger::journal::Writer;
use fwaste_ledger::{EffectKey, LedgerError, OccurrenceId};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::World;
use fwaste_wire::site::Index;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

/// The cut of a read with no `--as-known-at`: every commit.
pub const HEAD: TxTime = TxTime::from_unix_seconds(i64::MAX);

const DAY: i64 = 86_400;
const CLI_LEASE_SECS: i64 = 60;

fn instant(secs: i64) -> Value {
    match TxTime::from_unix_seconds(secs).to_rfc3339() {
        Some(t) => json!(t),
        None => json!(secs),
    }
}

fn witness(w: &TimeWitness) -> Value {
    let strength = match &w.strength {
        WitnessStrength::LocalSequence => json!({"kind": "local_sequence"}),
        WitnessStrength::OperatorAttested { operator } => {
            json!({"kind": "operator_attested", "operator": operator})
        }
        WitnessStrength::IndependentlyWitnessedBefore { anchor } => {
            json!({"kind": "independently_witnessed_before", "anchor": anchor})
        }
        WitnessStrength::MultiWitness { anchors } => {
            json!({"kind": "multi_witness", "anchors": anchors})
        }
    };
    json!({
        "strength": strength,
        "seq": w.seq,
        "root": w.root.0.to_string(),
        "tx_time": instant(w.tx_time),
    })
}

/// Whether the forecast may back a prospective claim to `audience`, and if not, the refusal that says why.
fn may_back(v: &ForecastView, audience: Audience) -> Value {
    match check_prospective_claim(v, audience) {
        Ok(()) => json!({"allowed": true}),
        Err(r) => json!({"allowed": false, "refusal": r.code.code(), "cause": r.cause}),
    }
}

fn resolution(r: &ResolutionView) -> Value {
    json!({
        "vintage": r.record.vintage,
        "outcome": r.record.outcome,
        "published": instant(r.record.published),
        "retrieved": instant(r.record.retrieved),
        "seq": r.seq,
        "tx_time": instant(r.tx_time),
        "score": r.score,
    })
}

fn view(v: &ForecastView) -> Value {
    json!({
        "forecast": v.forecast.to_string(),
        "world": v.world,
        "record": v.record,
        "witness": witness(&v.witness),
        "resolutions": v.resolutions.iter().map(resolution).collect::<Vec<_>>(),
        "may_back": {
            "internal": may_back(v, Audience::Internal),
            "public": may_back(v, Audience::Public),
        },
    })
}

/// What `forecast show` found.
pub enum Shown {
    Report(Value),
    /// `--forecast <key>` names no forecast the ledger held at the cut.
    NoSuchForecast(String),
}

/// `fwaste forecast show <run> [--forecast <key>]`: every forecast the ledger held at `cut`, or the one `only` names,
/// with its record, witness, resolutions and their scores, and whether it may back an internal or a public prospective
/// claim (FWASTE-REF-206, FWASTE-REF-216).
pub fn show(run: &Path, cut: TxTime, only: Option<&EffectKey>) -> Result<Shown, LedgerError> {
    let views = known_at(run, cut)?;
    let picked: Vec<&ForecastView> = views
        .iter()
        .filter(|v| only.is_none_or(|k| v.forecast == *k))
        .collect();
    if let (Some(k), true) = (only, picked.is_empty()) {
        return Ok(Shown::NoSuchForecast(k.to_string()));
    }
    Ok(Shown::Report(json!({
        "kind": "report",
        "count": picked.len(),
        "forecasts": picked.into_iter().map(view).collect::<Vec<_>>(),
    })))
}

/// `fwaste forecast monitor <run> --monitor <file>`: a declared monitor (ADR-FCST-03) evaluated over the forecasts the
/// ledger held at `cut`. A breach demotes the model's claims to `Estimated` until it is recalibrated and registered
/// anew. Sample forecasts are scored from the samples stored in the run's CAS.
pub fn monitor(run: &Path, cut: TxTime, m: &Monitor) -> Result<Value, LedgerError> {
    let status = m.evaluate_in(run, &known_at(run, cut)?)?;
    let consequence = match status {
        MonitorStatus::Breached { .. } => {
            "breached: the model's claims are demoted to estimated until it is recalibrated and registered anew"
        }
        MonitorStatus::Within { .. } => "within: the model's claims keep their knowledge state",
        MonitorStatus::Insufficient { .. } => {
            "insufficient: fewer scored pairs than the monitor needs; nothing is demoted"
        }
    };
    Ok(json!({
        "kind": "report",
        "monitor": m,
        "status": status,
        "consequence": consequence,
    }))
}

/// Derive a deterministic 128-bit `OccurrenceId` from a tag and canonical payload bytes when `--occurrence` is omitted,
/// so retrying `--plan` -> `--commit` over the same record stays idempotent.
fn derive_occurrence(tag: &str, payload: &[u8]) -> OccurrenceId {
    let mut h = Sha256::new();
    h.update(tag.as_bytes());
    h.update(b":");
    h.update(payload);
    let digest = h.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    OccurrenceId::from_bytes(bytes)
}

fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn plan_digest_for(plan_payload: &Value) -> Result<String, LedgerError> {
    let bytes = to_canonical_bytes(plan_payload)
        .map_err(|e| LedgerError::Usage(format!("plan serialization: {e:?}")))?;
    Ok(sha256_prefixed(&bytes))
}

/// Outcome of a planned or committed `forecast.register` or `forecast.score`.
#[derive(Debug)]
pub struct PlanOutcome {
    pub plan_digest: String,
    pub occurrence: OccurrenceId,
    pub result: Value,
    pub receipt_key: Option<String>,
}

/// Whether a forecast leaves one value possible.
fn is_point(dist: &Distribution) -> bool {
    match dist {
        Distribution::Quantiles { points } => {
            let mut values = points.iter().map(|p| Ratio::from_decimal(p.value).ok());
            let first = values.next().flatten();
            values.all(|v| v == first)
        }
        Distribution::Categorical { probabilities } => {
            probabilities.iter().filter(|c| c.p.mantissa() != 0).count() < 2
        }
        Distribution::Sample { n, .. } => *n < 2,
    }
}

/// `fwaste twin forecast register`: what a forecast about a landfill must meet besides [`ForecastRecord::check`]
/// (plan section 37.5). It is about one site of the pinned federal index and was made from that index. It leaves a
/// range (INV-TWIN-1). A release that EPA still publishes will score it (FWASTE-REF-902). Returns the site.
pub fn twin_site(index: &Index, pin: &str, rec: &ForecastRecord) -> Result<Value, LedgerError> {
    rec.check()?;
    let place = match rec.subject.split_once(':') {
        Some(("hh", id)) => index.hh.get(id).map(|r| &r.place),
        Some(("lmop", id)) => index.lmop.get(id).map(|l| &l.place),
        _ => None,
    };
    let Some(place) = place else {
        return Err(LedgerError::Usage(format!(
            "subject {:?} is not a site in this index: a twin forecast is about one landfill, named hh:<id> or lmop:<id>",
            rec.subject
        )));
    };
    if rec.cut != pin {
        return Err(LedgerError::Usage(format!(
            "the forecast was made from {}, not from the index passed here ({pin}): pass that index, or forecast again",
            rec.cut
        )));
    }
    if is_point(&rec.dist) {
        return Err(LedgerError::Refused(
            Refusal::new(
                RefCode::Ref230,
                "a landfill forecast keeps its range: give at least two outcomes that differ",
            )
            .with_arg("<id>", &rec.subject),
        ));
    }
    let withheld = Date::new(2024, 1, 1).expect("a real day");
    if rec.resolution_source.starts_with("epa.ghgrp_hh") && rec.horizon_end > withheld {
        return Err(LedgerError::Refused(
            Refusal::new(
                RefCode::Ref902,
                "the federal landfill filings stop at reporting year 2023, so this forecast would never be scored",
            )
            .with_evidence(format!(
                "horizon [{}, {}) scored by {}",
                rec.horizon_start, rec.horizon_end, rec.resolution_source
            )),
        ));
    }
    Ok(json!({"id": rec.subject, "place": place, "scope": index.scope, "covers": "one_site"}))
}

/// One registration as its plan and its commit both see it. The same record is the same registration whichever command
/// sends it, so the occurrence is derived from the record and not from `verb`.
pub struct Registration<'a> {
    pub verb: &'a str,
    pub run: &'a Path,
    pub world: World,
    pub rec: &'a ForecastRecord,
    pub occurrence: Option<OccurrenceId>,
}

impl Registration<'_> {
    /// The occurrence it is admitted under and the digest of its plan.
    fn plan(&self) -> Result<(OccurrenceId, String), LedgerError> {
        self.rec.check()?;
        let payload = to_canonical_bytes(self.rec)
            .map_err(|e| LedgerError::Usage(format!("forecast record: {e:?}")))?;
        let occ = self
            .occurrence
            .unwrap_or_else(|| derive_occurrence("forecast.register", &payload));
        let digest = plan_digest_for(&json!({
            "verb": self.verb,
            "run": self.run.display().to_string(),
            "world": self.world,
            "occurrence": occ.hex(),
            "record": self.rec,
        }))?;
        Ok((occ, digest))
    }
}

/// Validate a [`ForecastRecord`] and produce its deterministic `plan_digest` without touching disk.
/// Refuses prospective records whose horizon has already begun at `now` with `FWASTE-REF-206`.
pub fn plan_register(asked: &Registration<'_>, now: TxTime) -> Result<PlanOutcome, LedgerError> {
    let (occ, plan_digest) = asked.plan()?;
    let rec = asked.rec;
    if rec.purpose == Purpose::Prospective
        && rec.horizon_start.days_since_epoch() <= now.unix_seconds().div_euclid(DAY)
    {
        return Err(LedgerError::Refused(
            Refusal::new(
                RefCode::Ref206,
                format!(
                    "the forecast's horizon starts {} but it would be registered at {}: the outcome period has begun",
                    rec.horizon_start,
                    now.to_rfc3339().unwrap_or_else(|| format!("{}s", now.unix_seconds()))
                ),
            )
            .with_evidence(format!("horizon [{}, {})", rec.horizon_start, rec.horizon_end)),
        ));
    }
    let result = json!({
        "kind": "report",
        "phase": "plan",
        "plan_digest": plan_digest,
        "occurrence": occ.hex(),
        "run": asked.run.display().to_string(),
        "world": asked.world,
        "record": rec,
        "plan": {
            "verbs": [asked.verb],
            "effects": ["forecast_registration"],
            "admissions": [{"cell": fwaste_ledger::forecast_registry::CELL, "occurrence": occ.hex()}],
        },
    });
    Ok(PlanOutcome {
        plan_digest,
        occurrence: occ,
        result,
        receipt_key: None,
    })
}

/// Commit a planned registration into its ledger via [`ledger_register`], after verifying
/// `commit_digest` matches the canonical plan digest.
pub fn commit_register(
    asked: &Registration<'_>,
    principal: &str,
    commit_digest: &str,
    now: TxTime,
) -> Result<PlanOutcome, LedgerError> {
    let (occ, expected) = asked.plan()?;
    let (run, world, rec) = (asked.run, asked.world, asked.rec);
    if commit_digest != expected {
        return Err(LedgerError::Usage(format!(
            "--commit digest {commit_digest} does not match the canonical plan digest {expected}; run with --plan first"
        )));
    }
    let (mut writer, _rec) = Writer::open(run, principal, now, CLI_LEASE_SECS)?;
    let reg = ledger_register(&mut writer, occ, world, rec, now)?;
    let fv = ForecastView {
        forecast: reg.forecast,
        world,
        record: rec.clone(),
        witness: reg.witness.clone(),
        resolutions: Vec::new(),
    };
    let result = json!({
        "kind": "report",
        "phase": "committed",
        "plan_digest": expected,
        "run": run.display().to_string(),
        "forecast": reg.forecast.to_string(),
        "occurrence": occ.hex(),
        "seq": reg.receipt.seq,
        "root": reg.receipt.root.0.to_string(),
        "witness": witness(&reg.witness),
        "may_back": {
            "internal": may_back(&fv, Audience::Internal),
            "public": may_back(&fv, Audience::Public),
        },
    });
    Ok(PlanOutcome {
        plan_digest: expected,
        occurrence: occ,
        result,
        receipt_key: Some(reg.forecast.to_string()),
    })
}

fn validate_resolution_against_view(
    view: &ForecastView,
    res: &ResolutionRecord,
) -> Result<(), LedgerError> {
    if res.retrieved < res.published {
        return Err(LedgerError::Usage(format!(
            "retrieved at {}s before published at {}s",
            res.retrieved, res.published
        )));
    }
    if res.published < view.witness.tx_time {
        return Err(LedgerError::Refused(
            Refusal::new(
                RefCode::Ref206,
                format!(
                    "the resolution data were published at {}s, before the forecast was registered at {}s",
                    res.published, view.witness.tx_time
                ),
            )
            .with_evidence(format!(
                "forecast {} registered at seq {}",
                view.forecast, view.witness.seq
            )),
        ));
    }
    match (&res.outcome, &view.record.dist) {
        (Outcome::Value { .. }, Distribution::Quantiles { .. } | Distribution::Sample { .. }) => {}
        (Outcome::Category { category }, Distribution::Categorical { probabilities }) => {
            if !probabilities.iter().any(|c| &c.category == category) {
                return Err(LedgerError::Usage(format!(
                    "category {category:?} is not one the forecast named"
                )));
            }
        }
        (Outcome::Unresolved { reason }, _) if !reason.trim().is_empty() => {}
        (o, _) => {
            return Err(LedgerError::Usage(format!(
                "outcome {o:?} does not resolve this forecast's distribution"
            )));
        }
    }
    if let Vintage::Named { name } = &res.vintage
        && name.trim().is_empty()
    {
        return Err(LedgerError::Usage("a named vintage has a name".into()));
    }
    Ok(())
}

/// Pure read-only scoring preview for `fwaste forecast score` (writes nothing to disk).
/// Checks registration existence, publication order (`FWASTE-REF-206`), computes the exact proper score, and returns
/// the deterministic `plan_digest` so callers may optionally commit the resolution with `--commit <plan_digest>`.
pub fn preview_score(
    run: &Path,
    world: World,
    res: &ResolutionRecord,
    occurrence: Option<OccurrenceId>,
) -> Result<PlanOutcome, LedgerError> {
    let key = EffectKey::parse(&res.forecast)
        .map_err(|e| LedgerError::Usage(format!("forecast {:?}: {e:?}", res.forecast)))?;
    let views = known_at(run, HEAD)?;
    let fv = views.iter().find(|v| v.forecast == key).ok_or_else(|| {
        LedgerError::Usage(format!(
            "{key} is not a forecast registration in {}",
            run.display()
        ))
    })?;
    validate_resolution_against_view(fv, res)?;
    let computed = score_in(run, &fv.record, &res.outcome)?;
    let payload = to_canonical_bytes(res)
        .map_err(|e| LedgerError::Usage(format!("resolution record: {e:?}")))?;
    let occ = occurrence.unwrap_or_else(|| derive_occurrence("forecast.score", &payload));
    let plan_obj = json!({
        "verb": "forecast.score",
        "run": run.display().to_string(),
        "world": world,
        "occurrence": occ.hex(),
        "resolution": res,
    });
    let plan_digest = plan_digest_for(&plan_obj)?;
    let result = json!({
        "kind": "report",
        "phase": "scored_preview",
        "plan_digest": plan_digest,
        "occurrence": occ.hex(),
        "run": run.display().to_string(),
        "forecast": fv.forecast.to_string(),
        "model": fv.record.model,
        "baseline": fv.record.baseline,
        "rule": fv.record.rule,
        "vintage": res.vintage,
        "outcome": res.outcome,
        "score": computed,
        "committed": false,
    });
    Ok(PlanOutcome {
        plan_digest,
        occurrence: occ,
        result,
        receipt_key: None,
    })
}

/// Commit a resolved outcome and proper score into the ledger at `run` via [`ledger_resolve`].
pub fn commit_score(
    run: &Path,
    world: World,
    principal: &str,
    res: &ResolutionRecord,
    occurrence: Option<OccurrenceId>,
    commit_digest: &str,
    now: TxTime,
) -> Result<PlanOutcome, LedgerError> {
    let preview = preview_score(run, world, res, occurrence)?;
    if commit_digest != preview.plan_digest {
        return Err(LedgerError::Usage(format!(
            "--commit digest {commit_digest} does not match the canonical plan digest {}; run `fwaste forecast score` first",
            preview.plan_digest
        )));
    }
    let (mut writer, _rec) = Writer::open(run, principal, now, CLI_LEASE_SECS)?;
    let receipt = ledger_resolve(&mut writer, preview.occurrence, world, res, now)?;
    let mut result = preview.result;
    result["phase"] = json!("committed");
    result["committed"] = json!(true);
    result["seq"] = json!(receipt.seq);
    result["root"] = json!(receipt.root.0.to_string());
    result["resolution_key"] = json!(receipt.key.to_string());
    Ok(PlanOutcome {
        plan_digest: preview.plan_digest,
        occurrence: preview.occurrence,
        result,
        receipt_key: Some(receipt.key.to_string()),
    })
}

/// Parse `--vintage <first_release|final|named:<name>>`.
pub fn parse_vintage_filter(raw: &str) -> Result<Vintage, String> {
    match raw {
        "first_release" => Ok(Vintage::FirstRelease),
        "final" => Ok(Vintage::Final),
        other => match other.strip_prefix("named:") {
            Some(name) if !name.trim().is_empty() => Ok(Vintage::Named {
                name: name.to_string(),
            }),
            _ => Err(format!(
                "--vintage takes first_release, final, or named:<name>, not {raw:?}"
            )),
        },
    }
}

fn rule_label(rule: &ScoringRule) -> String {
    match rule {
        ScoringRule::Crps => "crps".to_string(),
        ScoringRule::Log => "log".to_string(),
        ScoringRule::Brier => "brier".to_string(),
        ScoringRule::IntervalScore { alpha } => format!("interval_score({alpha})"),
    }
}

fn vintage_label(v: &Vintage) -> String {
    match v {
        Vintage::FirstRelease => "first_release".to_string(),
        Vintage::Final => "final".to_string(),
        Vintage::Named { name } => format!("named:{name}"),
    }
}

fn ratio_mean(sum: Ratio, count: usize) -> Result<String, LedgerError> {
    let n = i128::try_from(count).map_err(|_| LedgerError::Usage("count overflow".into()))?;
    let mean = sum
        .checked_div(Ratio::int(n).map_err(|e| LedgerError::Usage(format!("arith: {e:?}")))?)
        .map_err(|e| LedgerError::Usage(format!("arith: {e:?}")))?;
    let dec = mean
        .to_decimal(SCORE_SCALE, Rounding::HalfEven)
        .map_err(|e| LedgerError::Usage(format!("arith: {e:?}")))?;
    Ok(dec.to_string())
}

#[derive(Default)]
struct Bucket {
    scored: usize,
    infinite: usize,
    unresolved: usize,
    not_computable: usize,
    prospective: usize,
    backtest: usize,
    score_sum: Option<Ratio>,
    paired: usize,
    excess_sum: Option<Ratio>,
}

/// `fwaste forecast leaderboard --run <dir> [--model <id>] [--vintage <v>] [--as-known-at <t>]` (plan §11.3):
/// per-model proper-score leaderboard at transaction-time cut `cut` (INV-P13), with exact paired excess over each
/// model's declared baseline (ADR-FCST-03, lower is better).
pub fn leaderboard(
    run: &Path,
    cut: TxTime,
    model_filter: Option<&str>,
    vintage_filter: Option<&Vintage>,
) -> Result<Value, LedgerError> {
    let views = known_at(run, cut)?;

    // Index every model's numeric score by (model, estimand, subject, horizon_start, horizon_end, vintage) for pairing.
    let mut index: BTreeMap<(String, String, String, String, String, String), Ratio> =
        BTreeMap::new();
    for fv in &views {
        for rv in &fv.resolutions {
            if let Some(Score::Value { score, .. }) = &rv.score
                && let Ok(val) = Ratio::from_decimal(*score)
            {
                let key = (
                    fv.record.model.clone(),
                    fv.record.estimand.clone(),
                    fv.record.subject.clone(),
                    fv.record.horizon_start.to_string(),
                    fv.record.horizon_end.to_string(),
                    vintage_label(&rv.record.vintage),
                );
                index.insert(key, val);
            }
        }
    }

    // Group by (model, baseline, rule, vintage).
    let mut buckets: BTreeMap<(String, String, String, String), Bucket> = BTreeMap::new();
    for fv in &views {
        if model_filter.is_some_and(|m| fv.record.model != m) {
            continue;
        }
        let rule = rule_label(&fv.record.rule);
        for rv in &fv.resolutions {
            if vintage_filter.is_some_and(|vf| &rv.record.vintage != vf) {
                continue;
            }
            let vlabel = vintage_label(&rv.record.vintage);
            let bkey = (
                fv.record.model.clone(),
                fv.record.baseline.clone(),
                rule.clone(),
                vlabel.clone(),
            );
            let b = buckets.entry(bkey).or_default();
            match fv.record.purpose {
                Purpose::Prospective => b.prospective += 1,
                Purpose::Backtest => b.backtest += 1,
            }
            match &rv.score {
                None => b.unresolved += 1,
                Some(Score::Infinite) => b.infinite += 1,
                Some(Score::NotComputable { .. }) => b.not_computable += 1,
                Some(Score::Value { score, .. }) => {
                    let val = Ratio::from_decimal(*score)
                        .map_err(|e| LedgerError::Usage(format!("score decimal: {e:?}")))?;
                    b.scored += 1;
                    b.score_sum = Some(match b.score_sum {
                        None => val,
                        Some(acc) => acc
                            .checked_add(val)
                            .map_err(|e| LedgerError::Usage(format!("arith: {e:?}")))?,
                    });
                    let base_key = (
                        fv.record.baseline.clone(),
                        fv.record.estimand.clone(),
                        fv.record.subject.clone(),
                        fv.record.horizon_start.to_string(),
                        fv.record.horizon_end.to_string(),
                        vlabel,
                    );
                    if let Some(&base_val) = index.get(&base_key) {
                        let diff = val
                            .checked_sub(base_val)
                            .map_err(|e| LedgerError::Usage(format!("arith: {e:?}")))?;
                        b.paired += 1;
                        b.excess_sum = Some(match b.excess_sum {
                            None => diff,
                            Some(acc) => acc
                                .checked_add(diff)
                                .map_err(|e| LedgerError::Usage(format!("arith: {e:?}")))?,
                        });
                    }
                }
            }
        }
    }

    let mut rows = Vec::with_capacity(buckets.len());
    for ((model, baseline, rule, vintage), b) in buckets {
        let mean_score = match b.score_sum {
            Some(s) if b.scored > 0 => Some(ratio_mean(s, b.scored)?),
            _ => None,
        };
        let mean_excess_over_baseline = match b.excess_sum {
            Some(s) if b.paired > 0 => Some(ratio_mean(s, b.paired)?),
            _ => None,
        };
        rows.push(json!({
            "model": model,
            "baseline": baseline,
            "rule": rule,
            "vintage": vintage,
            "orientation": "lower_is_better",
            "scored": b.scored,
            "infinite": b.infinite,
            "unresolved": b.unresolved,
            "not_computable": b.not_computable,
            "prospective": b.prospective,
            "backtest": b.backtest,
            "mean_score": mean_score,
            "paired_with_baseline": b.paired,
            "mean_excess_over_baseline": mean_excess_over_baseline,
        }));
    }

    Ok(json!({
        "kind": "report",
        "scope": "per_model_single_ledger",
        "run": run.display().to_string(),
        "model_filter": model_filter,
        "vintage_filter": vintage_filter.map(vintage_label),
        "count": rows.len(),
        "rows": rows,
    }))
}
