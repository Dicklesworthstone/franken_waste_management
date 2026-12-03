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
use crate::warc::{WarcResponse, visit_warc_responses};
use fsqlite::blocking::{Connection, OptionalExtension, params};
use fwaste_core::time::{Date, TxTime};
use fwaste_ledger::cas::{Cas, CasRef};
use fwaste_ledger::digest::Digest;
use fwaste_ledger::retention::Retention;
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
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

/// Summary returned by importing a WARC archive into the mirror.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarcImportReport {
    pub source: String,
    pub warc_path: String,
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
    let mut out = Vec::new();
    for (idx, line) in BufReader::new(f).lines().enumerate() {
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
        let cas_ref = self
            .cas
            .put(CAS_KIND, payload)
            .map_err(IngestError::from_ledger)?;
        let payload_sha256 = raw_sha256_hex(payload);
        let valid_from = input.valid_from.to_string();
        let known_from = input
            .known_from
            .to_rfc3339()
            .ok_or_else(|| IngestError::Usage("known_from timestamp out of range".into()))?;
        let known_from_secs = input.known_from.unix_seconds();

        let id = compute_snapshot_id(
            &input.source,
            &input.url,
            &payload_sha256,
            &valid_from,
            &known_from,
            &input.parser_version,
            input.status,
        );

        let snap = SourceSnapshot {
            id: id.clone(),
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
            status: input.status,
            provenance: input.provenance.clone(),
            baseline_immutable: input.baseline_immutable,
        };
        snap.validate()?;

        // Check if this snapshot id already exists in fsqlite.
        let existing: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT cas_digest, baseline_immutable FROM snapshots WHERE id = ?1",
                params![snap.id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| db_err("check existing snapshot", e))?;
        if let Some((existing_digest, _)) = existing {
            if existing_digest == snap.cas_digest {
                return Ok(snap);
            }
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "snapshot {} already exists with cas_digest {existing_digest}, cannot replace with {}",
                    snap.id, snap.cas_digest
                ),
            )
            .into());
        }

        // INV-P13: Reject backdated knowledge for the same source (`known_from < latest known_from`).
        let max_known: Option<i64> = self
            .conn
            .query_row(
                "SELECT MAX(known_from_secs) FROM snapshots WHERE source = ?1",
                params![snap.source.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| db_err("check monotonic known_from", e))?
            .flatten();
        if let Some(prev_max) = max_known
            && snap.known_from_secs < prev_max
        {
            return Err(IngestRefusal::new(
                codes::REF_BACKDATED_KNOWLEDGE,
                format!(
                    "backdated knowledge rejected for source {:?}: known_from_secs {} < latest committed {prev_max} (INV-P13)",
                    snap.source, snap.known_from_secs
                ),
            )
            .into());
        }

        self.insert_snapshot_row(&snap)?;
        append_jsonl(&self.root.join(SNAPSHOTS_LOG), &snap)?;

        // ADR-DATA-04: every non-Admitted fetch opens a typed task.
        if snap.status != FetchStatus::Admitted {
            let detail = input.quarantine_detail.clone().unwrap_or_else(|| {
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
        let mut snapshot_ids = Vec::new();
        let mut total_bytes = 0u64;
        let warc_name = warc_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| warc_path.display().to_string());

        visit_warc_responses(warc_path, |resp: WarcResponse| {
            let status = match resp.http_status {
                Some(200..=299) => FetchStatus::Admitted,
                _ => FetchStatus::FetchFailed,
            };
            let retrieval_time = if resp.warc_date.is_empty() {
                known_from
                    .to_rfc3339()
                    .unwrap_or_else(|| "1970-01-01T00:00:00Z".into())
            } else {
                resp.warc_date.clone()
            };
            let prov = match &resp.warc_record_id {
                Some(rid) => format!("warc:{warc_name}#{rid}"),
                None => format!("warc:{warc_name}"),
            };
            let input = SnapshotInput {
                source: source.to_string(),
                url: resp.target_uri,
                retrieval_time,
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
            let snap = self.put_snapshot(&input, &resp.body)?;
            total_bytes += snap.byte_len;
            snapshot_ids.push(snap.id);
            Ok(())
        })?;

        Ok(WarcImportReport {
            source: source.to_string(),
            warc_path: warc_path.display().to_string(),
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
            out.push(row.map_err(|e| db_err("read snapshot row", e))?);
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
            out.push(row.map_err(|e| db_err("read snapshot row", e))?);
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
            .map_err(|e| db_err("query snapshot_by_id", e))
    }

    /// Return the latest snapshot for `source` as known at `cut`, refusing with `FWASTE-REF-253` if no snapshot
    /// exists yet at that cut.
    pub fn latest_snapshot_at(
        &self,
        source: &str,
        cut: KnownAtCut,
    ) -> IngestResult<SourceSnapshot> {
        let snaps = self.snapshots_at(source, cut)?;
        snaps.into_iter().last().ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_NO_SNAPSHOT,
                format!(
                    "source {source:?} has no CAS mirror snapshot known at {}",
                    cut.to_rfc3339()
                ),
            )
            .with_arg("<src>", source)
            .into()
        })
    }

    /// Read the verified raw bytes for a specific snapshot, enforcing:
    /// - `INV-TWIN-8` (non-readable `FetchStatus` refused with `REF-256` / `REF-254` / `REF-257`);
    /// - retention expiry (`Expired` → `FWASTE-REF-511`, never a cache hit);
    /// - CAS integrity re-hashing (`FWASTE-REF-530` on tamper or missing object) and raw SHA-256 equality.
    pub fn read_payload(&self, snap: &SourceSnapshot) -> IngestResult<Vec<u8>> {
        if let Some(refusal) = snap.status.refusal_on_read(&snap.source) {
            return Err(refusal.into());
        }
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
        let digest = Digest::parse(&snap.cas_digest)
            .map_err(|e| IngestError::Io(format!("bad cas_digest {:?}: {e}", snap.cas_digest)))?;
        let cas_ref = CasRef {
            digest,
            kind: CAS_KIND.to_string(),
            len: snap.byte_len,
        };
        let bytes = self
            .cas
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

    /// Read the latest snapshot + verified raw bytes for `source` at `cut` (`INV-TWIN-6` + `INV-TWIN-8`).
    pub fn read_latest_at(
        &self,
        source: &str,
        cut: KnownAtCut,
    ) -> IngestResult<(SourceSnapshot, Vec<u8>)> {
        let snap = self.latest_snapshot_at(source, cut)?;
        let bytes = self.read_payload(&snap)?;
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
                let status =
                    FetchStatus::parse(&status_s).unwrap_or(FetchStatus::ParserIncompatible);
                Ok(QuarantineTask {
                    task_id: row.get(0)?,
                    snapshot_id: row.get(1)?,
                    source: row.get(2)?,
                    status,
                    detail: row.get(4)?,
                    opened_at: row.get(5)?,
                    opened_at_secs: row.get(6)?,
                })
            })
            .map_err(|e| db_err("query quarantine_tasks", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| db_err("read quarantine row", e))?);
        }
        Ok(out)
    }

    /// Record an authorized payload expiry and remove the CAS bytes on disk (GATE-DATA-05; review A15).
    ///
    /// Subsequent reads see an explicit `Expired` refusal (`FWASTE-REF-511`), never a cache hit.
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

    /// Compute the deterministic committed-prefix digest over all snapshots + expiries in `fsqlite` order.
    pub fn prefix_digest(&self) -> IngestResult<String> {
        let cut = KnownAtCut::from_unix_seconds(i64::MAX);
        let snaps = self.all_snapshots_at(cut)?;
        let expiries: Vec<PayloadExpiry> = read_jsonl(&self.root.join(EXPIRIES_LOG))?;
        let mut h = Sha256::new();
        h.update(b"fwaste\0mirror_prefix\0v1\0");
        for s in &snaps {
            let bytes = to_canonical_bytes(s)
                .map_err(|e| IngestError::Io(format!("canonical snapshot: {e}")))?;
            h.update(&bytes);
            h.update(*b"\n");
        }
        h.update(b"--expiries--\n");
        for e in &expiries {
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
        if let Some(l) = lease {
            l.check_valid_at(now)?;
        }
        fs::create_dir_all(dest).map_err(|e| io_err(dest, e))?;

        let mut manifest_lines: Vec<String> = Vec::new();

        // Copy append-only logs.
        for name in [SNAPSHOTS_LOG, EXPIRIES_LOG, QUARANTINE_LOG, LEASES_LOG] {
            let src = self.root.join(name);
            if src.is_file() {
                let dst = dest.join(name);
                let bytes = fs::read(&src).map_err(|e| io_err(&src, e))?;
                fs::write(&dst, &bytes).map_err(|e| io_err(&dst, e))?;
                manifest_lines.push(format!("{}  {name}", raw_sha256_hex(&bytes)));
            }
        }

        // Copy all non-expired CAS objects.
        let objects = self.cas.list().map_err(IngestError::from_ledger)?;
        for d in objects {
            let h = d.hex();
            let rel = format!("cas/objects/{}/{}", &h[..2], &h[2..]);
            let src = self.root.join(&rel);
            let dst = dest.join(&rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
            }
            let bytes = fs::read(&src).map_err(|e| io_err(&src, e))?;
            fs::write(&dst, &bytes).map_err(|e| io_err(&dst, e))?;
            manifest_lines.push(format!("{}  {rel}", raw_sha256_hex(&bytes)));
        }

        manifest_lines.sort();
        let manifest_path = dest.join("MANIFEST.sha256");
        let manifest_text = if manifest_lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", manifest_lines.join("\n"))
        };
        fs::write(&manifest_path, manifest_text.as_bytes())
            .map_err(|e| io_err(&manifest_path, e))?;
        self.prefix_digest()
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
        // 1. Verify MANIFEST.sha256 in backup_dir.
        let manifest_path = backup_dir.join("MANIFEST.sha256");
        let manifest_str = fs::read_to_string(&manifest_path)
            .map_err(|e| IngestError::Missing(format!("{}: {e}", manifest_path.display())))?;
        for (idx, line) in manifest_str.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let Some((want_hex, rel)) = line.split_once("  ") else {
                return Err(IngestRefusal::new(
                    codes::REF_CAS_MISMATCH,
                    format!("malformed MANIFEST.sha256 line {}", idx + 1),
                )
                .into());
            };
            let file_path = backup_dir.join(rel);
            let bytes = fs::read(&file_path).map_err(|_| {
                IngestRefusal::new(
                    codes::REF_CAS_MISMATCH,
                    format!("backup file missing from manifest: {rel}"),
                )
            })?;
            let got_hex = raw_sha256_hex(&bytes);
            if got_hex != want_hex {
                return Err(IngestRefusal::new(
                    codes::REF_CAS_MISMATCH,
                    format!(
                        "backup file {rel} digest mismatch: expected {want_hex}, got {got_hex}"
                    ),
                )
                .into());
            }
        }

        // 2. Open fresh target MirrorStore (brand-new fsqlite mirror.db + CAS).
        let restored = MirrorStore::open(target_dir)?;

        // 3. Replay expiries first so expired payloads are known.
        let expiries: Vec<PayloadExpiry> = read_jsonl(&backup_dir.join(EXPIRIES_LOG))?;
        for exp in &expiries {
            restored.insert_expiry_row(exp)?;
            append_jsonl(&target_dir.join(EXPIRIES_LOG), exp)?;
        }

        // 4. Replay snapshots and restore CAS payloads (skipping explicitly expired payloads).
        let snapshots: Vec<SourceSnapshot> = read_jsonl(&backup_dir.join(SNAPSHOTS_LOG))?;
        let mut payloads_verified = 0u64;
        let mut payloads_expired = 0u64;
        for snap in &snapshots {
            snap.validate()?;
            if restored.expiry_for(&snap.cas_digest)?.is_some() {
                payloads_expired += 1;
            } else {
                let d = Digest::parse(&snap.cas_digest).map_err(|e| {
                    IngestError::Io(format!("invalid cas_digest {}: {e}", snap.cas_digest))
                })?;
                let h = d.hex();
                let src_obj = backup_dir.join("cas/objects").join(&h[..2]).join(&h[2..]);
                let bytes = fs::read(&src_obj).map_err(|_| {
                    IngestRefusal::new(
                        codes::REF_CAS_MISMATCH,
                        format!("backup missing non-expired CAS object {}", snap.cas_digest),
                    )
                })?;
                let stored = restored
                    .cas
                    .put(CAS_KIND, &bytes)
                    .map_err(IngestError::from_ledger)?;
                if stored.digest.to_string() != snap.cas_digest
                    || raw_sha256_hex(&bytes) != snap.payload_sha256
                {
                    return Err(IngestRefusal::new(
                        codes::REF_CAS_MISMATCH,
                        format!("restored CAS digest mismatch for snapshot {}", snap.id),
                    )
                    .into());
                }
                payloads_verified += 1;
            }
            restored.insert_snapshot_row(snap)?;
            append_jsonl(&target_dir.join(SNAPSHOTS_LOG), snap)?;
        }

        // 5. Replay quarantine tasks.
        let tasks: Vec<QuarantineTask> = read_jsonl(&backup_dir.join(QUARANTINE_LOG))?;
        for task in &tasks {
            restored.insert_quarantine_row(task)?;
            append_jsonl(&target_dir.join(QUARANTINE_LOG), task)?;
        }

        let restored_prefix = restored.prefix_digest()?;
        let backup_prefix = expected_prefix
            .map(str::to_string)
            .unwrap_or_else(|| restored_prefix.clone());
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
            snapshots_replayed: snapshots.len() as u64,
            payloads_verified,
            payloads_expired,
            quarantine_tasks_replayed: tasks.len() as u64,
            prefix_matches,
        };
        Ok((restored, report))
    }
}

fn row_to_snapshot(
    row: &fsqlite::blocking::Row<'_>,
) -> Result<SourceSnapshot, fsqlite::blocking::Error> {
    let headers_json: String = row.get(5)?;
    let headers: BTreeMap<String, String> = serde_json::from_str(&headers_json).unwrap_or_default();
    let http_status: Option<i64> = row.get(4)?;
    let byte_len: i64 = row.get(8)?;
    let tier_s: String = row.get(9)?;
    let status_s: String = row.get(15)?;
    let baseline: i64 = row.get(17)?;
    Ok(SourceSnapshot {
        id: row.get(0)?,
        source: row.get(1)?,
        url: row.get(2)?,
        retrieval_time: row.get(3)?,
        http_status: http_status.and_then(|v| u16::try_from(v).ok()),
        headers,
        payload_sha256: row.get(6)?,
        cas_digest: row.get(7)?,
        byte_len: u64::try_from(byte_len).unwrap_or(0),
        tier: LicenceTier::parse(&tier_s).unwrap_or(LicenceTier::T3),
        rights_ref: row.get(10)?,
        parser_version: row.get(11)?,
        valid_from: row.get(12)?,
        known_from: row.get(13)?,
        known_from_secs: row.get(14)?,
        status: FetchStatus::parse(&status_s).unwrap_or(FetchStatus::ParserIncompatible),
        provenance: row.get(16)?,
        baseline_immutable: baseline != 0,
    })
}
