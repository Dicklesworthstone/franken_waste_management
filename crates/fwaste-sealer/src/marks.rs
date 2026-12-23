//! Private terminal valuations (BD-020, ADR-AIR-06, ADR-GYM-09).
//!
//! A new table must name a real draw. Equal imports replay the same commitment.
//! Only the block receipt and the digest of the salted private file leave the store.
//! The manifest checks the public copy. Reopening also checks an external receipt
//! pin, the original draw, the actual private bytes and every reconciliation.

mod table;
use self::table::Table;
use crate::SealerError;
use crate::seeds::{SeedBlock, check_family, check_request};
use crate::store::{MARKS, SealedStore, io_err, private, sha256};
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, from_strict_json, to_canonical_bytes};
use serde::{Deserialize, Serialize};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
pub use table::TerminalMarks;

const RECEIPT: &str = "marks.json";
const MANIFEST: &str = "MANIFEST.sha256";
const FORMAT: &str = "fwaste.mark_receipt.v1";

/// Do not quote private inputs or decoding failures on either CLI stream.
fn invalid(reason: &str) -> SealerError {
    SealerError::Usage(format!("terminal table: {reason}"))
}

fn mismatch(bundle: &str) -> SealerError {
    SealerError::Refused(Refusal::new(
        RefCode::Ref605, "The sealed terminal table could not be verified against this receipt. Check the public bundle and replay from the original store.",
    ).with_arg("<path>",bundle))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    salt: String,
    table: Table,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    format: String,
    block: SeedBlock,
    table_digest: String,
}

/// What the operator can retain separately from the bundle.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct MarkPin {
    pub block: String,
    pub receipt_digest: String,
}

fn read_file(path: &Path, sealed: bool) -> Result<Vec<u8>, SealerError> {
    let md = fs::symlink_metadata(path).map_err(|e| io_err(path, "inspect", e))?;
    if !md.is_file() || md.nlink() != 1 {
        return Err(invalid("use a regular file without links"));
    }
    if sealed {
        private(path, &md)?;
    }
    let mut f = File::open(path).map_err(|e| io_err(path, "open", e))?;
    let opened = f.metadata().map_err(|e| io_err(path, "inspect", e))?;
    if (opened.dev(), opened.ino(), opened.nlink()) != (md.dev(), md.ino(), 1) {
        return Err(invalid("file changed while opening"));
    }
    if sealed {
        private(path, &opened)?;
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)
        .map_err(|e| io_err(path, "read", e))?;
    Ok(bytes)
}

fn new_file(path: &Path, bytes: &[u8]) -> Result<(), SealerError> {
    let mut f = OpenOptions::new()
        .write(true)
        .mode(0o600)
        .create_new(true)
        .open(path)
        .map_err(|e| io_err(path, "create", e))?;
    f.write_all(bytes)
        .and_then(|()| f.sync_all())
        .map_err(|e| io_err(path, "write", e))
}

fn sync(dir: &Path) -> Result<(), SealerError> {
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| io_err(dir, "sync", e))
}

fn manifest(bytes: &[u8]) -> String {
    format!("{}  {RECEIPT}\n", &sha256(bytes)["sha256:".len()..])
}

fn inspect_bundle(dir: &Path, pin: &str) -> Result<Receipt, SealerError> {
    let md = fs::symlink_metadata(dir).map_err(|e| io_err(dir, "inspect", e))?;
    if !md.is_dir()
        || fs::read_dir(dir)
            .map_err(|e| io_err(dir, "read", e))?
            .count()
            != 2
    {
        return Err(invalid("expected a receipt and its manifest"));
    }
    let bytes = read_file(&dir.join(RECEIPT), false)?;
    if sha256(&bytes) != pin
        || read_file(&dir.join(MANIFEST), false)? != manifest(&bytes).as_bytes()
    {
        return Err(invalid("check the receipt pin and manifest"));
    }
    let receipt: Receipt = from_canonical_json(&bytes).map_err(|_| invalid("invalid receipt"))?;
    if receipt.format != FORMAT {
        return Err(invalid("unsupported receipt"));
    }
    check_family(&receipt.block.family)?;
    check_request(&receipt.table_digest)?;
    Ok(receipt)
}

impl SealedStore {
    fn marks_dir(&self, create: bool) -> Result<PathBuf, SealerError> {
        let dir = self.dir().join(MARKS);
        if create {
            match DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => sync(self.dir())?,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(io_err(&dir, "create", e)),
            }
        }
        let md = fs::symlink_metadata(&dir).map_err(|e| io_err(&dir, "inspect", e))?;
        if !md.is_dir() {
            return Err(invalid("use a private marks directory without links"));
        }
        private(&dir, &md)?;
        Ok(dir)
    }

    /// Import a private evaluator output under an already drawn block. No input is
    /// replaced. A retry can deliver a fresh public bundle after an interrupted export.
    pub fn seal_marks(&self, input: &Path, out: &Path) -> Result<MarkPin, SealerError> {
        let mut table: Table = from_strict_json(&read_file(input, true)?)
            .map_err(|_| invalid("expected fwaste.terminal_marks.v1 with exact decimal strings"))?;
        table.check()?;
        let block = table.block.clone();
        let salt = self
            .replay(&block)
            .map_err(|e| match e {
                SealerError::Usage(_) => invalid("use the block receipt drawn by this store"),
                other => other,
            })?
            .mark_salt();
        let bytes = to_canonical_bytes(&Sealed { salt, table })
            .map_err(|_| invalid("cannot encode table"))?;
        let receipt = Receipt {
            format: FORMAT.into(),
            block,
            table_digest: sha256(&bytes),
        };
        let doc = to_canonical_bytes(&receipt).map_err(|_| invalid("cannot encode receipt"))?;
        let pin = MarkPin {
            block: receipt.block.id(),
            receipt_digest: sha256(&doc),
        };
        let out = std::path::absolute(out).map_err(|e| io_err(out, "resolve", e))?;
        let parent = out
            .parent()
            .ok_or_else(|| invalid("choose a public bundle path"))?;
        let outside = parent
            .canonicalize()
            .map_err(|e| io_err(parent, "resolve", e))?;
        let store = self
            .dir()
            .canonicalize()
            .map_err(|e| io_err(self.dir(), "resolve", e))?;
        if outside.starts_with(&store) {
            return Err(invalid("keep the receipt bundle outside the private store"));
        }
        // Serialize competing imports under the same exclusive lock used for draws.
        let (_lock, _) = self.log()?;
        let exists = out.try_exists().map_err(|e| io_err(&out, "inspect", e))?;
        if exists {
            inspect_bundle(&out, &pin.receipt_digest)
                .map_err(|_| invalid("choose a new output directory"))?;
        }
        let dir = self.marks_dir(true)?;
        let path = dir.join(format!("{}.json", pin.block));
        match fs::symlink_metadata(&path) {
            Ok(_) => {
                if sha256(&read_file(&path, true)?) != receipt.table_digest {
                    return Err(SealerError::Conflict(
                        "a different table already occupies this block".into(),
                    ));
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let n = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos();
                let temp = dir.join(format!(".{}-{n}.tmp", std::process::id()));
                new_file(&temp, &bytes)?;
                fs::rename(&temp, &path).map_err(|e| io_err(&path, "publish", e))?;
                sync(&dir)?;
            }
            Err(e) => return Err(io_err(&path, "inspect", e)),
        }
        if !exists {
            DirBuilder::new()
                .mode(0o700)
                .create(&out)
                .map_err(|e| io_err(&out, "create", e))?;
            new_file(&out.join(RECEIPT), &doc)?;
            new_file(&out.join(MANIFEST), manifest(&doc).as_bytes())?;
            sync(&out)?;
            sync(parent)?;
        }
        Ok(pin)
    }

    /// Authenticate a separate public receipt before opening the corresponding private
    /// table. Never select the expected digest from the bundle being checked.
    pub fn replay_marks(
        &self,
        bundle: &Path,
        expected: &str,
    ) -> Result<(MarkPin, TerminalMarks), SealerError> {
        let path = std::path::absolute(bundle).map_err(|e| io_err(bundle, "resolve", e))?;
        let name = path
            .to_str()
            .filter(|s| !s.chars().any(char::is_control))
            .ok_or_else(|| invalid("choose a UTF-8 receipt path without control characters"))?;
        check_request(expected).map_err(|_| invalid("supply the original receipt_digest"))?;
        let verify = || {
            let receipt = inspect_bundle(&path, expected)?;
            let id = receipt.block.id();
            let seed = self.replay(&receipt.block)?;
            let bytes = read_file(&self.marks_dir(false)?.join(format!("{id}.json")), true)?;
            if sha256(&bytes) != receipt.table_digest {
                return Err(mismatch(name));
            }
            let mut sealed: Sealed = from_canonical_json(&bytes).map_err(|_| mismatch(name))?;
            if sealed.table.block != receipt.block {
                return Err(mismatch(name));
            }
            sealed.table.check()?;
            sealed.salt = seed.mark_salt();
            // Re-derive the entire commitment, including order and the private block salt.
            let derived = to_canonical_bytes(&sealed).map_err(|_| mismatch(name))?;
            if sha256(&derived) != receipt.table_digest {
                return Err(mismatch(name));
            }
            Ok((
                MarkPin {
                    block: id,
                    receipt_digest: expected.to_owned(),
                },
                TerminalMarks(sealed.table),
            ))
        };
        verify().map_err(|e| match e {
            SealerError::Refused(r) if r.code == RefCode::Ref604 => SealerError::Refused(r),
            _ => mismatch(name),
        })
    }
}
