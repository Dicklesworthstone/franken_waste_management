//! Content-addressed, bitemporal mirror store backed by `fwaste_ledger::cas::Cas` + `fsqlite =0.5.1`
//! (ADR-DATA-01, ADR-TWIN-10, ADR-SUB-01/02; BD-001, BD-002, BD-006, GATE-DATA-05).
//!
//! Storage layout under `<store>`:
//! - `cas/objects/<2hex>/<62hex>`: immutable payload bytes, verified on every read (`INV-LEDGER-2`, `FWASTE-REF-530`).
//! - `mirror.db`: FrankenSQLite (`fsqlite =0.5.1`) MVCC/WAL relational index of `snapshots`, `quarantine_tasks` and
//!   `payload_expiries`, enabling fast bitemporal queries (`known_from_secs <= as_known_at`).
//! - `snapshots.jsonl`: append-only canonical JSONL mirror log so backups can be verified offline and `mirror.db` can
//!   be rebuilt deterministically during a restore drill (`GATE-DATA-05`).
//! - `expiries.jsonl`: append-only authorized retention expiry log (`Expired` references; `FWASTE-REF-511`, never a
//!   cache hit).
//! - `leases.jsonl`: append-only tenant export retention leases (`GATE-DATA-05`: expired-lease export refused).

use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use crate::sources::{
    FetchStatus, KnownAtCut, LicenceTier, PayloadExpiry, QuarantineTask, SourceSnapshot,
};
use crate::warc::{WarcResponse, visit_hashed};
use fsqlite::blocking::{Connection, OptionalExtension, params};
use fwaste_core::time::{Date, TxTime};
use fwaste_ledger::cas::{Cas, CasRef};
use fwaste_ledger::digest::Digest;
use fwaste_ledger::retention::Retention;
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

pub const CAS_KIND: &str = "mirror_snapshot";
pub const SNAPSHOTS_LOG: &str = "snapshots.jsonl";
pub const EXPIRIES_LOG: &str = "expiries.jsonl";
pub const QUARANTINE_LOG: &str = "quarantine.jsonl";
pub const LEASES_LOG: &str = "leases.jsonl";
pub const DB_FILE: &str = "mirror.db";

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS snapshots (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    source TEXT NOT NULL,
    url TEXT NOT NULL,
    retrieval_time TEXT NOT NULL,
    http_status INTEGER,
    headers_json TEXT NOT NULL,
    payload_sha256 TEXT NOT NULL,
    cas_digest TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    tier TEXT NOT NULL,
    rights_ref TEXT NOT NULL,
    parser_version TEXT NOT NULL,
    valid_from TEXT NOT NULL,
    known_from TEXT NOT NULL,
    known_from_secs INTEGER NOT NULL,
    status TEXT NOT NULL,
    provenance TEXT,
    baseline_immutable INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_snapshots_source_known
    ON snapshots (source, known_from_secs, seq);

CREATE TABLE IF NOT EXISTS quarantine_tasks (
    task_id TEXT PRIMARY KEY,
    snapshot_id TEXT NOT NULL,
    source TEXT NOT NULL,
    status TEXT NOT NULL,
    detail TEXT NOT NULL,
    opened_at TEXT NOT NULL,
    opened_at_secs INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS payload_expiries (
    cas_digest TEXT PRIMARY KEY,
    authority TEXT NOT NULL,
    reason TEXT NOT NULL,
    expired_at TEXT NOT NULL,
    expired_at_secs INTEGER NOT NULL
);
";

/// Input specification for recording one snapshot into the mirror.
#[derive(Debug, Clone)]
pub struct SnapshotInput {
    pub source: String,
    pub url: String,
    pub retrieval_time: String,
    pub http_status: Option<u16>,
    pub headers: BTreeMap<String, String>,
    pub tier: LicenceTier,
    pub rights_ref: String,
    pub parser_version: String,
    pub valid_from: Date,
    pub known_from: TxTime,
    pub status: FetchStatus,
    pub provenance: Option<String>,
    pub baseline_immutable: bool,
    pub quarantine_detail: Option<String>,
}

/// Retention lease governing an exported tenant/mirror dataset (GATE-DATA-05; review A15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportLease {
    pub lease_id: String,
    pub tenant_or_scope: String,
    pub expires_at: String,
    pub expires_at_secs: i64,
    pub authority: String,
}

impl ExportLease {
    pub fn new(
        lease_id: impl Into<String>,
        tenant_or_scope: impl Into<String>,
        expires_at: TxTime,
        authority: impl Into<String>,
    ) -> Self {
        Self {
            lease_id: lease_id.into(),
            tenant_or_scope: tenant_or_scope.into(),
            expires_at: expires_at
                .to_rfc3339()
                .unwrap_or_else(|| "1970-01-01T00:00:00Z".into()),
            expires_at_secs: expires_at.unix_seconds(),
            authority: authority.into(),
        }
    }

    pub fn check_valid_at(&self, now: TxTime) -> IngestResult<()> {
        if now.unix_seconds() >= self.expires_at_secs {
            return Err(IngestRefusal::new(
                codes::REF_EXPIRED,
                format!(
                    "export lease {:?} for {:?} expired at {} (now {}); export refused (GATE-DATA-05)",
                    self.lease_id,
                    self.tenant_or_scope,
                    self.expires_at,
                    now.to_rfc3339().unwrap_or_default()
                ),
            )
            .into());
        }
        Ok(())
    }
}

/// Keep both digests separately from the backup. The prefix covers snapshots
/// and expiries, while the manifest also binds lease history and task details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupReceipt {
    pub prefix_digest: String,
    pub manifest_digest: String,
}

/// Summary returned by a restore drill (GATE-DATA-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreDrillReport {
    pub backup_prefix_digest: String,
    pub restored_prefix_digest: String,
    pub snapshots_replayed: u64,
    pub payloads_verified: u64,
    pub payloads_expired: u64,
    pub quarantine_tasks_replayed: u64,
    pub prefix_matches: bool,
}

/// One archive in the verified week-one T1 staging inventory.
#[derive(Debug, Clone, Copy)]
pub struct StagedArchive<'a> {
    pub warc_sha256: &'a str,
    pub responses: usize,
}

/// A dated document can have one effective day, whereas an observation
/// spanning midnight needs each response's own UTC retrieval day.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WarcDates {
    Fixed,
    Retrieval,
}

/// Release metadata shared by every response in a capture.
pub struct WarcImport<'a> {
    pub source: &'a str,
    pub tier: LicenceTier,
    pub rights_ref: &'a str,
    pub parser_version: &'a str,
    pub valid_from: Date,
    pub known_from: TxTime,
    pub baseline_immutable: bool,
    pub staged: Option<StagedArchive<'a>>,
}

struct PreparedSnapshot {
    snap: SourceSnapshot,
    existing: bool,
    quarantine_detail: Option<String>,
}

/// Summary returned by importing a WARC archive into the mirror.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarcImportReport {
    pub source: String,
    pub warc_path: String,
    pub warc_sha256: String,
    pub snapshots_imported: u64,
    pub total_bytes: u64,
    pub snapshot_ids: Vec<String>,
}

/// The content-addressed, bitemporal mirror store.
///
/// Holds a thread-local `fsqlite::blocking::Connection` (`!Send`) to `mirror.db` alongside the CAS directory.
pub struct MirrorStore {
    root: PathBuf,
    cas: Cas,
    conn: Connection,
}

impl std::fmt::Debug for MirrorStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MirrorStore")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn db_err(ctx: &str, e: impl std::fmt::Display) -> IngestError {
    IngestError::Io(format!("fsqlite ({ctx}): {e}"))
}

fn io_err(path: &Path, e: io::Error) -> IngestError {
    IngestError::Io(format!("{}: {e}", path.display()))
}

fn append_jsonl<T: Serialize>(path: &Path, item: &T) -> IngestResult<()> {
    let mut bytes = to_canonical_bytes(item)
        .map_err(|e| IngestError::Io(format!("canonical json encode: {e}")))?;
    bytes.push(b'\n');
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| io_err(path, e))?;
    f.write_all(&bytes).map_err(|e| io_err(path, e))?;
    f.sync_all().map_err(|e| io_err(path, e))?;
    Ok(())
}

fn read_jsonl<T: for<'de> Deserialize<'de>>(path: &Path) -> IngestResult<Vec<T>> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let f = File::open(path).map_err(|e| io_err(path, e))?;
    decode_jsonl(path, BufReader::new(f))
}

fn decode_jsonl<T: for<'de> Deserialize<'de>>(
    path: &Path,
    input: impl BufRead,
) -> IngestResult<Vec<T>> {
    let mut out = Vec::new();
    for (idx, line) in input.lines().enumerate() {
        let line = line.map_err(|e| io_err(path, e))?;
        if line.trim().is_empty() {
            continue;
        }
        let item: T = from_strict_json(line.as_bytes())
            .map_err(|e| IngestError::Io(format!("{}:{}: {e}", path.display(), idx + 1)))?;
        out.push(item);
    }
    Ok(out)
}

fn compute_snapshot_id(
    source: &str,
    url: &str,
    payload_sha256: &str,
    valid_from: &str,
    known_from: &str,
    parser_version: &str,
    status: FetchStatus,
) -> String {
    let mut h = Sha256::new();
    h.update(b"fwaste\0mirror_snapshot_id\0v1\0");
    for part in [
        source,
        url,
        payload_sha256,
        valid_from,
        known_from,
        parser_version,
        status.as_str(),
    ] {
        h.update(part.as_bytes());
        h.update([0u8]);
    }
    let hex = format!("{:x}", h.finalize());
    format!("snap:{}", &hex[..24])
}

fn raw_sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl MirrorStore {
    /// Open or create a mirror store at `root`.
    pub fn open(root: &Path) -> IngestResult<Self> {
        fs::create_dir_all(root).map_err(|e| io_err(root, e))?;
        let cas = Cas::open(root).map_err(IngestError::from_ledger)?;
        let db_path = root.join(DB_FILE);
        let conn = Connection::open(&db_path).map_err(|e| db_err("open", e))?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| db_err("init schema", e))?;
        Ok(Self {
            root: root.to_path_buf(),
            cas,
            conn,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn cas(&self) -> &Cas {
        &self.cas
    }

    /// Store raw payload bytes into the CAS and record the immutable bitemporal snapshot in `fsqlite` + JSONL log.
    ///
    /// Idempotent when the exact same `SourceSnapshot` id already exists; refuses any attempt to overwrite an
    /// existing immutable baseline snapshot with different bytes (`BD-002`).
    pub fn put_snapshot(
        &self,
        input: &SnapshotInput,
        payload: &[u8],
    ) -> IngestResult<SourceSnapshot> {
        let prepared = self.prepare_snapshot(input, payload, raw_sha256_hex(payload), false)?;
        self.publish_snapshot(prepared)
    }

    // Keep only the metadata between WARC responses. CAS objects may be staged
    // independently, but publication waits for the entire capture to validate.
    fn prepare_snapshot(
        &self,
        input: &SnapshotInput,
        payload: &[u8],
        payload_sha256: String,
        require_staged: bool,
    ) -> IngestResult<PreparedSnapshot> {
        let valid_from = input.valid_from.to_string();
        let known_from = input
            .known_from
            .to_rfc3339()
            .ok_or_else(|| IngestError::Usage("known_from timestamp out of range".into()))?;
        let known_from_secs = input.known_from.unix_seconds();
        let status = input.status.for_response(input.http_status);

        let id = compute_snapshot_id(
            &input.source,
            &input.url,
            &payload_sha256,
            &valid_from,
            &known_from,
            &input.parser_version,
            status,
        );

        let cas_ref = Cas::address(CAS_KIND, payload);
        let snap = SourceSnapshot {
            id,
            source: input.source.clone(),
            url: input.url.clone(),
            retrieval_time: input.retrieval_time.clone(),
            http_status: input.http_status,
            headers: input.headers.clone(),
            payload_sha256,
            cas_digest: cas_ref.digest.to_string(),
            byte_len: cas_ref.len,
            tier: input.tier,
            rights_ref: input.rights_ref.clone(),
            parser_version: input.parser_version.clone(),
            valid_from,
            known_from,
            known_from_secs,
            status,
            provenance: input.provenance.clone(),
            baseline_immutable: input.baseline_immutable,
        };
        snap.validate()?;
        let prior = self.snapshot_by_id(&snap.id, KnownAtCut::from_unix_seconds(i64::MAX))?;
        if let Some(previous) = &prior {
            // The stable id omits rights, headers and provenance.
            if previous != &snap {
                return Err(IngestRefusal::new(
                    531,
                    format!("snapshot {} replay changed immutable metadata", snap.id),
                )
                .into());
            }
        } else {
            self.check_monotonic(&input.source, known_from_secs)?;
        }

        // A new id must not recreate bytes expired under a different id.
        self.check_retention(&snap)?;
        // Failed fetches also retain evidence. Verify it without serving it as data.
        let verify =
            require_staged || prior.is_some() || Self::object_present(&self.root, &cas_ref)?;
        if verify && Self::verified_payload(&self.root, &snap)? != payload {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!("snapshot {} differs from the captured payload", snap.id),
            )
            .into());
        }
        if !require_staged && prior.is_none() {
            // Cas::put also re-syncs a pre-existing object left by an interrupted writer.
            self.cas
                .put(CAS_KIND, payload)
                .map_err(IngestError::from_ledger)?;
        }

        Ok(PreparedSnapshot {
            snap,
            existing: prior.is_some(),
            quarantine_detail: input.quarantine_detail.clone(),
        })
    }

    fn publish_snapshot(&self, prepared: PreparedSnapshot) -> IngestResult<SourceSnapshot> {
        let PreparedSnapshot {
            snap,
            existing,
            quarantine_detail,
        } = prepared;
        if existing {
            return Ok(snap);
        }
        self.insert_snapshot_row(&snap)?;
        append_jsonl(&self.root.join(SNAPSHOTS_LOG), &snap)?;

        // ADR-DATA-04: every non-Admitted fetch opens a typed task.
        if snap.status != FetchStatus::Admitted {
            let detail = quarantine_detail.unwrap_or_else(|| {
                format!(
                    "snapshot {} for source {:?} ended with status {}",
                    snap.id, snap.source, snap.status
                )
            });
            let task = QuarantineTask {
                task_id: format!("qtask:{}", &snap.id[5..]),
                snapshot_id: snap.id.clone(),
                source: snap.source.clone(),
                status: snap.status,
                detail,
                opened_at: snap.known_from.clone(),
                opened_at_secs: snap.known_from_secs,
            };
            self.insert_quarantine_row(&task)?;
            append_jsonl(&self.root.join(QUARANTINE_LOG), &task)?;
        }

        Ok(snap)
    }

    /// INV-P13: reject backdated knowledge before writing any payload.
    fn check_monotonic(&self, source: &str, known_from_secs: i64) -> IngestResult<()> {
        let max_known: Option<i64> = self
            .conn
            .query_row(
                "SELECT MAX(known_from_secs) FROM snapshots WHERE source = ?1",
                params![source],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| db_err("check monotonic known_from", e))?
            .flatten();
        if let Some(prev_max) = max_known
            && known_from_secs < prev_max
        {
            return Err(IngestRefusal::new(
                codes::REF_BACKDATED_KNOWLEDGE,
                format!(
                    "backdated knowledge rejected for source {source:?}: known_from_secs {known_from_secs} < latest committed {prev_max} (INV-P13)"
                ),
            )
            .into());
        }
        Ok(())
    }

    fn insert_snapshot_row(&self, snap: &SourceSnapshot) -> IngestResult<()> {
        let headers_json = String::from_utf8(
            to_canonical_bytes(&snap.headers)
                .map_err(|e| IngestError::Io(format!("encode headers: {e}")))?,
        )
        .map_err(|e| IngestError::Io(format!("headers utf8: {e}")))?;
        let http_status: Option<i64> = snap.http_status.map(i64::from);
        let byte_len = i64::try_from(snap.byte_len)
            .map_err(|_| IngestError::Usage("byte_len exceeds i64".into()))?;
        let baseline_i64 = i64::from(snap.baseline_immutable);

        self.conn
            .execute(
                "INSERT INTO snapshots (
                    id, source, url, retrieval_time, http_status, headers_json,
                    payload_sha256, cas_digest, byte_len, tier, rights_ref,
                    parser_version, valid_from, known_from, known_from_secs,
                    status, provenance, baseline_immutable
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                params![
                    snap.id.as_str(),
                    snap.source.as_str(),
                    snap.url.as_str(),
                    snap.retrieval_time.as_str(),
                    http_status,
                    headers_json.as_str(),
                    snap.payload_sha256.as_str(),
                    snap.cas_digest.as_str(),
                    byte_len,
                    snap.tier.as_str(),
                    snap.rights_ref.as_str(),
                    snap.parser_version.as_str(),
                    snap.valid_from.as_str(),
                    snap.known_from.as_str(),
                    snap.known_from_secs,
                    snap.status.as_str(),
                    snap.provenance.as_deref(),
                    baseline_i64,
                ],
            )
            .map_err(|e| db_err("insert snapshot", e))?;
        Ok(())
    }

    fn insert_quarantine_row(&self, task: &QuarantineTask) -> IngestResult<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO quarantine_tasks (
                    task_id, snapshot_id, source, status, detail, opened_at, opened_at_secs
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    task.task_id.as_str(),
                    task.snapshot_id.as_str(),
                    task.source.as_str(),
                    task.status.as_str(),
                    task.detail.as_str(),
                    task.opened_at.as_str(),
                    task.opened_at_secs,
                ],
            )
            .map_err(|e| db_err("insert quarantine_task", e))?;
        Ok(())
    }

    fn insert_expiry_row(&self, exp: &PayloadExpiry) -> IngestResult<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO payload_expiries (
                    cas_digest, authority, reason, expired_at, expired_at_secs
                 ) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    exp.cas_digest.as_str(),
                    exp.authority.as_str(),
                    exp.reason.as_str(),
                    exp.expired_at.as_str(),
                    exp.expired_at_secs,
                ],
            )
            .map_err(|e| db_err("insert payload_expiry", e))?;
        Ok(())
    }

    /// Import every HTTP `response` record from a `.warc` or `.warc.gz` capture into CAS + `fsqlite`.
    ///
    /// Never re-fetches anything from the network; operates strictly on stored WARC bytes.
    #[allow(clippy::too_many_arguments)]
    pub fn import_warc(
        &self,
        warc_path: &Path,
        source: &str,
        tier: LicenceTier,
        rights_ref: &str,
        parser_version: &str,
        valid_from: Date,
        known_from: TxTime,
        baseline_immutable: bool,
    ) -> IngestResult<WarcImportReport> {
        self.import_warc_checked(
            warc_path,
            WarcImport {
                source,
                tier,
                rights_ref,
                parser_version,
                valid_from,
                known_from,
                baseline_immutable,
                staged: None,
            },
        )
    }

    /// With a staged inventory, require every object to be present and intact.
    /// A bad final gzip member, missing response or changed pin publishes no snapshots.
    pub fn import_warc_checked(
        &self,
        warc_path: &Path,
        release: WarcImport<'_>,
    ) -> IngestResult<WarcImportReport> {
        self.import_warc_dated(warc_path, release, WarcDates::Fixed)
    }

    /// Retrieval dates must start on the declared valid day, never run
    /// backwards, and never exceed the cut at which the set is released.
    /// The same pin, staging, and all-responses checks apply to both modes.
    pub fn import_warc_dated(
        &self,
        warc_path: &Path,
        release: WarcImport<'_>,
        dates: WarcDates,
    ) -> IngestResult<WarcImportReport> {
        let WarcImport {
            source,
            tier,
            rights_ref,
            parser_version,
            valid_from,
            known_from,
            baseline_immutable,
            staged,
        } = release;
        if let Some(pin) = staged
            && (tier != LicenceTier::T1
                || pin.responses == 0
                || pin.warc_sha256.len() != 64
                || !pin
                    .warc_sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
        {
            return Err(IngestError::Usage(
                "staged import needs T1, a lowercase SHA-256 hex digest and a positive response count".into()
            ));
        }
        let mut pending = Vec::new();
        let mut seen = BTreeSet::new();
        let mut total_bytes = 0u64;
        let warc_name = warc_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| warc_path.display().to_string());

        let mismatch = |what: &str| {
            IngestRefusal::new(
                531,
                format!(
                    "source {source:?}: {what}. Restore the pinned WARC and check the staging inventory."
                ),
            )
        };
        let mut previous = None;
        let warc_sha256 = visit_hashed(warc_path, |resp: WarcResponse| {
            let status = match resp.http_status {
                Some(200..=299) => FetchStatus::Admitted,
                _ => FetchStatus::FetchFailed,
            };
            let captured = TxTime::parse(&resp.warc_date)
                .map_err(|_| mismatch("missing target URI or invalid capture time"))?;
            if resp.target_uri.trim().is_empty() {
                return Err(mismatch("missing target URI or invalid capture time").into());
            }
            let valid_from = match dates {
                WarcDates::Fixed => valid_from,
                WarcDates::Retrieval => {
                    let day =
                        Date::from_days_since_epoch(captured.unix_seconds().div_euclid(86_400))
                            .ok_or_else(|| mismatch("invalid retrieval day"))?;
                    if previous.is_none() && day != valid_from {
                        return Err(mismatch("first response differs from --valid-from").into());
                    }
                    if previous.is_some_and(|last| captured < last) || captured > known_from {
                        return Err(
                            mismatch("retrieval times out of order or after publication").into(),
                        );
                    }
                    previous = Some(captured);
                    day
                }
            };
            if staged.is_some()
                && resp
                    .warc_record_id
                    .as_ref()
                    .is_none_or(|id| id.trim().is_empty())
            {
                return Err(mismatch("missing staged response record id").into());
            }
            let prov = match &resp.warc_record_id {
                Some(rid) => format!("warc:{warc_name}#{rid}"),
                None => format!("warc:{warc_name}"),
            };
            let input = SnapshotInput {
                source: source.to_string(),
                url: resp.target_uri,
                retrieval_time: resp.warc_date,
                http_status: resp.http_status,
                headers: resp.http_headers,
                tier,
                rights_ref: rights_ref.to_string(),
                parser_version: parser_version.to_string(),
                valid_from,
                known_from,
                status,
                provenance: Some(prov),
                baseline_immutable,
                quarantine_detail: if status == FetchStatus::FetchFailed {
                    Some(format!(
                        "WARC response had HTTP status {:?}",
                        resp.http_status
                    ))
                } else {
                    None
                },
            };
            let prepared =
                self.prepare_snapshot(&input, &resp.body, resp.payload_sha256, staged.is_some())?;
            if !seen.insert(prepared.snap.id.clone()) {
                return Err(mismatch("duplicate snapshot within one archive").into());
            }
            total_bytes += prepared.snap.byte_len;
            pending.push(prepared);
            Ok(())
        })
        .map_err(|err| match err {
            IngestError::Refused(mut refusal) => {
                refusal
                    .evidence
                    .push(format!("source {source:?}, archive {warc_name}"));
                IngestError::Refused(refusal)
            }
            IngestError::Missing(_) => IngestRefusal::new(
                codes::REF_NO_SNAPSHOT,
                format!("restore missing archive {warc_name} for source {source:?}"),
            )
            .with_arg("<src>", source)
            .into(),
            other => other,
        })?;
        if pending.is_empty() {
            return Err(mismatch("no responses in archive").into());
        }
        if let Some(pin) = staged {
            if pin.responses != pending.len() {
                return Err(mismatch(&format!(
                    "expected {} responses, found {}",
                    pin.responses,
                    pending.len()
                ))
                .into());
            }
            if pin.warc_sha256 != warc_sha256 {
                return Err(IngestRefusal::new(
                    codes::REF_CAS_MISMATCH,
                    format!("source {source:?}: archive digest differs from the pinned SHA-256. Restore the pinned WARC."),
                ).into());
            }
        }
        let mut snapshot_ids = Vec::with_capacity(pending.len());
        for prepared in pending {
            snapshot_ids.push(self.publish_snapshot(prepared)?.id);
        }

        Ok(WarcImportReport {
            source: source.to_string(),
            warc_path: warc_path.display().to_string(),
            warc_sha256,
            snapshots_imported: snapshot_ids.len() as u64,
            total_bytes,
            snapshot_ids,
        })
    }

    /// Query all snapshots for `source` known at or before `cut` (`INV-TWIN-6`, `INV-P13`), oldest first.
    pub fn snapshots_at(&self, source: &str, cut: KnownAtCut) -> IngestResult<Vec<SourceSnapshot>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source, url, retrieval_time, http_status, headers_json,
                        payload_sha256, cas_digest, byte_len, tier, rights_ref,
                        parser_version, valid_from, known_from, known_from_secs,
                        status, provenance, baseline_immutable
                 FROM snapshots
                 WHERE source = ?1 AND known_from_secs <= ?2
                 ORDER BY known_from_secs ASC, seq ASC",
            )
            .map_err(|e| db_err("prepare snapshots_at", e))?;
        let rows = stmt
            .query_map(params![source, cut.unix_seconds()], row_to_snapshot)
            .map_err(|e| db_err("query snapshots_at", e))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| db_err("read snapshot row", e))??);
        }
        Ok(out)
    }

    /// Query every snapshot across all sources known at or before `cut` (`INV-TWIN-6`, `INV-P13`).
    pub fn all_snapshots_at(&self, cut: KnownAtCut) -> IngestResult<Vec<SourceSnapshot>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source, url, retrieval_time, http_status, headers_json,
                        payload_sha256, cas_digest, byte_len, tier, rights_ref,
                        parser_version, valid_from, known_from, known_from_secs,
                        status, provenance, baseline_immutable
                 FROM snapshots
                 WHERE known_from_secs <= ?1
                 ORDER BY seq ASC",
            )
            .map_err(|e| db_err("prepare all_snapshots_at", e))?;
        let rows = stmt
            .query_map(params![cut.unix_seconds()], row_to_snapshot)
            .map_err(|e| db_err("query all_snapshots_at", e))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| db_err("read snapshot row", e))??);
        }
        Ok(out)
    }

    /// Lookup one snapshot by its exact `id`, respecting `as_known_at` (`INV-P13`, `INV-TWIN-6`).
    pub fn snapshot_by_id(
        &self,
        id: &str,
        cut: KnownAtCut,
    ) -> IngestResult<Option<SourceSnapshot>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source, url, retrieval_time, http_status, headers_json,
                        payload_sha256, cas_digest, byte_len, tier, rights_ref,
                        parser_version, valid_from, known_from, known_from_secs,
                        status, provenance, baseline_immutable
                 FROM snapshots
                 WHERE id = ?1 AND known_from_secs <= ?2",
            )
            .map_err(|e| db_err("prepare snapshot_by_id", e))?;
        stmt.query_row(params![id, cut.unix_seconds()], row_to_snapshot)
            .optional()
            .map_err(|e| db_err("query snapshot_by_id", e))?
            .transpose()
    }

    /// Select the first unreadable or expired page at the newest visible
    /// transaction time. When all pages are usable, preserve the original
    /// last-page convention. A request by id still checks that page alone.
    pub fn latest_snapshot_at(
        &self,
        source: &str,
        cut: KnownAtCut,
    ) -> IngestResult<SourceSnapshot> {
        self.latest_page(source, cut, None)
    }

    fn latest_page(
        &self,
        source: &str,
        cut: KnownAtCut,
        freshness: Option<(u32, Date)>,
    ) -> IngestResult<SourceSnapshot> {
        let mut pages = self.snapshots_at(source, cut)?;
        let last = pages.pop().ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_NO_SNAPSHOT,
                format!(
                    "source {source:?} has no CAS mirror snapshot known at {}",
                    cut.to_rfc3339()
                ),
            )
            .with_arg("<src>", source)
        })?;
        // snapshots_at is ordered by knowledge time and then by insertion
        // sequence, as is the agent's view of the published catalog.
        let start = pages.partition_point(|p| p.known_from_secs < last.known_from_secs);
        if start != pages.len() {
            let expired: BTreeSet<_> = self
                .all_expiries()?
                .into_iter()
                .map(|e| e.cas_digest)
                .collect();
            for page in pages.into_iter().skip(start) {
                if !page.effective_status().is_readable() || expired.contains(&page.cas_digest) {
                    return Ok(page);
                }
                if let Some((days, as_of)) = freshness {
                    page.check_staleness(days, as_of)?;
                }
            }
        }
        Ok(last)
    }

    /// Read the verified raw bytes for a specific snapshot, enforcing:
    /// - `INV-TWIN-8` (non-readable `FetchStatus` refused with `REF-256` / `REF-254` / `REF-257`);
    /// - retention expiry (`Expired` → `FWASTE-REF-511`, never a cache hit);
    /// - CAS integrity re-hashing (`FWASTE-REF-530` on tamper or missing object) and raw SHA-256 equality.
    pub fn read_payload(&self, snap: &SourceSnapshot) -> IngestResult<Vec<u8>> {
        if let Some(refusal) = snap.effective_status().refusal_on_read(&snap.source) {
            return Err(refusal
                .with_evidence(format!("snapshot={}", snap.id))
                .into());
        }
        self.check_retention(snap)?;
        Self::verified_payload(&self.root, snap)
    }

    fn check_retention(&self, snap: &SourceSnapshot) -> IngestResult<()> {
        if let Some(exp) = self.expiry_for(&snap.cas_digest)? {
            return Err(IngestRefusal::new(
                codes::REF_EXPIRED,
                format!(
                    "snapshot {} payload {} is Expired under retention authority {:?} ({})",
                    snap.id, snap.cas_digest, exp.authority, exp.reason
                ),
            )
            .into());
        }
        Ok(())
    }

    // Match the offline stage's file checks before following a path or reading
    // an unexpectedly large object into memory.
    fn object_present(root: &Path, reference: &CasRef) -> IngestResult<bool> {
        let path = Cas::at(root).object_path(&reference.digest);
        let invalid = || {
            IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "missing, linked or invalid object {}. Restore the verified capture.",
                    reference.digest
                ),
            )
        };
        let mut parent = root.to_path_buf();
        for component in ["cas", "objects", &reference.digest.hex()[..2]] {
            parent.push(component);
            match parent.symlink_metadata() {
                Ok(meta) if meta.is_dir() => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
                _ => return Err(invalid().into()),
            }
        }
        let meta = match path.symlink_metadata() {
            Ok(meta) if meta.is_file() && meta.len() == reference.len => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            _ => return Err(invalid().into()),
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() != 1 {
                return Err(invalid().into());
            }
        }
        Ok(true)
    }

    fn verified_payload(root: &Path, snap: &SourceSnapshot) -> IngestResult<Vec<u8>> {
        let digest = Digest::parse(&snap.cas_digest)
            .map_err(|e| IngestError::Io(format!("bad cas_digest {:?}: {e}", snap.cas_digest)))?;
        let cas_ref = CasRef {
            digest,
            kind: CAS_KIND.to_string(),
            len: snap.byte_len,
        };
        if !Self::object_present(root, &cas_ref)? {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "missing object {}. Restore the verified capture.",
                    snap.cas_digest
                ),
            )
            .into());
        }
        let bytes = Cas::at(root)
            .get(&cas_ref, &Retention::default())
            .map_err(IngestError::from_ledger)?;
        let actual_sha = raw_sha256_hex(&bytes);
        if actual_sha != snap.payload_sha256 {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "snapshot {} payload SHA-256 mismatch: expected {}, got {actual_sha}",
                    snap.id, snap.payload_sha256
                ),
            )
            .into());
        }
        Ok(bytes)
    }

    /// Read a particular response, even when several pages share a source and cut.
    /// A foreign or future id is indistinguishable from an absent one.
    pub fn read_snapshot_at(
        &self,
        source: &str,
        id: &str,
        cut: KnownAtCut,
    ) -> IngestResult<(SourceSnapshot, Vec<u8>)> {
        self.read_at(source, Some(id), cut, None)
    }

    /// Read the latest snapshot + verified raw bytes for `source` at `cut` (`INV-TWIN-6` + `INV-TWIN-8`).
    pub fn read_latest_at(
        &self,
        source: &str,
        cut: KnownAtCut,
    ) -> IngestResult<(SourceSnapshot, Vec<u8>)> {
        self.read_at(source, None, cut, None)
    }

    /// A source read applies the requested age limit to all the pages sharing
    /// the latest cut. An explicit page read applies it to the selected id.
    pub fn read_at(
        &self,
        source: &str,
        id: Option<&str>,
        cut: KnownAtCut,
        freshness: Option<(u32, Date)>,
    ) -> IngestResult<(SourceSnapshot, Vec<u8>)> {
        let snap = match id {
            Some(id) => self
                .snapshot_by_id(id, cut)?
                .filter(|snap| snap.source == source)
                .ok_or_else(|| {
                    IngestRefusal::new(
                        codes::REF_NO_SNAPSHOT,
                        format!(
                            "snapshot {id:?} unavailable for {source:?} at {}",
                            cut.to_rfc3339()
                        ),
                    )
                    .with_arg("<src>", source)
                })?,
            None => self.latest_page(source, cut, freshness)?,
        };
        let bytes = self.read_payload(&snap)?;
        if let Some((days, as_of)) = freshness {
            snap.check_staleness(days, as_of)?;
        }
        Ok((snap, bytes))
    }

    /// List open quarantine tasks known at or before `cut`.
    pub fn quarantine_tasks_at(&self, cut: KnownAtCut) -> IngestResult<Vec<QuarantineTask>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT task_id, snapshot_id, source, status, detail, opened_at, opened_at_secs
                 FROM quarantine_tasks
                 WHERE opened_at_secs <= ?1
                 ORDER BY opened_at_secs ASC, task_id ASC",
            )
            .map_err(|e| db_err("prepare quarantine_tasks", e))?;
        let rows = stmt
            .query_map(params![cut.unix_seconds()], |row| {
                let status_s: String = row.get(3)?;
                let task_id: String = row.get(0)?;
                let snapshot_id: String = row.get(1)?;
                let source: String = row.get(2)?;
                let detail: String = row.get(4)?;
                let opened_at: String = row.get(5)?;
                let opened_at_secs: i64 = row.get(6)?;
                Ok((
                    task_id,
                    snapshot_id,
                    source,
                    status_s,
                    detail,
                    opened_at,
                    opened_at_secs,
                ))
            })
            .map_err(|e| db_err("query quarantine_tasks", e))?;
        let mut out = Vec::new();
        for r in rows {
            let (task_id, snapshot_id, source, status_s, detail, opened_at, opened_at_secs) =
                r.map_err(|e| db_err("read quarantine row", e))?;
            let status = FetchStatus::parse(&status_s).map_err(|_| {
                IngestError::Io(format!(
                    "corrupted quarantine_tasks status {status_s:?} for task {task_id}"
                ))
            })?;
            out.push(QuarantineTask {
                task_id,
                snapshot_id,
                source,
                status,
                detail,
                opened_at,
                opened_at_secs,
            });
        }
        Ok(out)
    }

    /// Record an authorized payload expiry and remove the CAS bytes on disk (GATE-DATA-05; review A15).
    ///
    /// Idempotent when `cas_digest` is already expired. Subsequent reads see an explicit `Expired` refusal
    /// (`FWASTE-REF-511`), never a cache hit.
    pub fn expire_payload(
        &self,
        cas_digest: &str,
        authority: &str,
        reason: &str,
        at: TxTime,
    ) -> IngestResult<PayloadExpiry> {
        if authority.trim().is_empty() || reason.trim().is_empty() {
            return Err(IngestError::Usage(
                "authorized payload expiry requires non-empty authority and reason".into(),
            ));
        }
        let digest = Digest::parse(cas_digest)
            .map_err(|e| IngestError::Usage(format!("invalid cas_digest {cas_digest:?}: {e}")))?;
        if let Some(existing) = self.expiry_for(cas_digest)? {
            let obj_path = self.cas.object_path(&digest);
            if obj_path.is_file() {
                fs::remove_file(&obj_path).map_err(|e| io_err(&obj_path, e))?;
            }
            return Ok(existing);
        }
        let exp = PayloadExpiry {
            cas_digest: cas_digest.to_string(),
            authority: authority.to_string(),
            reason: reason.to_string(),
            expired_at: at
                .to_rfc3339()
                .ok_or_else(|| IngestError::Usage("expired_at out of range".into()))?,
            expired_at_secs: at.unix_seconds(),
        };
        self.insert_expiry_row(&exp)?;
        append_jsonl(&self.root.join(EXPIRIES_LOG), &exp)?;

        let obj_path = self.cas.object_path(&digest);
        if obj_path.is_file() {
            fs::remove_file(&obj_path).map_err(|e| io_err(&obj_path, e))?;
        }
        Ok(exp)
    }

    /// Look up whether a CAS payload has been explicitly expired.
    pub fn expiry_for(&self, cas_digest: &str) -> IngestResult<Option<PayloadExpiry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT cas_digest, authority, reason, expired_at, expired_at_secs
                 FROM payload_expiries
                 WHERE cas_digest = ?1",
            )
            .map_err(|e| db_err("prepare expiry_for", e))?;
        stmt.query_row(params![cas_digest], |row| {
            Ok(PayloadExpiry {
                cas_digest: row.get(0)?,
                authority: row.get(1)?,
                reason: row.get(2)?,
                expired_at: row.get(3)?,
                expired_at_secs: row.get(4)?,
            })
        })
        .optional()
        .map_err(|e| db_err("query expiry_for", e))
    }

    /// Record a tenant/export retention lease.
    pub fn register_export_lease(&self, lease: &ExportLease) -> IngestResult<()> {
        append_jsonl(&self.root.join(LEASES_LOG), lease)
    }

    /// Look up `lease_id` and verify it has not expired at `now` (`GATE-DATA-05` -> `FWASTE-REF-511`).
    pub fn verify_export_lease(&self, lease_id: &str, now: TxTime) -> IngestResult<ExportLease> {
        let leases: Vec<ExportLease> = read_jsonl(&self.root.join(LEASES_LOG))?;
        let lease = leases
            .into_iter()
            .rev()
            .find(|l| l.lease_id == lease_id)
            .ok_or_else(|| {
                IngestRefusal::new(
                    codes::REF_EXPIRED,
                    format!("export retention lease {lease_id:?} not found or expired"),
                )
            })?;
        lease.check_valid_at(now)?;
        Ok(lease)
    }

    /// List all recorded payload expiries in deterministic `cas_digest` order from `fsqlite`.
    pub fn all_expiries(&self) -> IngestResult<Vec<PayloadExpiry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT cas_digest, authority, reason, expired_at, expired_at_secs
                 FROM payload_expiries
                 ORDER BY cas_digest ASC",
            )
            .map_err(|e| db_err("prepare all_expiries", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PayloadExpiry {
                    cas_digest: row.get(0)?,
                    authority: row.get(1)?,
                    reason: row.get(2)?,
                    expired_at: row.get(3)?,
                    expired_at_secs: row.get(4)?,
                })
            })
            .map_err(|e| db_err("query all_expiries", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| db_err("read expiry row", e))?);
        }
        Ok(out)
    }

    /// Compute the deterministic committed-prefix digest over all snapshots + expiries in `fsqlite` order.
    pub fn prefix_digest(&self) -> IngestResult<String> {
        let cut = KnownAtCut::from_unix_seconds(i64::MAX);
        let snaps = self.all_snapshots_at(cut)?;
        let expiries = self.all_expiries()?;
        Self::prefix_of(&snaps, &expiries)
    }

    fn prefix_of(snaps: &[SourceSnapshot], expiries: &[PayloadExpiry]) -> IngestResult<String> {
        let mut h = Sha256::new();
        h.update(b"fwaste\0mirror_prefix\0v1\0");
        for s in snaps {
            let bytes = to_canonical_bytes(s)
                .map_err(|e| IngestError::Io(format!("canonical snapshot: {e}")))?;
            h.update(&bytes);
            h.update(*b"\n");
        }
        h.update(b"--expiries--\n");
        for e in expiries {
            let bytes = to_canonical_bytes(e)
                .map_err(|err| IngestError::Io(format!("canonical expiry: {err}")))?;
            h.update(&bytes);
            h.update(*b"\n");
        }
        Ok(format!("sha256:{:x}", h.finalize()))
    }

    /// Write a portable, manifest-checked backup of the mirror (CAS objects + JSONL logs) to `dest`.
    ///
    /// If `lease` is provided, checks the retention lease at `now` first (`GATE-DATA-05`: expired lease → `REF-511`).
    pub fn backup(
        &self,
        dest: &Path,
        lease: Option<&ExportLease>,
        now: TxTime,
    ) -> IngestResult<String> {
        Ok(self.backup_with_receipt(dest, lease, now)?.prefix_digest)
    }

    /// Write the backup and return commitments to both the index and the exact files.
    pub fn backup_with_receipt(
        &self,
        dest: &Path,
        lease: Option<&ExportLease>,
        now: TxTime,
    ) -> IngestResult<BackupReceipt> {
        if let Some(l) = lease {
            l.check_valid_at(now)?;
        }
        // The CAS may already contain the rest of a staged archive, or bytes
        // from a failed import. Only committed rows authorize a backup copy.
        let logs = backup_logs(&self.root, None)?;
        let records = BackupRecords::decode(&logs)?;
        let prefix = Self::prefix_of(&records.snapshots, &records.expiries)?;
        let cut = KnownAtCut::from_unix_seconds(i64::MAX);
        if prefix != self.prefix_digest()? || records.tasks != self.quarantine_tasks_at(cut)? {
            return Err(backup_mismatch("mirror logs differ from committed rows"));
        }
        let objects = records.live_objects()?;
        fresh_directory(dest)?;

        let mut manifest_lines: Vec<String> = Vec::new();

        for (name, bytes) in &logs {
            write_new(&dest.join(name), bytes)?;
            manifest_lines.push(format!("{}  {name}", raw_sha256_hex(bytes)));
        }

        for (rel, snap) in objects {
            // A failed fetch is still committed evidence, never a successful data read.
            self.check_retention(snap)?;
            let bytes = Self::verified_payload(&self.root, snap)?;
            let dst = dest.join(&rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
            }
            write_new(&dst, &bytes)?;
            manifest_lines.push(format!("{}  {rel}", snap.payload_sha256));
        }
        if prefix != self.prefix_digest()? || logs != backup_logs(&self.root, None)? {
            return Err(backup_mismatch("mirror changed while copying the backup"));
        }

        manifest_lines.sort();
        let manifest_path = dest.join("MANIFEST.sha256");
        let manifest_text = if manifest_lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", manifest_lines.join("\n"))
        };
        write_new(&manifest_path, manifest_text.as_bytes())?;
        Ok(BackupReceipt {
            prefix_digest: prefix,
            manifest_digest: format!("sha256:{}", raw_sha256_hex(manifest_text.as_bytes())),
        })
    }

    /// Rebuild a brand-new mirror store at `target` strictly from `backup_dir` (never reading the original
    /// `mirror.db`), verify every manifest file, replay every snapshot & expiry into a fresh `fsqlite` database,
    /// re-hash every non-expired payload, and prove the rebuilt committed prefix matches `expected_prefix`
    /// (`GATE-DATA-05`).
    pub fn restore_drill(
        backup_dir: &Path,
        target_dir: &Path,
        expected_prefix: Option<&str>,
    ) -> IngestResult<(MirrorStore, RestoreDrillReport)> {
        Self::restore_drill_with_manifest(backup_dir, target_dir, expected_prefix, None)
    }

    /// Check the saved manifest digest against the same bytes used to verify the replay.
    pub fn restore_drill_with_manifest(
        backup_dir: &Path,
        target_dir: &Path,
        expected_prefix: Option<&str>,
        expected_manifest: Option<&str>,
    ) -> IngestResult<(MirrorStore, RestoreDrillReport)> {
        // Validate the input, including the caller's commitment, before opening a target.
        let records = BackupRecords::verify(backup_dir, expected_manifest)?;
        let backup_prefix = Self::prefix_of(&records.snapshots, &records.expiries)?;
        if let Some(expected) = expected_prefix
            && expected != backup_prefix
        {
            return Err(backup_mismatch(format!(
                "backup prefix mismatch: expected {expected}, got {backup_prefix}"
            )));
        }

        // Open a fresh target only after the complete preflight.
        fresh_directory(target_dir)?;
        let restored = MirrorStore::open(target_dir)?;

        // Replay expiries first so expired payloads are known.
        for exp in &records.expiries {
            restored.insert_expiry_row(exp)?;
            append_jsonl(&target_dir.join(EXPIRIES_LOG), exp)?;
        }

        // Verify again at copy time, once per shared object. Counts are per snapshot.
        let mut copied = BTreeSet::new();
        let mut payloads_verified = 0u64;
        let mut payloads_expired = 0u64;
        for snap in &records.snapshots {
            if restored.expiry_for(&snap.cas_digest)?.is_some() {
                payloads_expired += 1;
            } else {
                if copied.insert(&snap.cas_digest) {
                    let bytes = Self::verified_payload(backup_dir, snap)?;
                    let stored = restored
                        .cas
                        .put(CAS_KIND, &bytes)
                        .map_err(IngestError::from_ledger)?;
                    if stored.digest.to_string() != snap.cas_digest {
                        return Err(backup_mismatch(format!(
                            "restored CAS digest mismatch for {}",
                            snap.id
                        )));
                    }
                }
                payloads_verified += 1;
            }
            restored.insert_snapshot_row(snap)?;
            append_jsonl(&target_dir.join(SNAPSHOTS_LOG), snap)?;
        }

        // Replay quarantine tasks and export retention leases.
        for task in &records.tasks {
            restored.insert_quarantine_row(task)?;
            append_jsonl(&target_dir.join(QUARANTINE_LOG), task)?;
        }
        for lease in &records.leases {
            append_jsonl(&target_dir.join(LEASES_LOG), lease)?;
        }

        let restored_prefix = restored.prefix_digest()?;
        let prefix_matches = restored_prefix == backup_prefix;

        if !prefix_matches {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "restore drill prefix mismatch: expected {backup_prefix}, got {restored_prefix}"
                ),
            )
            .into());
        }

        let report = RestoreDrillReport {
            backup_prefix_digest: backup_prefix,
            restored_prefix_digest: restored_prefix,
            snapshots_replayed: records.snapshots.len() as u64,
            payloads_verified,
            payloads_expired,
            quarantine_tasks_replayed: records.tasks.len() as u64,
            prefix_matches,
        };
        Ok((restored, report))
    }
}

fn backup_mismatch(message: impl Into<String>) -> IngestError {
    IngestRefusal::new(codes::REF_CAS_MISMATCH, message).into()
}

fn fresh_directory(path: &Path) -> IngestResult<()> {
    fs::create_dir_all(path).map_err(|e| io_err(path, e))?;
    if !path
        .symlink_metadata()
        .map_err(|e| io_err(path, e))?
        .is_dir()
        || fs::read_dir(path)
            .map_err(|e| io_err(path, e))?
            .next()
            .is_some()
    {
        return Err(IngestError::Usage(
            "choose a fresh empty directory for the backup or restore".into(),
        ));
    }
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> IngestResult<()> {
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| io_err(path, e))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| io_err(path, e))
}

fn object_name(snap: &SourceSnapshot) -> IngestResult<String> {
    let digest = Digest::parse(&snap.cas_digest)
        .map_err(|_| backup_mismatch(format!("invalid object address for {}", snap.id)))?;
    let h = digest.hex();
    Ok(format!("cas/objects/{}/{}", &h[..2], &h[2..]))
}

// Only fixed names at the backup root. Manifest strings are comparison keys,
// never filesystem paths.
fn read_member(root: &Path, name: &str) -> IngestResult<Vec<u8>> {
    let invalid = || backup_mismatch(format!("missing, linked or invalid backup member {name}"));
    if !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(invalid());
    }
    let path = root.join(name);
    let meta = path.symlink_metadata().map_err(|_| invalid())?;
    if !meta.is_file() {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return Err(invalid());
        }
    }
    fs::read(path).map_err(|_| invalid())
}

type BackupLogs = BTreeMap<&'static str, Vec<u8>>;

fn backup_logs(
    root: &Path,
    mut manifest: Option<&mut BTreeMap<&str, &str>>,
) -> IngestResult<BackupLogs> {
    let mut logs = BTreeMap::new();
    for name in [SNAPSHOTS_LOG, EXPIRIES_LOG, QUARANTINE_LOG, LEASES_LOG] {
        match root.join(name).symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(io_err(&root.join(name), e)),
            Ok(_) => {}
        }
        let bytes = read_member(root, name)?;
        if let Some(entries) = &mut manifest
            && entries.remove(name) != Some(raw_sha256_hex(&bytes).as_str())
        {
            return Err(backup_mismatch(format!("unlisted or changed log {name}")));
        }
        logs.insert(name, bytes);
    }
    Ok(logs)
}

struct BackupRecords {
    snapshots: Vec<SourceSnapshot>,
    expiries: Vec<PayloadExpiry>,
    tasks: Vec<QuarantineTask>,
    leases: Vec<ExportLease>,
}

impl BackupRecords {
    // Decode the same bytes we verified. Expiry and task queries have a
    // deterministic order independent of the order of their append logs.
    fn decode(logs: &BackupLogs) -> IngestResult<Self> {
        fn rows<T: for<'de> Deserialize<'de>>(
            logs: &BackupLogs,
            name: &str,
        ) -> IngestResult<Vec<T>> {
            decode_jsonl(
                Path::new(name),
                logs.get(name).map_or(&[][..], Vec::as_slice),
            )
            .map_err(|_| backup_mismatch(format!("malformed backup log {name}")))
        }
        let mut records = Self {
            snapshots: rows(logs, SNAPSHOTS_LOG)?,
            expiries: rows(logs, EXPIRIES_LOG)?,
            tasks: rows(logs, QUARANTINE_LOG)?,
            leases: rows(logs, LEASES_LOG)?,
        };
        records
            .expiries
            .sort_by(|a, b| a.cas_digest.cmp(&b.cas_digest));
        records.tasks.sort_by(|a, b| {
            a.opened_at_secs
                .cmp(&b.opened_at_secs)
                .then(a.task_id.cmp(&b.task_id))
        });
        for lease in &records.leases {
            if !TxTime::parse(&lease.expires_at)
                .is_ok_and(|t| t.unix_seconds() == lease.expires_at_secs)
            {
                return Err(backup_mismatch("inconsistent export lease expiry"));
            }
        }
        Ok(records)
    }

    fn live_objects(&self) -> IngestResult<BTreeMap<String, &SourceSnapshot>> {
        let mut expired = BTreeSet::new();
        for e in &self.expiries {
            if !expired.insert(&e.cas_digest)
                || Digest::parse(&e.cas_digest).is_err()
                || e.authority.trim().is_empty()
                || e.reason.trim().is_empty()
                || !TxTime::parse(&e.expired_at)
                    .is_ok_and(|t| t.unix_seconds() == e.expired_at_secs)
            {
                return Err(backup_mismatch("invalid or repeated payload expiry"));
            }
        }
        let mut objects = BTreeMap::new();
        let mut snapshots = BTreeMap::new();
        for snap in &self.snapshots {
            snap.validate()
                .map_err(|_| backup_mismatch("invalid snapshot in backup"))?;
            if snap.id
                != compute_snapshot_id(
                    &snap.source,
                    &snap.url,
                    &snap.payload_sha256,
                    &snap.valid_from,
                    &snap.known_from,
                    &snap.parser_version,
                    snap.status,
                )
                || snapshots.insert(&snap.id, snap).is_some()
            {
                return Err(backup_mismatch("invalid or repeated snapshot id in backup"));
            }
            if !expired.contains(&snap.cas_digest)
                && let Some(prior) = objects.insert(object_name(snap)?, snap)
                && (prior.payload_sha256 != snap.payload_sha256 || prior.byte_len != snap.byte_len)
            {
                return Err(backup_mismatch(
                    "inconsistent references to a shared object",
                ));
            }
        }
        // A missing quarantine log must not make failed fetches disappear
        // from the operator's queue, even if the manifest also lost its entry.
        snapshots.retain(|_, snap| snap.status != FetchStatus::Admitted);
        for task in &self.tasks {
            let Some(snap) = snapshots.remove(&task.snapshot_id) else {
                return Err(backup_mismatch("unexpected or repeated quarantine task"));
            };
            if task.task_id != snap.id.replacen("snap:", "qtask:", 1)
                || task.status != snap.status
                || task.source != snap.source
                || task.opened_at_secs != snap.known_from_secs
                || task.opened_at != snap.known_from
            {
                return Err(backup_mismatch("quarantine task differs from its snapshot"));
            }
        }
        if !snapshots.is_empty() {
            return Err(backup_mismatch("missing quarantine task"));
        }
        Ok(objects)
    }

    fn verify(root: &Path, expected_manifest: Option<&str>) -> IngestResult<Self> {
        let manifest_path = root.join("MANIFEST.sha256");
        if let Err(e) = manifest_path.symlink_metadata()
            && e.kind() == io::ErrorKind::NotFound
        {
            return Err(IngestError::Missing(format!(
                "{}: {e}",
                manifest_path.display()
            )));
        }
        let manifest = read_member(root, "MANIFEST.sha256")?;
        if let Some(expected) = expected_manifest
            && expected != format!("sha256:{}", raw_sha256_hex(&manifest))
        {
            return Err(backup_mismatch(
                "backup manifest differs from the saved digest",
            ));
        }
        let text = std::str::from_utf8(&manifest)
            .map_err(|_| backup_mismatch("invalid MANIFEST.sha256 encoding"))?;
        let mut entries = BTreeMap::new();
        for line in text.lines() {
            let (hash, name) = line
                .split_once("  ")
                .ok_or_else(|| backup_mismatch("malformed MANIFEST.sha256 entry"))?;
            if entries.insert(name, hash).is_some() {
                return Err(backup_mismatch("repeated MANIFEST.sha256 entry"));
            }
        }
        let logs = backup_logs(root, Some(&mut entries))?;
        let records = Self::decode(&logs)?;
        let objects = records.live_objects()?;
        for (name, snap) in objects {
            if entries.remove(name.as_str()) != Some(snap.payload_sha256.as_str()) {
                return Err(backup_mismatch(format!(
                    "missing or changed object entry for {}",
                    snap.id
                )));
            }
            MirrorStore::verified_payload(root, snap)?;
        }
        if !entries.is_empty() {
            return Err(backup_mismatch(
                "unexpected or missing file in MANIFEST.sha256",
            ));
        }
        Ok(records)
    }
}

fn row_to_snapshot(
    row: &fsqlite::blocking::Row<'_>,
) -> Result<IngestResult<SourceSnapshot>, fsqlite::blocking::Error> {
    let id: String = row.get(0)?;
    let source: String = row.get(1)?;
    let url: String = row.get(2)?;
    let retrieval_time: String = row.get(3)?;
    let http_status: Option<i64> = row.get(4)?;
    let headers_json: String = row.get(5)?;
    let payload_sha256: String = row.get(6)?;
    let cas_digest: String = row.get(7)?;
    let byte_len: i64 = row.get(8)?;
    let tier_s: String = row.get(9)?;
    let rights_ref: String = row.get(10)?;
    let parser_version: String = row.get(11)?;
    let valid_from: String = row.get(12)?;
    let known_from: String = row.get(13)?;
    let known_from_secs: i64 = row.get(14)?;
    let status_s: String = row.get(15)?;
    let provenance: Option<String> = row.get(16)?;
    let baseline: i64 = row.get(17)?;

    let headers: BTreeMap<String, String> = match serde_json::from_str(&headers_json) {
        Ok(h) => h,
        Err(e) => {
            return Ok(Err(IngestError::Io(format!(
                "corrupted headers_json for snapshot {id}: {e}"
            ))));
        }
    };
    let http_status = match http_status {
        Some(v) => match u16::try_from(v) {
            Ok(code) => Some(code),
            Err(_) => {
                return Ok(Err(IngestError::Io(format!(
                    "corrupted http_status {v} for snapshot {id}"
                ))));
            }
        },
        None => None,
    };
    let byte_len = match u64::try_from(byte_len) {
        Ok(n) => n,
        Err(_) => {
            return Ok(Err(IngestError::Io(format!(
                "corrupted negative byte_len {byte_len} for snapshot {id}"
            ))));
        }
    };
    let tier = match LicenceTier::parse(&tier_s) {
        Ok(t) => t,
        Err(_) => {
            return Ok(Err(IngestError::Io(format!(
                "corrupted tier {tier_s:?} for snapshot {id}"
            ))));
        }
    };
    let status = match FetchStatus::parse(&status_s) {
        Ok(s) => s,
        Err(_) => {
            return Ok(Err(IngestError::Io(format!(
                "corrupted status {status_s:?} for snapshot {id}"
            ))));
        }
    };

    Ok(Ok(SourceSnapshot {
        id,
        source,
        url,
        retrieval_time,
        http_status,
        headers,
        payload_sha256,
        cas_digest,
        byte_len,
        tier,
        rights_ref,
        parser_version,
        valid_from,
        known_from,
        known_from_secs,
        status,
        provenance,
        baseline_immutable: baseline != 0,
    }))
}
