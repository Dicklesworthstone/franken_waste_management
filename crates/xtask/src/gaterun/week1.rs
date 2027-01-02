//! The day-one capture stays in the source repository's ignored data tree.
//! Resolve its names from the selected checkout, never from the source's
//! working tree. Bind both manifests like any other named runner input.
use super::{INPUT_KIND, Registered, RunError, checked_file, digest, read_input};
use fwaste_core::RefCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};

pub(super) const SOURCE: &str = "FWASTE_WEEK1_SOURCE";
const WARC: &str = "evidence/bootstrap/BD-000/WARC.sha256";
const BUNDLE: &str = "evidence/bootstrap/BD-000/MANIFEST.sha256";

#[derive(PartialEq)]
pub(super) struct Capture {
    pub source: PathBuf,
    pub summary: Value,
}

pub(super) fn verify(
    cmd: &Registered,
    repo: &Path,
    work: &Path,
    inputs: &[(&str, String)],
) -> Result<Option<Capture>, RunError> {
    if cmd.id != "gate:GATE-DATA-01" {
        return Ok(None);
    }
    let [shell, script, run] = cmd.argv.as_slice() else {
        return Err(offline_only());
    };
    if shell != "bash" || script != "tests/e2e/gate-data-01/bd-000.sh" || !component(run) {
        return Err(offline_only());
    }
    let bound = |name: &str| {
        let bytes = read_input(work, name).map_err(missing)?;
        let pin = digest(INPUT_KIND, &bytes);
        if !inputs.iter().any(|(p, d)| *p == name && *d == pin) {
            return Err(RunError::Unapproved(format!(
                "Register {name} and select a fresh plan."
            )));
        }
        String::from_utf8(bytes).map_err(|_| changed(format!("Unreadable {name}")))
    };
    let warc = bound(WARC)?;
    let bundle = bound(BUNDLE)?;
    let pin = format!("{:x}", Sha256::digest(warc.as_bytes()));
    let members = bundle
        .lines()
        .filter_map(|l| l.strip_suffix("  WARC.sha256"));
    if !members.eq([pin.as_str()]) {
        return Err(changed(
            "WARC.sha256 differs from the selected BD-000 bundle",
        ));
    }
    let source = repo.canonicalize().map_err(missing)?;
    let (files, bytes) = check_files(&source, run, &warc)?;
    Ok(Some(Capture {
        source,
        summary: json!({"manifest":WARC, "sha256":pin, "files":files, "bytes":bytes}),
    }))
}

fn offline_only() -> RunError {
    RunError::Unapproved(
        "Register the offline command bash tests/e2e/gate-data-01/bd-000.sh <run-id>.".into(),
    )
}

fn missing(why: impl std::fmt::Display) -> RunError {
    RunError::Capture(
        RefCode::Ref253,
        format!("Day-one capture: {why}. Restore the retained files and retry offline."),
    )
}

fn changed(why: impl std::fmt::Display) -> RunError {
    RunError::Capture(
        RefCode::Ref530,
        format!("Day-one capture: {why}. Compare it with the original anchored manifest."),
    )
}

fn component(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

fn check_files(root: &Path, run: &str, manifest: &str) -> Result<(usize, u64), RunError> {
    let prefix = format!("data/week1/{run}/");
    let invalid = || changed("invalid or repeated WARC.sha256 entry");
    let mut names = BTreeSet::new();
    let mut bytes = 0u64;
    for line in manifest.lines() {
        let (expected, path) = line.split_once("  ").ok_or_else(invalid)?;
        let (dir, file) = path
            .strip_prefix(&prefix)
            .and_then(|p| p.split_once('/'))
            .ok_or_else(invalid)?;
        if !matches!(dir, "warc" | "warc-t3-isolated")
            || !component(file)
            || !(file.ends_with(".warc.gz") || file.ends_with(".cdx"))
            || !names.insert(path)
        {
            return Err(invalid());
        }
        let source = checked_file(root, path)
            .map_err(changed)?
            .ok_or_else(|| missing(format!("{path} is missing")))?;
        let mut input = File::open(source).map_err(|e| missing(format!("{path}: {e}")))?;
        let mut hash = Sha256::new();
        let count =
            std::io::copy(&mut input, &mut hash).map_err(|e| missing(format!("{path}: {e}")))?;
        if format!("{:x}", hash.finalize()) != expected {
            return Err(changed(format!("{path} changed")));
        }
        bytes = bytes
            .checked_add(count)
            .ok_or_else(|| changed("capture size overflow"))?;
    }
    for &path in &names {
        let pair = if let Some(stem) = path.strip_suffix(".cdx") {
            format!("{stem}.warc.gz")
        } else {
            format!("{}.cdx", path.strip_suffix(".warc.gz").ok_or_else(invalid)?)
        };
        if !names.contains(pair.as_str()) {
            return Err(changed("missing archive or index in WARC.sha256"));
        }
    }
    // report.py reads both directories. An unlisted archive must never
    // supply responses or change retry order, even if its bytes match.
    for dir in ["warc", "warc-t3-isolated"] {
        let folder = format!("{prefix}{dir}/");
        if !names.iter().any(|p| p.starts_with(&folder)) {
            return Err(changed(format!("no {dir} files in WARC.sha256")));
        }
        for entry in std::fs::read_dir(root.join(&folder)).map_err(missing)? {
            let name = entry.map_err(missing)?.file_name();
            let name = name.to_str().ok_or_else(invalid)?;
            if (name.ends_with(".warc.gz") || name.ends_with(".cdx"))
                && !names.contains(format!("{folder}{name}").as_str())
            {
                return Err(changed(format!("unlisted archive or index in {dir}")));
            }
        }
    }
    Ok((names.len(), bytes))
}
