//! The content-addressed store (ADR-LEDGER-01) and step 1 of the admission protocol (ADR-LEDGER-06): an
//! immutable payload is written to a temporary file, synced, renamed into place and its directory synced, so it
//! is durable before any commit record can name it.
//!
//! Layout: `<ledger>/cas/objects/<first two hex digits>/<other 62>`, and `<ledger>/cas/tmp/` for writes in flight.
//! A read re-hashes the bytes (INV-LEDGER-2): a truncated or altered object is FWASTE-REF-530, an expired one
//! FWASTE-REF-511, and nothing is ever served from a cache.

use crate::digest::Digest;
use crate::error::{Fault, Faults, LedgerError, Stage, SyncEvent, io};
use crate::retention::Retention;
use fwaste_core::refusal::RefCode;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A reference to a stored payload: its address, the kind it was hashed under and its length.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CasRef {
    pub digest: Digest,
    pub kind: String,
    pub len: u64,
}

/// The CAS under one ledger directory.
#[derive(Debug, Clone)]
pub struct Cas {
    root: PathBuf,
}

static TMP: AtomicU64 = AtomicU64::new(0);

/// Sync a directory so a rename or create inside it is durable.
pub(crate) fn sync_dir(dir: &Path) -> std::io::Result<()> {
    File::open(dir)?.sync_all()
}

/// Cut an incomplete last line off an append-only log (a crash or failed write mid-append), so the next append
/// starts on a line of its own. Returns the bytes removed. Only the lease holder calls this.
pub(crate) fn truncate_torn(path: &Path) -> Result<u64, LedgerError> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(io(path.display())(e)),
    };
    let keep = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    if keep == bytes.len() {
        return Ok(0);
    }
    let f = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(io(path.display()))?;
    f.set_len(keep as u64).map_err(io(path.display()))?;
    f.sync_all().map_err(io(path.display()))?;
    Ok((bytes.len() - keep) as u64)
}

impl Cas {
    /// The writer's CAS: created if absent, with `cas/` and the ledger directory synced so the new entries are
    /// durable.
    pub fn open(ledger: &Path) -> Result<Cas, LedgerError> {
        let root = ledger.join("cas");
        for d in [root.join("objects"), root.join("tmp")] {
            fs::create_dir_all(&d).map_err(io(d.display()))?;
        }
        for d in [root.as_path(), ledger] {
            sync_dir(d).map_err(io(d.display()))?;
        }
        Ok(Cas { root })
    }

    /// A reader's view of an existing ledger's CAS; creates nothing.
    pub fn at(ledger: &Path) -> Cas {
        Cas {
            root: ledger.join("cas"),
        }
    }

    pub fn object_path(&self, d: &Digest) -> PathBuf {
        let h = d.hex();
        self.root.join("objects").join(&h[..2]).join(&h[2..])
    }

    pub fn contains(&self, d: &Digest) -> bool {
        self.object_path(d).is_file()
    }

    /// The address `bytes` would be stored at under `kind`.
    pub fn address(kind: &str, bytes: &[u8]) -> CasRef {
        CasRef {
            digest: Digest::of(kind, 1, bytes),
            kind: kind.to_string(),
            len: bytes.len() as u64,
        }
    }

    /// Store `bytes` durably (step 1 of ADR-LEDGER-06). An object already present and intact is reused; a damaged
    /// one is replaced.
    pub fn put(&self, kind: &str, bytes: &[u8]) -> Result<CasRef, LedgerError> {
        self.put_with(kind, bytes, &mut Faults::default(), true)
    }

    pub(crate) fn put_with(
        &self,
        kind: &str,
        bytes: &[u8],
        faults: &mut Faults,
        durable: bool,
    ) -> Result<CasRef, LedgerError> {
        let r = Cas::address(kind, bytes);
        let dest = self.object_path(&r.digest);
        let parent = dest.parent().expect("objects/<xx>").to_path_buf();
        let objects = self.root.join("objects");
        if fs::read(&dest).is_ok_and(|have| have == bytes) {
            // Present and intact, but perhaps left by a put that failed before its syncs: sync it again.
            if durable {
                let again = |e: std::io::Error| LedgerError::NotCommitted {
                    stage: Stage::PayloadDurable,
                    error: e.to_string(),
                };
                faults
                    .synced(SyncEvent::PayloadFile, || File::open(&dest)?.sync_all())
                    .map_err(again)?;
                faults
                    .synced(SyncEvent::PayloadShardDir, || sync_dir(&parent))
                    .map_err(again)?;
                faults
                    .synced(SyncEvent::ObjectsDir, || sync_dir(&objects))
                    .map_err(again)?;
            }
            return Ok(r);
        }
        let fail = |stage: Stage| {
            move |e: std::io::Error| LedgerError::NotCommitted {
                stage,
                error: e.to_string(),
            }
        };
        let tmp = self.root.join("tmp").join(format!(
            "{}.{}.{}",
            r.digest.hex(),
            std::process::id(),
            TMP.fetch_add(1, Ordering::Relaxed)
        ));
        let mut f = File::create(&tmp).map_err(fail(Stage::PayloadWritten))?;
        if faults.fires(Fault::DiskFull) {
            let _ = f.write_all(&bytes[..bytes.len() / 2]);
            drop(f);
            let _ = fs::remove_file(&tmp);
            return Err(fail(Stage::PayloadWritten)(std::io::Error::new(
                ErrorKind::StorageFull,
                "no space left on device (injected)",
            )));
        }
        f.write_all(bytes).map_err(fail(Stage::PayloadWritten))?;
        faults.crash_at(Stage::PayloadWritten)?;
        if durable {
            if faults.fires(Fault::PayloadSyncFails) {
                drop(f);
                let _ = fs::remove_file(&tmp);
                return Err(fail(Stage::PayloadSynced)(std::io::Error::other(
                    "fsync failed (injected)",
                )));
            }
            faults
                .synced(SyncEvent::PayloadFile, || f.sync_all())
                .map_err(fail(Stage::PayloadSynced))?;
        }
        drop(f);
        faults.crash_at(Stage::PayloadSynced)?;
        fs::create_dir_all(&parent).map_err(fail(Stage::PayloadRenamed))?;
        if faults.fires(Fault::RenameFails) {
            let _ = fs::remove_file(&tmp);
            return Err(fail(Stage::PayloadRenamed)(std::io::Error::other(
                "rename failed (injected)",
            )));
        }
        fs::rename(&tmp, &dest).map_err(fail(Stage::PayloadRenamed))?;
        faults.crash_at(Stage::PayloadRenamed)?;
        if durable {
            faults
                .synced(SyncEvent::PayloadShardDir, || sync_dir(&parent))
                .map_err(fail(Stage::PayloadDurable))?;
            faults
                .synced(SyncEvent::ObjectsDir, || sync_dir(&objects))
                .map_err(fail(Stage::PayloadDurable))?;
        }
        faults.crash_at(Stage::PayloadDurable)?;
        Ok(r)
    }

    /// Read a payload and re-hash it. Expired → FWASTE-REF-511 (exit 5; the reference reads `Expired`, with no
    /// cache fallback); missing, truncated or altered → FWASTE-REF-530 (exit 8).
    pub fn get(&self, r: &CasRef, retention: &Retention) -> Result<Vec<u8>, LedgerError> {
        if let Some(e) = retention.expired(&r.digest) {
            return Err(LedgerError::refused(
                RefCode::Ref511,
                format!(
                    "{} is Expired: removed under retention authority {:?} ({})",
                    r.digest, e.authority, e.reason
                ),
            ));
        }
        let path = self.object_path(&r.digest);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(LedgerError::Refused(
                    fwaste_core::Refusal::new(
                        RefCode::Ref530,
                        format!("{} is referenced but not in the CAS", r.digest),
                    )
                    .with_evidence(path.display().to_string()),
                ));
            }
            Err(e) => return Err(io(path.display())(e)),
        };
        let again = Digest::of(&r.kind, 1, &bytes);
        if again != r.digest || bytes.len() as u64 != r.len {
            return Err(LedgerError::Refused(
                fwaste_core::Refusal::new(
                    RefCode::Ref530,
                    format!(
                        "{} re-hashes to {again} ({} of {} bytes)",
                        r.digest,
                        bytes.len(),
                        r.len
                    ),
                )
                .with_evidence(path.display().to_string()),
            ));
        }
        Ok(bytes)
    }

    /// Every stored object's address.
    pub fn list(&self) -> Result<Vec<Digest>, LedgerError> {
        let objects = self.root.join("objects");
        let mut out = Vec::new();
        for shard in fs::read_dir(&objects).map_err(io(objects.display()))? {
            let shard = shard.map_err(io(objects.display()))?;
            let prefix = shard.file_name().to_string_lossy().to_string();
            if !shard.path().is_dir() {
                continue;
            }
            for obj in fs::read_dir(shard.path()).map_err(io(shard.path().display()))? {
                let obj = obj.map_err(io(shard.path().display()))?;
                let name = obj.file_name().to_string_lossy().to_string();
                if let Ok(d) = Digest::parse(&format!("sha256:{prefix}{name}")) {
                    out.push(d);
                }
            }
        }
        out.sort();
        Ok(out)
    }

    pub(crate) fn remove(&self, d: &Digest) -> Result<bool, LedgerError> {
        let path = self.object_path(d);
        match fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io(path.display())(e)),
        }
    }

    /// Remove writes a crashed process left in `tmp/`. Only the lease holder calls this.
    pub(crate) fn clear_tmp(&self) -> Result<usize, LedgerError> {
        let tmp = self.root.join("tmp");
        let mut n = 0;
        for e in fs::read_dir(&tmp).map_err(io(tmp.display()))? {
            let e = e.map_err(io(tmp.display()))?;
            if fs::remove_file(e.path()).is_ok() {
                n += 1;
            }
        }
        Ok(n)
    }

    /// Append one line to `path` and sync it (the retention and hold logs). A torn last line is cut off first, and
    /// a failed write is cut back off, so one bad append never fuses with the next into an unreadable log.
    pub(crate) fn append_synced(path: &Path, line: &[u8]) -> Result<(), LedgerError> {
        truncate_torn(path)?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(io(path.display()))?;
        let before = f.metadata().map_err(io(path.display()))?.len();
        if let Err(e) = f.write_all(line) {
            let _ = f.set_len(before);
            return Err(io(path.display())(e));
        }
        f.sync_all().map_err(io(path.display()))?;
        if let Some(dir) = path.parent() {
            sync_dir(dir).map_err(io(dir.display()))?;
        }
        Ok(())
    }
}
