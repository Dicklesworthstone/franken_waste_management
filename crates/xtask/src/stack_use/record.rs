//! Resolve the runtime conditions only from the selected, registered BD-017 run.
//! The full output stays with the runner. Its one public step commits to the exact
//! names of the tests that passed, which we can check offline.

use super::{Report, Status, check};
use crate::gaterun::INPUT_KIND;
use fwaste_core::{RefCode, Refusal};
use fwaste_verify::gates::{LOG, LOG_KIND, RecordReport, Trust, verify_candidate};
use fwaste_verify::{VerifyError, digest};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::Path;
use std::process::Command;

const GATE: &str = "GATE-SUB-ADMIT-01";
const COMMAND: &str = "e2e:bd-017-admit";
const STEP: &str = "python3 -I tests/e2e/gate-sub-admit-01/admission.py";
const INGEST: &str = "ingest/Cargo.lock";
const CASES: &str = "tests/e2e/gate-sub-admit-01/cases.txt";
const REQUIRED: &[u8] = include_bytes!("../../../../tests/e2e/gate-sub-admit-01/cases.txt");

fn invalid(reason: impl Into<String>) -> VerifyError {
    VerifyError::Refused(
        Refusal::new(
            RefCode::Ref536,
            "runtime admission evidence does not match the selected run",
        )
        .with_arg("<id>", GATE)
        .with_evidence(reason),
    )
}

fn read(path: &Path) -> Result<Vec<u8>, VerifyError> {
    std::fs::read(path).map_err(|e| invalid(format!("{}: {e}", path.display())))
}

fn checkout(root: &Path) -> Result<String, VerifyError> {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["--no-optional-locks", "--no-replace-objects"])
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .current_dir(root)
            .output()
            .map_err(|e| invalid(format!("cannot inspect checkout: {e}")))?;
        if !out.status.success() {
            return Err(invalid(
                "supply a clean Git checkout of the selected revision",
            ));
        }
        Ok(out.stdout)
    };
    if !matches!(
        git(&["rev-parse", "--show-prefix"])?.as_slice(),
        b"" | b"\n"
    ) || !git(&["status", "--porcelain=v1", "--untracked-files=normal"])?.is_empty()
    {
        return Err(invalid(
            "use the clean repository root with evidence outside it",
        ));
    }
    let output = git(&["rev-parse", "--verify", "HEAD"])?;
    let id = String::from_utf8(output).map_err(|_| invalid("invalid HEAD"))?;
    Ok(id.trim().to_owned())
}

/// Recheck the v1 log with the digest of the very bytes we parsed. Bind the main lock
/// and the separate ingest lock to the approved checkout. This registration declares
/// the ingest lock as its sole extra input. Both the order and the path are significant.
fn transcript(root: &Path, log: &[u8], record: &RecordReport) -> Result<(), VerifyError> {
    let body = &record.body;
    if body["log"] != digest(LOG_KIND, log)
        || body["closure"] != digest("cargo_lock", &read(&root.join("Cargo.lock"))?)
        || read(&root.join(CASES))? != REQUIRED
    {
        return Err(invalid("log, lockfile or required test set differs"));
    }
    let text = std::str::from_utf8(log).map_err(|_| invalid("invalid log encoding"))?;
    let mut lines = text.split_terminator('\n');
    let input = digest(INPUT_KIND, &read(&root.join(INGEST))?);
    let first = format!("input {INGEST} {input}");
    if lines.next() != Some(first.as_str()) {
        return Err(invalid("missing or different ingest lockfile input"));
    }
    let registration = lines
        .next()
        .and_then(|line| line.strip_prefix("registration "))
        .filter(|d| {
            d.strip_prefix("sha256:").is_some_and(|h| {
                h.len() == 64
                    && h.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
        })
        .ok_or_else(|| invalid("missing command registration"))?;
    let files = json!({"files":[[INGEST, input]],"registration":registration});
    let bytes = to_canonical_bytes(&files).map_err(|_| invalid("invalid input manifest"))?;
    let manifest = digest("gate_input_manifest", &bytes);
    let header = format!("manifest {manifest}");
    let mut inputs = [input, manifest];
    inputs.sort();
    if lines.next() != Some(header.as_str()) || body["inputs"] != json!(inputs) {
        return Err(invalid(
            "the signed input set differs from the named inputs",
        ));
    }
    let step = lines
        .next()
        .ok_or_else(|| invalid("missing runtime test step"))?;
    let row: Value =
        from_strict_json(step.as_bytes()).map_err(|_| invalid("invalid runtime test step"))?;
    let short = body["checkout"]
        .as_str()
        .and_then(|id| id.get(..12))
        .ok_or_else(|| invalid("missing checkout identity"))?;
    let prefix = format!("e2e-bd-017-admit-{short}-");
    let run = row["run_id"]
        .as_str()
        .filter(|id| {
            id.strip_prefix(&prefix)
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        })
        .ok_or_else(|| invalid("wrong runtime test run"))?;
    let expected = json!({
        "log":"ADR-VER-04", "gate":GATE, "bead":"BD-017", "run_id":run,
        "step":"runtime-tests", "command":STEP, "exit_code":0,
        "duration_ms":row["duration_ms"], "refusal_codes":[], "next_actions":[],
        "envelope_digest":format!("sha256:{:x}", Sha256::digest(REQUIRED)),
    });
    if row != expected || !row["duration_ms"].is_u64() || lines.next().is_some() {
        return Err(invalid(
            "expected the complete successful BD-017 runtime test step",
        ));
    }
    Ok(())
}

/// Combine local structural checks with the exact plan selected outside the record.
/// The default check never discovers or selects a record by itself.
pub fn check_record(
    root: &Path,
    dir: &Path,
    trust: &Trust,
    approved: &str,
) -> Result<Report, VerifyError> {
    let head = checkout(root)?;
    let record = verify_candidate(dir, GATE, &head, trust, approved)?;
    if record.body["command"] != COMMAND {
        return Err(invalid("expected the bd-017-admit end-to-end command"));
    }
    let mut report = check(root).map_err(invalid)?;
    if !record.counts {
        // An authentic failed or pending run cannot say which individual tests passed.
        return Ok(report);
    }
    transcript(root, &read(&dir.join(LOG))?, &record)?;
    if checkout(root)? != head {
        return Err(invalid("the checkout moved while reading the evidence"));
    }
    for row in &mut report.conditions {
        if matches!(
            row.id,
            "one-durable-event-through-retry"
                | "native-timeout-and-reap"
                | "exact-retry-after-lost-ack"
                | "lab-determinism"
        ) {
            row.status = Status::Pass;
            row.detail = format!("{COMMAND} on {head}, record {}", record.record);
        }
    }
    report.admitted = report
        .conditions
        .iter()
        .all(|row| row.status == Status::Pass);
    Ok(report)
}
