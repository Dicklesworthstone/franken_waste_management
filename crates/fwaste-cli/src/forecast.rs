//! `fwaste forecast show` and `fwaste forecast monitor` (plan §11.3): reads of the forecast registry
//! ([`fwaste_ledger::forecast_registry`], BD-016) in the ledger at `<run>`.
//!
//! A read is cut in transaction time with `--as-known-at <t>`, as `fwaste replay` is: a forecast, resolution or
//! revision committed after the cut never appears (INV-P13). With no cut, the read is of every commit.
//!
//! Registering and resolving are effects. They wait for plan-bound commits and mandates (BD-033), so
//! `forecast register` and `forecast score` are not built here.

use fwaste_core::time::TxTime;
use fwaste_ledger::forecast_registry::{
    Audience, ForecastView, ResolutionView, TimeWitness, WitnessStrength, check_prospective_claim,
    known_at,
};
use fwaste_ledger::forecast_score::{Monitor, MonitorStatus};
use fwaste_ledger::{EffectKey, LedgerError};
use serde_json::{Value, json};
use std::path::Path;

/// The cut of a read with no `--as-known-at`: every commit.
pub const HEAD: TxTime = TxTime::from_unix_seconds(i64::MAX);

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
/// anew.
pub fn monitor(run: &Path, cut: TxTime, m: &Monitor) -> Result<Value, LedgerError> {
    let status = m.evaluate(&known_at(run, cut)?)?;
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
