//! The sealed store: a directory of mode 0700 owned by the sealer's OS user, holding
//! - `sealer.key`, 32 bytes from the operating system's random source (mode 0600), and
//! - `draws.log`, one canonical-JSON [`SeedBlock`] per line, appended and synced under an exclusive lock (0600);
//! - `truth/` (0700), one canonical-JSON file per world holding its sealed [`TruthParcel`]s (0600). A receipt
//!   commits to the file's digest, and every read checks it, then checks INV-STREAM-2 (FWASTE-REF-119).
//! - `marks/` (0700), immutable private tables bound to individual seed blocks (0600).
//!
//! Opening checks the modes first: a store any other account could read is refused, never used. From an account
//! that cannot read the store, opening is refused with FWASTE-REF-604. Every load re-derives each recorded block's
//! seed and checks its commitment, so a store opened with a different key, or a log edited by hand, fails before
//! it can draw.

use crate::SealerError;
use crate::seeds::{BlockSeed, SeedBlock, check_family, check_request};
use crate::truth::TruthParcel;
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const KEY: &str = "sealer.key";
pub const DRAWS: &str = "draws.log";
pub const TRUTH: &str = "truth";
pub const MARKS: &str = "marks";
pub const WORLDS: &str = "worlds";
/// Reserved negative control. No valid store has this entry, even as a dangling link.
pub(crate) const ABSENT: &str = "absent-control";

/// FWASTE-REF-604. The cause is the same whatever was asked for, so a refusal says nothing about what the store
/// holds.
pub fn sealed_read_refused() -> Refusal {
    Refusal::new(
        RefCode::Ref604,
        "this account cannot read the sealed store; sealed truth, seeds and mark tables are read only by the sealer",
    )
}

pub(crate) fn io_err(path: &Path, what: &str, e: std::io::Error) -> SealerError {
    if e.kind() == ErrorKind::PermissionDenied {
        return SealerError::Refused(sealed_read_refused());
    }
    SealerError::Io(format!("{what} {}: {e}", path.display()))
}

pub(crate) fn private(path: &Path, md: &fs::Metadata) -> Result<(), SealerError> {
    let mode = md.mode() & 0o7777;
    if mode & 0o077 != 0 {
        return Err(SealerError::Exposed {
            path: path.to_path_buf(),
            mode,
        });
    }
    Ok(())
}

/// A world id: the same rule as a family name, 1–64 characters of `[a-z0-9-]`, so it is a safe file name.
pub(crate) fn check_world(world: &str) -> Result<(), SealerError> {
    check_family(world).map_err(|_| {
        SealerError::Usage(format!(
            "world {world:?} is not 1-64 characters of [a-z0-9-]"
        ))
    })
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("sha256:{}", crate::hex(&Sha256::digest(bytes)))
}

/// An open sealed store. Only the sealer's own account can hold one.
pub struct SealedStore {
    dir: PathBuf,
    key: [u8; 32],
}

impl SealedStore {
    /// Create a store at `dir`, which must not exist (its parent must). The key comes from `/dev/urandom`.
    pub fn init(dir: &Path) -> Result<SealedStore, SealerError> {
        DirBuilder::new().mode(0o700).create(dir).map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                SealerError::Usage(format!("{} already exists", dir.display()))
            } else {
                io_err(dir, "create", e)
            }
        })?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
            .map_err(|e| io_err(dir, "chmod", e))?;
        let mut key = [0u8; 32];
        File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut key))
            .map_err(|e| SealerError::Io(format!("reading /dev/urandom: {e}")))?;
        for (name, bytes) in [(KEY, &key[..]), (DRAWS, &[][..])] {
            let p = dir.join(name);
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&p)
                .map_err(|e| io_err(&p, "create", e))?;
            f.write_all(bytes)
                .and_then(|()| f.sync_all())
                .map_err(|e| io_err(&p, "write", e))?;
        }
        File::open(dir)
            .and_then(|d| d.sync_all())
            .map_err(|e| io_err(dir, "sync", e))?;
        Ok(SealedStore {
            dir: dir.to_path_buf(),
            key,
        })
    }

    /// Open the store at `dir`: FWASTE-REF-604 from an account that cannot read it; refused if any other account
    /// could.
    pub fn open(dir: &Path) -> Result<SealedStore, SealerError> {
        let md = fs::symlink_metadata(dir).map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                SealerError::Missing(dir.to_path_buf())
            } else {
                io_err(dir, "stat", e)
            }
        })?;
        if !md.is_dir() {
            return Err(SealerError::Usage(format!(
                "{} is not a directory",
                dir.display()
            )));
        }
        match fs::symlink_metadata(dir.join(ABSENT)) {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(io_err(dir, "check control", e)),
            Ok(_) => {
                return Err(SealerError::Corrupt(
                    "the absent witness control is present".into(),
                ));
            }
        }
        let kp = dir.join(KEY);
        let mut f = File::open(&kp).map_err(|e| match e.kind() {
            ErrorKind::NotFound => SealerError::Corrupt(format!("{} is missing", kp.display())),
            _ => io_err(&kp, "open", e),
        })?;
        private(dir, &md)?;
        private(&kp, &f.metadata().map_err(|e| io_err(&kp, "stat", e))?)?;
        let lp = dir.join(DRAWS);
        private(&lp, &fs::metadata(&lp).map_err(|e| io_err(&lp, "stat", e))?)?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)
            .map_err(|e| io_err(&kp, "read", e))?;
        let key: [u8; 32] = bytes.try_into().map_err(|b: Vec<u8>| {
            SealerError::Corrupt(format!("the key is {} bytes, not 32", b.len()))
        })?;
        Ok(SealedStore {
            dir: dir.to_path_buf(),
            key,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn log(&self) -> Result<(File, PathBuf), SealerError> {
        let p = self.dir.join(DRAWS);
        let f = OpenOptions::new()
            .read(true)
            .append(true)
            .open(&p)
            .map_err(|e| io_err(&p, "open", e))?;
        f.lock().map_err(|e| io_err(&p, "lock", e))?;
        Ok((f, p))
    }

    /// Read and check the log. A final line without its newline is a torn append: it was never acknowledged, so it
    /// is cut off (only when `repair`, under the lock).
    fn load(&self, f: &mut File, p: &Path, repair: bool) -> Result<Vec<SeedBlock>, SealerError> {
        let mut bytes = Vec::new();
        f.seek(SeekFrom::Start(0))
            .and_then(|_| f.read_to_end(&mut bytes))
            .map_err(|e| io_err(p, "read", e))?;
        let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        if whole < bytes.len() && repair {
            f.set_len(whole as u64)
                .and_then(|()| f.sync_data())
                .map_err(|e| io_err(p, "truncate", e))?;
        }
        let mut blocks: Vec<SeedBlock> = Vec::new();
        let mut next: BTreeMap<String, u64> = BTreeMap::new();
        let mut requests = BTreeSet::new();
        for (n, line) in bytes[..whole].split(|b| *b == b'\n').enumerate() {
            if line.is_empty() {
                continue;
            }
            let bad = |why: String| {
                SealerError::Corrupt(format!("{} line {}: {why}", p.display(), n + 1))
            };
            let b: SeedBlock = from_canonical_json(line).map_err(|e| bad(e.to_string()))?;
            let want = next.entry(b.family.clone()).or_insert(0);
            if b.index != *want {
                return Err(bad(format!(
                    "block {} out of order; expected index {want}",
                    b.id()
                )));
            }
            *want += 1;
            if !requests.insert(b.request.clone()) {
                return Err(bad(format!("request {} drawn twice", b.request)));
            }
            if BlockSeed::derive(&self.key, &b.family, b.index).commitment() != b.commitment {
                return Err(bad(format!(
                    "block {}'s commitment does not match this store's key",
                    b.id()
                )));
            }
            blocks.push(b);
        }
        Ok(blocks)
    }

    /// Every block drawn so far, checked against the key.
    pub fn draws(&self) -> Result<Vec<SeedBlock>, SealerError> {
        let (mut f, p) = self.log()?;
        self.load(&mut f, &p, false)
    }

    /// Draw the block for a committed request: on a retry, the block already drawn for it; otherwise the family's
    /// next index, which no earlier request in the family has had.
    pub fn draw(&self, family: &str, request: &str) -> Result<SeedBlock, SealerError> {
        check_family(family)?;
        check_request(request)?;
        let (mut f, p) = self.log()?;
        let blocks = self.load(&mut f, &p, true)?;
        if let Some(b) = blocks.iter().find(|b| b.request == request) {
            return if b.family == family {
                Ok(b.clone())
            } else {
                Err(SealerError::Conflict(format!(
                    "request {request} already drew {} in family {}",
                    b.id(),
                    b.family
                )))
            };
        }
        let index = blocks.iter().filter(|b| b.family == family).count() as u64;
        let b = SeedBlock {
            family: family.to_string(),
            index,
            request: request.to_string(),
            commitment: BlockSeed::derive(&self.key, family, index).commitment(),
        };
        let mut line = to_canonical_bytes(&b).map_err(|e| SealerError::Io(e.to_string()))?;
        line.push(b'\n');
        f.write_all(&line)
            .and_then(|()| f.sync_data())
            .map_err(|e| io_err(&p, "append", e))?;
        Ok(b)
    }

    /// Seal a world's truth (ADR-STREAM-02): every parcel well formed (INV-STREAM-2, FWASTE-REF-119) and each id
    /// once, written as canonical JSON to `truth/<world>.json` (mode 0600), replacing any earlier file atomically.
    /// Returns the file's digest, which a receipt commits to.
    pub fn put_truth(&self, world: &str, parcels: &[TruthParcel]) -> Result<String, SealerError> {
        check_world(world)?;
        let mut ids = BTreeSet::new();
        for p in parcels {
            p.check()?;
            if !ids.insert(p.id.as_str()) {
                return Err(SealerError::Usage(format!(
                    "parcel {} appears twice in world {world}",
                    p.id
                )));
            }
        }
        let dir = self.dir.join(TRUTH);
        match DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(io_err(&dir, "create", e)),
        }
        private(
            &dir,
            &fs::metadata(&dir).map_err(|e| io_err(&dir, "stat", e))?,
        )?;
        let bytes = to_canonical_bytes(parcels).map_err(|e| SealerError::Io(e.to_string()))?;
        let tmp = dir.join(format!(".{world}.json.tmp"));
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| io_err(&tmp, "create", e))?;
        private(&tmp, &f.metadata().map_err(|e| io_err(&tmp, "stat", e))?)?;
        f.write_all(&bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| io_err(&tmp, "write", e))?;
        let path = dir.join(format!("{world}.json"));
        fs::rename(&tmp, &path).map_err(|e| io_err(&path, "rename", e))?;
        File::open(&dir)
            .and_then(|d| d.sync_all())
            .map_err(|e| io_err(&dir, "sync", e))?;
        Ok(sha256(&bytes))
    }

    /// A world's sealed truth, checked against the digest [`SealedStore::put_truth`] returned (an edited file fails,
    /// exit 8) and then against INV-STREAM-2 (FWASTE-REF-119).
    pub fn truth(&self, world: &str, digest: &str) -> Result<Vec<TruthParcel>, SealerError> {
        check_world(world)?;
        let path = self.dir.join(TRUTH).join(format!("{world}.json"));
        let mut f = File::open(&path).map_err(|e| match e.kind() {
            ErrorKind::NotFound => SealerError::Missing(path.clone()),
            _ => io_err(&path, "open", e),
        })?;
        private(&path, &f.metadata().map_err(|e| io_err(&path, "stat", e))?)?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)
            .map_err(|e| io_err(&path, "read", e))?;
        let got = sha256(&bytes);
        if got != digest {
            return Err(SealerError::Corrupt(format!(
                "the truth of world {world} has digest {got}, not the committed {digest}"
            )));
        }
        let parcels: Vec<TruthParcel> = from_canonical_json(&bytes)
            .map_err(|e| SealerError::Corrupt(format!("the truth of world {world}: {e}")))?;
        for p in &parcels {
            p.check()?;
        }
        Ok(parcels)
    }

    /// Positive replay: the seed of a block this store drew, re-derived from the key and checked against the
    /// commitment recorded when it was drawn.
    pub fn replay(&self, block: &SeedBlock) -> Result<BlockSeed, SealerError> {
        if !self.draws()?.contains(block) {
            return Err(SealerError::Usage(format!(
                "{} for {} was not drawn by this store",
                block.id(),
                block.request
            )));
        }
        let seed = BlockSeed::derive(&self.key, &block.family, block.index);
        debug_assert_eq!(seed.commitment(), block.commitment, "checked on load");
        Ok(seed)
    }
}
