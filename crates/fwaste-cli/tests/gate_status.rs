//! BD-008 on the agent surface: `fwaste gate status [--milestone <m>] [--records <dir> --trust <file>]` (plan
//! §50.4), the read-only view of the gate register and of the records that count for it.
//!
//! - Without records it lists the register, or one milestone's rows (M0's include Week 1's).
//! - Its usage errors (a milestone outside the register, records without a trust file or the reverse, a missing
//!   records directory or trust file) exit 2 with a next action.
//!
//! The view over real Ed25519-signed records (closable only when every exit row has a record that counts) is
//! `crates/xtask/tests/gate_status_records.rs`: GATE-SCOPE-01 keeps `ed25519-dalek` out of the CLI, even as a
//! dev-dependency.
//!
//! Each binary run logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use fwaste_core::gates::GATES;
use fwaste_verify::gates;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// A valid Ed25519 public key (seed `[11; 32]`); the usage errors never reach a signature.
const KEY: &str = "66be7e332c7a453332bd9d0a7f7db055f5c5ef1a06ada66d98b39fb6810c473a";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-gate-status")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

/// M0's exit rows as the register holds them: M0's and Week 1's.
fn m0_exit_rows() -> Vec<&'static fwaste_core::gates::GateDef> {
    GATES
        .iter()
        .filter(|g| (g.milestone == "M0" || g.milestone == "Week 1") && g.class == "exit")
        .collect()
}

/// A trust file that authorizes the runner key and the registered command of every gate.
fn write_trust(dir: &Path) -> String {
    let mut commands: Vec<String> = GATES.iter().map(|g| format!("gate:{}", g.id)).collect();
    commands.sort();
    commands.dedup();
    let t = json!({
        "format": gates::TRUST_FORMAT,
        "runners": [{"runner": "gaterun-1", "key": KEY, "from": "2026-12-01T00:00:00Z", "until": "2027-06-01T00:00:00Z"}],
        "commands": commands,
    });
    let p = dir.join("trust.json");
    std::fs::write(&p, serde_json::to_vec(&t).unwrap()).unwrap();
    p.to_str().unwrap().to_string()
}

fn fwaste(step: &str, args: &[&str]) -> (i32, Value) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .output()
        .expect("run fwaste");
    let exit = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.lines().count(),
        1,
        "{step}: stdout is not one line: {text}"
    );
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: not a checked envelope ({e:?}): {text}"));
    assert_eq!(exit, i32::from(env.exit.code()), "{step}");
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-REG-01",
            "bead": "BD-008",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn gate_status_lists_the_register_and_one_milestones_rows() {
    let (exit, v) = fwaste("all", &["gate", "status", "--json"]);
    assert_eq!(exit, 0, "{v}");
    let r = &v["result"];
    assert_eq!(r["report"], "gates");
    assert_eq!(r["rows"], json!(GATES.len()));
    assert_eq!(r["milestone"], Value::Null);
    assert_eq!(r["records_checked"], json!(false));
    assert_eq!(r["closable"], json!(false));

    let (exit, v) = fwaste("m0", &["gate", "status", "--milestone", "M0", "--json"]);
    assert_eq!(exit, 0, "{v}");
    let r = &v["result"];
    let m0 = GATES
        .iter()
        .filter(|g| g.milestone == "M0" || g.milestone == "Week 1")
        .count();
    assert_eq!(r["rows"], json!(m0));
    assert_eq!(r["exit_rows"], json!(m0_exit_rows().len()));
    assert_eq!(r["exit_rows"], json!(21), "§51 gives M0 21 nominal exits");
    assert_eq!(r["due_exit_rows"], 22);
    assert_eq!(r["early_exits"][0]["gate"], "GATE-DATA-03");
    assert_eq!(r["early_exits"][0]["task"], "BD-005");
    assert_eq!(r["early_exits"][0]["milestone"], "M0");
    assert_eq!(r["early_exits"][0]["scheduled_rerun"], "M1");
    assert_eq!(r["exit_assessment"], "inventory");
    assert_eq!(
        r["fixture_only"],
        json!([{"task":"BD-018","gate":"GATE-DATA-02","exit_at":"M1","counts":false}])
    );
    assert_eq!(r["exit_rows_with_record"], json!(0));
    let rows = r["gates"].as_array().unwrap();
    let surf = rows.iter().find(|g| g["gate"] == "GATE-SURF-01").unwrap();
    assert_eq!(
        (&surf["class"], &surf["rung"], &surf["section"]),
        (&json!("exit"), &json!("SC"), &json!("44.6"))
    );
    assert!(
        rows.iter().any(|g| g["gate"] == "GATE-DATA-01"),
        "Week 1 sits in M0's view"
    );
    assert!(
        !rows.iter().any(|g| g["gate"] == "GATE-STREAM-01"),
        "an M1 gate does not"
    );

    let (exit, v) = fwaste("m1-5", &["gate", "status", "--milestone", "M1.5", "--json"]);
    assert_eq!(exit, 0, "{v}");
    assert!(
        v["result"]["gates"]
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["milestone"] == "M1.5")
    );
}

#[test]
fn a_selected_run_needs_a_concrete_milestone_and_records() {
    let d = fresh("selected");
    let tf = write_trust(&d.0);
    let selected = d.0.join("checked.jsonl");
    std::fs::write(&selected, b"").unwrap();
    let picks = selected.to_str().unwrap();
    let history = d.0.join("history");
    std::fs::create_dir(&history).unwrap();
    let dir = history.to_str().unwrap();
    let review = ["gate", "status", "--selected", picks, "--json"];
    let records = ["--records", dir, "--trust", tf.as_str()];
    for (label, args) in [
        ("inventory", review.to_vec()),
        ("no-records", [&review[..], &["--milestone", "M0"]].concat()),
        ("all-milestones", [&review[..], &records].concat()),
        (
            "m4-decision",
            [&review[..], &records, &["--milestone", "M4"]].concat(),
        ),
    ] {
        let (exit, v) = fwaste(label, &args);
        assert_eq!(exit, 2, "{v}");
        assert!(v["result"].is_null());
        assert!(!v["next_actions"].as_array().unwrap().is_empty());
    }
    let args = [&review[..], &records, &["--milestone", "M0"]].concat();
    let (exit, v) = fwaste("unreviewed", &args);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(v["refusals"][0]["code"], "FWASTE-REF-536");
    assert!(!v["next_actions"].as_array().unwrap().is_empty());
    assert_eq!(v["result"]["closable"], false);
    assert_eq!(
        v["result"]["selection"]["missing"]
            .as_array()
            .unwrap()
            .len(),
        22
    );
}

#[test]
fn gate_status_usage_errors_say_what_to_add() {
    let d = fresh("usage");
    let tf = write_trust(&d.0);
    for (step, args) in [
        (
            "bad-milestone",
            vec!["gate", "status", "--milestone", "M10", "--json"],
        ),
        (
            "records-without-trust",
            vec!["gate", "status", "--records", ".", "--json"],
        ),
        (
            "trust-without-records",
            vec!["gate", "status", "--trust", tf.as_str(), "--json"],
        ),
        (
            "no-such-records",
            vec![
                "gate",
                "status",
                "--records",
                "/nonexistent-fwaste-records",
                "--trust",
                tf.as_str(),
                "--json",
            ],
        ),
        (
            "bad-trust",
            vec![
                "gate",
                "status",
                "--records",
                ".",
                "--trust",
                "/nonexistent-fwaste-trust.json",
                "--json",
            ],
        ),
    ] {
        let (exit, v) = fwaste(step, &args);
        assert_eq!(exit, 2, "{step}: {v}");
        assert!(v["result"].is_null(), "{step}: {v}");
        assert!(
            !v["next_actions"].as_array().unwrap().is_empty(),
            "{step}: {v}"
        );
    }
}
