//! Retention, legal holds and reachability (ADR-LEDGER-08; INV-LEDGER-3).
//!
//! Journal commitments are never deleted; payloads may be. An expiry is recorded in `<ledger>/retention.jsonl`
//! (digest, authority, reason, time) before the payload is removed, so a crash between the two leaves an `Expired`
//! reference, never a silently missing one. A legal hold (`<ledger>/holds.jsonl`) blocks expiry and garbage
//! collection of its payload until released. Both logs are append-only canonical JSON lines. A torn last line (a
//! crash or failed write mid-append) is ignored by readers and cut off by the writer, on open and before its next
//! append, so it never fuses with the next line.

use crate::digest::Digest;
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const RETENTION_LOG: &str = "retention.jsonl";
pub const HOLD_LOG: &str = "holds.jsonl";

/// One expiry: the payload at `digest` was removed under `authority`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expiry {
    pub digest: Digest,
    pub authority: String,
    pub reason: String,
    /// Transaction time, Unix seconds.
    pub at: i64,
}

/// One hold event: `placed` true places hold `hold` on `digest`, false releases it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldEvent {
    pub digest: Digest,
    pub hold: String,
    pub placed: bool,
    pub at: i64,
}

/// The retention state read from the two logs.
#[derive(Debug, Clone, Default)]
pub struct Retention {
    expired: BTreeMap<Digest, Expiry>,
    holds: BTreeMap<Digest, BTreeSet<String>>,
}

fn complete_lines<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Vec<T>, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut out = Vec::new();
    for (i, line) in bytes.split_inclusive(|b| *b == b'\n').enumerate() {
        let Some(body) = line.strip_suffix(b"\n") else {
            break; // a torn last line was never acknowledged
        };
        out.push(
            from_canonical_json(body)
                .map_err(|e| format!("{} line {}: {e}", path.display(), i + 1))?,
        );
    }
    Ok(out)
}

pub(crate) fn line<T: Serialize>(v: &T) -> Vec<u8> {
    let mut b = to_canonical_bytes(v).expect("retention records have a canonical form");
    b.push(b'\n');
    b
}

impl Retention {
    pub fn load(ledger: &Path) -> Result<Retention, String> {
        let mut r = Retention::default();
        for e in complete_lines::<Expiry>(&ledger.join(RETENTION_LOG))? {
            r.expired.entry(e.digest).or_insert(e);
        }
        for h in complete_lines::<HoldEvent>(&ledger.join(HOLD_LOG))? {
            r.apply_hold(h);
        }
        Ok(r)
    }

    pub(crate) fn apply_hold(&mut self, h: HoldEvent) {
        let set = self.holds.entry(h.digest).or_default();
        if h.placed {
            set.insert(h.hold);
        } else {
            set.remove(&h.hold);
        }
    }

    pub(crate) fn apply_expiry(&mut self, e: Expiry) {
        self.expired.entry(e.digest).or_insert(e);
    }

    pub fn expired(&self, d: &Digest) -> Option<&Expiry> {
        self.expired.get(d)
    }

    /// The holds on `d`, if any.
    pub fn holds(&self, d: &Digest) -> Vec<String> {
        self.holds
            .get(d)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn is_held(&self, d: &Digest) -> bool {
        self.holds.get(d).is_some_and(|s| !s.is_empty())
    }
}

/// What a garbage collection removed and kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GcReport {
    /// Unreferenced objects removed.
    pub removed: usize,
    /// Expired objects still present (a crash between the expiry record and the removal) and removed now.
    pub removed_expired: usize,
    /// Unreferenced objects kept under a legal hold.
    pub kept_held: usize,
    /// Temporary files of interrupted writes removed.
    pub removed_tmp: usize,
}
