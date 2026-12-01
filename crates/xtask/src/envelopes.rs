//! `check-envelopes`: GATE-CLAIM-01 over envelope files (BD-013; plan §8.7).
//!
//! A `.json` file holds one `FMT-ENV-1` envelope; each non-empty line of a `.jsonl` file holds one. Directories are
//! walked without following links. Every envelope must decode as `FMT-ENV-1` and pass
//! [`fwaste_wire::claimcheck`]: no bare number, and basis, evidence class and knowledge state on every claim. The
//! gate's corpus is the KA corpus once BD-024 registers it; until then it runs over the paths it is given.
//!
//! Finding no envelope at all is an error, never a pass: a gate that checked nothing has shown nothing.

use fwaste_wire::claimcheck;
use std::path::{Path, PathBuf};

/// What one run checked and found.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub files: usize,
    pub envelopes: usize,
    /// `file[:line]: <json path>: <rule>`, or `file[:line]: not FMT-ENV-1: <error>`.
    pub violations: Vec<String>,
}

/// Check every envelope file under `paths`.
pub fn check_paths(paths: &[PathBuf]) -> Result<Report, String> {
    let mut files = Vec::new();
    for p in paths {
        collect(p, true, &mut files)?;
    }
    files.sort();
    files.dedup();
    let mut r = Report::default();
    for f in &files {
        let bytes = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
        r.files += 1;
        let items: Vec<(String, &[u8])> = if f.extension().is_some_and(|e| e == "jsonl") {
            bytes
                .split(|&b| b == b'\n')
                .enumerate()
                .filter(|(_, line)| !line.iter().all(u8::is_ascii_whitespace))
                .map(|(i, line)| (format!("{}:{}", f.display(), i + 1), line))
                .collect()
        } else {
            vec![(f.display().to_string(), bytes.as_slice())]
        };
        for (at, envelope) in items {
            r.envelopes += 1;
            match claimcheck::check_envelope(envelope) {
                Ok(found) => r
                    .violations
                    .extend(found.into_iter().map(|v| format!("{at}: {v}"))),
                Err(e) => r.violations.push(format!("{at}: not FMT-ENV-1: {e}")),
            }
        }
    }
    if r.envelopes == 0 {
        return Err(format!(
            "no envelope found under {}",
            paths
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(r)
}

fn collect(p: &Path, named: bool, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if meta.is_dir() {
        let mut entries = Vec::new();
        for e in std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))? {
            entries.push(e.map_err(|e| format!("{}: {e}", p.display()))?.path());
        }
        entries.sort();
        for e in entries {
            collect(&e, false, out)?;
        }
    } else if meta.is_file() && p.extension().is_some_and(|e| e == "json" || e == "jsonl") {
        out.push(p.to_path_buf());
    } else if named {
        return Err(format!(
            "{} is not a directory or a .json or .jsonl file",
            p.display()
        ));
    }
    Ok(())
}
