//! Exercise the real installed CLI and replay the same captures used by
//! fwaste-gaterun. The observer sees a stopped writer, never a simulated exit.
#[path = "support/capture.rs"]
mod capture;

use capture::Visit;
use fwaste_verify::e2e::{expectations, scenarios};
use fwaste_wire::canonical::from_strict_json;
use serde_json::{Value, json};
use std::{env, fs, path::Path, process::Command};

#[test]
fn investigate_and_reopen() {
    let run = env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd038".into());
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(scratch).unwrap();
    let out = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("FWASTE_E2E_RUN_ID", &run)
        .env("TMPDIR", scratch)
        .env("FWASTE_WASTEDB_ROOT", "must-not-inherit-an-operator-path")
        .args([
            "-k",
            "10",
            "360",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-038/twin.py",
            "--packet",
            env!("CARGO_BIN_EXE_fwaste"),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let packet: Value = from_strict_json(&out.stdout).unwrap();
    let spec = &packet["registration"];
    let steps = expectations(&spec["steps"]).unwrap();
    let strings = |field: &str| serde_json::from_value::<Vec<String>>(spec[field].clone()).unwrap();
    let argv = strings("argv");
    let inputs = strings("inputs");
    assert_eq!(spec["id"], "e2e:bd-038");
    assert_eq!(spec["gate"], "GATE-SURF-01");
    assert_eq!(spec["milestone"], "M0");
    assert_eq!(steps.len(), 43);
    scenarios::check_selection("e2e:bd-038", "GATE-SURF-01", "M0", &argv, &inputs, &steps).unwrap();
    let mut visit = Visit {
        gate: "GATE-SURF-01",
        run,
        steps,
        lines: serde_json::from_value(packet["lines"].clone()).unwrap(),
        outputs: serde_json::from_value(packet["outputs"].clone()).unwrap(),
    };
    assert_eq!(visit.outputs.len(), 43);
    assert_eq!(visit.replay(), Ok(43));
    let tail = visit.lines.pop().unwrap();
    assert!(visit.replay().is_err(), "truncated run");
    visit.lines.push(tail);
    visit.lines.swap(1, 2);
    assert!(visit.replay().is_err(), "reordered commands");
    visit.lines.swap(1, 2);
    visit.lines.push(visit.lines[0].clone());
    assert!(visit.replay().is_err(), "repeated step");
    visit.lines.pop();

    // Visit::alter also repairs the SHA of a modified response. The reader
    // must detect a changed result even when byte integrity alone agrees.
    for (step, field, value) in [
        ("cohort", "/run_id", json!("unrelated-pilot")),
        ("cohort", "response/result/coverage/national", json!(true)),
        (
            "observed",
            "response/result/bench/0/observed/compared",
            json!(3),
        ),
        (
            "observed",
            "response/result/bench/1/p50/lo",
            json!("0.6614"),
        ),
        (
            "contradictions",
            "response/result/contradictions/0/comparison/federal_st",
            json!(["0", "1"]),
        ),
        (
            "new-contradictions",
            "response/result/contradictions/1/comparison/state_st/1",
            json!("1077"),
        ),
        (
            "new-contradictions",
            "response/result/contradictions/0/comparison/design_error_to_reconcile_bps",
            json!("4778"),
        ),
        (
            "queue",
            "response/result/tasks/2/state_measured_on",
            json!("2024-09-01"),
        ),
        (
            "contradictions",
            "response/result/contradictions/1/comparison/gap_st",
            json!("0"),
        ),
        (
            "queue",
            "response/result/tasks/1/next/argv/4",
            json!("remaining:hh:2000001"),
        ),
        (
            "inspect",
            "response/result/state_evidence/inputs/2/value/amount",
            json!("900"),
        ),
        (
            "links",
            "response/result/link_stats/annual_disposal/linked/hi/amount",
            json!("360"),
        ),
        (
            "empty",
            "response/result/link_stats/needs_review",
            json!([{}]),
        ),
        (
            "tie",
            "response/result/link/relations/0/supported",
            json!(true),
        ),
        ("assign-plan", "response/result/plan/written", json!(true)),
        ("unapproved", "/refusal_codes/0", json!("FWASTE-REF-300")),
        ("assign", "response/result/review/certified", json!(true)),
        (
            "repeat",
            "response/result/review/scenario/disposition",
            json!("withhold"),
        ),
        ("other-reader", "response/world", json!("sim")),
        (
            "peer-stats",
            "response/result/link_stats/annual_disposal/if_applied/linked/lo/amount",
            json!("120"),
        ),
        (
            "hold-stats",
            "response/result/link_stats/annual_disposal/if_applied/linked/hi/amount",
            json!("240"),
        ),
        (
            "initial",
            "response/result/export/withheld/0/fields",
            json!([]),
        ),
        ("new-queue", "response/as_of", json!("2026-12-01T05:46:55Z")),
        (
            "replace-plan",
            "response/result/plan/out_pin",
            json!("absent"),
        ),
        ("interrupt", "response/partial", json!("00")),
        (
            "interrupt",
            "response/previous/state/visibility",
            json!("visible"),
        ),
        ("after-queue", "response/result/tasks/0/priced", json!(true)),
        (
            "reopen",
            "response/result/review/source_records_changed",
            json!(true),
        ),
        ("replace", "response/result/export/replaced", Value::Null),
        (
            "settled",
            "response/result/state_evidence/earlier",
            json!([]),
        ),
        (
            "historical",
            "response/result/population/conflicts",
            json!(2),
        ),
        (
            "files",
            "response/card/federal/cumulative/amount",
            json!("321"),
        ),
        (
            "files",
            "response/choices/peer/edge",
            json!("lmop:24/hh:2000004"),
        ),
        ("no-authority", "response/result", json!({"kind":"report"})),
        (
            "offer",
            "response/result/record/subject",
            json!("hh:2000005"),
        ),
        ("disconnect", "response/journal/body/seq", json!(1)),
        ("retry", "response/mandate", json!("other.grant")),
        ("retry", "response/result/witness/seq", json!(1)),
        (
            "witness",
            "response/result/forecasts/0/may_back/public/allowed",
            json!(true),
        ),
        ("ledger", "response/result/count", json!(2)),
        ("status", "response/result/committed", json!(false)),
    ] {
        visit.alter(step, field, value);
    }
    assert_eq!(visit.replay(), Ok(43));
    if env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        visit.relay("BD038-OUTPUT");
    }
}
