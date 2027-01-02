//! Read the reviewed pilot through the installed CLI. The independent
//! Python calculation and Rust reader both check the actual command results.
#[path = "support/capture.rs"]
mod capture;

use capture::Visit;
use fwaste_verify::e2e::{expectations, scenarios};
use fwaste_wire::canonical::from_strict_json;
use serde_json::{Value, json};
use std::{env, fs, path::Path, process::Command};

#[test]
fn seven_installed_diagnostics() {
    let run = env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd039".into());
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(scratch).unwrap();
    let child = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("FWASTE_E2E_RUN_ID", &run)
        .env("TMPDIR", scratch)
        .env_remove("FWASTE_E2E_CAPTURE")
        .args([
            "-k",
            "10",
            "650",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-039/pilot.py",
            "--packet",
            env!("CARGO_BIN_EXE_fwaste"),
        ])
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    let packet: Value = from_strict_json(&child.stdout).unwrap();
    let spec = &packet["registration"];
    assert_eq!(spec["id"], "e2e:bd-039");
    assert_eq!(spec["gate"], "GATE-SURF-01");
    assert_eq!(spec["milestone"], "M0");
    let steps = expectations(&spec["steps"]).unwrap();
    let strings = |field: &str| serde_json::from_value::<Vec<String>>(spec[field].clone()).unwrap();
    scenarios::check_selection(
        "e2e:bd-039",
        "GATE-SURF-01",
        "M0",
        &strings("argv"),
        &strings("inputs"),
        &steps,
    )
    .unwrap();
    let mut visit = Visit {
        gate: "GATE-SURF-01",
        run,
        steps,
        lines: serde_json::from_value(packet["lines"].clone()).unwrap(),
        outputs: serde_json::from_value(packet["outputs"].clone()).unwrap(),
    };
    assert_eq!(visit.outputs.len(), 263);
    assert_eq!(visit.replay(), Ok(263));
    let tail = visit.lines.pop().unwrap();
    assert!(visit.replay().is_err());
    visit.lines.push(tail);
    visit.lines.swap(10, 11);
    assert!(visit.replay().is_err());
    visit.lines.swap(10, 11);
    visit.lines.push(visit.lines[0].clone());
    assert!(visit.replay().is_err());
    visit.lines.pop();
    for (name, pointer, change) in [
        (
            "survey-gross",
            "response/result/auf/basis/volume",
            json!("in_place"),
        ),
        (
            "survey-net_apparent",
            "response/result/auf/yd3_per_st/hi",
            json!("2.000000"),
        ),
        (
            "survey-status",
            "response/result/zones/2/usable",
            json!(true),
        ),
        (
            "network-list",
            "response/result/snapshots/0/as_of",
            json!("2026-07-01"),
        ),
        ("network-show", "response/result/legs/0/miles", json!("75")),
        (
            "network-time-north-landfill",
            "response/result/paths/0/minutes/lo",
            json!("31.00"),
        ),
        ("older-paths", "response/refusals/0/evidence", json!([])),
        ("before-pricing", "/run_id", json!("foreign-diagnostic-run")),
        (
            "pricing-preview",
            "response/result/plan/commit_supported",
            json!(true),
        ),
        (
            "closed-direct",
            "response/result/paths/0/usable",
            json!(true),
        ),
        (
            "alternative-catchment-north-landfill",
            "response/result/catchment/origins/0/standing",
            json!("contested"),
        ),
        (
            "return-only",
            "response/result/paths/0/stopped_by",
            json!([]),
        ),
        (
            "random-2-net_apparent",
            "response/result/auf/st_per_yd3/hi",
            json!("10.000000"),
        ),
        (
            "random-19-catchment-south-landfill",
            "response/result/catchment/legal_market",
            json!(true),
        ),
    ] {
        visit.alter(name, pointer, change);
    }
    assert_eq!(visit.replay(), Ok(263));
    visit.relay("BD039-OUTPUT");
}
