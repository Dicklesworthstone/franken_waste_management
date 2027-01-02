//! The append-only journal and the admission protocol (ADR-LEDGER-01, -02, -03, -06; INV-LEDGER-1..3).
//!
//! `<ledger>/journal.jsonl` holds one commit record per line: `{"body":<canonical body>,"root":"sha256:…"}`, where
//! the root is a domain-separated digest of the body's canonical bytes and the body names the prior root, so the
//! journal is a hash chain. A line is committed once it is complete with its newline; a partial last line (a torn
//! tail) was never acknowledged, and recovery truncates it. A complete line that fails to verify is never cut, even
//! when it is the last: it may be an acknowledged record, so every reader refuses (FWASTE-REF-531) rather than
//! repair it silently. Recovery and every reader sync the journal before trusting it, and readers trust only the
//! prefix they synced, so nothing a crash could still take away is ever reported as committed.
//!
//! Admission follows ADR-LEDGER-06:
//! 1. the payload is persisted in the CAS, with its directory entry, before anything names it;
//! 2. the writer takes the commit lock and checks its fencing token against `<ledger>/lease.json` (a stale writer
//!    is FWASTE-REF-510);
//! 3. it validates the transition against the committed prefix: the same occurrence with the same payload returns
//!    the committed receipt (exactly once, ADR-LEDGER-02); with a different payload it is FWASTE-REF-532; an
//!    `ExpectedState` that is no longer the head is FWASTE-REF-539;
//! 4. it appends exactly one commit record holding the prior and new roots and the occurrence id;
//! 5. it acknowledges only after the record is synced. A failed sync leaves the outcome unknown: FWASTE-REF-533,
//!    whose next action is the status lookup.
//!
//! One host and a local filesystem are assumed: on Linux a ledger on a network filesystem is refused
//! (FWASTE-REF-510). Elsewhere the filesystem type is not checked.

use crate::cas::{Cas, CasRef, sync_dir, truncate_torn};
use crate::digest::Digest;
use crate::error::{Fault, Faults, LedgerError, Stage, SyncEvent, io};
use crate::forecast_registry::{
    SAMPLE_KIND, read_draws, registration_sample, stored_for_registration,
};
use crate::identity::{
    EffectKey, EffectKind, ExpectedState, OccurrenceId, PAYLOAD_KIND, PayloadDigest, StateRoot,
};
use crate::retention::{Expiry, GcReport, HOLD_LOG, HoldEvent, RETENTION_LOG, Retention, line};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::World;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

pub const JOURNAL: &str = "journal.jsonl";
pub const LEASE: &str = "lease.json";
pub const LOCK: &str = "lock";

/// The body of one commit record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitBody {
    /// Position in the journal, from 0.
    pub seq: u64,
    pub occurrence: OccurrenceId,
    pub payload: CasRef,
    pub kind: EffectKind,
    pub world: World,
    /// The company cell the effect belongs to.
    pub cell: String,
    /// Effects this one depends on or supersedes (a correction names the entry it corrects).
    pub parents: Vec<EffectKey>,
    /// Valid time (ADR-LEDGER-05): the half-open interval `[valid_start, valid_end)` the effect holds for in the
    /// world.
    pub valid_start: Date,
    pub valid_end: Date,
    /// Transaction time, Unix seconds: when the ledger learned of the effect. It never decreases along the journal.
    pub tx_time: i64,
    /// The writer's fencing token.
    pub fence: u64,
    /// The state root before this commit.
    pub prior: StateRoot,
}

impl CommitBody {
    pub fn key(&self) -> EffectKey {
        EffectKey {
            occurrence: self.occurrence,
            payload: PayloadDigest(self.payload.digest),
        }
    }
}

/// The acknowledgement of a committed effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Receipt {
    pub key: EffectKey,
    pub seq: u64,
    /// The state root after the commit.
    pub root: StateRoot,
}

/// An effect to admit. Mint the occurrence id once, before the first attempt, and reuse it on every retry.
#[derive(Debug, Clone)]
pub struct Intent<'a> {
    pub occurrence: OccurrenceId,
    pub kind: EffectKind,
    pub world: World,
    pub cell: &'a str,
    /// The payload's canonical JSON bytes (`fwaste_wire::canonical`).
    pub payload: &'a [u8],
    pub parents: &'a [EffectKey],
    /// When the effect holds in the world (valid time).
    pub valid: TimeInterval,
    /// The head the caller planned against, if the admission depends on it.
    pub expected: Option<ExpectedState>,
}

const LINE_HEAD: &[u8] = b"{\"body\":";
const LINE_ROOT: &[u8] = b",\"root\":\"";
const LINE_END: &[u8] = b"\"}";

fn root_of(body_bytes: &[u8]) -> StateRoot {
    StateRoot(Digest::of("state-root", 1, body_bytes))
}

/// The journal line for `body` (with its newline) and the root after it.
pub fn encode_line(body: &CommitBody) -> (Vec<u8>, StateRoot) {
    let b = to_canonical_bytes(body).expect("a commit body has a canonical form");
    let root = root_of(&b);
    let mut line = Vec::with_capacity(b.len() + 96);
    line.extend_from_slice(LINE_HEAD);
    line.extend_from_slice(&b);
    line.extend_from_slice(LINE_ROOT);
    line.extend_from_slice(root.0.to_string().as_bytes());
    line.extend_from_slice(LINE_END);
    line.push(b'\n');
    (line, root)
}

/// Decode one line (without its newline): the body, the root it states, and the root its bytes hash to.
pub fn decode_line(line: &[u8]) -> Result<(CommitBody, StateRoot, StateRoot), String> {
    let rest = line.strip_prefix(LINE_HEAD).ok_or("not a commit record")?;
    let tail = LINE_ROOT.len() + "sha256:".len() + 64 + LINE_END.len();
    if rest.len() <= tail {
        return Err("too short for a commit record".into());
    }
    let (body, end) = rest.split_at(rest.len() - tail);
    let stated = end
        .strip_prefix(LINE_ROOT)
        .and_then(|e| e.strip_suffix(LINE_END))
        .and_then(|d| std::str::from_utf8(d).ok())
        .ok_or("malformed root")
        .and_then(|d| Digest::parse(d).map_err(|_| "malformed root"))?;
    let decoded: CommitBody = from_canonical_json(body).map_err(|e| e.to_string())?;
    Ok((decoded, StateRoot(stated), root_of(body)))
}

/// What reading a journal found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// Committed records read.
    pub entries: u64,
    /// The root after the last committed record.
    pub head: StateRoot,
    /// Bytes up to the end of the last complete line.
    pub valid_len: u64,
    /// Bytes of an incomplete last line (a torn tail), never acknowledged.
    pub torn_bytes: u64,
    /// Records that fail to decode or verify, with their line numbers.
    pub mismatches: Vec<String>,
}

/// Read the journal at `path`, calling `visit` on each committed record. A missing journal is empty.
pub fn scan(
    path: &Path,
    visit: impl FnMut(&CommitBody, StateRoot) -> Result<(), String>,
) -> Result<Scan, LedgerError> {
    scan_prefix(path, None, visit)
}

/// As [`scan`], reading at most `limit` bytes; a line the limit cuts counts as a torn tail.
pub fn scan_prefix(
    path: &Path,
    limit: Option<u64>,
    mut visit: impl FnMut(&CommitBody, StateRoot) -> Result<(), String>,
) -> Result<Scan, LedgerError> {
    scan_indexed(
        path,
        limit,
        &mut HashMap::new(),
        |digest| *digest,
        |body, root| {
            visit(body, root)?;
            Ok(PayloadDigest(body.payload.digest))
        },
    )
}

/// Validate a parent against the prefix *before* indexing the child. This
/// needs only committed identities, even after payload expiry. Recovery
/// supplies the writer's own retry index so it never builds a second copy.
fn scan_indexed<T>(
    path: &Path,
    limit: Option<u64>,
    index: &mut HashMap<OccurrenceId, T>,
    payload: impl Fn(&T) -> PayloadDigest,
    mut visit: impl FnMut(&CommitBody, StateRoot) -> Result<T, String>,
) -> Result<Scan, LedgerError> {
    let mut s = Scan {
        entries: 0,
        head: StateRoot::genesis(),
        valid_len: 0,
        torn_bytes: 0,
        mismatches: Vec::new(),
    };
    let f = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(s),
        Err(e) => return Err(io(path.display())(e)),
    };
    let mut r = BufReader::with_capacity(1 << 20, f.take(limit.unwrap_or(u64::MAX)));
    let mut last_tx = i64::MIN;
    let mut last_fence = 0;
    let mut buf = Vec::with_capacity(1024);
    loop {
        buf.clear();
        let n = r.read_until(b'\n', &mut buf).map_err(io(path.display()))?;
        if n == 0 {
            break;
        }
        let Some(body) = buf.strip_suffix(b"\n") else {
            s.torn_bytes = n as u64;
            break;
        };
        let line_no = s.entries + 1;
        match decode_line(body) {
            Err(e) => s.mismatches.push(format!("line {line_no}: {e}")),
            Ok((rec, stated, recomputed)) => {
                if rec.seq != s.entries {
                    s.mismatches.push(format!(
                        "line {line_no}: seq {} (expected {})",
                        rec.seq, s.entries
                    ));
                }
                if rec.prior != s.head {
                    s.mismatches.push(format!(
                        "line {line_no}: prior root {} is not the head {}",
                        rec.prior.0, s.head.0
                    ));
                }
                if recomputed != stated {
                    s.mismatches.push(format!(
                        "line {line_no}: body hashes to {}, the record states {}",
                        recomputed.0, stated.0
                    ));
                }
                if rec.tx_time < last_tx {
                    s.mismatches.push(format!(
                        "line {line_no}: transaction time {} is before the previous record's {last_tx}",
                        rec.tx_time
                    ));
                }
                last_tx = last_tx.max(rec.tx_time);
                if rec.valid_start >= rec.valid_end {
                    s.mismatches.push(format!(
                        "line {line_no}: valid time [{}, {}) is empty",
                        rec.valid_start, rec.valid_end
                    ));
                }
                if rec.cell.trim().is_empty() {
                    s.mismatches
                        .push(format!("line {line_no}: blank company cell"));
                }
                if rec.payload.kind != PAYLOAD_KIND {
                    s.mismatches.push(format!(
                        "line {line_no}: expected payload kind {PAYLOAD_KIND}"
                    ));
                }
                if rec.fence == 0 || rec.fence < last_fence {
                    s.mismatches.push(format!(
                        "line {line_no}: invalid writer fence {} after {last_fence}",
                        rec.fence
                    ));
                }
                last_fence = last_fence.max(rec.fence);
                for parent in &rec.parents {
                    if index.get(&parent.occurrence).map(&payload) != Some(parent.payload) {
                        s.mismatches.push(format!(
                            "line {line_no}: parent {parent} is not an earlier committed effect"
                        ));
                    }
                }
                match visit(&rec, stated) {
                    Ok(item) => {
                        if index.insert(rec.occurrence, item).is_some() {
                            s.mismatches.push(format!(
                                "line {line_no}: occurrence {} is committed twice",
                                rec.occurrence
                            ));
                        }
                    }
                    Err(e) => s.mismatches.push(format!("line {line_no}: {e}")),
                }
                s.head = stated;
            }
        }
        s.entries += 1;
        s.valid_len += n as u64;
    }
    Ok(s)
}

fn mismatch_refusal(path: &Path, mismatches: &[String]) -> LedgerError {
    let mut r = Refusal::new(
        RefCode::Ref531,
        format!(
            "the journal at {} does not verify: {} record(s) mismatch",
            path.display(),
            mismatches.len()
        ),
    );
    r.evidence = mismatches.iter().take(20).cloned().collect();
    LedgerError::Refused(r)
}

/// An existing ledger's journal, synced, with its length at the sync. Readers trust only that prefix, so none
/// reports a record that a crash could still take away (a writer may be between its append and its sync).
/// Creates nothing: a missing ledger is a usage error, never an empty one.
fn synced_prefix(ledger: &Path) -> Result<(PathBuf, u64), LedgerError> {
    let path = ledger.join(JOURNAL);
    let f = match File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(LedgerError::Usage(format!(
                "no ledger at {}: {JOURNAL} is missing",
                ledger.display()
            )));
        }
        Err(e) => return Err(io(path.display())(e)),
    };
    let len = f.metadata().map_err(io(path.display()))?.len();
    f.sync_all().map_err(io(path.display()))?;
    Ok((path, len))
}

/// Read every committed record (for small journals: tests, census populations, status).
pub fn records(ledger: &Path) -> Result<Vec<(CommitBody, StateRoot)>, LedgerError> {
    let (path, len) = synced_prefix(ledger)?;
    let mut out = Vec::new();
    let s = scan_prefix(&path, Some(len), |b, root| {
        out.push((b.clone(), root));
        Ok(())
    })?;
    if !s.mismatches.is_empty() {
        return Err(mismatch_refusal(&path, &s.mismatches));
    }
    Ok(out)
}

/// The determinism class a replay was checked at (ADR-LEDGER-03): the ledger is `Bitwise`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeterminismClass {
    Bitwise,
}

/// The result of replaying a journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    pub class: DeterminismClass,
    pub entries: u64,
    pub head: StateRoot,
    pub torn_tail_bytes: u64,
    /// Chain, sequence and identity failures (FWASTE-REF-531).
    pub mismatches: Vec<String>,
    /// Effect payloads checked, plus each distinct sample checked once.
    pub payloads_verified: u64,
    /// Payloads that read `Expired` under their retention authority (not a failure).
    pub payloads_expired: u64,
    /// Payloads that are missing or do not re-hash (FWASTE-REF-530).
    pub payload_failures: Vec<String>,
}

impl ReplayReport {
    /// Refuse unless every record re-derives its committed root and every unexpired payload re-hashes.
    pub fn check(&self) -> Result<(), Refusal> {
        if !self.mismatches.is_empty() {
            let mut r = Refusal::new(
                RefCode::Ref531,
                format!("replay at Bitwise: {} mismatch(es)", self.mismatches.len()),
            );
            r.evidence = self.mismatches.iter().take(20).cloned().collect();
            return Err(r);
        }
        if !self.payload_failures.is_empty() {
            let mut r = Refusal::new(
                RefCode::Ref530,
                format!(
                    "{} stored payload(s) fail to re-hash",
                    self.payload_failures.len()
                ),
            );
            r.evidence = self.payload_failures.iter().take(20).cloned().collect();
            return Err(r);
        }
        Ok(())
    }
}

/// Replay the journal: re-derive every root from the bytes, check sequence and occurrence uniqueness, and (with
/// `payloads`) re-hash every stored payload (INV-LEDGER-2). Read-only; a torn tail is reported, not repaired.
pub fn replay(ledger: &Path, payloads: bool) -> Result<ReplayReport, LedgerError> {
    replay_into(ledger, payloads, None)
}

/// Return the rows from the same scan that verified their payloads, including
/// any sample referenced by a forecast registration. The whole committed
/// chain must be sound. A payload first committed after the cut is outside
/// this replay, as is a torn tail. Recorded retention expirations still count
/// as expired rather than damaged objects.
pub fn replay_at(ledger: &Path, cut: TxTime) -> Result<KnownAt, LedgerError> {
    let mut prefix = KnownAt {
        cut,
        records: Vec::new(),
        head: StateRoot::genesis(),
    };
    replay_into(ledger, true, Some(&mut prefix))?
        .check()
        .map_err(LedgerError::Refused)?;
    Ok(prefix)
}

// The report counts the entire chain. When collecting a prefix only its
// rows contribute payload checks. Never return the later head to that reader.
fn replay_into(
    ledger: &Path,
    payloads: bool,
    mut prefix: Option<&mut KnownAt>,
) -> Result<ReplayReport, LedgerError> {
    let (path, len) = synced_prefix(ledger)?;
    let cas = Cas::at(ledger);
    let retention = Retention::load(ledger).map_err(LedgerError::Io)?;
    let mut samples = HashMap::new();
    let mut verified = 0;
    let mut expired = 0;
    let mut failures = Vec::new();
    let s = scan_prefix(&path, Some(len), |b, root| {
        if let Some(view) = prefix.as_deref_mut() {
            if b.tx_time > view.cut.unix_seconds() {
                return Ok(());
            }
            view.records.push((b.clone(), root));
            view.head = root;
        }
        if payloads {
            match cas.get(&b.payload, &retention) {
                Ok(bytes) => {
                    verified += 1;
                    if b.kind != EffectKind::ForecastRegistration {
                        return Ok(());
                    }
                    match registration_sample(&bytes) {
                        Err(e) => failures.push(format!("seq {}: {e}", b.seq)),
                        Ok(None) => {}
                        Ok(Some((digest, n))) => {
                            if let Some(prior) = samples.insert(digest, n) {
                                if prior != n {
                                    failures.push(format!(
                                        "seq {}: sample {digest} registered with both {prior} and {n} draws", b.seq
                                    ));
                                }
                                return Ok(());
                            }
                            match read_draws(&cas, &retention, digest, n) {
                                Ok(_) => verified += 1,
                                Err(e) if e.code() == Some(RefCode::Ref511) => expired += 1,
                                Err(e) => {
                                    failures.push(format!("seq {} sample {digest}: {e}", b.seq))
                                }
                            }
                        }
                    }
                }
                Err(e) if e.code() == Some(RefCode::Ref511) => expired += 1,
                Err(e) => failures.push(format!("seq {}: {e}", b.seq)),
            }
        }
        Ok(())
    })?;
    Ok(ReplayReport {
        class: DeterminismClass::Bitwise,
        entries: s.entries,
        head: s.head,
        torn_tail_bytes: s.torn_bytes,
        mismatches: s.mismatches,
        payloads_verified: verified,
        payloads_expired: expired,
        payload_failures: failures,
    })
}

/// Who is asking for an effect's status, and until when their mandate runs.
#[derive(Debug, Clone, Copy)]
pub struct Requester<'a> {
    pub principal: &'a str,
    /// Exclusive expiry, as for a Charter mandate.
    pub authorized_until: TxTime,
}

/// The status of an effect (the next action of FWASTE-REF-533). Answered only to a requester whose mandate is
/// current; an expired one gets FWASTE-REF-301 and learns nothing about the effect. Read-only: it reads the
/// committed prefix, so it can run while a writer recovers, and ignores a torn tail.
pub fn status(
    ledger: &Path,
    key: &EffectKey,
    who: &Requester,
    now: TxTime,
) -> Result<Option<Receipt>, LedgerError> {
    Ok(status_with_record(ledger, key, who, now)?.map(|(receipt, _)| receipt))
}

/// Return the receipt and the row that established it in a single scan of
/// the committed prefix. Keep checking the chain after finding the row.
/// Apply the same authorization and intent checks as [`status`] before
/// disclosing either the receipt or any metadata.
pub fn status_with_record(
    ledger: &Path,
    key: &EffectKey,
    who: &Requester,
    now: TxTime,
) -> Result<Option<(Receipt, CommitBody)>, LedgerError> {
    if who.authorized_until <= now {
        return Err(LedgerError::refused(
            RefCode::Ref301,
            format!(
                "{}'s mandate ended at {}s; effect status is answered to a currently authorized principal only",
                who.principal,
                who.authorized_until.unix_seconds()
            ),
        ));
    }
    let Some((body, root)) = committed_record(ledger, key.occurrence)? else {
        return Ok(None);
    };
    if body.key() != *key {
        return Err(occurrence_conflict());
    }
    let receipt = Receipt {
        key: *key,
        seq: body.seq,
        root,
    };
    Ok(Some((receipt, body)))
}

// A caller already knows the occurrence. Returning the stored payload digest
// on a conflict would disclose the complete original effect key.
fn occurrence_conflict() -> LedgerError {
    LedgerError::refused(
        RefCode::Ref532,
        "This occurrence was committed with a different payload or intent.",
    )
}

/// Keep only the matching row, but verify the entire synced prefix before
/// answering. A torn suffix cannot acknowledge a new effect.
fn committed_record(
    ledger: &Path,
    occurrence: OccurrenceId,
) -> Result<Option<(CommitBody, StateRoot)>, LedgerError> {
    let (path, len) = synced_prefix(ledger)?;
    let mut found = None;
    let s = scan_prefix(&path, Some(len), |b, root| {
        if b.occurrence == occurrence {
            found = Some((b.clone(), root));
        }
        Ok(())
    })?;
    if !s.mismatches.is_empty() {
        return Err(mismatch_refusal(&path, &s.mismatches));
    }
    Ok(found)
}

/// A restarted consumer can recover an already admitted intent without
/// fencing the live writer. A miss is never permission to write. The writer
/// must still check the occurrence under its own lease.
pub(crate) fn committed_retry(
    ledger: &Path,
    it: &Intent<'_>,
) -> Result<Option<(Receipt, i64)>, LedgerError> {
    if !ledger
        .join(JOURNAL)
        .try_exists()
        .map_err(io(ledger.display()))?
    {
        return Ok(None);
    }
    qualify_filesystem(ledger)?;
    let Some((b, root)) = committed_record(ledger, it.occurrence)? else {
        return Ok(None);
    };
    let key = b.key();
    if key.payload != PayloadDigest::of(it.payload)
        || b.kind != it.kind
        || b.world != it.world
        || b.cell != it.cell
        || b.parents != it.parents
        || b.valid_start != it.valid.start()
        || b.valid_end != it.valid.end()
    {
        return Err(occurrence_conflict());
    }
    // Do not silently replace a damaged object with the caller's copy.
    // Authorized expiry preserves the historical acknowledgement even if
    // the object itself has since been collected.
    let retention = Retention::load(ledger).map_err(LedgerError::Io)?;
    if retention.expired(&b.payload.digest).is_none() {
        let cas = Cas::at(ledger);
        let stored = cas.get(&b.payload, &retention)?;
        if b.kind == EffectKind::ForecastRegistration
            && let Some((digest, n)) = registration_sample(&stored)?
            && retention.expired(&digest).is_none()
        {
            read_draws(&cas, &retention, digest, n)?;
        }
    }
    Ok(Some((
        Receipt {
            key,
            seq: b.seq,
            root,
        },
        b.tx_time,
    )))
}

/// Check a receipt against the ledger: the record at the receipt's sequence number must hold its key and root. An
/// acknowledged effect missing from the journal (INV-LEDGER-1), or one the journal contradicts, is FWASTE-REF-531.
pub fn verify_receipt(ledger: &Path, receipt: &Receipt) -> Result<(), LedgerError> {
    let (path, len) = synced_prefix(ledger)?;
    let mut at: Option<(EffectKey, StateRoot)> = None;
    let s = scan_prefix(&path, Some(len), |b, root| {
        if b.seq == receipt.seq {
            at = Some((b.key(), root));
        }
        Ok(())
    })?;
    if !s.mismatches.is_empty() {
        return Err(mismatch_refusal(&path, &s.mismatches));
    }
    let why = match at {
        None => format!(
            "the journal holds {} record(s); the receipt is for seq {}",
            s.entries, receipt.seq
        ),
        Some((k, _)) if k != receipt.key => format!("seq {} holds {k}", receipt.seq),
        Some((_, root)) if root != receipt.root => format!(
            "seq {} has root {}, the receipt {}",
            receipt.seq, root.0, receipt.root.0
        ),
        Some(_) => return Ok(()),
    };
    Err(LedgerError::refused(
        RefCode::Ref531,
        format!("the receipt for {} does not verify: {why}", receipt.key),
    ))
}

/// INV-LEDGER-1 for airspace (INV-P11; FWASTE-REF-111): every airspace consumption the disposal layer observed in
/// `cell`, named by the key of the placement that debits it, must be a committed `AirspaceDebit` of that cell.
/// Consumption with no such entry is refused, every missing key listed as evidence. One debit covers one
/// consumption, so a key listed twice is refused the second time. The ledger does not read payloads: netting a debit
/// against a later effect that reverses it is the airspace layer's job, not this check's.
pub fn check_airspace_debits(
    ledger: &Path,
    cell: &str,
    consumed: &[EffectKey],
) -> Result<(), LedgerError> {
    let debits: HashSet<EffectKey> = records(ledger)?
        .into_iter()
        .filter(|(b, _)| b.kind == EffectKind::AirspaceDebit && b.cell == cell)
        .map(|(b, _)| b.key())
        .collect();
    let mut covered: HashSet<EffectKey> = HashSet::new();
    let missing: Vec<String> = consumed
        .iter()
        .filter_map(|k| {
            if !debits.contains(k) {
                Some(k.to_string())
            } else if !covered.insert(*k) {
                Some(format!(
                    "{k} (listed again; one debit covers one consumption)"
                ))
            } else {
                None
            }
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut r = Refusal::new(
        RefCode::Ref111,
        format!(
            "{} airspace consumption(s) in cell {cell} have no airspace debit in the ledger",
            missing.len()
        ),
    );
    r.evidence = missing;
    Err(LedgerError::Refused(r))
}

/// What the ledger knew at a cut (ADR-LEDGER-05; INV-P13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownAt {
    pub cut: TxTime,
    /// The committed records whose transaction time is at or before the cut: a prefix of the journal, because
    /// transaction time never decreases along it.
    pub records: Vec<(CommitBody, StateRoot)>,
    /// The head after those records (the evidence cut a census or a replay names).
    pub head: StateRoot,
}

impl KnownAt {
    /// The effects whose valid time contains `day`, as known at the cut.
    pub fn valid_on(&self, day: Date) -> impl Iterator<Item = &CommitBody> {
        self.records
            .iter()
            .map(|(b, _)| b)
            .filter(move |b| b.valid_start <= day && day < b.valid_end)
    }
}

/// The as-known-at read (`--as-known-at`; INV-P13): what the ledger held at `cut`. Knowledge recorded after the
/// cut never appears, however it is queried.
pub fn as_known_at(ledger: &Path, cut: TxTime) -> Result<KnownAt, LedgerError> {
    let (path, len) = synced_prefix(ledger)?;
    let mut records = Vec::new();
    let mut head = StateRoot::genesis();
    let s = scan_prefix(&path, Some(len), |b, root| {
        if b.tx_time <= cut.unix_seconds() {
            records.push((b.clone(), root));
            head = root;
        }
        Ok(())
    })?;
    if !s.mismatches.is_empty() {
        return Err(mismatch_refusal(&path, &s.mismatches));
    }
    Ok(KnownAt { cut, records, head })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lease {
    holder: String,
    token: u64,
    expires: i64,
}

fn read_lease(ledger: &Path) -> Result<Option<Lease>, LedgerError> {
    let path = ledger.join(LEASE);
    match fs::read(&path) {
        Ok(b) => from_canonical_json(&b)
            .map(Some)
            .map_err(|e| LedgerError::Io(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(path.display())(e)),
    }
}

fn write_lease(ledger: &Path, lease: &Lease) -> Result<(), LedgerError> {
    let tmp = ledger.join("lease.json.tmp");
    let bytes = to_canonical_bytes(lease).expect("a lease has a canonical form");
    let mut f = File::create(&tmp).map_err(io(tmp.display()))?;
    f.write_all(&bytes).map_err(io(tmp.display()))?;
    f.sync_all().map_err(io(tmp.display()))?;
    fs::rename(&tmp, ledger.join(LEASE)).map_err(io(ledger.display()))?;
    sync_dir(ledger).map_err(io(ledger.display()))
}

/// Network and remote filesystems the ledger refuses (ADR-LEDGER-06: single-host local filesystems only, until
/// qualified).
pub const REMOTE_FILESYSTEMS: &[&str] = &[
    "nfs",
    "nfs4",
    "cifs",
    "smb3",
    "smbfs",
    "9p",
    "afs",
    "ceph",
    "glusterfs",
    "lustre",
    "davfs",
    "fuse.sshfs",
    "fuse.rclone",
    "fuse.s3fs",
    "fuse.gcsfuse",
];

fn unescape_mount(s: &str) -> String {
    s.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

/// The filesystem type of the mount holding `path`, from `/proc/self/mountinfo` text (the longest matching mount
/// point wins).
pub fn mount_fstype(path: &Path, mountinfo: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for l in mountinfo.lines() {
        let Some((pre, post)) = l.split_once(" - ") else {
            continue;
        };
        let (Some(mp), Some(fstype)) = (pre.split(' ').nth(4), post.split(' ').next()) else {
            continue;
        };
        let mp = unescape_mount(mp);
        if path.starts_with(Path::new(&mp)) && best.as_ref().is_none_or(|(n, _)| mp.len() >= *n) {
            best = Some((mp.len(), fstype.to_string()));
        }
    }
    best.map(|(_, t)| t)
}

/// Refuse `path` if `mountinfo` puts it on a network filesystem (FWASTE-REF-510).
pub fn qualify_mounts(path: &Path, mountinfo: &str) -> Result<(), LedgerError> {
    match mount_fstype(path, mountinfo) {
        Some(t) if REMOTE_FILESYSTEMS.contains(&t.as_str()) => Err(LedgerError::refused(
            RefCode::Ref510,
            format!(
                "{} is on a {t} filesystem; the ledger runs on a local qualified volume",
                path.display()
            ),
        )),
        _ => Ok(()),
    }
}

/// Refuse a ledger directory on a network filesystem (FWASTE-REF-510). Checked on Linux, from
/// `/proc/self/mountinfo`; elsewhere the filesystem type is not read.
pub fn qualify_filesystem(ledger: &Path) -> Result<(), LedgerError> {
    if cfg!(target_os = "linux") {
        let canon = fs::canonicalize(ledger).map_err(io(ledger.display()))?;
        if let Ok(mi) = fs::read_to_string("/proc/self/mountinfo") {
            return qualify_mounts(&canon, &mi);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct Indexed {
    payload: PayloadDigest,
    /// What a retry must repeat besides the payload: kind, world, cell and parents.
    intent: Digest,
    len: u64,
    seq: u64,
    root: StateRoot,
}

fn intent_digest(
    kind: EffectKind,
    world: World,
    cell: &str,
    parents: &[EffectKey],
    valid: (Date, Date),
) -> Digest {
    #[derive(Serialize)]
    struct Shape<'a> {
        kind: EffectKind,
        world: World,
        cell: &'a str,
        parents: &'a [EffectKey],
        valid: (Date, Date),
    }
    let shape = Shape {
        kind,
        world,
        cell,
        parents,
        valid,
    };
    Digest::of(
        "effect-intent",
        1,
        &to_canonical_bytes(&shape).expect("an intent has a canonical form"),
    )
}

/// What the journal held when a writer opened it, read under the commit lock.
struct Opened {
    token: u64,
    last_tx: i64,
    scan: Scan,
    index: HashMap<OccurrenceId, Indexed>,
    journal: File,
}

/// The single writer of one ledger directory: it holds the lease and is the only process that appends.
#[derive(Debug)]
pub struct Writer {
    root: PathBuf,
    cas: Cas,
    retention: Retention,
    holder: String,
    token: u64,
    ttl: i64,
    lock: File,
    journal: File,
    /// Bytes of the journal this writer has committed (the length check against other appenders).
    journal_bytes: u64,
    /// The latest transaction time committed; the next commit's is never earlier.
    last_tx: i64,
    head: StateRoot,
    next_seq: u64,
    index: HashMap<OccurrenceId, Indexed>,
    faults: Faults,
    poisoned: bool,
    durable: bool,
    store_payloads: bool,
}

/// What opening a writer recovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    pub entries: u64,
    /// Bytes of a torn tail truncated.
    pub truncated_bytes: u64,
    /// Bytes of torn last lines cut from the retention and hold logs.
    pub truncated_log_bytes: u64,
    /// The syncs recovery performed before acknowledging anything (the journal, so a record a crashed writer
    /// wrote but never synced is durable before any retry is told it is committed).
    pub synced: Vec<SyncEvent>,
    pub gc: GcReport,
}

impl Writer {
    /// Take the lease on `ledger` for `holder` and recover. A lease held by another holder until after `now` is
    /// FWASTE-REF-510 (one writer at a time). Under the commit lock, recovery verifies the committed prefix (a
    /// mismatch is FWASTE-REF-531), rebuilds the index, truncates a torn tail, syncs the journal before anything in
    /// it is acknowledged, cuts torn lines off the retention and hold logs, and takes a fencing token above every
    /// token the journal records and the lease carries. It then reclaims unreferenced payloads.
    pub fn open(
        ledger: &Path,
        holder: &str,
        now: TxTime,
        lease_secs: i64,
    ) -> Result<(Writer, Recovery), LedgerError> {
        if holder.trim().is_empty() || lease_secs <= 0 {
            return Err(LedgerError::Usage(
                "a writer needs a holder name and a positive lease".into(),
            ));
        }
        fs::create_dir_all(ledger).map_err(io(ledger.display()))?;
        let parent = ledger
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        sync_dir(parent).map_err(io(parent.display()))?;
        qualify_filesystem(ledger)?;
        let cas = Cas::open(ledger)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(ledger.join(LOCK))
            .map_err(io(ledger.join(LOCK).display()))?;
        let mut faults = Faults::default();
        faults.record(true);
        lock.lock().map_err(io("commit lock"))?;
        let opened = Writer::recover_locked(ledger, holder, now, lease_secs, &mut faults);
        let unlocked = lock.unlock();
        let (opened, truncated_log_bytes) = opened?;
        unlocked.map_err(io("commit lock"))?;
        let synced = faults.take_trace();
        faults.record(false);
        let s = opened.scan;
        let mut w = Writer {
            root: ledger.to_path_buf(),
            cas,
            retention: Retention::load(ledger).map_err(LedgerError::Io)?,
            holder: holder.to_string(),
            token: opened.token,
            ttl: lease_secs,
            lock,
            journal: opened.journal,
            journal_bytes: s.valid_len,
            last_tx: opened.last_tx,
            head: s.head,
            next_seq: s.entries,
            index: opened.index,
            faults,
            poisoned: false,
            durable: true,
            store_payloads: true,
        };
        let gc = w.gc()?;
        Ok((
            w,
            Recovery {
                entries: s.entries,
                truncated_bytes: s.torn_bytes,
                truncated_log_bytes,
                synced,
                gc,
            },
        ))
    }

    fn recover_locked(
        ledger: &Path,
        holder: &str,
        now: TxTime,
        lease_secs: i64,
        faults: &mut Faults,
    ) -> Result<(Opened, u64), LedgerError> {
        let lease = read_lease(ledger)?;
        if let Some(l) = &lease
            && l.holder != holder
            && l.expires > now.unix_seconds()
        {
            return Err(LedgerError::refused(
                RefCode::Ref510,
                format!(
                    "the lease is held by {:?} (token {}) until {}s; one writer at a time",
                    l.holder, l.token, l.expires
                ),
            ));
        }
        let path = ledger.join(JOURNAL);
        let mut index = HashMap::new();
        let mut max_fence = 0;
        let mut last_tx = i64::MIN;
        let s = scan_indexed(
            &path,
            None,
            &mut index,
            |entry: &Indexed| entry.payload,
            |b, root| {
                max_fence = max_fence.max(b.fence);
                last_tx = last_tx.max(b.tx_time);
                Ok(Indexed {
                    payload: PayloadDigest(b.payload.digest),
                    intent: intent_digest(
                        b.kind,
                        b.world,
                        &b.cell,
                        &b.parents,
                        (b.valid_start, b.valid_end),
                    ),
                    len: b.payload.len,
                    seq: b.seq,
                    root,
                })
            },
        )?;
        if !s.mismatches.is_empty() {
            return Err(mismatch_refusal(&path, &s.mismatches));
        }
        let journal = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(io(path.display()))?;
        if s.torn_bytes > 0 {
            journal.set_len(s.valid_len).map_err(io(path.display()))?;
        }
        // A crashed writer may have written records it never synced; they are acknowledged from now on.
        faults
            .synced(SyncEvent::Recovery, || journal.sync_all())
            .map_err(io(path.display()))?;
        sync_dir(ledger).map_err(io(ledger.display()))?;
        let mut cut = 0;
        for log in [RETENTION_LOG, HOLD_LOG] {
            cut += truncate_torn(&ledger.join(log))?;
        }
        // Above every token in the journal as well as the lease: a lost or deleted lease file never reissues one.
        let token = lease.map_or(0, |l| l.token).max(max_fence) + 1;
        write_lease(
            ledger,
            &Lease {
                holder: holder.to_string(),
                token,
                expires: now.unix_seconds() + lease_secs,
            },
        )?;
        Ok((
            Opened {
                token,
                last_tx,
                scan: s,
                index,
                journal,
            },
            cut,
        ))
    }

    /// The transaction time a commit made at `now` carries: `now`, or the latest committed time if the clock is
    /// behind it (a commit's time never steps back).
    pub fn commit_time(&self, now: TxTime) -> i64 {
        now.unix_seconds().max(self.last_tx)
    }

    pub fn head(&self) -> StateRoot {
        self.head
    }

    /// The number of committed records.
    pub fn len(&self) -> u64 {
        self.next_seq
    }

    pub fn is_empty(&self) -> bool {
        self.next_seq == 0
    }

    pub fn token(&self) -> u64 {
        self.token
    }

    pub fn holder(&self) -> &str {
        &self.holder
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn cas(&self) -> &Cas {
        &self.cas
    }

    pub fn retention(&self) -> &Retention {
        &self.retention
    }

    /// Arm a one-shot fault at a crash-protocol boundary (the crash tests' failpoint).
    pub fn arm_fault(&mut self, f: Fault) {
        self.faults.arm(f);
    }

    /// Bulk writing for the seeded Analog journal: no sync per commit. Never for effects that must survive a crash.
    #[cfg(feature = "lab")]
    pub fn set_durable(&mut self, durable: bool) {
        self.durable = durable;
    }

    /// Bulk writing: commit records name their payloads' addresses without storing the bytes.
    #[cfg(feature = "lab")]
    pub fn set_store_payloads(&mut self, store: bool) {
        self.store_payloads = store;
    }

    /// Record the syncs the protocol performs from now on (the durability-order tests); `false` stops and clears.
    pub fn record_syncs(&mut self, on: bool) {
        self.faults.record(on);
    }

    /// The syncs recorded since the last call.
    pub fn take_syncs(&mut self) -> Vec<SyncEvent> {
        self.faults.take_trace()
    }

    /// Sync the journal (after bulk writing; a durable writer syncs every commit).
    pub fn sync(&mut self) -> Result<(), LedgerError> {
        self.journal.sync_data().map_err(io(JOURNAL))
    }

    fn receipt(&self, occurrence: OccurrenceId, payload: PayloadDigest) -> Option<Receipt> {
        let i = self.index.get(&occurrence)?;
        (i.payload == payload).then_some(Receipt {
            key: EffectKey {
                occurrence,
                payload,
            },
            seq: i.seq,
            root: i.root,
        })
    }

    /// The committed receipt for `key`, if any.
    pub fn committed(&self, key: &EffectKey) -> Option<Receipt> {
        self.receipt(key.occurrence, key.payload)
    }

    pub(crate) fn has_occurrence(&self, occurrence: OccurrenceId) -> bool {
        self.index.contains_key(&occurrence)
    }

    fn crashed(&mut self, e: LedgerError) -> LedgerError {
        if matches!(e, LedgerError::Crashed(_)) {
            self.poisoned = true;
        }
        e
    }

    /// Admit one effect (ADR-LEDGER-06). Returns the receipt once the commit record is durable. A retry with the
    /// same occurrence id and payload returns the committed receipt and adds nothing.
    pub fn admit(&mut self, it: &Intent, now: TxTime) -> Result<Receipt, LedgerError> {
        if self.poisoned {
            return Err(LedgerError::Poisoned);
        }
        if it.cell.trim().is_empty() {
            return Err(LedgerError::Usage("an effect names its cell".into()));
        }
        if let Err(e) = from_canonical_json::<serde_json::Value>(it.payload) {
            return Err(LedgerError::Usage(format!(
                "a payload is canonical JSON: {e}"
            )));
        }
        let payload = PayloadDigest::of(it.payload);
        let key = EffectKey {
            occurrence: it.occurrence,
            payload,
        };
        if let Some(i) = self.index.get(&it.occurrence) {
            return if i.payload != payload
                || i.intent
                    != intent_digest(
                        it.kind,
                        it.world,
                        it.cell,
                        it.parents,
                        (it.valid.start(), it.valid.end()),
                    )
            {
                Err(occurrence_conflict())
            } else {
                Ok(self.receipt(it.occurrence, payload).expect("indexed"))
            };
        }
        if let Some(e) = self.retention.expired(&payload.0) {
            return Err(LedgerError::refused(
                RefCode::Ref511,
                format!(
                    "payload {} was expired under retention authority {:?} ({}); a new effect cannot name it",
                    payload.0, e.authority, e.reason
                ),
            ));
        }
        for p in it.parents {
            if self.committed(p).is_none() {
                return Err(LedgerError::Usage(format!(
                    "parent {p} is not a committed effect"
                )));
            }
        }

        // 1. Persist the payload, with its directory entry.
        let cas_ref = if self.store_payloads {
            let r = self
                .cas
                .put_with(PAYLOAD_KIND, it.payload, &mut self.faults, self.durable);
            r.map_err(|e| self.crashed(e))?
        } else {
            Cas::address(PAYLOAD_KIND, it.payload)
        };

        // 2–5 under the commit lock.
        self.lock.lock().map_err(io("commit lock"))?;
        let out = self.commit_locked(it, key, cas_ref, now);
        let out = out.map_err(|e| self.crashed(e));
        if self.lock.unlock().is_err() {
            // The commit's outcome stands as reported; with the lock in an unknown state, nothing more is admitted.
            self.poisoned = true;
        }
        out
    }

    /// The journal must be exactly as long as this writer left it: anything else means another writer appended.
    fn check_len(&self) -> Result<(), LedgerError> {
        let on_disk = fs::metadata(self.root.join(JOURNAL))
            .map_err(io(JOURNAL))?
            .len();
        if on_disk != self.journal_bytes {
            return Err(LedgerError::refused(
                RefCode::Ref510,
                format!(
                    "the journal is {on_disk} bytes, not the {} this lease holder wrote: another writer appended",
                    self.journal_bytes
                ),
            ));
        }
        Ok(())
    }

    fn commit_locked(
        &mut self,
        it: &Intent,
        key: EffectKey,
        payload: CasRef,
        now: TxTime,
    ) -> Result<Receipt, LedgerError> {
        // 2. Fence: the lease must still carry this writer's token.
        match read_lease(&self.root)? {
            Some(l) if l.token == self.token => {
                if l.expires - now.unix_seconds() < self.ttl / 2 {
                    write_lease(
                        &self.root,
                        &Lease {
                            expires: now.unix_seconds() + self.ttl,
                            ..l
                        },
                    )?;
                }
            }
            other => {
                return Err(LedgerError::refused(
                    RefCode::Ref510,
                    format!(
                        "stale fenced writer: {:?} holds token {}, the lease now carries {}",
                        self.holder,
                        self.token,
                        other.map_or("no lease".to_string(), |l| format!(
                            "token {} for {:?}",
                            l.token, l.holder
                        ))
                    ),
                ));
            }
        }
        self.faults.crash_at(Stage::LeaseChecked)?;

        // 3. Validate against the committed prefix.
        self.check_len()?;
        if let Some(ExpectedState(expected)) = it.expected
            && expected != self.head
        {
            return Err(LedgerError::refused(
                RefCode::Ref539,
                format!(
                    "planned against {}, but the head is now {}",
                    expected.0, self.head.0
                ),
            ));
        }
        // A caller using the generic intent API must meet the same custody rule as register().
        // Check under the fence, after retries have returned their existing receipt.
        if it.kind == EffectKind::ForecastRegistration {
            stored_for_registration(self, it.payload)?;
        }
        self.faults.crash_at(Stage::Validated)?;

        // 4. Exactly one commit record.
        let body = CommitBody {
            seq: self.next_seq,
            occurrence: it.occurrence,
            payload,
            kind: it.kind,
            world: it.world,
            cell: it.cell.to_string(),
            parents: it.parents.to_vec(),
            valid_start: it.valid.start(),
            valid_end: it.valid.end(),
            // A clock that steps back never reorders knowledge: transaction time is monotonic along the journal.
            // The cost: one forward clock jump is carried into every later record until the clock catches up, so a
            // read as known at the true time omits them. Refusing a large step instead is an open owner decision.
            tx_time: self.commit_time(now),
            fence: self.token,
            prior: self.head,
        };
        let (line, root) = encode_line(&body);
        if self.faults.fires(Fault::Crash(Stage::CommitPartial)) {
            let _ = self.journal.write_all(&line[..line.len() / 2]);
            return Err(LedgerError::Crashed(Stage::CommitPartial));
        }
        let unknown = |why: String| {
            LedgerError::Refused(
                Refusal::new(
                    RefCode::Ref533,
                    format!("the commit of {key} may or may not be durable: {why}"),
                )
                .with_arg("<key>", key.to_string()),
            )
        };
        if let Err(e) = self.journal.write_all(&line) {
            self.poisoned = true;
            return Err(unknown(format!("write failed: {e}")));
        }
        self.faults.crash_at(Stage::CommitWritten)?;

        // 5. Acknowledge only once the record is durable.
        if self.durable {
            let synced = if self.faults.fires(Fault::CommitSyncFails) {
                Err(std::io::Error::other("fsync failed (injected)"))
            } else {
                let journal = &self.journal;
                self.faults
                    .synced(SyncEvent::CommitRecord, || journal.sync_data())
            };
            if let Err(e) = synced {
                self.poisoned = true;
                return Err(unknown(format!("sync failed: {e}")));
            }
        }
        self.faults.crash_at(Stage::CommitDurable)?;

        self.journal_bytes += line.len() as u64;
        self.last_tx = body.tx_time;
        self.next_seq += 1;
        self.head = root;
        self.index.insert(
            it.occurrence,
            Indexed {
                payload: key.payload,
                intent: intent_digest(
                    body.kind,
                    body.world,
                    &body.cell,
                    &body.parents,
                    (body.valid_start, body.valid_end),
                ),
                len: body.payload.len,
                seq: body.seq,
                root,
            },
        );
        Ok(Receipt {
            key,
            seq: body.seq,
            root,
        })
    }

    fn check_fence(&self) -> Result<(), LedgerError> {
        match read_lease(&self.root)? {
            Some(l) if l.token == self.token => self.check_len(),
            _ => Err(LedgerError::refused(
                RefCode::Ref510,
                format!(
                    "stale fenced writer: token {} no longer holds the lease",
                    self.token
                ),
            )),
        }
    }

    /// Store the draws under the same fence as expiry and collection. An independent file
    /// handle releases the lock on drop, including when validation or the write fails.
    pub(crate) fn put_sample(&self, bytes: &[u8]) -> Result<CasRef, LedgerError> {
        if self.poisoned {
            return Err(LedgerError::Poisoned);
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(self.root.join(LOCK))
            .map_err(io(LOCK))?;
        lock.lock().map_err(io("commit lock"))?;
        self.check_fence()?;
        let r = Cas::address(SAMPLE_KIND, bytes);
        if self.retention.expired(&r.digest).is_some() {
            return Err(LedgerError::refused(
                RefCode::Ref511,
                format!("sample {} has expired and cannot be stored again", r.digest),
            ));
        }
        // A fresh registration must not hide damage to an existing forecast.
        if self.cas.contains(&r.digest) {
            self.cas.get(&r, &self.retention)?;
        }
        self.cas.put(SAMPLE_KIND, bytes)
    }

    /// Check, under the commit lock, that this writer still holds the lease; then run `f`.
    fn fenced<T>(
        &mut self,
        f: impl FnOnce(&mut Writer) -> Result<T, LedgerError>,
    ) -> Result<T, LedgerError> {
        if self.poisoned {
            return Err(LedgerError::Poisoned);
        }
        self.lock.lock().map_err(io("commit lock"))?;
        let out = self.check_fence().and_then(|()| f(self));
        if self.lock.unlock().is_err() {
            self.poisoned = true;
        }
        out
    }

    /// Reclaim CAS objects no commit references (ADR-LEDGER-08 reachability), except those under a legal hold;
    /// remove expired objects a crash left behind, and interrupted writes.
    pub fn gc(&mut self) -> Result<GcReport, LedgerError> {
        self.fenced(|w| {
            let (scan, referenced) =
                reachable(&w.root.join(JOURNAL), w.journal_bytes, &w.cas, &w.retention)?;
            if scan.valid_len != w.journal_bytes || scan.head != w.head {
                return Err(LedgerError::refused(
                    RefCode::Ref531,
                    "the journal changed under the writer, so reachability is unknown",
                ));
            }
            let mut rep = GcReport::default();
            for d in w.cas.list()? {
                if w.retention.expired(&d).is_some() {
                    if w.cas.remove(&d)? {
                        rep.removed_expired += 1;
                    }
                } else if referenced.contains(&d) {
                    continue;
                } else if w.retention.is_held(&d) {
                    rep.kept_held += 1;
                } else if w.cas.remove(&d)? {
                    rep.removed += 1;
                }
            }
            rep.removed_tmp = w.cas.clear_tmp()?;
            Ok(rep)
        })
    }

    /// Expire a payload under `authority` (ADR-LEDGER-08): the expiry is recorded, then the bytes are removed. The
    /// journal is untouched (INV-LEDGER-3); the reference then reads `Expired` (FWASTE-REF-511). A legal hold blocks
    /// it.
    pub fn expire(
        &mut self,
        digest: &Digest,
        authority: &str,
        reason: &str,
        now: TxTime,
    ) -> Result<(), LedgerError> {
        if authority.trim().is_empty() || reason.trim().is_empty() {
            return Err(LedgerError::Usage(
                "an expiry names its authority and reason".into(),
            ));
        }
        self.fenced(|w| {
            let holds = w.retention.holds(digest);
            if !holds.is_empty() {
                return Err(LedgerError::Held {
                    digest: *digest,
                    holds,
                });
            }
            let e = Expiry {
                digest: *digest,
                authority: authority.to_string(),
                reason: reason.to_string(),
                at: now.unix_seconds(),
            };
            Cas::append_synced(&w.root.join(RETENTION_LOG), &line(&e))?;
            w.retention.apply_expiry(e);
            w.cas.remove(digest)?;
            Ok(())
        })
    }

    /// Place (`placed`) or release a legal hold on a payload.
    pub fn hold(
        &mut self,
        digest: &Digest,
        hold: &str,
        placed: bool,
        now: TxTime,
    ) -> Result<(), LedgerError> {
        if hold.trim().is_empty() {
            return Err(LedgerError::Usage("a hold has a name".into()));
        }
        self.fenced(|w| {
            let h = HoldEvent {
                digest: *digest,
                hold: hold.to_string(),
                placed,
                at: now.unix_seconds(),
            };
            Cas::append_synced(&w.root.join(HOLD_LOG), &line(&h))?;
            w.retention.apply_hold(h);
            Ok(())
        })
    }

    /// The payload of a committed effect, re-hashed.
    pub fn payload(&self, key: &EffectKey) -> Result<Vec<u8>, LedgerError> {
        let i = self
            .index
            .get(&key.occurrence)
            .filter(|i| i.payload == key.payload)
            .ok_or_else(|| LedgerError::Usage(format!("{key} is not committed")))?;
        let r = CasRef {
            digest: i.payload.0,
            kind: PAYLOAD_KIND.to_string(),
            len: i.len,
        };
        self.cas.get(&r, &self.retention)
    }
}

/// Read a stored payload by its reference, honouring retention (a free-standing reader; no lease needed).
pub fn load_payload(ledger: &Path, r: &CasRef) -> Result<Vec<u8>, LedgerError> {
    synced_prefix(ledger)?;
    let retention = Retention::load(ledger).map_err(LedgerError::Io)?;
    Cas::at(ledger).get(r, &retention)
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), LedgerError> {
    // The backup's empty-directory check cannot reserve its filenames. A file
    // that arrived during the copy belongs to someone else, even if it is a link.
    let mut f = File::create_new(path).map_err(io(path.display()))?;
    f.write_all(bytes).map_err(io(path.display()))?;
    f.sync_all().map_err(io(path.display()))
}

/// Walk only committed references. Finish the mark pass *before* touching any objects: if a live
/// registration cannot be read, its draws could be anywhere in the CAS.
fn reachable(
    path: &Path,
    len: u64,
    cas: &Cas,
    retention: &Retention,
) -> Result<(Scan, HashSet<Digest>), LedgerError> {
    let mut referenced = HashSet::new();
    let mut forecasts = HashSet::new();
    let scan = scan_prefix(path, Some(len), |b, _| {
        if retention.expired(&b.payload.digest).is_none() {
            referenced.insert(b.payload.digest);
            if b.kind == EffectKind::ForecastRegistration {
                forecasts.insert(b.payload.clone());
            }
        }
        Ok(())
    })?;
    if !scan.mismatches.is_empty() {
        return Err(mismatch_refusal(path, &scan.mismatches));
    }
    for payload in forecasts {
        let bytes = cas.get(&payload, retention)?;
        let sample = registration_sample(&bytes).map_err(|e| {
            LedgerError::refused(RefCode::Ref530, format!("forecast {}: {e}", payload.digest))
        })?;
        if let Some((digest, _)) = sample
            && retention.expired(&digest).is_none()
        {
            referenced.insert(digest);
        }
    }
    Ok((scan, referenced))
}

/// Copy a ledger's committed journal, retention and hold logs and live or held CAS objects into `dest` (absent or empty), sync
/// every file and directory written, then replay the copy with payload checks. A backup counts only once it is
/// durable and verifies (ADR-LEDGER-08). The lease is not copied: a writer on the restored ledger takes a fencing
/// token above every token its journal records.
pub fn backup(ledger: &Path, dest: &Path) -> Result<ReplayReport, LedgerError> {
    copy_ledger(ledger, dest, true)
}

/// Copy only objects reachable from the committed prefix for receipt export. A legal hold
/// preserves uncommitted evidence for the custodian but does not make it part of a receipt.
pub fn export_committed(ledger: &Path, dest: &Path) -> Result<ReplayReport, LedgerError> {
    copy_ledger(ledger, dest, false)
}

fn copy_ledger(
    ledger: &Path,
    dest: &Path,
    include_held: bool,
) -> Result<ReplayReport, LedgerError> {
    let (path, len) = synced_prefix(ledger)?;
    if dest.exists()
        && fs::read_dir(dest)
            .map_err(io(dest.display()))?
            .next()
            .is_some()
    {
        return Err(LedgerError::Usage(format!(
            "the backup destination {} is not empty",
            dest.display()
        )));
    }
    fs::create_dir_all(dest).map_err(io(dest.display()))?;
    let (src, dst) = (Cas::at(ledger), Cas::open(dest)?);
    for log in [RETENTION_LOG, HOLD_LOG] {
        match fs::read(ledger.join(log)) {
            Ok(b) => write_synced(&dest.join(log), &b)?,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(io(log)(e)),
        }
    }
    // Use precisely the retention state the reader of this copy will see. A crash between
    // logging expiry and unlinking the bytes must never bring those bytes back in a copy.
    let retention = Retention::load(dest).map_err(LedgerError::Io)?;
    let (s, mut objects) = reachable(&path, len, &src, &retention)?;
    if include_held {
        for d in src.list()? {
            if retention.is_held(&d) && retention.expired(&d).is_none() {
                objects.insert(d);
            }
        }
    }
    let mut journal = Vec::new();
    File::open(&path)
        .map_err(io(path.display()))?
        .take(s.valid_len)
        .read_to_end(&mut journal)
        .map_err(io(path.display()))?;
    write_synced(&dest.join(JOURNAL), &journal)?;
    let mut dirs = std::collections::BTreeSet::new();
    for d in objects {
        let to = dst.object_path(&d);
        let shard = to.parent().expect("objects/<xx>").to_path_buf();
        fs::create_dir_all(&shard).map_err(io(shard.display()))?;
        let bytes = fs::read(src.object_path(&d)).map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                LedgerError::refused(
                    RefCode::Ref530,
                    format!("referenced CAS object {d} is missing"),
                )
            } else {
                io(d)(e)
            }
        })?;
        write_synced(&to, &bytes)?;
        dirs.insert(shard);
    }
    dirs.insert(dest.join("cas").join("objects"));
    dirs.insert(dest.to_path_buf());
    for d in &dirs {
        sync_dir(d).map_err(io(d.display()))?;
    }
    let rep = replay(dest, true)?;
    rep.check()?;
    if rep.entries != s.entries || rep.head != s.head || rep.torn_tail_bytes != 0 {
        return Err(LedgerError::refused(
            RefCode::Ref531,
            "the copy differs from the committed prefix",
        ));
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mountinfo_picks_the_longest_mount_point_and_unescapes_spaces() {
        let mi = "22 1 8:1 / / rw,relatime - ext4 /dev/sda1 rw\n\
                  40 22 0:50 / /data rw - xfs /dev/sdb rw\n\
                  41 40 0:51 / /data/nfs\\040share rw - nfs4 server:/x rw\n\
                  42 22 0:52 / /srv/nfs rw - nfs server:/y rw\n";
        assert_eq!(
            mount_fstype(Path::new("/data/nfs share/ledger"), mi).as_deref(),
            Some("nfs4")
        );
        assert_eq!(
            mount_fstype(Path::new("/data/projects/x"), mi).as_deref(),
            Some("xfs")
        );
        assert_eq!(
            mount_fstype(Path::new("/home/u"), mi).as_deref(),
            Some("ext4")
        );
        assert_eq!(
            mount_fstype(Path::new("/srv/nfsother/ledger"), mi).as_deref(),
            Some("ext4"),
            "a mount point matches whole path components only"
        );
        assert_eq!(
            mount_fstype(Path::new("/srv/nfs/l"), mi).as_deref(),
            Some("nfs")
        );
    }

    #[test]
    fn a_line_round_trips_and_any_flipped_byte_is_caught() {
        let body = CommitBody {
            seq: 0,
            occurrence: OccurrenceId::from_bytes([7; 16]),
            payload: Cas::address(PAYLOAD_KIND, b"{}"),
            kind: EffectKind::CustodyMove,
            world: World::Sim,
            cell: "cell-1".into(),
            parents: vec![],
            valid_start: Date::new(2027, 1, 15).unwrap(),
            valid_end: Date::new(2027, 1, 16).unwrap(),
            tx_time: 1_800_000_000,
            fence: 1,
            prior: StateRoot::genesis(),
        };
        let (line, root) = encode_line(&body);
        let (back, stated, recomputed) = decode_line(&line[..line.len() - 1]).unwrap();
        assert_eq!((back, stated, recomputed), (body, root, root));
        // Flip each byte of the body in turn: it either fails to decode or no longer hashes to the stated root.
        let body_end = line.len() - 1 - (LINE_ROOT.len() + 71 + LINE_END.len());
        for i in LINE_HEAD.len()..body_end {
            let mut bad = line[..line.len() - 1].to_vec();
            bad[i] ^= 0x01;
            if let Ok((_, s, r)) = decode_line(&bad) {
                assert_ne!(s, r, "flipping byte {i} went unnoticed");
            }
        }
    }
}
