//! `fwaste effect status <key> [--run <dir>]` and `fwaste replay diff [--a <dir> --b <dir>]`
//! (plan §13.4; BD-015, BD-017, BD-009 `franken-stack.lock` consumer command).
//!
//! - [`effect_status`] calls [`fwaste_ledger::journal::status_with_record`] on the committed synced prefix (ignoring torn tails,
//!   refusing expired mandates with `FWASTE-REF-301` without leaking status, refusing chain tamper with
//!   `FWASTE-REF-530`, and refusing payload-mismatched occurrence reuse with `FWASTE-REF-532`).
//! - [`replay_diff`] verifies and compares two ledgers or exported receipt bundles (`--a` and `--b`) at an optional
//!   transaction-time cut (`--as-known-at <t>`), returning exit 0 when byte-identical at `Determinism::Bitwise` or
//!   refusing with `FWASTE-REF-531` (exit 8) and the exact first diverging entry when they differ.

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::TxTime;
use fwaste_ledger::journal::{self, CommitBody, Requester};
use fwaste_ledger::{EffectKey, LedgerError, StateRoot};
use fwaste_verify::{MANIFEST, VerifyError};
use serde_json::{Value, json};
use std::path::Path;

/// Outcome of `fwaste effect status <key>`.
#[derive(Debug)]
pub struct EffectStatusReport {
    pub result: Value,
    pub receipt_key: Option<String>,
}

/// Query whether `key` is committed in the synced prefix of `run` via [`journal::status`].
pub fn effect_status(
    run: &Path,
    key: &EffectKey,
    principal: &str,
    authorized_until: TxTime,
    now: TxTime,
) -> Result<EffectStatusReport, LedgerError> {
    let who = Requester {
        principal,
        authorized_until,
    };
    match journal::status_with_record(run, key, &who, now)? {
        Some((r, b)) => {
            let record_json = json!({
                "seq": b.seq,
                "occurrence": b.occurrence.hex(),
                "kind": b.kind,
                "world": b.world,
                "cell": b.cell,
                "payload_digest": b.payload.digest.to_string(),
                "valid_start": b.valid_start.to_string(),
                "valid_end": b.valid_end.to_string(),
                "tx_time": TxTime::from_unix_seconds(b.tx_time).to_rfc3339(),
            });
            Ok(EffectStatusReport {
                result: json!({
                    "kind": "report",
                    "run": run.display().to_string(),
                    "key": r.key.to_string(),
                    "status": "committed",
                    "committed": true,
                    "seq": r.seq,
                    "root": r.root.0.to_string(),
                    "record": record_json,
                }),
                receipt_key: Some(r.key.to_string()),
            })
        }
        None => Ok(EffectStatusReport {
            result: json!({
                "kind": "report",
                "run": run.display().to_string(),
                "key": key.to_string(),
                "status": "not_committed",
                "committed": false,
                "seq": Value::Null,
                "root": Value::Null,
                "record": Value::Null,
            }),
            receipt_key: None,
        }),
    }
}

/// Failure during `fwaste replay diff`.
#[derive(Debug)]
pub enum DiffError {
    Ledger(LedgerError),
    Verify(VerifyError),
    Refused(Refusal),
}

struct LoadedRun {
    head: StateRoot,
    records: Vec<(CommitBody, StateRoot)>,
    bundle_verified: bool,
}

fn load_run(dir: &Path, cut: Option<TxTime>) -> Result<LoadedRun, DiffError> {
    let verified = match dir.join(MANIFEST).symlink_metadata() {
        Ok(meta) if meta.is_file() => {
            Some(fwaste_verify::verify_bundle(dir).map_err(DiffError::Verify)?)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        _ => {
            return Err(DiffError::Refused(Refusal::new(
                RefCode::Ref530,
                format!(
                    "Expected a readable regular {MANIFEST} for the bundle at {}",
                    dir.display()
                ),
            )));
        }
    };
    // A bundle attests the whole journal. Check that the chain consumed
    // by this reader ends at the same root the offline verifier saw before
    // cutting it. A live ledger needs payloads only through the requested cut.
    let through = if verified.is_some() {
        crate::forecast::HEAD
    } else {
        cut.unwrap_or(crate::forecast::HEAD)
    };
    let view = journal::replay_at(dir, through).map_err(DiffError::Ledger)?;
    if let Some(report) = &verified
        && (report.journal_entries != Some(view.records.len() as u64)
            || report.head.as_deref() != Some(view.head.0.to_string().as_str()))
    {
        return Err(DiffError::Refused(Refusal::new(
            RefCode::Ref531,
            "The journal being compared differs from the verified bundle. Reopen the original export on a stable path.",
        )));
    }
    let mut records = view.records;
    if let Some(t) = cut {
        records.truncate(records.partition_point(|(b, _)| b.tx_time <= t.unix_seconds()));
    }
    let head = records
        .last()
        .map_or_else(StateRoot::genesis, |(_, root)| *root);
    Ok(LoadedRun {
        head,
        records,
        bundle_verified: verified.is_some(),
    })
}

fn record_diffs(a: &(CommitBody, StateRoot), b: &(CommitBody, StateRoot)) -> Vec<String> {
    let ((ba, ra), (bb, rb)) = (a, b);
    let mut fields = Vec::new();
    if ba.seq != bb.seq {
        fields.push(format!("seq: {} vs {}", ba.seq, bb.seq));
    }
    if ba.occurrence != bb.occurrence {
        fields.push(format!(
            "occurrence: {} vs {}",
            ba.occurrence.hex(),
            bb.occurrence.hex()
        ));
    }
    if ba.kind != bb.kind {
        fields.push(format!("kind: {:?} vs {:?}", ba.kind, bb.kind));
    }
    if ba.world != bb.world {
        fields.push(format!("world: {:?} vs {:?}", ba.world, bb.world));
    }
    if ba.cell != bb.cell {
        fields.push(format!("cell: {:?} vs {:?}", ba.cell, bb.cell));
    }
    if ba.payload.digest != bb.payload.digest {
        fields.push(format!(
            "payload: {} vs {}",
            ba.payload.digest, bb.payload.digest
        ));
    }
    if ba.payload.kind != bb.payload.kind {
        fields.push(format!(
            "payload kind: {:?} vs {:?}",
            ba.payload.kind, bb.payload.kind
        ));
    }
    if ba.payload.len != bb.payload.len {
        fields.push(format!(
            "payload length: {} vs {}",
            ba.payload.len, bb.payload.len
        ));
    }
    if ba.parents != bb.parents {
        let i = ba
            .parents
            .iter()
            .zip(&bb.parents)
            .take_while(|(a, b)| a == b)
            .count();
        let key = |row: &CommitBody| {
            row.parents
                .get(i)
                .map_or_else(|| "missing".to_owned(), ToString::to_string)
        };
        fields.push(format!("parents[{i}]: {} vs {}", key(ba), key(bb)));
    }
    if ba.valid_start != bb.valid_start || ba.valid_end != bb.valid_end {
        fields.push(format!(
            "valid: [{}, {}) vs [{}, {})",
            ba.valid_start, ba.valid_end, bb.valid_start, bb.valid_end
        ));
    }
    if ba.tx_time != bb.tx_time {
        fields.push(format!("tx_time: {} vs {}", ba.tx_time, bb.tx_time));
    }
    if ba.fence != bb.fence {
        fields.push(format!("writer fence: {} vs {}", ba.fence, bb.fence));
    }
    if ba.prior != bb.prior {
        fields.push(format!("prior: {} vs {}", ba.prior.0, bb.prior.0));
    }
    if ra != rb {
        fields.push(format!("root: {} vs {}", ra.0, rb.0));
    }
    fields
}

/// The same two verified reads supply the equality check, the first
/// mismatch and the exact boundary a recipient may inspect. Never reopen
/// a mutable path between finding a mismatch and pinning its diagnosis.
pub(crate) struct Comparison<'a> {
    a: LoadedRun,
    b: LoadedRun,
    a_dir: &'a Path,
    b_dir: &'a Path,
    cut_text: Option<&'a str>,
    shared: usize,
}

impl<'a> Comparison<'a> {
    pub(crate) fn read(
        a_dir: &'a Path,
        b_dir: &'a Path,
        cut: Option<TxTime>,
        cut_text: Option<&'a str>,
    ) -> Result<Self, DiffError> {
        let a = load_run(a_dir, cut)?;
        let b = load_run(b_dir, cut)?;
        let shared = a
            .records
            .iter()
            .zip(&b.records)
            .take_while(|(left, right)| left == right)
            .count();
        Ok(Self {
            a,
            b,
            a_dir,
            b_dir,
            cut_text,
            shared,
        })
    }

    fn equal(&self) -> bool {
        self.a.head == self.b.head
            && self.shared == self.a.records.len()
            && self.shared == self.b.records.len()
    }

    /// A successful boundary read never certifies a divergent suffix. Two
    /// commits can share a second, so use sequence numbers, not a time guess.
    pub(crate) fn prefix(&self) -> Value {
        let side = |dir: &Path, run: &LoadedRun| {
            let next = run.records.get(self.shared).map(|(body, root)| {
                json!({
                    "seq":body.seq, "key":body.key().to_string(), "tx_time":body.tx_time,
                    "prior":body.prior.0.to_string(), "root":root.0.to_string()
                })
            });
            json!({"run":dir.display().to_string(), "bundle_verified":run.bundle_verified,
                "entries":run.records.len(), "head":run.head.0.to_string(),
                "unmatched_entries":run.records.len()-self.shared, "first_unmatched":next})
        };
        let common_head = self
            .shared
            .checked_sub(1)
            .map_or_else(StateRoot::genesis, |i| self.a.records[i].1);
        let difference = match (
            self.a.records.get(self.shared),
            self.b.records.get(self.shared),
        ) {
            (None, None) => Value::Null,
            (Some(_), None) => json!({"seq":self.shared,"kind":"only_a"}),
            (None, Some(_)) => json!({"seq":self.shared,"kind":"only_b"}),
            (Some(a), Some(b)) => {
                json!({"seq":self.shared,"kind":"changed","fields":record_diffs(a,b)})
            }
        };
        json!({
            "kind":"report", "report":"common_prefix", "match":self.equal(),
            "as_known_at":self.cut_text,
            "common":{"entries":self.shared,"head":common_head.0.to_string()},
            "a":side(self.a_dir,&self.a),"b":side(self.b_dir,&self.b),
            "first_difference":difference,
        })
    }

    pub(crate) fn require_match(&self) -> Result<Value, Refusal> {
        let Self {
            a,
            b,
            a_dir,
            b_dir,
            cut_text,
            ..
        } = self;
        if self.equal() {
            return Ok(json!({
                "kind": "report",
                "match": true,
                "determinism": "bitwise",
                "a": a_dir.display().to_string(),
                "b": b_dir.display().to_string(),
                "a_bundle_verified": a.bundle_verified,
                "b_bundle_verified": b.bundle_verified,
                "as_known_at": cut_text,
                "entries": a.records.len(),
                "head": a.head.0.to_string(),
            }));
        }
        let mut r = Refusal::new(
            RefCode::Ref531,
            format!(
                "replay mismatch between {} (entries={}, head={}) and {} (entries={}, head={})",
                a_dir.display(),
                a.records.len(),
                a.head.0,
                b_dir.display(),
                b.records.len(),
                b.head.0
            ),
        )
        .with_evidence(format!("a: entries={} head={}", a.records.len(), a.head.0))
        .with_evidence(format!("b: entries={} head={}", b.records.len(), b.head.0));
        let common = self.shared;
        if let (Some(left), Some(right)) = (a.records.get(common), b.records.get(common)) {
            let diffs = record_diffs(left, right);
            r = r.with_evidence(format!(
                "first diverging seq={common}: {}",
                diffs.join("; ")
            ));
        } else {
            r = r.with_evidence(format!(
                "prefix of {common} entry(ies) matches, length differs ({} vs {})",
                a.records.len(),
                b.records.len()
            ));
        }
        Err(r)
    }
}

/// Compare two verified ledger directories or exported bundles at `cut` (or full committed history when `None`).
/// Returns `Ok(report)` when bitwise-identical; returns `Err(DiffError::Refused(REF-531))` on any divergence.
pub fn replay_diff(
    a_dir: &Path,
    b_dir: &Path,
    cut: Option<TxTime>,
    cut_text: Option<&str>,
) -> Result<Value, DiffError> {
    Comparison::read(a_dir, b_dir, cut, cut_text)?
        .require_match()
        .map_err(DiffError::Refused)
}
