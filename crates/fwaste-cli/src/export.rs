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
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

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

/// Inspect the existing prefix without repairing a torn tail, taking a writer lease,
/// creating the output directory or copying any evidence. This reserves nothing.
pub fn preview(ledger: &Path, dest: &Path) -> Result<journal::ReplayReport, LedgerError> {
    let report = journal::replay(ledger, true)?;
    report.check()?;
    check_destination(ledger, dest)?;
    Ok(report)
}

/// Resolve the nearest existing parent. A missing final component must not hide a path
/// into the original ledger (including through an alias to its CAS).
fn check_destination(ledger: &Path, dest: &Path) -> Result<(), LedgerError> {
    let invalid = |why: &str| {
        LedgerError::Usage(format!(
            "receipt destination {} {why}. Choose an absent or empty directory outside the run",
            dest.display()
        ))
    };
    let io = |e: std::io::Error| invalid(&format!("could not be checked ({e})"));
    let source = ledger.canonicalize().map_err(io)?;
    let target: PathBuf = std::path::absolute(dest)
        .map_err(io)?
        .components()
        .collect();
    for ancestor in target.ancestors() {
        let meta = match fs::symlink_metadata(ancestor) {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound && ancestor.file_name().is_some() => continue,
            Err(e) => return Err(io(e)),
        };
        if ancestor == target && meta.is_symlink() {
            return Err(invalid("is a symbolic link"));
        }
        let resolved = ancestor.canonicalize().map_err(io)?;
        if resolved.starts_with(&source) {
            return Err(invalid("is inside the source ledger"));
        }
        let directory = resolved.metadata().map_err(io)?;
        if !directory.is_dir() {
            return Err(invalid("is blocked by a file"));
        }
        if ancestor == target && fs::read_dir(&resolved).map_err(io)?.next().is_some() {
            return Err(invalid("is not empty"));
        }
        if directory.permissions().readonly() {
            return Err(invalid("is read-only"));
        }
        return Ok(());
    }
    Err(invalid("has no accessible parent"))
}

/// Write the bundle for the ledger at `ledger` into `dest` (absent or empty), then verify it.
pub fn export(ledger: &Path, dest: &Path) -> Result<Report, ExportError> {
    export_pinned(ledger, dest).map(|(report, _)| report)
}

/// Return the pin of the bytes written here, after checking that the
/// recipient can use that pin independently of the sender's directory.
pub(crate) fn export_pinned(ledger: &Path, dest: &Path) -> Result<(Report, String), ExportError> {
    // Even after a successful preview the authority, source and destination may have changed.
    preview(ledger, dest).map_err(ExportError::Ledger)?;
    let copied = journal::export_committed(ledger, dest).map_err(ExportError::Ledger)?;
    // A writer may have committed since the backup; the bundle holds exactly the prefix the backup copied.
    let records = journal::records(dest).map_err(ExportError::Ledger)?;
    let mut lines = Vec::new();
    for (body, root) in &records {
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
    let pin = format!("sha256:{:x}", Sha256::digest(manifest.as_bytes()));
    let report = fwaste_verify::verify_receipt_bundle(dest, &pin).map_err(ExportError::Verify)?;
    if report.head != Some(copied.head.0.to_string())
        || report.journal_entries != Some(copied.entries)
    {
        return Err(ExportError::Ledger(LedgerError::refused(
            fwaste_core::RefCode::Ref531,
            "the exported receipts differ from the copied journal prefix",
        )));
    }
    Ok((report, pin))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    // Checking an empty directory cannot reserve a later filename.
    let io = |e| ExportError::Io(format!("{}: {e}", path.display()));
    let mut file = fs::File::create_new(path).map_err(io)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(io)
}

/// Every regular file under `dir` but the manifest, as sorted `/`-separated relative paths.
fn files(dir: &Path) -> Result<Vec<String>, ExportError> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<(), ExportError> {
        let io = |e: std::io::Error| ExportError::Io(format!("{}: {e}", dir.display()));
        for entry in fs::read_dir(dir).map_err(io)? {
            let entry = entry.map_err(io)?;
            let path = entry.path();
            let kind = entry.file_type().map_err(io)?;
            if kind.is_dir() {
                walk(root, &path, out)?;
            } else if kind.is_file() {
                let rel = path.strip_prefix(root).expect("under root");
                let rel = rel
                    .to_str()
                    .ok_or_else(|| ExportError::Io(format!("{} is not UTF-8", rel.display())))?;
                out.insert(rel.replace('\\', "/"));
            } else {
                return Err(ExportError::Io(format!(
                    "{} is not a regular file",
                    path.display()
                )));
            }
        }
        Ok(())
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out)?;
    out.remove(MANIFEST);
    Ok(out.into_iter().collect())
}
