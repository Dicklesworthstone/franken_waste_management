//! BD-023, GATE-VERIFY-03: the e2e step runner `tests/e2e/harness.py` logs every step as an ADR-VER-04 line that
//! passes the verifier's log schema (`fwaste_verify::e2e::check_steps`), and a planted failing step explains itself:
//! it prints its last envelope and a next action that runs. Every step runs the real `fwaste` binary (the timeout case
//! runs `sleep`). The harness's own step lines are this test's ADR-VER-04 log; they are printed as they come.

use fwaste_verify::e2e::check_steps;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Instant;

const AS_OF: &str = "2026-12-01T00:00:00Z";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run_id() -> String {
    std::env::var("FWASTE_E2E_RUN_ID")
        .unwrap_or_else(|_| format!("local-bd-023-{}", std::process::id()))
}

/// Run one harness step; print its step line (this test's log) and return the harness's output.
fn harness(step: &str, expect: i32, timeout: &str, command: &[&str]) -> Output {
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join("tests/e2e/harness.py"))
        .args([
            "step",
            "--gate",
            "GATE-VERIFY-03",
            "--bead",
            "BD-023",
            "--step",
            step,
        ])
        .args(["--expect", &expect.to_string(), "--timeout", timeout, "--"])
        .args(command)
        .env("FWASTE_E2E_RUN_ID", run_id())
        .output()
        .expect("python3 runs tests/e2e/harness.py (the e2e scripts already require python3)");
    // Keep libtest's progress prefix off the first JSON line.
    print!("\n{}", String::from_utf8_lossy(&out.stdout));
    out
}

fn fwaste() -> &'static str {
    env!("CARGO_BIN_EXE_fwaste")
}

fn line(out: &Output) -> Value {
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(text.lines().count(), 1, "one step line: {text}");
    assert_eq!(check_steps(&text, &run_id()), Ok(1), "{text}");
    serde_json::from_str(text.trim()).unwrap()
}

#[test]
fn a_passing_step_logs_one_schema_line_with_its_envelopes_digest() {
    let t = Instant::now();
    let args = ["robot-docs", "verb", "list", "--as-of", AS_OF];
    let direct = Command::new(fwaste()).args(args).output().unwrap();
    assert_eq!(direct.status.code(), Some(0));
    let mut cmd = vec![fwaste()];
    cmd.extend(args);
    let out = harness("verb_list", 0, "120", &cmd);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let l = line(&out);
    assert_eq!(l["exit_code"], json!(0));
    assert_eq!(
        l["envelope_digest"],
        json!(format!("sha256:{:x}", Sha256::digest(&direct.stdout))),
        "the digest is the envelope's, byte for byte"
    );
    assert_eq!(l["refusal_codes"], json!([]));
    assert_eq!(l["gate"], "GATE-VERIFY-03");
    assert!(
        l["command"]
            .as_str()
            .unwrap()
            .ends_with("robot-docs verb list --as-of 2026-12-01T00:00:00Z")
    );
    assert!(t.elapsed().as_secs() < 120);
}

#[test]
fn a_planted_failing_step_prints_its_last_envelope_and_a_next_action_that_runs() {
    // `gate stats` is a typo: usage (exit 2), with "did you mean `status`" as a cmd next action.
    let out = harness(
        "planted_typo",
        0,
        "120",
        &[fwaste(), "gate", "stats", "--as-of", AS_OF],
    );
    assert_eq!(
        out.status.code(),
        Some(8),
        "a failing step fails the script"
    );
    let l = line(&out);
    assert_eq!(l["exit_code"], json!(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("step planted_typo exited 2; expected exit 0"),
        "{err}"
    );
    // The last envelope, whole, on stderr: it decodes, and it is the one the digest names.
    let env_line = err
        .lines()
        .find_map(|l| l.strip_prefix("harness: last envelope: "))
        .unwrap_or_else(|| panic!("no envelope on stderr: {err}"));
    let env: Value = serde_json::from_str(env_line).unwrap();
    assert_eq!(env["exit"], json!(2), "{env}");
    assert_eq!(
        format!(
            "sha256:{:x}",
            Sha256::digest(format!("{env_line}\n").as_bytes())
        ),
        l["envelope_digest"].as_str().unwrap(),
        "the printed envelope is the one the step's digest names"
    );
    assert_eq!(
        l["next_actions"], env["next_actions"],
        "the log carries every argument and the reason for each action"
    );
    // Each cmd next action is printed as a shell line, and the first one runs.
    let nexts: Vec<&str> = err
        .lines()
        .filter_map(|l| l.strip_prefix("harness: next action: "))
        .collect();
    assert_eq!(nexts.first(), Some(&"fwaste gate status"), "{err}");
    for n in &nexts {
        let argv: Vec<&str> = n.split(' ').collect();
        assert_eq!(argv[0], "fwaste", "{n}");
        let ran = Command::new(fwaste()).args(&argv[1..]).output().unwrap();
        assert_eq!(ran.status.code(), Some(0), "the next action `{n}` runs");
    }
}

#[test]
fn an_expected_refusal_is_a_passing_step_and_logs_its_code() {
    // A verb registered for a later milestone is refused (FWASTE-REF-535, a usage refusal: exit 2). The step expects
    // that refusal, so it passes.
    let out = harness(
        "expected_refusal",
        2,
        "120",
        &[fwaste(), "gym", "baselines", "--as-of", AS_OF],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let l = line(&out);
    assert_eq!(l["exit_code"], json!(2));
    assert_eq!(l["refusal_codes"], json!(["FWASTE-REF-535"]));
    assert!(!l["next_actions"].as_array().unwrap().is_empty(), "{l}");
    assert!(out.stderr.is_empty(), "a passing step is quiet");

    // A shell reports the last process in this pipeline. cat preserves
    // every byte of the real usage refusal but exits successfully.
    let masked = harness(
        "masked_refusal",
        0,
        "120",
        &[
            "sh",
            "-c",
            r#""$@" | cat"#,
            "pipeline",
            fwaste(),
            "gym",
            "baselines",
            "--as-of",
            AS_OF,
        ],
    );
    let err = String::from_utf8_lossy(&masked.stderr);
    assert_eq!(masked.status.code(), Some(8), "{err}");
    assert!(err.contains("envelope exit 2"), "{err}");
    assert!(err.contains("harness: last envelope:"), "{err}");
    assert!(
        err.contains("harness: next action: fwaste robot-docs"),
        "{err}"
    );
    let m = line(&masked);
    assert_eq!(m["exit_code"], 0, "preserve the actual child exit");
    for field in ["refusal_codes", "next_actions", "envelope_digest"] {
        assert_eq!(m[field], l[field], "{field}");
    }
}

#[test]
fn a_step_past_its_deadline_is_killed_and_reported() {
    let t = Instant::now();
    let out = harness("deadline", 0, "1", &["sleep", "30"]);
    assert!(
        t.elapsed().as_secs() < 20,
        "the harness kills the step at its deadline"
    );
    assert_eq!(out.status.code(), Some(8));
    let l = line(&out);
    assert_eq!(l["exit_code"], json!(124));
    assert_eq!(
        l["envelope_digest"],
        json!(format!("sha256:{:x}", Sha256::digest(b""))),
        "no envelope was printed"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("timed out") && err.contains("printed no envelope"),
        "{err}"
    );
}

#[test]
fn the_harness_refuses_to_run_without_a_run_id_or_a_command() {
    let base = |extra: &[&str]| {
        Command::new("python3")
            .arg("-I")
            .arg(root().join("tests/e2e/harness.py"))
            .args(["step", "--gate", "G", "--bead", "B", "--step", "s"])
            .args(extra)
            .env_remove("FWASTE_E2E_RUN_ID")
            .output()
            .unwrap()
    };
    assert_eq!(base(&["--", fwaste()]).status.code(), Some(2), "no run id");
    assert_eq!(
        base(&["--run-id", "r", "--"]).status.code(),
        Some(2),
        "no command"
    );
    let missing = base(&["--run-id", "r", "--", "/nonexistent-fwaste-binary"]);
    assert_eq!(
        missing.status.code(),
        Some(5),
        "a command that cannot start is missing input"
    );
}
