//! Bootstrap evidence bundle inspection helper for `fwaste doctor` (ADR-VER-05).
//!
//! Scans `evidence/bootstrap/` (or `FWASTE_BOOTSTRAP_EVIDENCE_DIR`) to report hash-addressed bootstrap closure
//! bundles and whether each carries a `MANIFEST.sha256` file. Never self-attests a gate `PASS`.

use serde_json::{Value, json};
use std::path::PathBuf;

fn find_bootstrap_evidence_dir() -> Option<PathBuf> {
    if let Some(raw) = std::env::var_os("FWASTE_BOOTSTRAP_EVIDENCE_DIR").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(raw);
        return p.is_dir().then_some(p);
    }
    let cwd = std::env::current_dir().ok()?;
    for dir in cwd.ancestors() {
        let candidate = dir.join("evidence/bootstrap");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Inspect bootstrap closure bundles under `evidence/bootstrap/`, returning `(dir_found, entries)`.
pub fn scan_bootstrap_bundles() -> (bool, Vec<Value>) {
    let Some(dir) = find_bootstrap_evidence_dir() else {
        return (false, Vec::new());
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (false, Vec::new());
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    let out = names
        .into_iter()
        .map(|name| {
            let p = dir.join(&name);
            let has_manifest = p.join("MANIFEST.sha256").is_file();
            json!({
                "bead": name,
                "manifest_present": has_manifest,
            })
        })
        .collect();
    (true, out)
}
