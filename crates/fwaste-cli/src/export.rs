//! `fwaste receipt export <run> --out <dir>` (§13.4, IW-10): a portable bundle an auditor checks offline with
//! `fwaste-verify bundle <dir>`. The bundle holds:
//! - the ledger's committed prefix, as `journal::export_committed` copies it: the journal, the reachable CAS objects, and the retention
//!   and hold logs;
//! - `receipts.jsonl`, one receipt per committed effect: its key, sequence number and the state root after it;
//! - `MANIFEST.sha256`, `shasum -a 256` lines over every other file, sorted by path.
//!
//! The export is then checked by `fwaste-verify`'s own reading of the journal format, which shares no code with the
//! ledger's writer. A bundle it refuses is reported with the verifier's refusal, never as exported.

use fwaste_ledger::LedgerError;
use fwaste_ledger::journal;
use fwaste_verify::{MANIFEST, RECEIPTS, Report, VerifyError};
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Why an export stopped.
#[derive(Debug)]
pub enum ExportError {
    /// The ledger could not be read, or the destination is not empty.
    Ledger(LedgerError),
    /// The bundle was written and `fwaste-verify` refuses it.
    Verify(VerifyError),
    /// Writing the receipts or the manifest failed.
    Io(String),
}

/// Write the bundle for the ledger at `ledger` into `dest` (absent or empty), then verify it.
pub fn export(ledger: &Path, dest: &Path) -> Result<Report, ExportError> {
    let copied = journal::export_committed(ledger, dest).map_err(ExportError::Ledger)?;
    // A writer may have committed since the backup; the bundle holds exactly the prefix the backup copied.
    let records = journal::records(ledger).map_err(ExportError::Ledger)?;
    let n = usize::try_from(copied.entries).map_err(|e| ExportError::Io(e.to_string()))?;
    let mut lines = Vec::new();
    for (body, root) in records.iter().take(n) {
        let line =
            json!({"key": body.key().to_string(), "root": root.0.to_string(), "seq": body.seq});
        lines.extend(to_canonical_bytes(&line).map_err(|e| ExportError::Io(format!("{e:?}")))?);
        lines.push(b'\n');
    }
    write(&dest.join(RECEIPTS), &lines)?;
    let mut manifest = String::new();
    for rel in files(dest)? {
        let bytes =
            fs::read(dest.join(&rel)).map_err(|e| ExportError::Io(format!("{rel}: {e}")))?;
        manifest.push_str(&format!("{:x}  {rel}\n", Sha256::digest(&bytes)));
    }
    write(&dest.join(MANIFEST), manifest.as_bytes())?;
    fwaste_verify::verify_bundle(dest).map_err(ExportError::Verify)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    fs::write(path, bytes).map_err(|e| ExportError::Io(format!("{}: {e}", path.display())))
}

/// Every regular file under `dir` but the manifest, as sorted `/`-separated relative paths.
fn files(dir: &Path) -> Result<Vec<String>, ExportError> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<(), ExportError> {
        let io = |e: std::io::Error| ExportError::Io(format!("{}: {e}", dir.display()));
        for entry in fs::read_dir(dir).map_err(io)? {
            let entry = entry.map_err(io)?;
            let path = entry.path();
            if entry.file_type().map_err(io)?.is_dir() {
                walk(root, &path, out)?;
            } else {
                let rel = path.strip_prefix(root).expect("under root");
                let rel = rel
                    .to_str()
                    .ok_or_else(|| ExportError::Io(format!("{} is not UTF-8", rel.display())))?;
                out.insert(rel.replace('\\', "/"));
            }
        }
        Ok(())
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out)?;
    out.remove(MANIFEST);
    Ok(out.into_iter().collect())
}
