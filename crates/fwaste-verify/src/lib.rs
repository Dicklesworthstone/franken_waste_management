//! `fwaste-verify` (BD-021; plan §13.5, GATE-VERIFY-01): the small offline checker. It re-derives every digest in a
//! bundle from the bytes on disk, and needs no source checkout, network or subprocess.
//!
//! It does not link `fwaste-ledger`. The journal chain, the CAS addresses and the receipts are re-implemented here from
//! the record format, so a defect in the writer is not repeated in its checker. It does use `fwaste-wire` (the
//! canonical JSON contract, with its own gate) and `fwaste-core` (refusal codes and envelopes).
//!
//! A bundle is a directory of regular files:
//! - `MANIFEST.sha256`: one `<sha256 hex>  <relative path>` line per file, every other file listed exactly once. It
//!   also checks with `shasum -a 256 -c`. The bootstrap evidence bundles (`evidence/bootstrap/BD-*`) have only this.
//! - optionally a ledger export, as `fwaste_ledger::journal::backup` writes it: `journal.jsonl`,
//!   `cas/objects/<2 hex>/<62 hex>`, `retention.jsonl` and `holds.jsonl`;
//! - optionally `receipts.jsonl`: `{"key":"<occurrence>:sha256:<hex>","root":"sha256:<hex>","seq":<n>}` per line;
//! - optionally folds, census manifests and inclusion proofs under `folds/`, `census/` and `proofs/` ([`census`]).
//!
//! Each parent must be the exact occurrence and payload digest of an earlier
//! commit. The journal preserves that link even if the parent payload expired.
//!
//! Every file this tool reads (the journal, receipts, retention log and CAS objects) must be in the manifest. Any
//! other file outside it is reported as unattested: present, not checked, and not to be relied on. Attestations
//! written after the manifest, such as RFC 3161 tokens over it, are necessarily outside it.
//!
//! Refusals:
//! - FWASTE-REF-530 (exit 8): bytes that do not match their digest, a file missing from or absent in the manifest,
//!   a link or a path that escapes the bundle, or a journal that does not chain;
//! - FWASTE-REF-531 (exit 8): a receipt that the journal does not reproduce;
//! - FWASTE-REF-509 (exit 8): a fold with no census manifest, or one it is not complete for. An inclusion proof that
//!   does not reach its fold's root is REF-530; one that does shows inclusion, never completeness.
//!
//! `fwaste-verify record` checks a gate runner's signed `GateRecord` ([`gates`]; FWASTE-REF-536).
//!
//! `fwaste-verify beads audit` checks that every closed bead cites evidence that counts ([`beads`];
//! FWASTE-REF-537).
//!
//! `fwaste-verify gates [--milestone <m>]` lists the gate register's rows, and with `--records <dir> --trust <file>`
//! which have a record that counts: whether a milestone's exit gates are all recorded ([`gates::gates_view`]).
//!
//! `fwaste-verify census <manifest>` checks one fold against its census on its own.

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::Date;
use fwaste_wire::canonical::from_canonical_json;
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World};
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub mod beads;
pub mod census;
pub mod e2e;
pub mod gates;
pub mod plan;
mod presentation;
mod receipt;

pub use receipt::verify_receipt_bundle;

/// Inspect the directory itself, even with a trailing slash or '/.'.
/// A metadata lookup on the original spelling could follow a final link.
fn directory_entry(path: &Path) -> std::io::Result<std::fs::Metadata> {
    path.components()
        .collect::<std::path::PathBuf>()
        .symlink_metadata()
}

pub const MANIFEST: &str = "MANIFEST.sha256";
pub const JOURNAL: &str = "journal.jsonl";
pub const RECEIPTS: &str = "receipts.jsonl";
pub const RETENTION: &str = "retention.jsonl";
pub const OBJECTS: &str = "cas/objects";
pub const HOLDS: &str = "holds.jsonl";
pub const VERB: &str = "verify.bundle";

const LINE_HEAD: &[u8] = b"{\"body\":";
const LINE_ROOT: &[u8] = b",\"root\":\"";
const LINE_END: &[u8] = b"\"}";
/// `sha256:` and 64 hex digits.
const DIGEST_LEN: usize = 71;
/// The fields of a journal v1 commit body, in canonical (sorted) order.
const BODY_FIELDS: [&str; 12] = [
    "cell",
    "fence",
    "kind",
    "occurrence",
    "parents",
    "payload",
    "prior",
    "seq",
    "tx_time",
    "valid_end",
    "valid_start",
    "world",
];
const MAX_EVIDENCE: usize = 20;

/// SHA-256 over `fwaste\0<kind>\0v1\0` and `bytes`, written `sha256:<hex>`: the ledger's domain-separated digest, v1.
pub fn digest(kind: &str, bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b"fwaste\0");
    h.update(kind.as_bytes());
    h.update(b"\0v1\0");
    h.update(bytes);
    format!("sha256:{:x}", h.finalize())
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|h| is_hex(h, 64))
}

/// What a bundle that verifies holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Files the manifest lists, all present and matching.
    pub files: u64,
    /// Journal records, when the bundle carries a journal.
    pub journal_entries: Option<u64>,
    /// The journal's head root (the genesis root for an empty journal).
    pub head: Option<String>,
    /// Distinct effect payloads and forecast samples present whose bytes match their address.
    pub payloads_verified: u64,
    /// Distinct payloads absent because `retention.jsonl` records their expiry.
    pub payloads_expired: u64,
    /// Receipts the journal reproduces.
    pub receipts: u64,
    /// Folds complete for their census manifests.
    pub folds_complete: u64,
    /// Inclusion proofs that reach their fold's root (inclusion only, never completeness).
    pub proofs_verified: u64,
    /// Files present but outside the manifest, which this tool neither reads nor vouches for.
    pub unattested: Vec<String>,
}

impl Report {
    pub fn to_json(&self) -> Value {
        json!({
            "kind": "report",
            "files": self.files,
            "journal_entries": self.journal_entries,
            "head": self.head,
            "payloads_verified": self.payloads_verified,
            "payloads_expired": self.payloads_expired,
            "receipts": self.receipts,
            "folds_complete": self.folds_complete,
            "proofs_verified": self.proofs_verified,
            "unattested": self.unattested,
        })
    }
}

/// Why verification stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum VerifyError {
    /// The command was wrong: no such bundle directory (exit 2).
    Usage(String),
    /// The bundle does not verify.
    Refused(Refusal),
}

/// What does not verify, kept by refusal.
#[derive(Default)]
struct Findings {
    bytes: Vec<String>,
    receipts: Vec<String>,
}

impl Findings {
    fn bad(&mut self, s: impl Into<String>) {
        self.bytes.push(s.into());
    }
}

fn refusal(code: RefCode, cause: String, evidence: Vec<String>) -> Refusal {
    let n = evidence.len();
    let mut r = Refusal::new(code, cause);
    r.evidence = evidence.into_iter().take(MAX_EVIDENCE).collect();
    if n > MAX_EVIDENCE {
        r.evidence.push(format!("and {} more", n - MAX_EVIDENCE));
    }
    r
}

/// Verify the bundle at `bundle`.
pub fn verify_bundle(bundle: &Path) -> Result<Report, VerifyError> {
    verify_bundle_with(bundle, |_, _| {})
}

/// Verify the bundle at `bundle`, handing each distinct effect payload to `on_payload` (its digest and
/// bytes). Forecast draws are checked separately. A payload handed over is not yet a verdict on the bundle:
/// only `Ok` is.
pub fn verify_bundle_with(
    bundle: &Path,
    on_payload: impl FnMut(&str, &[u8]),
) -> Result<Report, VerifyError> {
    verify_contents(bundle, None, on_payload)
}

fn verify_contents(
    bundle: &Path,
    receipt_pin: Option<&str>,
    mut on_payload: impl FnMut(&str, &[u8]),
) -> Result<Report, VerifyError> {
    if !bundle.is_dir() {
        return Err(VerifyError::Usage(format!(
            "no bundle directory at {}",
            bundle.display()
        )));
    }
    let mut f = Findings::default();
    let mut report = Report::default();

    let mut found = BTreeSet::new();
    walk(bundle, "", &mut found, &mut f);
    let listed = if found.contains(MANIFEST) {
        read_manifest(bundle, receipt_pin, &mut f)
    } else {
        // The walk already diagnosed links, FIFOs and other non-files.
        // In particular, never open one as the manifest.
        f.bad(format!("{MANIFEST}: missing regular manifest"));
        BTreeMap::new()
    };
    if receipt_pin.is_some() {
        for required in [JOURNAL, RECEIPTS] {
            if !listed.contains_key(required) {
                f.bad(format!("{required}: required in a portable receipt export"));
            }
        }
    }
    for path in found.iter().filter(|p| p.as_str() != MANIFEST) {
        if listed.contains_key(path) {
            continue;
        }
        let read_here = [JOURNAL, RECEIPTS, RETENTION, HOLDS].contains(&path.as_str())
            || [OBJECTS, census::FOLDS, census::CENSUS, census::PROOFS]
                .iter()
                .any(|d| path.starts_with(&format!("{d}/")));
        if receipt_pin.is_some() {
            f.bad(format!("{path}: outside the reviewed receipt manifest"));
        } else if read_here {
            f.bad(format!(
                "{path}: present but not in the manifest, and this tool reads it"
            ));
        } else {
            report.unattested.push(path.clone());
        }
    }
    for (path, want) in &listed {
        if !found.contains(path) {
            f.bad(format!("{path}: in the manifest but missing"));
            continue;
        }
        match sha256_file(&bundle.join(path)) {
            Ok(got) if &got == want => report.files += 1,
            Ok(got) => f.bad(format!(
                "{path}: SHA-256 is {got}, the manifest says {want}"
            )),
            Err(e) => f.bad(format!("{path}: {e}")),
        }
    }

    let expired = read_expired(bundle, &found, &mut f);
    let receipts = read_receipts(bundle, &found, &mut f);
    if found.contains(JOURNAL) {
        verify_journal(
            bundle,
            &found,
            &expired,
            &receipts,
            &mut f,
            &mut report,
            &mut on_payload,
        );
    } else if !receipts.is_empty() {
        f.receipts
            .push(format!("{} receipt(s) but no journal", receipts.len()));
    }
    if receipt_pin.is_some()
        && let Some(n) = report.journal_entries
        && report.receipts != n
    {
        f.receipts.push(format!(
            "{RECEIPTS}: {} reproduced for {n} journal entries",
            report.receipts
        ));
    }
    let folds = census::check_bundle(bundle, &found);
    f.bytes.extend(folds.bytes);
    report.folds_complete = folds.complete;
    report.proofs_verified = folds.proofs;

    if !f.bytes.is_empty() {
        return Err(VerifyError::Refused(refusal(
            RefCode::Ref530,
            format!(
                "the bundle at {} does not verify: {} finding(s)",
                bundle.display(),
                f.bytes.len()
            ),
            f.bytes,
        )));
    }
    if !f.receipts.is_empty() {
        return Err(VerifyError::Refused(refusal(
            RefCode::Ref531,
            format!(
                "{} receipt(s) the bundle's journal does not reproduce",
                f.receipts.len()
            ),
            f.receipts,
        )));
    }
    if !folds.census.is_empty() {
        return Err(VerifyError::Refused(
            refusal(
                RefCode::Ref509,
                format!(
                    "{} fold finding(s): a fold is complete only for a census it agrees with",
                    folds.census.len()
                ),
                folds.census,
            )
            .with_arg("<manifest>", folds.first.unwrap_or_default()),
        ));
    }
    Ok(report)
}

/// Every entry under `root`, without following links: regular files are collected by relative path, and anything
/// else (a link, a device, a socket) is a finding.
fn walk(root: &Path, rel: &str, files: &mut BTreeSet<String>, f: &mut Findings) {
    let dir = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) => return f.bad(format!("{}: {e}", if rel.is_empty() { "." } else { rel })),
    };
    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                f.bad(format!("{rel}: {e}"));
                continue;
            }
        };
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            f.bad(format!("{rel}/{os_name:?}: a file name that is not UTF-8"));
            continue;
        };
        let path = if rel.is_empty() {
            name.to_string()
        } else {
            format!("{rel}/{name}")
        };
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(root, &path, files, f),
            Ok(t) if t.is_file() => {
                files.insert(path);
            }
            Ok(t) if t.is_symlink() => f.bad(format!(
                "{path}: a symbolic link; a bundle holds regular files only"
            )),
            Ok(_) => f.bad(format!("{path}: not a regular file")),
            Err(e) => f.bad(format!("{path}: {e}")),
        }
    }
}

/// A plain relative path that stays inside the bundle: no root, no `.` or `..`, no empty component, no backslash.
fn plain_relative(p: &str) -> bool {
    !p.is_empty()
        && !p.contains(['\\', '\0'])
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

fn read_manifest(bundle: &Path, pin: Option<&str>, f: &mut Findings) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let bytes = match std::fs::read(bundle.join(MANIFEST)) {
        Ok(b) => b,
        Err(e) => {
            f.bad(format!("{MANIFEST}: {e}"));
            return out;
        }
    };
    // Compare the very bytes we parse, including the order and final LF.
    if let Some(expected) = pin {
        let actual = format!("sha256:{:x}", Sha256::digest(&bytes));
        if actual != expected {
            f.bad(format!("{MANIFEST}: reviewed {expected}, found {actual}"));
        }
    }
    let Ok(text) = String::from_utf8(bytes) else {
        f.bad(format!("{MANIFEST}: not UTF-8"));
        return out;
    };
    if text.is_empty() {
        f.bad(format!("{MANIFEST}: empty"));
    } else if !text.ends_with('\n') {
        f.bad(format!("{MANIFEST}: the last line has no newline"));
    }
    for (i, line) in text.split_terminator('\n').enumerate() {
        let n = i + 1;
        let Some((hex, path)) = line.split_once("  ") else {
            f.bad(format!("{MANIFEST} line {n}: not `<sha256>  <path>`"));
            continue;
        };
        if !is_hex(hex, 64) {
            f.bad(format!("{MANIFEST} line {n}: {hex:?} is not a SHA-256"));
        } else if !plain_relative(path) {
            f.bad(format!(
                "{MANIFEST} line {n}: {path:?} is not a plain relative path inside the bundle"
            ));
        } else if path == MANIFEST {
            f.bad(format!("{MANIFEST} line {n}: the manifest lists itself"));
        } else if out.insert(path.to_string(), hex.to_string()).is_some() {
            f.bad(format!("{MANIFEST} line {n}: {path} is listed twice"));
        }
    }
    out
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(format!("{:x}", h.finalize()));
        }
        h.update(&buf[..n]);
    }
}

/// Complete lines of `rel`, each decoded as canonical JSON. A torn last line (no newline) is a finding: an export
/// copies only complete records.
fn canonical_lines(bundle: &Path, rel: &str, f: &mut Findings) -> Vec<Value> {
    let bytes = match std::fs::read(bundle.join(rel)) {
        Ok(b) => b,
        Err(e) => {
            f.bad(format!("{rel}: {e}"));
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (i, line) in bytes.split_inclusive(|b| *b == b'\n').enumerate() {
        let Some(body) = line.strip_suffix(b"\n") else {
            f.bad(format!("{rel} line {}: torn (no newline)", i + 1));
            break;
        };
        match from_canonical_json::<Value>(body) {
            Ok(v) => out.push(v),
            Err(e) => f.bad(format!("{rel} line {}: {e}", i + 1)),
        }
    }
    out
}

fn read_expired(bundle: &Path, found: &BTreeSet<String>, f: &mut Findings) -> HashSet<String> {
    if !found.contains(RETENTION) {
        return HashSet::new();
    }
    canonical_lines(bundle, RETENTION, f)
        .iter()
        .filter_map(|v| {
            let Some(d) = v["digest"].as_str().filter(|d| is_digest(d)) else {
                f.bad(format!("{RETENTION}: an expiry without a digest"));
                return None;
            };
            if v.as_object().is_none_or(|o| o.len() != 4)
                || v["at"].as_i64().is_none()
                || ["authority", "reason"]
                    .iter()
                    .any(|&k| v[k].as_str().is_none_or(|s| s.trim().is_empty()))
            {
                f.bad(format!(
                    "{RETENTION}: expiry for {d} needs authority, reason and time"
                ));
            }
            if found.contains(&object_path(d)) {
                f.bad(format!(
                    "{RETENTION}: expired object {d} is still in the bundle"
                ));
            }
            Some(d.to_string())
        })
        .collect()
}

/// Receipts by journal position: (key, root).
fn read_receipts(
    bundle: &Path,
    found: &BTreeSet<String>,
    f: &mut Findings,
) -> BTreeMap<u64, (String, String)> {
    let mut out = BTreeMap::new();
    if !found.contains(RECEIPTS) {
        return out;
    }
    for (i, v) in canonical_lines(bundle, RECEIPTS, f).into_iter().enumerate() {
        let n = i + 1;
        let fields = |v: &Value| -> Option<(String, String, u64)> {
            let o = v.as_object()?;
            if o.len() != 3 {
                return None;
            }
            Some((
                o.get("key")?.as_str()?.to_string(),
                o.get("root")?.as_str()?.to_string(),
                o.get("seq")?.as_u64()?,
            ))
        };
        match fields(&v) {
            Some((key, root, seq)) => {
                if out.insert(seq, (key, root)).is_some() {
                    f.receipts.push(format!(
                        "{RECEIPTS} line {n}: a second receipt for seq {seq}"
                    ));
                }
            }
            None => f.bad(format!(
                "{RECEIPTS} line {n}: not {{\"key\", \"root\", \"seq\"}}"
            )),
        }
    }
    out
}

/// The parts of a commit body the checks read.
struct Body {
    seq: u64,
    prior: String,
    tx_time: i64,
    fence: u64,
    valid: (Date, Date),
    occurrence: String,
    forecast: bool,
    payload: (String, u64),
}

fn body_fields(v: &Value, committed: &HashMap<String, String>) -> Result<Body, String> {
    let o = v.as_object().ok_or("the body is not an object")?;
    let keys: Vec<&str> = o.keys().map(String::as_str).collect();
    if keys != BODY_FIELDS {
        return Err(format!(
            "fields {keys:?} are not journal v1's {BODY_FIELDS:?}"
        ));
    }
    let s = |k: &str| o[k].as_str().ok_or(format!("{k} is not a string"));
    let date = |k: &str| Date::parse(s(k)?).map_err(|e| format!("{k}: {e}"));
    let p = o["payload"].as_object().ok_or("payload is not an object")?;
    let pk: Vec<&str> = p.keys().map(String::as_str).collect();
    if pk != ["digest", "kind", "len"] {
        return Err(format!("payload fields {pk:?} are not digest, kind, len"));
    }
    if p["kind"] != "effect-payload" {
        return Err("journal v1 requires payload kind effect-payload".into());
    }
    let payload = (
        p["digest"]
            .as_str()
            .filter(|d| is_digest(d))
            .ok_or("payload digest is not sha256:<hex>")?
            .to_string(),
        p["len"].as_u64().ok_or("payload len is not a count")?,
    );
    let occurrence = s("occurrence")?;
    if !is_hex(occurrence, 32) {
        return Err(format!("occurrence {occurrence:?} is not 32 hex digits"));
    }
    if s("cell")?.trim().is_empty() {
        return Err("blank company cell".into());
    }
    serde_json::from_value::<World>(o["world"].clone()).map_err(|e| format!("world: {e}"))?;
    // The verifier cannot link the writer. These are the journal v1 wire names.
    let forecast = match s("kind")? {
        "forecast_registration" => true,
        "custody_move" | "estimated_movement" | "transformation" | "airspace_debit"
        | "survey_epoch" | "admission" | "service_event" | "invoice" | "payment"
        | "contract_event" | "liability_accrual" | "score_receipt" | "ingest_snapshot"
        | "resolution" => false,
        kind => return Err(format!("unknown journal v1 effect kind {kind:?}")),
    };
    for value in o["parents"]
        .as_array()
        .ok_or("parents is not a list of keys")?
    {
        let parent = value.as_str().ok_or("parent is not a key")?;
        let (id, digest) = parent.split_once(':').ok_or("invalid parent key")?;
        if committed.get(id).map(String::as_str) != Some(digest) {
            return Err(format!(
                "parent {parent} is not an earlier committed effect"
            ));
        }
    }
    Ok(Body {
        seq: o["seq"].as_u64().ok_or("seq is not a count")?,
        prior: s("prior")?.to_string(),
        tx_time: o["tx_time"].as_i64().ok_or("tx_time is not an integer")?,
        fence: o["fence"].as_u64().ok_or("fence is not a count")?,
        valid: (date("valid_start")?, date("valid_end")?),
        occurrence: occurrence.to_string(),
        forecast,
        payload,
    })
}

/// Split a journal line (without its newline) into its body bytes and stated root.
fn frame(line: &[u8]) -> Result<(&[u8], &str), String> {
    let min = LINE_HEAD.len() + LINE_ROOT.len() + DIGEST_LEN + LINE_END.len();
    if line.len() < min || !line.starts_with(LINE_HEAD) || !line.ends_with(LINE_END) {
        return Err("not a commit record".into());
    }
    let root_at = line.len() - LINE_END.len() - DIGEST_LEN;
    let body_end = root_at - LINE_ROOT.len();
    if &line[body_end..root_at] != LINE_ROOT {
        return Err("not a commit record".into());
    }
    let root = std::str::from_utf8(&line[root_at..line.len() - LINE_END.len()])
        .ok()
        .filter(|r| is_digest(r))
        .ok_or("the stated root is not sha256:<hex>")?;
    Ok((&line[LINE_HEAD.len()..body_end], root))
}

#[allow(clippy::too_many_arguments)]
fn verify_journal(
    bundle: &Path,
    found: &BTreeSet<String>,
    expired: &HashSet<String>,
    receipts: &BTreeMap<u64, (String, String)>,
    f: &mut Findings,
    report: &mut Report,
    on_payload: &mut impl FnMut(&str, &[u8]),
) {
    let file = match File::open(bundle.join(JOURNAL)) {
        Ok(file) => file,
        Err(e) => return f.bad(format!("{JOURNAL}: {e}")),
    };
    let mut reader = BufReader::new(file);
    let mut prior = digest("state-root", b"genesis");
    let mut last_tx = i64::MIN;
    let mut last_fence = 0;
    let mut occurrences = HashMap::new();
    let mut effects: BTreeMap<String, (u64, u64, bool)> = BTreeMap::new();
    let mut receipts_seen = 0u64;
    let mut n = 0u64;
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                f.bad(format!("{JOURNAL}: {e}"));
                break;
            }
        }
        let no = n + 1;
        let Some(text) = line.strip_suffix(b"\n") else {
            f.bad(format!("{JOURNAL} line {no}: torn (no newline)"));
            break;
        };
        let (body, stated) = match frame(text) {
            Ok(x) => x,
            Err(e) => {
                f.bad(format!("{JOURNAL} line {no}: {e}"));
                break;
            }
        };
        let stated = stated.to_string();
        let recomputed = digest("state-root", body);
        if recomputed != stated {
            f.bad(format!(
                "{JOURNAL} line {no}: the body hashes to {recomputed}, the record states {stated}"
            ));
        }
        match from_canonical_json::<Value>(body)
            .map_err(|e| e.to_string())
            .and_then(|v| body_fields(&v, &occurrences))
        {
            Err(e) => f.bad(format!("{JOURNAL} line {no}: {e}")),
            Ok(b) => {
                if b.seq != n {
                    f.bad(format!(
                        "{JOURNAL} line {no}: seq {} at position {n}",
                        b.seq
                    ));
                }
                if b.prior != prior {
                    f.bad(format!(
                        "{JOURNAL} line {no}: prior {} is not the previous root {prior}",
                        b.prior
                    ));
                }
                if b.tx_time < last_tx {
                    f.bad(format!(
                        "{JOURNAL} line {no}: transaction time {} is before the previous record's {last_tx}",
                        b.tx_time
                    ));
                }
                last_tx = last_tx.max(b.tx_time);
                if b.valid.0 >= b.valid.1 {
                    f.bad(format!(
                        "{JOURNAL} line {no}: valid time [{}, {}) is empty",
                        b.valid.0, b.valid.1
                    ));
                }
                if b.fence == 0 || b.fence < last_fence {
                    f.bad(format!(
                        "{JOURNAL} line {no}: invalid writer fence {} after {last_fence}",
                        b.fence
                    ));
                }
                last_fence = last_fence.max(b.fence);
                if occurrences
                    .insert(b.occurrence.clone(), b.payload.0.clone())
                    .is_some()
                {
                    f.bad(format!(
                        "{JOURNAL} line {no}: occurrence {} is committed twice",
                        b.occurrence
                    ));
                }
                let (pd, len) = &b.payload;
                let (prior_len, _, forecast) =
                    effects.entry(pd.clone()).or_insert((*len, no, false));
                if *prior_len != *len {
                    f.bad(format!("{JOURNAL} line {no}: conflicting lengths for {pd}"));
                }
                // A reused address must be checked as a forecast even if another effect named it first.
                *forecast |= b.forecast;
                if let Some((key, root)) = receipts.get(&n) {
                    receipts_seen += 1;
                    let have = format!("{}:{pd}", b.occurrence);
                    if *key != have || *root != stated {
                        f.receipts.push(format!(
                            "receipt seq {n}: states {key} at {root}; the journal has {have} at {stated}"
                        ));
                    } else {
                        report.receipts += 1;
                    }
                }
            }
        }
        prior = stated;
        n += 1;
    }
    let objects = Objects {
        bundle,
        found,
        expired,
    };
    let mut samples = BTreeMap::new();
    for (pd, (len, no, forecast)) in effects {
        let Some(bytes) = objects.read(&pd, Some(len), no, f, report) else {
            continue;
        };
        let value = match from_canonical_json::<Value>(&bytes) {
            Ok(value) => value,
            Err(e) => {
                f.bad(format!("{pd}: the payload is not canonical JSON: {e}"));
                continue;
            }
        };
        if forecast {
            match forecast_sample(&value) {
                Ok(Some((digest, count))) => {
                    let (prior, _) = samples.entry(digest.to_string()).or_insert((count, no));
                    if *prior != count {
                        f.bad(format!(
                            "{JOURNAL} line {no}: conflicting draw counts for sample {digest}"
                        ));
                    }
                }
                Ok(None) => {}
                Err(e) => f.bad(format!("{JOURNAL} line {no}: {e}")),
            }
        }
        report.payloads_verified += 1;
        on_payload(&pd, &bytes);
    }
    for (pd, (count, no)) in samples {
        let Some(bytes) = objects.read(&pd, None, no, f, report) else {
            continue;
        };
        match from_canonical_json::<Vec<Decimal>>(&bytes) {
            Ok(values) if values.len() as u64 == count => report.payloads_verified += 1,
            Ok(values) => f.bad(format!(
                "sample {pd}: {} draws, expected {count}",
                values.len()
            )),
            Err(e) => f.bad(format!(
                "sample {pd}: expected a canonical array of decimals: {e}"
            )),
        }
    }
    if receipts_seen < receipts.len() as u64 {
        for seq in receipts.keys().filter(|s| **s >= n) {
            f.receipts
                .push(format!("receipt seq {seq}: the journal has {n} record(s)"));
        }
    }
    report.journal_entries = Some(n);
    report.head = Some(prior);
}

fn forecast_sample(record: &Value) -> Result<Option<(&str, u64)>, &'static str> {
    let dist = &record["dist"];
    match dist["kind"].as_str() {
        Some("quantiles" | "categorical") => Ok(None),
        Some("sample") => {
            let digest = dist["digest"]
                .as_str()
                .filter(|d| is_digest(d))
                .ok_or("invalid forecast sample digest")?;
            let n = dist["n"]
                .as_u64()
                .filter(|n| *n > 0)
                .ok_or("invalid forecast sample count")?;
            if dist.as_object().is_none_or(|o| o.len() != 3) {
                return Err("unexpected fields in a forecast sample reference");
            }
            Ok(Some((digest, n)))
        }
        _ => Err("missing or unknown forecast distribution"),
    }
}

fn object_path(pd: &str) -> String {
    let hex = &pd["sha256:".len()..];
    format!("{OBJECTS}/{}/{}", &hex[..2], &hex[2..])
}

struct Objects<'a> {
    bundle: &'a Path,
    found: &'a BTreeSet<String>,
    expired: &'a HashSet<String>,
}

impl Objects<'_> {
    /// Only a direct effect has a journal byte length. A sample commits its draw count instead.
    fn read(
        &self,
        pd: &str,
        len: Option<u64>,
        no: u64,
        f: &mut Findings,
        report: &mut Report,
    ) -> Option<Vec<u8>> {
        let rel = object_path(pd);
        if self.expired.contains(pd) {
            report.payloads_expired += 1;
            return None;
        }
        if !self.found.contains(&rel) {
            f.bad(format!(
                "{JOURNAL} line {no}: payload {pd} is neither in the bundle nor recorded as expired"
            ));
            return None;
        }
        let bytes = std::fs::read(self.bundle.join(&rel))
            .map_err(|e| f.bad(format!("{rel}: {e}")))
            .ok()?;
        if let Some(len) = len
            && bytes.len() as u64 != len
        {
            f.bad(format!(
                "{rel}: {} bytes, the journal says {len}",
                bytes.len()
            ));
            return None;
        }
        let kind = if len.is_some() {
            "effect-payload"
        } else {
            "forecast_sample"
        };
        let got = digest(kind, &bytes);
        if got != pd {
            f.bad(format!("{rel}: the bytes address to {got}, not {pd}"));
            return None;
        }
        Some(bytes)
    }
}

/// The `FMT-ENV-1` envelope for a bundle verification outcome, and the process exit code it carries.
pub fn envelope(outcome: &Result<Report, VerifyError>, as_of: &str) -> (Envelope, i32) {
    envelope_with(VERB, outcome.as_ref().map(Report::to_json), as_of)
}

fn base_envelope(verb: &str, as_of: &str, exit: ExitCode, result: Option<Value>) -> Envelope {
    Envelope {
        fmt: FmtEnv1,
        ok: exit == ExitCode::Ok,
        exit,
        verb: verb.to_string(),
        world: World::Sim,
        mandate: None,
        principal: None,
        plan_digest: None,
        as_of: as_of.to_string(),
        determinism: Determinism::Bitwise,
        result,
        refusals: Vec::new(),
        next_actions: Vec::new(),
        receipts: Vec::new(),
        no_claim: NoClaimFlags::NONE,
    }
}

/// The `FMT-ENV-1` envelope for `verb`'s outcome (its report as JSON, or why it stopped), and the exit code.
pub fn envelope_with(
    verb: &str,
    outcome: Result<Value, &VerifyError>,
    as_of: &str,
) -> (Envelope, i32) {
    match outcome {
        Ok(report) => (base_envelope(verb, as_of, ExitCode::Ok, Some(report)), 0),
        Err(VerifyError::Refused(r)) => {
            let env = r.envelope(verb, as_of);
            let code = i32::from(env.exit.code());
            (env, code)
        }
        Err(VerifyError::Usage(why)) => {
            let mut env = base_envelope(verb, as_of, ExitCode::Usage, None);
            env.next_actions.push(NextAction::human(why));
            (env, i32::from(ExitCode::Usage.code()))
        }
    }
}

pub const USAGE: &str = "usage: fwaste-verify bundle <path> [--receipt-pin <digest>] [--as-of <t>] | fwaste-verify census <manifest> \
                         [--as-of <t>] | fwaste-verify record <dir> --gate <id> --checkout <commit> --trust <file> \
                         [--candidate <digest>] [--as-of <t>] | fwaste-verify beads audit <issues.jsonl> [--root <dir>] \
                         [--records <dir> --trust <file> [--plans <file>]] [--as-of <t>] | fwaste-verify gates [--milestone <m>] \
                         [--records <dir> --trust <file> [--selected <jsonl>]] [--as-of <t>] | fwaste-verify plan check \
                         [--plan <file>] [--as-of <t>] | fwaste-verify envelope <file> [--as-of <t>] \
                         | fwaste-verify wording <file> [--as-of <t>] \
                         | fwaste-verify steps <log> --run-id <id> --captures <dir> \
                         (--scenario <e2e:name> [--log-pin <digest>] | --log-pin <digest>) [--as-of <t>]";

/// `<path>` then `--flag value` pairs, each flag from `allowed` and at most once.
fn parse_args<'a>(
    args: &'a [String],
    allowed: &[&str],
) -> Result<(&'a str, BTreeMap<&'a str, &'a str>), String> {
    let [path, rest @ ..] = args else {
        return Err(format!("missing <path>; {USAGE}"));
    };
    if path.starts_with("--") {
        return Err(format!("{path} where <path> belongs; {USAGE}"));
    }
    let mut flags = BTreeMap::new();
    for pair in rest.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{} takes a value; {USAGE}", pair[0]));
        };
        if !allowed.contains(&flag.as_str()) {
            return Err(format!("unknown flag {flag}; {USAGE}"));
        }
        if flags.insert(flag.as_str(), value.as_str()).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    Ok((path, flags))
}

/// Run `fwaste-verify` on its arguments (without the program name): the envelope to print and the exit code.
pub fn cli(args: &[String]) -> (Envelope, i32) {
    let usage =
        |verb: &str, why: String| envelope_with(verb, Err(&VerifyError::Usage(why)), &utc_now());
    if let Some((v, rest)) = args.split_first()
        && v == "gates"
    {
        return gates_cli(rest);
    }
    if let Some((v, rest)) = args.split_first()
        && v == "plan"
    {
        return plan_cli(rest);
    }
    let (verb, rest) = match args.split_first() {
        Some((v, rest)) if v == "bundle" => (VERB, rest),
        Some((v, rest)) if v == "record" => (gates::VERB, rest),
        Some((v, rest)) if v == "census" => (census::VERB, rest),
        Some((v, rest)) if v == "envelope" => (presentation::ENVELOPE, rest),
        Some((v, rest)) if v == "steps" => (e2e::inspect::VERB, rest),
        Some((v, rest)) if v == "wording" => (presentation::WORDING, rest),
        Some((v, rest)) if v == "beads" => match rest.split_first() {
            Some((a, rest)) if a == "audit" => (beads::VERB, rest),
            _ => return usage(beads::VERB, format!("beads takes `audit`; {USAGE}")),
        },
        _ => return usage(VERB, USAGE.to_string()),
    };
    let allowed: &[&str] = if verb == gates::VERB {
        &["--as-of", "--gate", "--checkout", "--trust", "--candidate"]
    } else if verb == beads::VERB {
        &["--as-of", "--root", "--records", "--trust", "--plans"]
    } else if verb == VERB {
        &["--as-of", "--receipt-pin"]
    } else if verb == e2e::inspect::VERB {
        &[
            "--as-of",
            "--run-id",
            "--captures",
            "--scenario",
            "--log-pin",
        ]
    } else {
        &["--as-of"]
    };
    let (path, flags) = match parse_args(rest, allowed) {
        Ok(p) => p,
        Err(why) => return usage(verb, why),
    };
    let as_of = match flags.get("--as-of") {
        Some(t) => match fwaste_wire::envelope::check_as_of(t) {
            Ok(()) => t.to_string(),
            Err(e) => return usage(verb, format!("--as-of: {e:?}")),
        },
        None => utc_now(),
    };
    if verb == VERB {
        if let Some(pin) = flags.get("--receipt-pin") {
            return receipt::check_transfer(path, pin, &as_of, rest);
        }
        let outcome = verify_bundle(Path::new(path));
        return envelope_with(verb, outcome.as_ref().map(Report::to_json), &as_of);
    }
    if verb == e2e::inspect::VERB {
        return e2e::inspect::inspect(path, &flags, &as_of);
    }
    if matches!(verb, presentation::ENVELOPE | presentation::WORDING) {
        let outcome = presentation::check(verb, Path::new(path));
        return envelope_with(verb, outcome.as_ref().cloned(), &as_of);
    }
    if verb == beads::VERB {
        return beads_audit(path, &flags, &as_of);
    }
    if verb == census::VERB {
        let outcome = census::verify_census(Path::new(path));
        return envelope_with(
            verb,
            outcome.as_ref().map(census::Complete::to_json),
            &as_of,
        );
    }
    let (Some(gate), Some(checkout), Some(trust)) = (
        flags.get("--gate"),
        flags.get("--checkout"),
        flags.get("--trust"),
    ) else {
        return usage(
            verb,
            format!("record needs --gate, --checkout and --trust; {USAGE}"),
        );
    };
    if !gates::is_gate_id(gate) {
        return usage(
            verb,
            format!("--gate takes a gate id such as GATE-VERIFY-01, not {gate:?}"),
        );
    }
    if !gates::is_commit(checkout) {
        return usage(
            verb,
            format!("--checkout takes a 40- or 64-digit lowercase commit id, not {checkout:?}"),
        );
    }
    let trust = match std::fs::read(trust) {
        Ok(b) => match gates::Trust::parse(&b) {
            Ok(t) => t,
            Err(e) => return usage(verb, format!("--trust {trust}: {e}")),
        },
        Err(e) => return usage(verb, format!("--trust {trust}: {e}")),
    };
    let expected = flags.get("--candidate").copied();
    let outcome = match expected {
        Some(id) => gates::verify_candidate(Path::new(path), gate, checkout, &trust, id),
        None => gates::verify_registered(Path::new(path), gate, checkout, &trust),
    };
    let mut response = envelope_with(
        verb,
        outcome.as_ref().map(gates::RecordReport::to_json),
        &as_of,
    );
    if outcome.is_ok() {
        response.0.plan_digest = expected.map(str::to_owned);
    }
    response
}

/// `fwaste-verify beads audit <issues.jsonl> [--root <dir>] [--records <dir> --trust <file> [--plans <file>]]`. The root defaults to
/// the directory that holds the export's `.beads/` directory.
fn beads_audit(path: &str, flags: &BTreeMap<&str, &str>, as_of: &str) -> (Envelope, i32) {
    let usage = |why: String| envelope_with(beads::VERB, Err(&VerifyError::Usage(why)), as_of);
    let issues = Path::new(path);
    let root = match flags.get("--root") {
        Some(r) => Path::new(r).to_path_buf(),
        None => issues
            .parent()
            .and_then(Path::parent)
            .map_or_else(|| Path::new(".").to_path_buf(), Path::to_path_buf),
    };
    let trust = match (flags.get("--records"), flags.get("--trust")) {
        (None, None) => None,
        (Some(dir), Some(file)) => match std::fs::read(file) {
            Ok(b) => match gates::Trust::parse(&b) {
                Ok(t) => Some((Path::new(dir), t)),
                Err(e) => return usage(format!("--trust {file}: {e}")),
            },
            Err(e) => return usage(format!("--trust {file}: {e}")),
        },
        _ => return usage(format!("--records and --trust go together; {USAGE}")),
    };
    let records = trust
        .as_ref()
        .map(|(dir, t)| beads::Records { dir, trust: t });
    let plans = flags.get("--plans").map(Path::new);
    let outcome = beads::audit_with_plans(issues, &root, records, plans).and_then(|a| {
        let mut report = beads::outcome(&a)?;
        report["plans_checked"] = serde_json::json!(plans.is_some());
        Ok(report)
    });
    envelope_with(beads::VERB, outcome.as_ref().cloned(), as_of)
}

/// Add `--selected` to check the saved candidate replies against the complete history.
fn gates_cli(args: &[String]) -> (Envelope, i32) {
    let verb = gates::GATES_VERB;
    let usage = |why: String| envelope_with(verb, Err(&VerifyError::Usage(why)), &utc_now());
    let mut flags = BTreeMap::new();
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return usage(format!("{} takes a value; {USAGE}", pair[0]));
        };
        if ![
            "--milestone",
            "--records",
            "--trust",
            "--selected",
            "--as-of",
        ]
        .contains(&flag.as_str())
        {
            return usage(format!("unknown flag {flag}; {USAGE}"));
        }
        if flags.insert(flag.as_str(), value.as_str()).is_some() {
            return usage(format!("{flag} given twice"));
        }
    }
    let as_of = match flags.get("--as-of") {
        Some(t) => match fwaste_wire::envelope::check_as_of(t) {
            Ok(()) => t.to_string(),
            Err(e) => return usage(format!("--as-of: {e:?}")),
        },
        None => utc_now(),
    };
    let trust = match (flags.get("--records"), flags.get("--trust")) {
        (None, None) => None,
        (Some(dir), Some(file)) => match std::fs::read(file) {
            Ok(b) => match gates::Trust::parse(&b) {
                Ok(t) => Some((Path::new(*dir), t)),
                Err(e) => return usage(format!("--trust {file}: {e}")),
            },
            Err(e) => return usage(format!("--trust {file}: {e}")),
        },
        _ => return usage(format!("--records and --trust go together; {USAGE}")),
    };
    match gates::gates_envelope(
        verb,
        &as_of,
        flags.get("--milestone").copied(),
        trust.as_ref().map(|(d, t)| (*d, t)),
        flags.get("--selected").map(Path::new),
    ) {
        Ok(env) => {
            let code = i32::from(env.exit.code());
            (env, code)
        }
        Err(error) => envelope_with(verb, Err(&error), &as_of),
    }
}

/// `fwaste-verify plan check [--plan <file>] [--as-of <t>]` (BD-008; §60.3, GATE-REG-01): the plan's own registries,
/// offline ([`plan::check`]). Exit 0 with what it read; otherwise 8 with FWASTE-REF-541 for the findings, and
/// FWASTE-REF-540 for a gate row without a class or one that blocks a milestone it cannot, each naming every finding.
fn plan_cli(args: &[String]) -> (Envelope, i32) {
    let verb = plan::PLAN_VERB;
    let usage = |why: String| envelope_with(verb, Err(&VerifyError::Usage(why)), &utc_now());
    let rest = match args.split_first() {
        Some((sub, rest)) if sub == "check" => rest,
        Some((sub, _)) => return usage(format!("plan takes `check`, not {sub:?}; {USAGE}")),
        None => return usage(format!("plan takes `check`; {USAGE}")),
    };
    let mut flags = BTreeMap::new();
    for pair in rest.chunks(2) {
        let [flag, value] = pair else {
            return usage(format!("{} takes a value; {USAGE}", pair[0]));
        };
        if !["--plan", "--as-of"].contains(&flag.as_str()) {
            return usage(format!("unknown flag {flag}; {USAGE}"));
        }
        if flags.insert(flag.as_str(), value.as_str()).is_some() {
            return usage(format!("{flag} given twice"));
        }
    }
    let as_of = match flags.get("--as-of") {
        Some(t) => match fwaste_wire::envelope::check_as_of(t) {
            Ok(()) => t.to_string(),
            Err(e) => return usage(format!("--as-of: {e:?}")),
        },
        None => utc_now(),
    };
    let path = flags.get("--plan").copied().unwrap_or(plan::PLAN_FILE);
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            return usage(format!(
                "--plan {path}: {e} (run from the repository root, or name the plan)"
            ));
        }
    };
    let report = plan::check(&text);
    if report.findings.is_empty() {
        return envelope_with(verb, Ok(report.to_json()), &as_of);
    }
    let named = |class: bool| -> Vec<String> {
        report
            .findings
            .iter()
            .filter(|f| matches!(f.arm, "gate-class" | "milestone") == class)
            .map(|f| format!("{}: {}", f.arm, f.detail))
            .collect()
    };
    let (classless, other) = (named(true), named(false));
    let mut refusals = Vec::new();
    if !other.is_empty() {
        refusals.push(refusal(
            RefCode::Ref541,
            format!(
                "the plan's registries are inconsistent: {} finding(s) (GATE-REG-01)",
                other.len()
            ),
            other,
        ));
    }
    if !classless.is_empty() {
        refusals.push(refusal(
            RefCode::Ref540,
            format!(
                "{} gate row(s) without a class, or blocking a milestone they cannot (§55.3)",
                classless.len()
            ),
            classless,
        ));
    }
    let first = refusals.remove(0);
    let (mut env, code) = envelope_with(verb, Err(&VerifyError::Refused(first)), &as_of);
    for r in &refusals {
        env.refusals.push(r.to_wire());
        env.next_actions.push(r.next());
    }
    (env, code)
}

/// The current instant as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn utc_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    utc(secs)
}

/// `secs` since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ` (proleptic Gregorian, UTC).
pub fn utc(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil from days (H. Hinnant), valid over the whole i64 day range used here.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_formats_known_instants() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_800_000_000), "2027-01-15T08:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc(-1), "1969-12-31T23:59:59Z");
        for s in [0, 1_800_000_000, 951_782_400, 4_102_444_799] {
            fwaste_wire::envelope::check_as_of(&utc(s)).unwrap();
        }
    }

    #[test]
    fn every_outcome_yields_an_envelope_that_meets_fmt_env_1() {
        let outcomes = [
            Ok(Report::default()),
            Err(VerifyError::Usage(
                "usage: fwaste-verify bundle <path>".into(),
            )),
            Err(VerifyError::Refused(Refusal::new(RefCode::Ref530, "x"))),
            Err(VerifyError::Refused(Refusal::new(RefCode::Ref531, "x"))),
        ];
        let want = [(0, true), (2, false), (8, false), (8, false)];
        for (o, (code, ok)) in outcomes.iter().zip(want) {
            let (env, exit) = envelope(o, "2027-01-15T08:00:00Z");
            env.check().unwrap_or_else(|e| panic!("{o:?}: {e:?}"));
            assert_eq!((exit, env.ok), (code, ok), "{o:?}");
        }
    }

    /// ADR-VER-02: no network and no subprocess. Neither source file may name the std APIs for either (the needles
    /// are split so that this test does not match itself).
    #[test]
    fn the_verifier_opens_no_socket_and_starts_no_process() {
        let needles = [
            concat!("std::", "net"),
            concat!("Tcp", "Stream"),
            concat!("Udp", "Socket"),
            concat!("Command", "::new"),
            concat!("process::", "Command"),
        ];
        for (name, src) in [
            ("lib.rs", include_str!("lib.rs")),
            ("main.rs", include_str!("main.rs")),
            ("e2e/inspect.rs", include_str!("e2e/inspect.rs")),
        ] {
            for n in needles {
                assert!(!src.contains(n), "{name} names {n}");
            }
        }
    }

    #[test]
    fn paths_that_escape_or_hide_are_not_plain() {
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../b",
            "a//b",
            "./a",
            "a\\b",
            "a/",
            "a\0b",
        ] {
            assert!(!plain_relative(bad), "{bad:?}");
        }
        for good in [
            "a",
            "cas/objects/ab/cd",
            "MANIFEST.sha256.bak",
            "..a",
            "a..",
        ] {
            assert!(plain_relative(good), "{good:?}");
        }
    }

    #[test]
    fn the_digest_is_the_ledgers_domain_separated_sha256() {
        // The genesis root, as the ledger and the golden journal state it.
        assert_eq!(
            digest("state-root", b"genesis"),
            "sha256:386307f73c6fff9a25ad72857cba25d81a3da15a8eb5b16373cc9fd362fb9d58"
        );
    }
}
