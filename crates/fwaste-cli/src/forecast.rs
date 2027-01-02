//! Forecast CLI verbs (`fwaste forecast show|monitor|register|score|leaderboard`, plan §11.3; BD-016):
//! reads, scoring, leaderboards, monitors, and plan-bound prospective registration & resolution over
//! [`fwaste_ledger::forecast_registry`] and [`fwaste_ledger::forecast_score`].
//!
//! - Reads (`show`, `monitor`, `leaderboard`) cut transaction time with `--as-known-at <t>` (INV-P13).
//! - Effects (`register`, and `score --commit`) are plan-bound: `--plan` validates the canonical record, checks
//!   horizon/publication order (`FWASTE-REF-206`), writes nothing to disk, and returns a deterministic `plan_digest`;
//!   `--commit <plan_digest>` verifies the digest and admits the effect into the `fwaste-ledger` journal via
//!   [`register`] / [`resolve`].

use fwaste_core::authz::Mandate;
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TxTime};
use fwaste_core::{Ratio, Rounding};
use fwaste_ledger::forecast_registry::{
    Audience, Distribution, ForecastRecord, ForecastView, Outcome, Purpose, ResolutionRecord,
    ResolutionView, ScoringRule, TimeWitness, Vintage, WitnessStrength, check_prospective_claim,
    known_at, read_sample, register_with_draws, registration_retry, resolution_retry,
    resolve as ledger_resolve, sample_distribution,
};
use fwaste_ledger::forecast_score::comparison::{Basis, comparisons_in, normalized};
use fwaste_ledger::forecast_score::{Monitor, MonitorReview, MonitorStatus, SCORE_SCALE, score_in};
use fwaste_ledger::journal::{Receipt, Writer};
use fwaste_ledger::{EffectKey, LedgerError, OccurrenceId, StateRoot};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use fwaste_wire::site::Index;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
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

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TargetState {
    NoResolution,
    OtherVintageOnly,
    AmbiguousResolutions,
    Unresolved,
    Resolved,
}

/// A forecast's declared target, separate from any revisions. The publication
/// day is inclusive. A head read may include a whole simulated calendar, so
/// it cannot tell us whether a deadline has passed at an observation cut.
#[derive(serde::Serialize)]
pub(crate) struct TargetReview<'a> {
    pub(crate) vintage: Vintage,
    pub(crate) state: TargetState,
    resolution_seqs: Vec<u64>,
    unresolved_reason: Option<&'a str>,
    pub(crate) deadline_passed: Option<bool>,
    published_after_deadline: Option<bool>,
    retrieved_after_deadline: Option<bool>,
    admitted_after_deadline: Option<bool>,
}

pub(crate) fn target_review(v: &ForecastView, cut: TxTime) -> TargetReview<'_> {
    let vintage = v.record.target_vintage.declared();
    let mut matching = v.resolutions.iter().filter(|r| r.record.vintage == vintage);
    let first = matching.next();
    let resolution_seqs: Vec<_> = first.into_iter().chain(matching).map(|r| r.seq).collect();
    let (state, observed, reason) = match first {
        None if v.resolutions.is_empty() => (TargetState::NoResolution, None, None),
        None => (TargetState::OtherVintageOnly, None, None),
        Some(_) if resolution_seqs.len() > 1 => (TargetState::AmbiguousResolutions, None, None),
        Some(r) => match &r.record.outcome {
            Outcome::Unresolved { reason } => {
                (TargetState::Unresolved, None, Some(reason.as_str()))
            }
            _ => (TargetState::Resolved, Some(r), None),
        },
    };
    let late = |t: i64| t.div_euclid(DAY) > v.record.publication_by.days_since_epoch();
    TargetReview {
        state,
        resolution_seqs,
        vintage,
        unresolved_reason: reason,
        deadline_passed: (cut != HEAD).then(|| late(cut.unix_seconds())),
        published_after_deadline: observed.map(|r| late(r.record.published)),
        retrieved_after_deadline: observed.map(|r| late(r.record.retrieved)),
        admitted_after_deadline: observed.map(|r| late(r.tx_time)),
    }
}

fn view(v: &ForecastView, cut: TxTime) -> Value {
    json!({
        "forecast": v.forecast.to_string(),
        "world": v.world,
        "record": v.record,
        "witness": witness(&v.witness),
        "target": target_review(v, cut),
        "resolutions": v.resolutions.iter().map(resolution).collect::<Vec<_>>(),
        "may_back": {
            "internal": may_back(v, Audience::Internal),
            "public": may_back(v, Audience::Public),
        },
    })
}

fn observation_cut(cut: TxTime) -> Value {
    if cut == HEAD {
        json!("head")
    } else {
        instant(cut.unix_seconds())
    }
}

/// What a registration or monitor read found.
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
        "as_known_at": observation_cut(cut),
        "count": picked.len(),
        "forecasts": picked.into_iter().map(|v| view(v, cut)).collect::<Vec<_>>(),
    })))
}

/// `fwaste forecast monitor <run> --monitor <file>`: a declared monitor (ADR-FCST-03) evaluated over the forecasts the
/// ledger held at `cut`. Show the current score and any prior breach separately.
/// Sample forecasts are scored from the run's CAS.
pub fn monitor(run: &Path, cut: TxTime, m: &Monitor) -> Result<Value, LedgerError> {
    let (root, views) = fwaste_ledger::forecast_registry::known_at_with_root(run, cut)?;
    let review = m.review_in(run, &views)?;
    Ok(monitor_report(root, cut, m, review))
}

/// A key selects one scoring basis, never just the one outcome. Include
/// every compatible subject and its baseline visible at the cut.
pub(crate) fn monitor_for(
    run: &Path,
    cut: TxTime,
    m: &Monitor,
    key: EffectKey,
    world: World,
) -> Result<Shown, LedgerError> {
    let (root, views) = fwaste_ledger::forecast_registry::known_at_with_root(run, cut)?;
    let Some(anchor) = views.iter().find(|v| v.forecast == key && v.world == world) else {
        return Ok(Shown::NoSuchForecast(key.to_string()));
    };
    if anchor.record.model != m.model || anchor.record.baseline != m.baseline {
        return Err(LedgerError::Usage(
            "Select a registration of the monitored model with its declared baseline.".into(),
        ));
    }
    let basis = Basis::of(anchor);
    let review = m.review_basis_in(run, views, &basis)?;
    let mut report = monitor_report(root, cut, m, review);
    report["basis_forecast"] = json!(key.to_string());
    Ok(Shown::Report(report))
}

fn monitor_report(root: StateRoot, cut: TxTime, m: &Monitor, review: MonitorReview) -> Value {
    let status = review.current;
    // The mean describes this cut. A later win cannot lift a restriction
    // that already applies to this model's claims (ADR-FCST-03).
    let restricted = review.first_breach.is_some();
    let consequence = match status {
        _ if restricted && !matches!(status, MonitorStatus::Breached { .. }) => {
            "The earlier breach still applies to this model. Read its claims with the same monitor and justified wider bounds until recalibration and a new registration."
        }
        MonitorStatus::Incomparable => {
            "The eligible comparisons use different scoring bases. Use --forecast with a registration key to inspect its group and prior breaches."
        }
        MonitorStatus::Breached { .. } => {
            "Known claims from this model must be demoted to estimated with wider intervals until recalibration and registration. This read changes no claims."
        }
        MonitorStatus::Within { .. } => {
            "Within the threshold at this cut. This read cannot clear a prior breach."
        }
        MonitorStatus::Insufficient { .. } => {
            "Too few scored pairs to test the threshold. This read changes no claims."
        }
    };
    json!({
        "kind": "report",
        "monitor": m,
        "as_known_at": observation_cut(cut),
        "status": status,
        "ledger_root": root.0.to_string(),
        "comparisons": review.comparisons,
        "first_breach": review.first_breach.as_ref().map(|(at, status)| json!({
            "as_known_at": instant(*at), "status": status
        })),
        "recalibration_required": restricted,
        "consequence": consequence,
        "claim_policy": {
            "read_only": true,
            "demote_known_at_this_cut": restricted,
            "widen_intervals_at_this_cut": restricted,
        },
    })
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

/// Only the calling context checked by the dispatcher. A plan includes the
/// typed mandate, never its location, in the digest. The payload, occurrence
/// and journal remain independent of the mandate file on the caller's disk.
#[derive(Clone, Copy)]
pub struct Caller<'a> {
    pub world: World,
    pub principal: &'a str,
    pub mandate: Option<&'a Mandate>,
}

impl Caller<'_> {
    fn bind(&self, proposal: &str) -> Result<String, LedgerError> {
        match self.mandate {
            Some(m) => plan_digest_for(&json!({
                "proposal": proposal, "principal": self.principal, "mandate": m,
            })),
            None => Ok(proposal.to_string()),
        }
    }
}

fn changed_plan() -> LedgerError {
    LedgerError::Refused(Refusal::new(
        RefCode::Ref539,
        "The supplied digest differs from the current forecast plan. Review the inputs and authority before committing.",
    ))
}

/// Outcome of a planned or committed `forecast.register` or `forecast.score`.
#[derive(Debug)]
pub struct PlanOutcome {
    pub plan_digest: String,
    pub occurrence: OccurrenceId,
    pub result: Value,
    pub receipt_key: Option<String>,
}

/// The CLI accepts draws in the record file. The ledger, plan, and receipt see only the
/// content address and the count. Digest-only inputs must already be readable in this run.
pub(crate) struct RecordInput {
    pub record: ForecastRecord,
    pub draws: Option<Vec<Decimal>>,
}

pub(crate) fn record_input(bytes: &[u8], run: &Path) -> Result<RecordInput, LedgerError> {
    let mut raw: Value = from_strict_json(bytes)
        .map_err(|e| LedgerError::Usage(format!("invalid forecast record JSON: {e}")))?;
    let mut draws = None;
    if raw["dist"]["kind"] == "sample" && raw["dist"].get("values").is_some() {
        if raw["dist"].as_object().is_none_or(|o| o.len() != 2) {
            return Err(LedgerError::Usage(
                "a sample supplies either values or digest and n, never both".into(),
            ));
        }
        let values: Vec<Decimal> =
            serde_json::from_value(raw["dist"]["values"].take()).map_err(|_| {
                LedgerError::Usage(
                    "sample values must be an array of decimal strings in draw order".into(),
                )
            })?;
        raw["dist"] = json!(sample_distribution(&values)?);
        draws = Some(values);
    }
    let record: ForecastRecord = serde_json::from_value(raw)
        .map_err(|e| LedgerError::Usage(format!("invalid ForecastRecord: {e}")))?;
    record.check()?;
    if draws.is_none() && matches!(record.dist, Distribution::Sample { .. }) {
        draws = Some(read_sample(run, &record.dist)?);
    }
    Ok(RecordInput { record, draws })
}

/// Whether a forecast leaves one value possible. Decimal scale alone does not make a range.
fn is_point(dist: &Distribution, draws: Option<&[Decimal]>) -> Result<bool, LedgerError> {
    fn all_equal(values: impl Iterator<Item = Decimal>) -> bool {
        let mut exact = values.map(normalized);
        let first = exact.next();
        exact.all(|v| Some(v) == first)
    }
    match dist {
        Distribution::Quantiles { points } => Ok(all_equal(points.iter().map(|p| p.value))),
        Distribution::Categorical { probabilities } => {
            Ok(probabilities.iter().filter(|c| c.p.mantissa() != 0).count() < 2)
        }
        Distribution::Sample { .. } => {
            let values = draws.ok_or_else(|| {
                LedgerError::Usage("checking a sample's range needs its draws".into())
            })?;
            if sample_distribution(values)? != *dist {
                return Err(LedgerError::Usage(
                    "the sample does not match its draws".into(),
                ));
            }
            Ok(all_equal(values.iter().copied()))
        }
    }
}

/// `fwaste twin forecast register`: what a forecast about a landfill must meet besides [`ForecastRecord::check`]
/// (plan section 37.5). It is about one site of the pinned federal index and was made from that index. It leaves a
/// range (INV-TWIN-1). A release that EPA still publishes will score it (FWASTE-REF-902). Returns the site.
pub fn twin_site(index: &Index, pin: &str, rec: &ForecastRecord) -> Result<Value, LedgerError> {
    twin_site_with_draws(index, pin, rec, None)
}

pub(crate) fn twin_site_with_draws(
    index: &Index,
    pin: &str,
    rec: &ForecastRecord,
    draws: Option<&[Decimal]>,
) -> Result<Value, LedgerError> {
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
    if is_point(&rec.dist, draws)? {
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
    pub caller: Caller<'a>,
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
            "world": self.caller.world,
            "occurrence": occ.hex(),
            "record": self.rec,
        }))?;
        Ok((occ, self.caller.bind(&digest)?))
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
        "world": asked.caller.world,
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

/// Commit a planned registration into its ledger via [`register_with_draws`], after verifying
/// `commit_digest` matches the canonical plan digest.
pub fn commit_register(
    asked: &Registration<'_>,
    commit_digest: &str,
    now: TxTime,
) -> Result<PlanOutcome, LedgerError> {
    commit_register_with_draws(asked, commit_digest, now, None)
}

pub(crate) fn commit_register_with_draws(
    asked: &Registration<'_>,
    commit_digest: &str,
    now: TxTime,
    draws: Option<&[Decimal]>,
) -> Result<PlanOutcome, LedgerError> {
    let (occ, expected) = asked.plan()?;
    let (run, world, rec) = (asked.run, asked.caller.world, asked.rec);
    if commit_digest != expected {
        return Err(changed_plan());
    }
    // A duplicate read must not fence a still-running writer. Only look up
    // the receipt after checking the caller's plan and current authorization.
    let reg = if let Some(original) = registration_retry(run, occ, world, rec)? {
        original
    } else {
        // An old preview cannot start a new admission after the horizon opens.
        plan_register(asked, now)?;
        let (mut writer, _) = Writer::open(run, asked.caller.principal, now, CLI_LEASE_SECS)?;
        register_with_draws(&mut writer, occ, world, rec, draws, now)?
    };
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
    caller: Caller<'_>,
    res: &ResolutionRecord,
    occurrence: Option<OccurrenceId>,
) -> Result<PlanOutcome, LedgerError> {
    score_plan(run, caller, res, occurrence, None).map(|(preview, _)| preview)
}

fn score_plan(
    run: &Path,
    caller: Caller<'_>,
    res: &ResolutionRecord,
    occurrence: Option<OccurrenceId>,
    committing: Option<&str>,
) -> Result<(PlanOutcome, Option<Receipt>), LedgerError> {
    let world = caller.world;
    let key = EffectKey::parse(&res.forecast)
        .map_err(|e| LedgerError::Usage(format!("forecast {:?}: {e:?}", res.forecast)))?;
    let views = known_at(run, HEAD)?;
    let fv = views.iter().find(|v| v.forecast == key).ok_or_else(|| {
        LedgerError::Usage(format!(
            "{key} is not a forecast registration in {}",
            run.display()
        ))
    })?;
    if world != fv.world {
        return Err(LedgerError::Usage(
            "resolve the forecast in its registration world".into(),
        ));
    }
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
        "registration": fv.record,
        "registration_root": fv.witness.root.0.to_string(),
        "resolution": res,
    });
    // A read without a mandate proposes an outcome. An authorized caller
    // may bring that proposal to commit. A preview that supplied a mandate
    // is bound to its contents. Both paths require a fresh authorization
    // at commit and the very same registration, evidence and observation.
    let proposal = plan_digest_for(&plan_obj)?;
    let plan_digest = if committing == Some(proposal.as_str()) {
        proposal.clone()
    } else {
        caller.bind(&proposal)?
    };
    let prior = if let Some(digest) = committing {
        if digest != plan_digest {
            return Err(changed_plan());
        }
        resolution_retry(run, occ, fv, res)?
    } else {
        None
    };
    let result = json!({
        "kind": "report",
        "phase": "scored_preview",
        "authority_bound": plan_digest != proposal,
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
    Ok((
        PlanOutcome {
            plan_digest,
            occurrence: occ,
            result,
            receipt_key: None,
        },
        prior,
    ))
}

/// Commit a resolved outcome and proper score into the ledger at `run` via [`ledger_resolve`].
pub fn commit_score(
    run: &Path,
    caller: Caller<'_>,
    res: &ResolutionRecord,
    occurrence: Option<OccurrenceId>,
    commit_digest: &str,
    now: TxTime,
) -> Result<PlanOutcome, LedgerError> {
    let (preview, prior) = score_plan(run, caller, res, occurrence, Some(commit_digest))?;
    let receipt = if let Some(receipt) = prior {
        receipt
    } else {
        let (mut writer, _) = Writer::open(run, caller.principal, now, CLI_LEASE_SECS)?;
        ledger_resolve(&mut writer, preview.occurrence, caller.world, res, now)?
    };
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

fn display(value: Option<Ratio>) -> Result<Option<String>, LedgerError> {
    value
        .map(|mean| {
            mean.to_decimal(SCORE_SCALE, Rounding::HalfEven)
                .map(|d| d.to_string())
                .map_err(|e| LedgerError::Usage(format!("score arithmetic: {e:?}")))
        })
        .transpose()
}

/// One row per compatible scoring basis. In particular, never pool a mass
/// error with a price error or a backtest with a prospective result.
pub fn leaderboard(
    run: &Path,
    cut: TxTime,
    model_filter: Option<&str>,
    vintage_filter: Option<&Vintage>,
) -> Result<Value, LedgerError> {
    let views = known_at(run, cut)?;
    let groups = comparisons_in(run, &views, model_filter, vintage_filter)?;
    let mut rows = Vec::with_capacity(groups.len());
    for group in &groups {
        let n = group.observations.len();
        let (prospective, backtest) = match group.basis.purpose {
            Purpose::Prospective => (n, 0),
            Purpose::Backtest => (0, n),
        };
        rows.push(json!({
            "model": group.model,
            "baseline": group.baseline,
            "rule": rule_label(&group.basis.rule),
            "vintage": vintage_label(&group.vintage),
            "orientation": "lower_is_better",
            "scored": group.scored,
            "infinite": group.infinite,
            "unresolved": group.unresolved,
            "not_computable": group.not_computable,
            "prospective": prospective,
            "backtest": backtest,
            "mean_score": display(group.mean_score)?,
            "paired_with_baseline": group.pairs,
            "mean_excess_over_baseline": display(group.mean_excess)?,
            "comparison": group,
        }));
    }

    Ok(json!({
        "kind": "report",
        "scope": "per_model_single_ledger",
        "as_known_at": observation_cut(cut),
        "run": run.display().to_string(),
        "model_filter": model_filter,
        "vintage_filter": vintage_filter.map(vintage_label),
        "count": rows.len(),
        "rows": rows,
    }))
}
