//! Bitemporal `as-known-at` reads across stores (BD-018; plan §11.4, ADR-FCST-01..03, ADR-TWIN-10, INV-P13,
//! GATE-DATA-02).
//!
//! Coordinates a single UTC transaction-time cut ([`BitemporalCut`]) across:
//! 1. the append-only journal ([`crate::journal::as_known_at`]);
//! 2. the forecast registry ([`crate::forecast_registry::known_at`]);
//! 3. an append-only, content-addressed, crash-recoverable bitemporal observation store ([`RevisionStore`]).
//!
//! Enforces:
//! - **INV-P13 / GATE-DATA-02:** a planted later revision (`known_from > cut`), later ledger commit, or later
//!   forecast resolution changes no snapshot, forecast view, or calibration result computed as known at `cut`.
//! - **INV-TWIN-8:** a non-`admitted` revision never reads as zero or absence.
//! - **FWASTE-REF-207 (exit 3):** calibration and validation windows or observation paths must be disjoint.
//! - **FWASTE-REF-208 (exit 3):** any backdated knowledge path (`known_from > cut` or `published_at > cut` in
//!   calibration, or appending a revision known before the store's latest `known_from`, for any cell) is refused.
//! - **FWASTE-REF-206 (exit 3):** forecast registration at a cut propagates `REF-206` unchanged when resolution
//!   data predate registration.

use crate::digest::Digest;
use crate::error::LedgerError;
use crate::forecast_registry::{
    ForecastRecord, ForecastView, Registered, register, views_in_prefix,
};
use crate::identity::{OccurrenceId, StateRoot};
use crate::journal::{self, Writer};
use fwaste_core::ratio::{Ratio, Rounding, pow10};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::World;
use fwaste_wire::exact::{Decimal, Exact};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const REVISIONS_FILE: &str = "revisions.jsonl";
const SCALE: u8 = 12;

mod tx_time_rfc3339 {
    use super::*;
    use serde::de;

    pub fn serialize<S: Serializer>(t: &TxTime, s: S) -> Result<S::Ok, S::Error> {
        let text = t
            .to_rfc3339()
            .ok_or_else(|| serde::ser::Error::custom("TxTime out of RFC3339 range"))?;
        s.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<TxTime, D::Error> {
        let text = String::deserialize(d)?;
        TxTime::parse(&text).map_err(|e| de::Error::custom(format!("invalid TxTime {text:?}: {e}")))
    }
}

fn is_sha256_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// A single transaction-time cut applied across every store (INV-P13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BitemporalCut {
    #[serde(with = "tx_time_rfc3339")]
    pub as_known_at: TxTime,
}

impl BitemporalCut {
    pub const fn new(as_known_at: TxTime) -> Self {
        Self { as_known_at }
    }

    pub fn parse(rfc3339: &str) -> Result<Self, LedgerError> {
        let t = TxTime::parse(rfc3339)
            .map_err(|e| LedgerError::Usage(format!("invalid bitemporal cut {rfc3339:?}: {e}")))?;
        Ok(Self { as_known_at: t })
    }
}

/// Identifies one time-series measurand for one entity from one source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeriesKey {
    pub source: String,
    pub entity: String,
    pub measurand: String,
}

impl SeriesKey {
    pub fn new(
        source: impl Into<String>,
        entity: impl Into<String>,
        measurand: impl Into<String>,
    ) -> Result<Self, LedgerError> {
        let source = source.into();
        let entity = entity.into();
        let measurand = measurand.into();
        if source.trim().is_empty() || entity.trim().is_empty() || measurand.trim().is_empty() {
            return Err(LedgerError::Usage(
                "SeriesKey requires non-empty source, entity, and measurand".into(),
            ));
        }
        Ok(Self {
            source,
            entity,
            measurand,
        })
    }
}

/// Primary bitemporal cell key: one series over one valid-time interval `[valid_from, valid_end)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellKey {
    pub series: SeriesKey,
    pub valid_from: Date,
    pub valid_end: Date,
}

/// One revision of an observed value over `[valid_from, valid_end)`, known from `known_from`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationRevision {
    pub series: SeriesKey,
    pub valid_from: Date,
    pub valid_end: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub published_at: TxTime,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub vintage: u32,
    pub value: Decimal,
    pub unit: String,
    pub basis: String,
    pub snapshot_digest: String,
    pub admitted: bool,
}

impl ObservationRevision {
    pub fn cell_key(&self) -> CellKey {
        CellKey {
            series: self.series.clone(),
            valid_from: self.valid_from,
            valid_end: self.valid_end,
        }
    }

    pub fn validate(&self) -> Result<(), LedgerError> {
        if self.series.source.trim().is_empty()
            || self.series.entity.trim().is_empty()
            || self.series.measurand.trim().is_empty()
        {
            return Err(LedgerError::Usage(
                "ObservationRevision series fields must be non-empty".into(),
            ));
        }
        if self.valid_from >= self.valid_end {
            return Err(LedgerError::Usage(format!(
                "valid_from ({}) must be strictly before valid_end ({})",
                self.valid_from, self.valid_end
            )));
        }
        if self.published_at > self.known_from {
            return Err(LedgerError::Usage(format!(
                "published_at ({}) cannot be after known_from ({})",
                self.published_at.unix_seconds(),
                self.known_from.unix_seconds()
            )));
        }
        if self.vintage == 0 {
            return Err(LedgerError::Usage("vintage must be >= 1".into()));
        }
        if self.unit.trim().is_empty() || self.basis.trim().is_empty() {
            return Err(LedgerError::Usage(
                "ObservationRevision requires non-empty unit and basis".into(),
            ));
        }
        if !is_sha256_digest(&self.snapshot_digest) {
            return Err(LedgerError::Usage(format!(
                "snapshot_digest {:?} must be sha256:<64 lowercase hex>",
                self.snapshot_digest
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionEnvelope {
    digest: String,
    rev: ObservationRevision,
}

fn revision_digest(rev: &ObservationRevision) -> Result<Digest, LedgerError> {
    let bytes = to_canonical_bytes(rev)
        .map_err(|e| LedgerError::Io(format!("canonical revision encoding failed: {e}")))?;
    Ok(Digest::of("bitemporal_revision", 1, &bytes))
}

/// Append-only, content-addressed, crash-recoverable bitemporal observation store (`<dir>/revisions.jsonl`).
///
/// Knowledge only moves forward. The store's frontier is the latest `known_from` it has committed, and an append
/// known before the frontier is refused, whatever its cell or series. So every cut before the frontier is closed:
/// no later append can change what a read as known at it returns (GATE-DATA-02).
#[derive(Debug, Clone)]
pub struct RevisionStore {
    path: PathBuf,
    history: History,
    committed: u64,
    modified: Option<std::time::SystemTime>,
}

#[derive(Debug, Clone, Default)]
struct History {
    revisions: Vec<ObservationRevision>,
    latest_by_cell: BTreeMap<CellKey, u32>,
    frontier: Option<TxTime>,
}

impl History {
    fn check_monotonic(&self, rev: &ObservationRevision) -> Result<(), LedgerError> {
        let key = rev.cell_key();
        // Checked across the whole store, not per cell: a revision of a cell never seen before, known before what is
        // already committed, would change a read as known at an earlier cut just as a backdated revision of an old
        // cell would. Every calibration also carries the digest of the whole snapshot at its cut.
        if let Some(frontier) = self.frontier
            && rev.known_from < frontier
        {
            return Err(LedgerError::refused(
                RefCode::Ref208,
                format!(
                    "backdated knowledge path for {:?} [{}..{}): known_from {} precedes the store's latest \
                     known_from {}; an append cannot be known before what is already committed",
                    key.series,
                    key.valid_from,
                    key.valid_end,
                    rev.known_from.unix_seconds(),
                    frontier.unix_seconds()
                ),
            ));
        }
        if let Some(&prev_vintage) = self.latest_by_cell.get(&key)
            && rev.vintage <= prev_vintage
        {
            return Err(LedgerError::Usage(format!(
                "revision vintage {} must exceed previous vintage {} for {:?}",
                rev.vintage, prev_vintage, key.series
            )));
        }
        Ok(())
    }

    fn record_in_memory(&mut self, rev: ObservationRevision) -> Result<(), LedgerError> {
        self.check_monotonic(&rev)?;
        let key = rev.cell_key();
        self.latest_by_cell.insert(key, rev.vintage);
        self.frontier = Some(
            self.frontier
                .map_or(rev.known_from, |f| f.max(rev.known_from)),
        );
        self.revisions.push(rev);
        Ok(())
    }

    fn as_known_at(&self, cut: TxTime) -> BTreeMap<CellKey, ObservationRevision> {
        let mut out: BTreeMap<CellKey, ObservationRevision> = BTreeMap::new();
        for rev in &self.revisions {
            if rev.known_from > cut || !rev.admitted {
                continue;
            }
            let key = rev.cell_key();
            let replace = match out.get(&key) {
                None => true,
                Some(prev) => (rev.known_from, rev.vintage) > (prev.known_from, prev.vintage),
            };
            if replace {
                out.insert(key, rev.clone());
            }
        }
        out
    }
}

fn revision_io(path: &Path) -> impl Fn(std::io::Error) -> LedgerError + '_ {
    move |e| LedgerError::Io(format!("{}: {e}", path.display()))
}

impl RevisionStore {
    /// Open or create a revision store in `dir`. Returns `(store, torn_tail_bytes)`.
    ///
    /// A partial trailing line without a newline (from a crash mid-append) is truncated away on recovery without
    /// losing any committed line; any tampered or corrupt committed line before EOF fails closed with
    /// `FWASTE-REF-530`: each line is content-addressed, and one that does not re-hash or parse is a CAS mismatch.
    pub fn open(dir: &Path) -> Result<(Self, usize), LedgerError> {
        fs::create_dir_all(dir).map_err(|e| LedgerError::Io(format!("{}: {e}", dir.display())))?;
        let path = dir.join(REVISIONS_FILE);
        // Existing, intact stores can be opened with read permission alone.
        match fs::File::open(&path) {
            Ok(file) => {
                file.lock_shared().map_err(revision_io(&path))?;
                let (store, torn) = Self::read_locked(&path, &file)?;
                if torn == 0 {
                    return Ok((store, 0));
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(revision_io(&path)(e)),
        }
        // Another process could have finished its append since our first
        // look. Recheck the entire prefix under the writer lock before repair.
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&path)
            .map_err(revision_io(&path))?;
        file.lock().map_err(revision_io(&path))?;
        let (mut store, torn) = Self::read_locked(&path, &file)?;
        if torn != 0 {
            file.set_len(store.committed).map_err(revision_io(&path))?;
            file.sync_all().map_err(revision_io(&path))?;
            store.modified = file.metadata().map_err(revision_io(&path))?.modified().ok();
        }
        Ok((store, torn))
    }

    fn read_locked(path: &Path, mut file: &fs::File) -> Result<(Self, usize), LedgerError> {
        let mut raw = Vec::new();
        file.read_to_end(&mut raw).map_err(revision_io(path))?;
        // Split on '\n': any trailing bytes after the final '\n' are an uncommitted torn tail.
        let (complete, torn_tail_bytes) = match raw.iter().rposition(|&b| b == b'\n') {
            Some(pos) => (&raw[..=pos], raw.len() - (pos + 1)),
            None => (&raw[..0], raw.len()),
        };
        let mut history = History::default();
        if !complete.is_empty() {
            let body = complete.strip_suffix(b"\n").unwrap_or(complete);
            for (line_idx, line) in body.split(|&b| b == b'\n').enumerate() {
                if line.is_empty() {
                    return Err(LedgerError::refused(
                        RefCode::Ref530,
                        format!(
                            "{}: committed revision line {} is empty",
                            path.display(),
                            line_idx + 1
                        ),
                    ));
                }
                let env: RevisionEnvelope = from_canonical_json(line).map_err(|e| {
                    LedgerError::refused(
                        RefCode::Ref530,
                        format!(
                            "{}: committed revision line {} is malformed ({e})",
                            path.display(),
                            line_idx + 1
                        ),
                    )
                })?;
                env.rev.validate().map_err(|e| {
                    LedgerError::refused(
                        RefCode::Ref530,
                        format!(
                            "{}: committed revision line {} fails invariant ({e})",
                            path.display(),
                            line_idx + 1
                        ),
                    )
                })?;
                let expected = revision_digest(&env.rev)?.to_string();
                if env.digest != expected {
                    return Err(LedgerError::refused(
                        RefCode::Ref530,
                        format!(
                            "{}: revision line {} digest mismatch (stored {}, recomputed {expected})",
                            path.display(),
                            line_idx + 1,
                            env.digest
                        ),
                    ));
                }
                history.record_in_memory(env.rev)?;
            }
        }
        Ok((
            Self {
                path: path.to_owned(),
                history,
                committed: complete.len() as u64,
                modified: file.metadata().map_err(revision_io(path))?.modified().ok(),
            },
            torn_tail_bytes,
        ))
    }

    /// A handle may outlive a different writer. Only a verified extension
    /// of the committed history we already observed can replace its view.
    fn current_locked(&self, file: &fs::File) -> Result<Self, LedgerError> {
        let (latest, torn) = Self::read_locked(&self.path, file)?;
        if torn != 0
            || !latest
                .history
                .revisions
                .starts_with(&self.history.revisions)
        {
            return Err(LedgerError::refused(
                RefCode::Ref530,
                format!(
                    "{}: revision prefix changed or has a partial tail. Reopen for recovery",
                    self.path.display()
                ),
            ));
        }
        Ok(latest)
    }

    /// Append a new revision durably (`fsync`). Refuses a `known_from` before the store's frontier with
    /// `FWASTE-REF-208`, writing nothing. A `known_from` equal to the frontier is accepted, so one snapshot's
    /// revisions can share it.
    pub fn append(&mut self, rev: ObservationRevision) -> Result<Digest, LedgerError> {
        rev.validate()?;
        let digest = revision_digest(&rev)?;
        let mut f = OpenOptions::new()
            .read(true)
            .append(true)
            .open(&self.path)
            .map_err(revision_io(&self.path))?;
        f.lock().map_err(revision_io(&self.path))?;
        let meta = f.metadata().map_err(revision_io(&self.path))?;
        // Appends always grow the file. Avoid rescanning an unchanged
        // history for a writer ingesting many rows from one release.
        if meta.len() != self.committed
            || self.modified.is_none()
            || meta.modified().ok() != self.modified
        {
            *self = self.current_locked(&f)?;
        }
        self.history.check_monotonic(&rev)?;

        let env = RevisionEnvelope {
            digest: digest.to_string(),
            rev: rev.clone(),
        };
        let mut line = to_canonical_bytes(&env)
            .map_err(|e| LedgerError::Io(format!("canonical envelope encode failed: {e}")))?;
        line.push(b'\n');
        f.write_all(&line)
            .map_err(|e| LedgerError::Io(format!("{}: {e}", self.path.display())))?;
        f.sync_all()
            .map_err(|e| LedgerError::Io(format!("{}: {e}", self.path.display())))?;
        if let Some(parent) = self.path.parent() {
            fs::File::open(parent)
                .and_then(|dir| dir.sync_all())
                .map_err(revision_io(parent))?;
        }
        self.committed += line.len() as u64;
        self.modified = f
            .metadata()
            .map_err(revision_io(&self.path))?
            .modified()
            .ok();
        self.history.record_in_memory(rev)?;
        Ok(digest)
    }

    /// Return the latest admitted revision for every cell known at or before `cut` (`INV-P13`, `INV-TWIN-8`).
    ///
    /// Revisions with `known_from > cut` are invisible; non-`admitted` revisions never read as zero or replace
    /// an earlier admitted value.
    /// This is the handle's snapshot. Cross-store reads check the current file.
    pub fn as_known_at(&self, cut: TxTime) -> BTreeMap<CellKey, ObservationRevision> {
        self.history.as_known_at(cut)
    }

    pub fn total_revisions(&self) -> usize {
        self.history.revisions.len()
    }

    /// The latest `known_from` committed, if any. Reads as known at an earlier cut can no longer change.
    pub fn frontier(&self) -> Option<TxTime> {
        self.history.frontier
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Half-open valid-time date window `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub start: Date,
    pub end: Date,
}

impl Window {
    pub fn new(start: Date, end: Date) -> Result<Self, LedgerError> {
        if start >= end {
            return Err(LedgerError::Usage(format!(
                "window start ({start}) must be strictly before end ({end})"
            )));
        }
        Ok(Self { start, end })
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn contains_interval(self, from: Date, end: Date) -> bool {
        from >= self.start && end <= self.end
    }
}

/// Unified bitemporal snapshot across the ledger journal, forecast registry, and observation revision store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossStoreSnapshot {
    pub cut: BitemporalCut,
    pub ledger_head: StateRoot,
    pub ledger_entries: usize,
    pub forecasts: Vec<ForecastView>,
    pub observations: BTreeMap<CellKey, ObservationRevision>,
    pub snapshot_digest: Digest,
}

#[derive(Serialize)]
struct ResolutionSummary {
    seq: u64,
    tx_time: i64,
    digest: String,
}

#[derive(Serialize)]
struct ForecastSummary {
    forecast: String,
    witness_seq: u64,
    witness_root: String,
    witness_tx_time: i64,
    resolutions: Vec<ResolutionSummary>,
}

#[derive(Serialize)]
struct CanonicalSnapshotPayload<'a> {
    cut: i64,
    ledger_head: String,
    ledger_entries: u64,
    forecast_summaries: Vec<ForecastSummary>,
    observations: Vec<&'a ObservationRevision>,
}

/// Read the ledger journal, forecast registry, and revision store at one unified [`BitemporalCut`].
pub fn read_across_stores(
    ledger_dir: &Path,
    rev_store: &RevisionStore,
    cut: BitemporalCut,
) -> Result<CrossStoreSnapshot, LedgerError> {
    let file = fs::File::open(&rev_store.path).map_err(revision_io(&rev_store.path))?;
    file.lock_shared().map_err(revision_io(&rev_store.path))?;
    let current = rev_store.current_locked(&file)?;
    let journal_cut = journal::as_known_at(ledger_dir, cut.as_known_at)?;
    drop(file);
    snapshot(
        ledger_dir,
        &journal_cut,
        current.as_known_at(cut.as_known_at),
    )
}

fn snapshot(
    ledger_dir: &Path,
    journal_cut: &journal::KnownAt,
    observations: BTreeMap<CellKey, ObservationRevision>,
) -> Result<CrossStoreSnapshot, LedgerError> {
    let cut = BitemporalCut::new(journal_cut.cut);
    let forecasts = views_in_prefix(ledger_dir, journal_cut)?;

    let mut forecast_summaries = Vec::with_capacity(forecasts.len());
    for f in &forecasts {
        let mut resolutions = Vec::with_capacity(f.resolutions.len());
        for r in &f.resolutions {
            let rec_bytes = to_canonical_bytes(&r.record)
                .map_err(|e| LedgerError::Io(format!("canonical resolution encode failed: {e}")))?;
            resolutions.push(ResolutionSummary {
                seq: r.seq,
                tx_time: r.tx_time,
                digest: Digest::of("resolution_record", 1, &rec_bytes).to_string(),
            });
        }
        forecast_summaries.push(ForecastSummary {
            forecast: f.forecast.to_string(),
            witness_seq: f.witness.seq,
            witness_root: f.witness.root.0.to_string(),
            witness_tx_time: f.witness.tx_time,
            resolutions,
        });
    }
    let obs_vec: Vec<&ObservationRevision> = observations.values().collect();
    let canonical = to_canonical_bytes(&CanonicalSnapshotPayload {
        cut: cut.as_known_at.unix_seconds(),
        ledger_head: journal_cut.head.0.to_string(),
        ledger_entries: journal_cut.records.len() as u64,
        forecast_summaries,
        observations: obs_vec,
    })
    .map_err(|e| LedgerError::Io(format!("canonical snapshot digest failed: {e}")))?;
    let snapshot_digest = Digest::of("bitemporal_snapshot", 1, &canonical);

    Ok(CrossStoreSnapshot {
        cut,
        ledger_head: journal_cut.head,
        ledger_entries: journal_cut.records.len(),
        forecasts,
        observations,
        snapshot_digest,
    })
}

/// Result of an exact rational calibration computed as known at [`BitemporalCut`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationResult {
    #[serde(with = "tx_time_rfc3339")]
    pub cut: TxTime,
    pub ledger_head: String,
    pub snapshot_digest: String,
    pub series: SeriesKey,
    pub calibration_window: Window,
    pub validation_window: Window,
    pub sample_count: u64,
    pub total: Exact,
    pub mean_lo: Exact,
    pub mean_hi: Exact,
    pub exact_mean: Option<Exact>,
}

fn ratio_to_exact(
    r: Ratio,
    scale: u8,
    rounding: Rounding,
    unit: &str,
    basis: &str,
) -> Result<Exact, LedgerError> {
    let p10 = pow10(scale);
    let scaled = r
        .checked_mul(Ratio::int(p10).map_err(|e| LedgerError::Usage(e.to_string()))?)
        .map_err(|e| LedgerError::Usage(e.to_string()))?;
    let q = Decimal::new(1, scale).map_err(|e| LedgerError::Usage(e.to_string()))?;
    Exact::from_quanta(scaled.round(rounding), q, unit, basis)
        .map_err(|e| LedgerError::Usage(e.to_string()))
}

fn exact_mean_bounds(
    r: Ratio,
    unit: &str,
    basis: &str,
) -> Result<(Exact, Exact, Option<Exact>), LedgerError> {
    for scale in 0..=SCALE {
        let p10 = pow10(scale);
        let scaled = r
            .checked_mul(Ratio::int(p10).map_err(|e| LedgerError::Usage(e.to_string()))?)
            .map_err(|e| LedgerError::Usage(e.to_string()))?;
        if scaled.is_integer() {
            let pt = ratio_to_exact(r, scale, Rounding::HalfEven, unit, basis)?;
            return Ok((pt.clone(), pt.clone(), Some(pt)));
        }
    }
    let lo = ratio_to_exact(r, SCALE, Rounding::Floor, unit, basis)?;
    let hi = ratio_to_exact(r, SCALE, Rounding::Ceiling, unit, basis)?;
    Ok((lo, hi, None))
}

/// Parameters identifying one bitemporal calibration cut and disjoint calibration/validation windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationSpec<'a> {
    pub cut: BitemporalCut,
    pub ledger_head: StateRoot,
    pub snapshot_digest: Digest,
    pub series: &'a SeriesKey,
    pub cal_window: Window,
    pub val_window: Window,
}

/// Validate and compute an exact rational calibration over `cal_obs` vs `val_obs` under `spec`.
///
/// Refuses:
/// - `FWASTE-REF-207` (exit 3): if `cal_window` overlaps `val_window`, OR if `cal_obs` and `val_obs` share any
///   overlapping valid-time interval on the same series;
/// - `FWASTE-REF-208` (exit 3): if ANY calibration observation has `known_from > cut` or `published_at > cut`
///   (backdated knowledge path / look-ahead leakage).
pub fn calibrate_observations(
    spec: &CalibrationSpec<'_>,
    cal_obs: &[ObservationRevision],
    val_obs: &[ObservationRevision],
) -> Result<CalibrationResult, LedgerError> {
    let cut = spec.cut;
    let ledger_head = spec.ledger_head;
    let snapshot_digest = spec.snapshot_digest;
    let series = spec.series;
    let cal_window = spec.cal_window;
    let val_window = spec.val_window;
    validate_windows(cal_window, val_window)?;

    let mut cal_intervals: Vec<(Date, Date)> = Vec::with_capacity(cal_obs.len());
    for c in cal_obs {
        c.validate()?;
        if &c.series != series {
            return Err(LedgerError::Usage(format!(
                "calibration observation series {:?} does not match requested series {:?}",
                c.series, series
            )));
        }
        if val_window.overlaps(Window::new(c.valid_from, c.valid_end)?) {
            return Err(LedgerError::refused(
                RefCode::Ref207,
                format!(
                    "calibration observation {:?} [{}..{}) overlaps validation window [{}..{})",
                    c.series, c.valid_from, c.valid_end, val_window.start, val_window.end
                ),
            ));
        }
        if !cal_window.contains_interval(c.valid_from, c.valid_end) {
            return Err(LedgerError::Usage(format!(
                "calibration observation {:?} [{}..{}) lies outside calibration window [{}..{})",
                c.series, c.valid_from, c.valid_end, cal_window.start, cal_window.end
            )));
        }
        cal_intervals.push((c.valid_from, c.valid_end));
    }
    cal_intervals.sort_unstable();
    for pair in cal_intervals.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(LedgerError::Usage(format!(
                "overlapping calibration intervals for {:?}: [{}..{}) and [{}..{})",
                series, pair[0].0, pair[0].1, pair[1].0, pair[1].1
            )));
        }
    }
    for v in val_obs {
        v.validate()?;
        if &v.series != series {
            return Err(LedgerError::Usage(format!(
                "validation observation series {:?} does not match requested series {:?}",
                v.series, series
            )));
        }
        if cal_window.overlaps(Window::new(v.valid_from, v.valid_end)?) {
            return Err(LedgerError::refused(
                RefCode::Ref207,
                format!(
                    "validation observation {:?} [{}..{}) overlaps calibration window [{}..{})",
                    v.series, v.valid_from, v.valid_end, cal_window.start, cal_window.end
                ),
            ));
        }
        if !val_window.contains_interval(v.valid_from, v.valid_end) {
            return Err(LedgerError::Usage(format!(
                "validation observation {:?} [{}..{}) lies outside validation window [{}..{})",
                v.series, v.valid_from, v.valid_end, val_window.start, val_window.end
            )));
        }
        for c in cal_obs {
            if c.series == v.series && c.valid_from < v.valid_end && v.valid_from < c.valid_end {
                return Err(LedgerError::refused(
                    RefCode::Ref207,
                    format!(
                        "calibration cell {:?} [{}..{}) and validation cell [{}..{}) share a path",
                        v.series, c.valid_from, c.valid_end, v.valid_from, v.valid_end
                    ),
                ));
            }
        }
    }

    if cal_obs.is_empty() {
        return Err(LedgerError::Usage(format!(
            "no admitted calibration observations for {:?} in [{}..{}) as known at {}",
            series,
            cal_window.start,
            cal_window.end,
            cut.as_known_at.unix_seconds()
        )));
    }

    let mut sum = Ratio::ZERO;
    let first_unit = cal_obs[0].unit.clone();
    let first_basis = cal_obs[0].basis.clone();
    for rev in cal_obs {
        if !rev.admitted {
            return Err(LedgerError::Usage(format!(
                "non-admitted revision for {:?} cannot enter calibration (INV-TWIN-8)",
                rev.series
            )));
        }
        if rev.known_from > cut.as_known_at || rev.published_at > cut.as_known_at {
            return Err(LedgerError::refused(
                RefCode::Ref208,
                format!(
                    "backdated knowledge path: revision {:?} [{}..{}) known_from={} published_at={} exceeds cut {}",
                    rev.series,
                    rev.valid_from,
                    rev.valid_end,
                    rev.known_from.unix_seconds(),
                    rev.published_at.unix_seconds(),
                    cut.as_known_at.unix_seconds()
                ),
            ));
        }
        if rev.unit != first_unit || rev.basis != first_basis {
            return Err(LedgerError::refused(
                RefCode::Ref100,
                format!(
                    "mixed unit/basis in calibration series {:?}: ({}, {}) vs ({}, {})",
                    rev.series, rev.unit, rev.basis, first_unit, first_basis
                ),
            ));
        }
        let r = Ratio::from_decimal(rev.value).map_err(|e| LedgerError::Usage(e.to_string()))?;
        sum = sum
            .checked_add(r)
            .map_err(|e| LedgerError::Usage(e.to_string()))?;
    }

    let count = cal_obs.len() as i128;
    let mean = sum
        .checked_div(Ratio::int(count).map_err(|e| LedgerError::Usage(e.to_string()))?)
        .map_err(|e| LedgerError::Usage(e.to_string()))?;
    let max_scale = cal_obs
        .iter()
        .map(|r| r.value.scale())
        .max()
        .unwrap_or(0)
        .min(Decimal::MAX_SCALE);
    let total = ratio_to_exact(
        sum,
        max_scale,
        Rounding::HalfEven,
        &first_unit,
        &first_basis,
    )?;
    let (mean_lo, mean_hi, exact_mean) = exact_mean_bounds(mean, &first_unit, &first_basis)?;

    Ok(CalibrationResult {
        cut: cut.as_known_at,
        ledger_head: ledger_head.0.to_string(),
        snapshot_digest: snapshot_digest.to_string(),
        series: series.clone(),
        calibration_window: cal_window,
        validation_window: val_window,
        sample_count: cal_obs.len() as u64,
        total,
        mean_lo,
        mean_hi,
        exact_mean,
    })
}

/// A caller's dated observations for a local replay. The flags and source
/// digests are the caller's assertions, never an independent admission.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationRequest {
    pub series: SeriesKey,
    pub calibration_window: Window,
    pub validation_window: Window,
    pub observations: Vec<ObservationRevision>,
}

/// Replay the journal and a supplied series without opening a writer. Return
/// the exact journal prefix so a CLI report can show the underlying records
/// without consulting a newer head. Rows must follow admission order.
pub fn replay_calibration(
    ledger_dir: &Path,
    cut: BitemporalCut,
    request: CalibrationRequest,
) -> Result<(journal::KnownAt, CalibrationResult), LedgerError> {
    let CalibrationRequest {
        series,
        calibration_window,
        validation_window,
        observations,
    } = request;
    validate_windows(calibration_window, validation_window)?;
    let mut history = History::default();
    for row in observations {
        row.validate()?;
        if row.series != series {
            return Err(LedgerError::Usage(
                "all supplied observations must match the requested series".into(),
            ));
        }
        history.record_in_memory(row)?;
    }
    let journal_cut = journal::as_known_at(ledger_dir, cut.as_known_at)?;
    let snap = snapshot(
        ledger_dir,
        &journal_cut,
        history.as_known_at(cut.as_known_at),
    )?;
    let result = calibrate_snapshot(&snap, &series, calibration_window, validation_window)?;
    Ok((journal_cut, result))
}

fn validate_windows(cal_window: Window, val_window: Window) -> Result<(), LedgerError> {
    // A literal or deserialized Window can bypass its checked constructor.
    Window::new(cal_window.start, cal_window.end)?;
    Window::new(val_window.start, val_window.end)?;
    if cal_window.overlaps(val_window) {
        return Err(LedgerError::refused(
            RefCode::Ref207,
            format!(
                "calibration window [{}..{}) overlaps validation window [{}..{})",
                cal_window.start, cal_window.end, val_window.start, val_window.end
            ),
        ));
    }
    Ok(())
}

/// Run an end-to-end cross-store bitemporal calibration at `cut` (GATE-DATA-02).
pub fn calibrate_as_known_at(
    ledger_dir: &Path,
    rev_store: &RevisionStore,
    cut: BitemporalCut,
    series: &SeriesKey,
    cal_window: Window,
    val_window: Window,
) -> Result<CalibrationResult, LedgerError> {
    validate_windows(cal_window, val_window)?;
    let snap = read_across_stores(ledger_dir, rev_store, cut)?;
    calibrate_snapshot(&snap, series, cal_window, val_window)
}

fn calibrate_snapshot(
    snap: &CrossStoreSnapshot,
    series: &SeriesKey,
    cal_window: Window,
    val_window: Window,
) -> Result<CalibrationResult, LedgerError> {
    let mut cal_obs = Vec::new();
    let mut val_obs = Vec::new();
    for r in snap.observations.values().filter(|r| &r.series == series) {
        let interval = Window::new(r.valid_from, r.valid_end)?;
        if cal_window.overlaps(interval) && val_window.overlaps(interval) {
            return Err(LedgerError::refused(
                RefCode::Ref207,
                format!(
                    "observation {:?} [{}..{}) spans calibration and validation",
                    r.series, r.valid_from, r.valid_end
                ),
            ));
        }
        if cal_window.contains_interval(r.valid_from, r.valid_end) {
            cal_obs.push(r.clone());
        } else if val_window.contains_interval(r.valid_from, r.valid_end) {
            val_obs.push(r.clone());
        }
    }

    let spec = CalibrationSpec {
        cut: snap.cut,
        ledger_head: snap.ledger_head,
        snapshot_digest: snap.snapshot_digest,
        series,
        cal_window,
        val_window,
    };
    calibrate_observations(&spec, &cal_obs, &val_obs)
}

/// Register a prospective forecast at `cut`, propagating `FWASTE-REF-206` unchanged when resolution data
/// already existed prior to `cut` (boundary refusal propagation check for BD-018).
pub fn register_prospective_at_cut(
    writer: &mut Writer,
    occ: OccurrenceId,
    world: World,
    record: &ForecastRecord,
    cut: BitemporalCut,
) -> Result<Registered, LedgerError> {
    register(writer, occ, world, record, cut.as_known_at)
}

/// Helper to build a checked `Refusal` envelope directly for `REF-207` / `REF-208` diagnostics.
pub fn refusal_envelope(
    refusal: &Refusal,
    verb: &str,
    as_of: &str,
) -> fwaste_wire::envelope::Envelope {
    refusal.envelope(verb, as_of)
}
