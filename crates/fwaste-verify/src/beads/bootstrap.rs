//! Provisional closures under ADR-VER-05. Check the bytes covered by the
//! manifest, not a second read of a log or a revision file.

use super::{BOOTSTRAP_CLAUSE, BOOTSTRAP_DIR, BUNDLE_REQUIRED, Bead, Standing, plan_id};
use crate::gates::is_commit;
use crate::plan::BOOTSTRAP_TASKS;
use fwaste_wire::canonical::from_strict_json;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub(super) fn expired(beads: &[Bead]) -> bool {
    ["BD-021", "BD-028"].iter().all(|&tool| {
        beads
            .iter()
            .any(|b| !b.epic && b.status == "closed" && plan_id(&b.title).as_deref() == Some(tool))
    })
}

fn directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn read(dir: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let mut path = dir.to_owned();
    let mut parts = rel.split('/').peekable();
    while let Some(part) = parts.next() {
        if matches!(part, "" | "." | "..") || part.contains('\\') {
            return Err(format!("{rel:?} is not inside the bundle"));
        }
        path.push(part);
        if parts.peek().is_some() && !directory(&path) {
            return Err(format!("{rel:?} has a missing or linked parent"));
        }
    }
    if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(format!("{rel} is not a regular file in the bundle"));
    }
    fs::read(path).map_err(|e| format!("{rel}: {e}"))
}

/// Archived JSONL is stricter than the mixed cargo output accepted by
/// check_steps. Every line must be a step from this task and the same run.
fn check_log(log: &str, task: &str) -> Result<(), String> {
    let mut run = None;
    for (i, line) in log.lines().enumerate() {
        let at = i + 1;
        let row: Value =
            from_strict_json(line.as_bytes()).map_err(|e| format!("e2e.jsonl line {at}: {e}"))?;
        if row["log"] != "ADR-VER-04" || row["bead"] != task {
            return Err(format!(
                "e2e.jsonl line {at} is not an ADR-VER-04 step for {task}"
            ));
        }
        for key in ["run_id", "step", "command", "gate"] {
            if row[key].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err(format!("e2e.jsonl line {at} needs a nonempty {key}"));
            }
        }
        if run.is_none() {
            run = row["run_id"].as_str().map(str::to_owned);
        }
    }
    let run = run.ok_or("e2e.jsonl has no steps")?;
    crate::e2e::check_steps(log, &run).map_err(|e| format!("e2e.jsonl: {e}"))?;
    Ok(())
}

fn revision(text: &str, task: &str) -> Result<String, String> {
    let prefix = if task == "BD-000" {
        "capture_tools_commit "
    } else {
        "revision "
    };
    let mut ids = text.lines().filter_map(|l| l.strip_prefix(prefix));
    match (ids.next(), ids.next()) {
        (Some(id), None) if is_commit(id) => Ok(id.to_string()),
        _ => Err(format!(
            "source_revision.txt needs exactly one {prefix}commit id"
        )),
    }
}

/// Check one evidence/bootstrap/BD-xxx directory. Return its file count and
/// source revision. The signature is shared with the historical reader.
pub fn check_bundle(dir: &Path) -> Result<(usize, Option<String>), String> {
    if !directory(dir) {
        return Err(format!("{} is not a directory", dir.display()));
    }
    let task = dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("missing task id")?;
    let manifest = String::from_utf8(read(dir, crate::MANIFEST)?)
        .map_err(|e| format!("{}: {e}", crate::MANIFEST))?;
    let mut listed = BTreeSet::new();
    let mut source = None;
    for (i, line) in manifest.lines().enumerate() {
        let (hex, rel) = line
            .split_once("  ")
            .ok_or_else(|| format!("{} line {}: not `<sha256>  <file>`", crate::MANIFEST, i + 1))?;
        if !listed.insert(rel) {
            return Err(format!("the manifest lists {rel} twice"));
        }
        let bytes = read(dir, rel)?;
        if format!("{:x}", Sha256::digest(&bytes)) != hex {
            return Err(format!("{rel} does not match its manifest line"));
        }
        if BUNDLE_REQUIRED.contains(&rel) {
            let text = std::str::from_utf8(&bytes).map_err(|e| format!("{rel}: {e}"))?;
            match rel {
                "command.txt"
                    if !text
                        .lines()
                        .map(str::trim)
                        .any(|l| !l.is_empty() && !l.starts_with('#')) =>
                {
                    return Err("command.txt has no command".into());
                }
                "source_revision.txt" => source = Some(revision(text, task)?),
                "e2e.jsonl" => check_log(text, task)?,
                _ => {}
            }
        }
    }
    for name in BUNDLE_REQUIRED {
        if !listed.contains(name) {
            return Err(format!("the manifest does not list {name}"));
        }
    }
    Ok((listed.len(), source))
}

pub(super) fn judge(name: &str, bead: &Bead, root: &Path, expired: bool) -> Standing {
    let unsupported = |why: String| Standing::Unsupported { why };
    if plan_id(&bead.title).as_deref() != Some(name) {
        return unsupported(format!(
            "cites {BOOTSTRAP_DIR}/{name}/, which is not this bead's own bundle"
        ));
    }
    if !BOOTSTRAP_TASKS.contains(&name) || !bead.description.contains(BOOTSTRAP_CLAUSE) {
        return unsupported(format!(
            "{name} is not granted the bootstrap route (ADR-VER-05)"
        ));
    }
    if expired {
        return unsupported(format!(
            "{name} needs a runner record after BD-021 and BD-028 close (ADR-VER-05)"
        ));
    }
    if !directory(&root.join("evidence")) || !directory(&root.join(BOOTSTRAP_DIR)) {
        return unsupported(format!("{BOOTSTRAP_DIR} is missing or linked"));
    }
    match check_bundle(&root.join(BOOTSTRAP_DIR).join(name)) {
        Ok((files, revision)) => Standing::Bootstrap {
            bundle: format!("{BOOTSTRAP_DIR}/{name}/"),
            files,
            revision,
        },
        Err(why) => unsupported(format!("{BOOTSTRAP_DIR}/{name}/ does not verify: {why}")),
    }
}
