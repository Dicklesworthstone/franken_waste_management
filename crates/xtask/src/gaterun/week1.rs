//! The day-one capture stays in the source repository's ignored data tree.
//! Resolve its names from the selected checkout, never from the source's
//! working tree. Bind both manifests like any other named runner input.
use super::{INPUT_KIND, Registered, RunError, checked_file, digest, read_input};
use fwaste_core::RefCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) const SOURCE: &str = "FWASTE_WEEK1_SOURCE";
const WARC: &str = "evidence/bootstrap/BD-000/WARC.sha256";
const BUNDLE: &str = "evidence/bootstrap/BD-000/MANIFEST.sha256";
const REPORT: &str = "evidence/bootstrap/BD-000/report.json";
pub(super) const MIRROR: &str = "bin/fwaste-mirror";

// Only the runner's own reviewed binary is selectable. The checkout and
// the retained source repository cannot provide an executable of this name.
pub(super) fn mirror_bytes(home: &Path) -> Result<Vec<u8>, RunError> {
    let path = checked_file(home, MIRROR)
        .map_err(RunError::Unapproved)?
        .ok_or_else(|| {
            RunError::Unapproved(
                "Install the reviewed bin/fwaste-mirror in the runner home.".into(),
            )
        })?;
    let meta = path
        .metadata()
        .map_err(|e| RunError::Missing(e.to_string()))?;
    if meta.permissions().mode() & 0o100 == 0 || meta.len() == 0 {
        return Err(RunError::Unapproved(
            "Select a nonempty executable bin/fwaste-mirror.".into(),
        ));
    }
    std::fs::read(path).map_err(|e| RunError::Missing(e.to_string()))
}

pub(super) fn select_mirror(
    command: &mut Command,
    home: &Path,
    work: &Path,
    files: &Value,
) -> Result<(), RunError> {
    let bytes = mirror_bytes(home)?;
    let pin = json!([MIRROR, digest(INPUT_KIND, &bytes)]);
    if !files.as_array().is_some_and(|rows| rows.contains(&pin)) {
        return Err(RunError::Unapproved(
            "Select the exact bin/fwaste-mirror in the approved plan.".into(),
        ));
    }
    // Execute the checked bytes, even if the operator installs a different
    // binary between two of the mirror's many invocations. Recheck the
    // selected input in the runner home before signing as usual.
    let path = work
        .canonicalize()
        .map_err(|e| RunError::Missing(e.to_string()))?
        .join(".git/fwaste-mirror");
    File::options()
        .create_new(true)
        .write(true)
        .mode(0o500)
        .open(&path)
        .and_then(|mut f| f.write_all(&bytes))
        .map_err(|e| RunError::Missing(format!("preparing the selected mirror: {e}")))?;
    command.env("FWASTE_MIRROR", path);
    Ok(())
}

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
    let run = match cmd.id.as_str() {
        "gate:GATE-DATA-01" => {
            let [shell, script, run] = cmd.argv.as_slice() else {
                return Err(offline_only());
            };
            if shell != "bash" || script != "tests/e2e/gate-data-01/bd-000.sh" || !component(run) {
                return Err(offline_only());
            }
            run.as_str()
        }
        "e2e:bd-001" => "week1-20261201",
        _ => return Ok(None),
    };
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
    let selected = if cmd.id == "e2e:bd-001" {
        let report = bound(REPORT)?;
        let report_pin = format!("{:x}", Sha256::digest(report.as_bytes()));
        if pin != "4a33a527109d54bb974b55fb2875ae5e15ac32d1f39825bd71d2c1867c8d6e17"
            || report_pin != "6192f115d168c09df14803feba39637720ca2697d9030df4b6164b2e46ecaafe"
            || !bundle
                .lines()
                .filter_map(|l| l.strip_suffix("  report.json"))
                .eq([report_pin.as_str()])
        {
            return Err(changed(
                "the mirror requires the anchored December capture and rights tiers",
            ));
        }
        Some(public_files(&report)?)
    } else {
        None
    };
    let (files, bytes) = check_files(&source, run, &warc, selected.as_ref())?;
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

// Decide membership from the anchored report before looking at any
// retained path. Two restricted archives share the public directory.
fn public_files(report: &str) -> Result<BTreeSet<String>, RunError> {
    let invalid = || changed("unreadable public archive inventory");
    let r: Value = serde_json::from_str(report).map_err(|_| invalid())?;
    let families = r["families"].as_array().ok_or_else(invalid)?;
    let mut names = BTreeSet::new();
    for item in r["warcs"].as_array().ok_or_else(invalid)? {
        let archive = item.as_str().ok_or_else(invalid)?;
        let stem = archive.strip_suffix(".warc.gz").ok_or_else(invalid)?;
        let (_, file) = stem.rsplit_once('/').ok_or_else(invalid)?;
        let (id, _) = file.rsplit_once('-').ok_or_else(invalid)?;
        let family = families
            .iter()
            .find(|f| f["id"] == id)
            .ok_or_else(invalid)?;
        if family["tier"] == "T1" && family["isolated"] == false {
            names.insert(archive.to_owned());
            names.insert(format!("{stem}.cdx"));
        }
    }
    if names.len() != 18 {
        return Err(invalid());
    }
    Ok(names)
}

fn check_files(
    root: &Path,
    run: &str,
    manifest: &str,
    public: Option<&BTreeSet<String>>,
) -> Result<(usize, u64), RunError> {
    let prefix = format!("data/week1/{run}/");
    let invalid = || changed("invalid or repeated WARC.sha256 entry");
    let mut names = BTreeSet::new();
    let mut bytes = 0u64;
    for line in manifest.lines() {
        let (expected, path) = line.split_once("  ").ok_or_else(invalid)?;
        if public.is_some_and(|set| !set.contains(path)) {
            continue;
        }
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
    if let Some(public) = public {
        if names.len() != public.len() {
            return Err(changed("incomplete public archive set"));
        }
        return Ok((names.len(), bytes));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_mirror_reads_only_the_public_pairs() {
        let report = include_str!("../../../../evidence/bootstrap/BD-000/report.json");
        let pins = include_str!("../../../../evidence/bootstrap/BD-000/WARC.sha256");
        let names = public_files(report).unwrap();
        assert_eq!(names.len(), 18);
        for entry in pins.lines() {
            let (_, file) = entry.split_once("  ").unwrap();
            let public = file.starts_with("data/week1/week1-20261201/warc/epa.");
            assert_eq!(names.contains(file), public, "{file}");
        }
        let mut changed: Value = serde_json::from_str(report).unwrap();
        let family = changed["families"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == "ca.swis")
            .unwrap();
        family["tier"] = json!("T1");
        assert!(public_files(&changed.to_string()).is_err());
    }
}
