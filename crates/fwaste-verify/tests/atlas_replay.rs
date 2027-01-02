//! Synthetic, rehashed mutations of BD-241's capture protocol. The private editions
//! and their readers stay out of the test corpus. Run the real script separately.
use fwaste_verify::e2e::{expectations, scenarios};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const RUN: &str = "atlas-synthetic";
const ID: &str = "e2e:bd-241";

fn proposal() -> Value {
    let result = Command::new("timeout")
        .args([
            "-k",
            "10",
            "30",
            "python3",
            "-I",
            "-B",
            "-S",
            "tests/e2e/bd-241/replay.py",
            "--registration",
        ])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    serde_json::from_slice(&result.stdout).unwrap()
}

fn select(proposal: &Value) -> Result<(), String> {
    scenarios::check_selection(
        ID,
        "GATE-TWIN-06",
        "M1",
        &serde_json::from_value::<Vec<String>>(proposal["argv"].clone()).unwrap(),
        &serde_json::from_value::<Vec<String>>(proposal["inputs"].clone()).unwrap(),
        &expectations(&proposal["steps"])?,
    )
}

#[test]
fn the_script_and_offline_reader_require_the_same_audit_and_rollback() {
    let plan = proposal();
    assert_eq!(plan["id"], ID);
    assert_eq!(plan["steps"].as_array().unwrap().len(), 10);
    select(&plan).unwrap();
    for i in 0..10 {
        let mut shorter = plan.clone();
        shorter["steps"].as_array_mut().unwrap().remove(i);
        assert!(select(&shorter).is_err());
    }
    let mut substituted = plan.clone();
    substituted["inputs"][3] = json!("tests/e2e/bd-241/replay.py");
    assert!(select(&substituted).is_err());
    let mut swapped = plan;
    swapped["steps"].as_array_mut().unwrap().swap(7, 8);
    assert!(select(&swapped).is_err());
}

fn samples(steps: &[Value]) -> Vec<Value> {
    let mut views = json!({});
    for (i, name) in [
        "national",
        "dispatch",
        "airspace",
        "terrain",
        "relief",
        "weather",
        "storm",
        "hourly",
        "methane",
        "plumes",
        "georgia",
        "massachusetts",
        "facilities",
        "lidar",
        "capacity",
        "intake",
    ]
    .into_iter()
    .enumerate()
    {
        views[name] = json!(format!("{:064x}", i + 1));
    }
    let (old, new) = ("b".repeat(64), "c".repeat(64));
    let (first, last) = ("d".repeat(40), "e".repeat(40));
    let tabs = ["1".repeat(64), "2".repeat(64), "3".repeat(64)];
    let pins = json!({"intake":views["intake"],"capacity":views["capacity"]});
    let audit = json!({
        "release":new, "edition":"CANDIDATE", "decision_grade":false, "export_authorized":false,
        "source":{
            "study_pins":pins, "decision_grade":false, "export_authorized":false, "embedded_studies_checked":true,
            "counts":{"settings":192, "mode_cases":1005696, "plans":40872}, "sweep_sha256":"4".repeat(64),
            "trucks":{
                "fleet_rows_sha256":"5".repeat(64), "timing_sha256":"6".repeat(64),
                "national":{"days":157140,"schedules":5238}, "closures":{"days":23400,"schedules":780}
            }
        },
        "browser":{
            "study_pins":pins, "decision_grade":false, "export_authorized":false,
            "full":true, "page_errors":0, "external_requests":0,
            "capacity":{"lists":{"1":52,"2":1326,"3":22100},"reporters":191},
            "intake":{"settings":192, "mode_cases":1005696,"counts":{"plans":10218},
                "sweep_sha256":"4".repeat(64),
                "trucks":{"national_schedules":5238,"timing_cases":390,
                          "fleet_rows_sha256":"5".repeat(64),"timing_sha256":"6".repeat(64)}
            }
        },
    });
    let mut rows = Vec::new();
    for spec in steps {
        let name = spec["step"].as_str().unwrap();
        if matches!(name, "CURRENT" | "CANDIDATE") {
            let mut report = audit.clone();
            report["edition"] = json!(name);
            rows.push(report);
            continue;
        }
        let mut env = json!({
            "fmt":"FMT-ENV-1","world":"replay","verb":"atlas.rehearsal","as_of":"2026-12-01T00:00:00Z",
            "ok":spec["exit_code"]==0,"exit":spec["exit_code"],"principal":null,"mandate":null,
            "plan_digest":null,"determinism":"bitwise","receipts":[], "no_claim":NoClaimFlags::NONE,
            "next_actions":spec["next_actions"], "refusals":[], "result":null,
        });
        env["result"] = match name {
            "rebuild" => json!({"kind":"report","views":views,"selections":tabs,
                "BASE":"a".repeat(64),"OLD_RELEASE":old,"NEW_RELEASE":new,"OLD_READER":first,"NEW_READER":last}),
            "switch" => json!({"kind":"report","confirmed":old,"release":new}),
            "restore" => json!({"kind":"report","current":old,"retained":new,"views":views,
            "export_authorized":false,"snapshots":[
                {"edition":"SNAPSHOT","release":old,"reader":first,"selection":tabs[1]},
                {"edition":"SNAPSHOT","release":new,"reader":last,"selection":tabs[2]}
            ]}),
            _ => {
                let cause = match name {
                    "reject-confirmation" => "receipt differs from the tested release",
                    "changed-link" => "receipt does not describe this installation",
                    "changed-input" => "unrecognized capture bytes for intake.json",
                    "old-on-new" | "new-on-old" => "reader did not verify this edition",
                    _ => panic!("unexpected step {name}"),
                };
                env["refusals"] = json!([{"exit":8,"code":spec["refusal_codes"][0],"cause":cause,
                    "next":spec["next_actions"][0],"evidence":[],"retry":"after_correction"}]);
                Value::Null
            }
        };
        rows.push(env);
    }
    rows
}

// Recompute even the outer line and stdout digest. These tests exercise the
// meaning of the responses, independently of the generic capture checks.
fn recorded<'a>(steps: &'a [Value], rows: &[Value]) -> (String, BTreeMap<&'a str, Vec<u8>>) {
    let mut log = String::new();
    let mut captures = BTreeMap::new();
    for (spec, body) in steps.iter().zip(rows) {
        let mut row = spec.as_object().unwrap().clone();
        row.remove("verb");
        let stdout = format!("{body}\n");
        row.insert(
            "envelope_digest".into(),
            json!(format!("sha256:{:x}", Sha256::digest(stdout.as_bytes()))),
        );
        row.insert("run_id".into(), json!(RUN));
        row.insert("gate".into(), json!("GATE-TWIN-06"));
        row.insert("log".into(), json!("ADR-VER-04"));
        row.insert("duration_ms".into(), json!(1));
        let line = format!("{}\n", Value::Object(row));
        log.push_str(&line);
        captures.insert(
            spec["step"].as_str().unwrap(),
            format!("{line}{stdout}").into_bytes(),
        );
    }
    (log, captures)
}

fn replay(steps: &[Value], rows: &[Value]) -> Result<usize, String> {
    let (log, mut captures) = recorded(steps, rows);
    scenarios::replay(ID, RUN, &log, |name| {
        captures.remove(name).ok_or_else(|| name.to_string())
    })
}

#[path = "support/scratch.rs"]
mod scratch;

#[test]
fn installed_steps_requires_the_reviewed_sequence_and_original_answers() {
    let plan = proposal();
    let steps = plan["steps"].as_array().unwrap();
    let clean = samples(steps);
    let dir = scratch::fresh("atlas-reader");
    let captures = dir.join("original stdout");
    std::fs::create_dir(&captures).unwrap();
    let run = |stream: &str, exit: i32| {
        std::fs::write(dir.join("steps"), stream).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
            .args([
                "steps",
                "steps",
                "--captures",
                "original stdout",
                "--run-id",
                RUN,
                "--scenario",
                ID,
            ])
            .current_dir(&*dir)
            .output()
            .unwrap();
        assert!(out.stderr.is_empty());
        let env = fwaste_wire::envelope::Envelope::<Value>::decode(&out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(exit), "{env:?}");
        if exit == 0 {
            let body = env.result.unwrap();
            assert_eq!(body["checked_steps"], steps.len());
            assert_eq!(body["scenario"], ID);
            assert_eq!(body["scenario_checked"], true);
            assert_eq!(body["log_pin_checked"], false);
            assert_eq!(body["attestation_checked"], false);
        } else {
            assert_eq!(env.refusals[0].code, "FWASTE-REF-531");
        }
    };
    let save = |rows: &[Value]| {
        let (stream, files) = recorded(steps, rows);
        for (name, bytes) in files {
            let path = captures.join(format!("{:x}", Sha256::digest(name.as_bytes())));
            std::fs::write(path, bytes).unwrap();
        }
        stream
    };
    let original = save(&clean);
    run(&original, 0);
    let refusal = steps.iter().position(|s| s["exit_code"] != 0).unwrap();
    let mut lines: Vec<_> = original.split_inclusive('\n').collect();
    lines[refusal] = lines[0];
    assert_ne!(lines.concat(), original);
    run(&lines.concat(), 8);
    let mut changed = clean.clone();
    changed[0]["result"]["OLD_READER"] = json!("e".repeat(40));
    run(&save(&changed), 8);
    assert_eq!(save(&clean), original);
    run(&original, 0);
    std::fs::write(captures.join("extra"), b"unexpected").unwrap();
    run(&original, 8);
}

#[test]
fn replacing_reports_and_their_digests_cannot_hide_a_different_result() {
    let plan = proposal();
    let steps = plan["steps"].as_array().unwrap();
    let clean = samples(steps);
    assert_eq!(replay(steps, &clean), Ok(10));
    let different = json!("f".repeat(64));
    for (index, path, change) in [
        (0, "/result/OLD_READER", json!("e".repeat(40))),
        (0, "/result/views/dispatch", different.clone()),
        (0, "/result/selections/2", json!("2".repeat(64))),
        (1, "/release", different.clone()),
        (2, "/result/confirmed", json!("c".repeat(64))),
        (3, "/browser/intake/counts/plans", json!(10217)),
        (4, "/result", json!({"kind":"report"})),
        (5, "/refusals/0/cause", json!("wrong incident")),
        (6, "/receipts", json!(["forbidden"])),
        (7, "/as_of", json!("2026-12-02T00:00:00Z")),
        (8, "/world", json!("reality")),
        (9, "/result/current", json!("c".repeat(64))),
        (9, "/result/snapshots/0/selection", different.clone()),
        (9, "/result/snapshots/1/reader", json!("d".repeat(40))),
        (9, "/result/snapshots/1/edition", json!("CURRENT")),
        (9, "/result/export_authorized", json!(true)),
    ] {
        let mut rows = clean.clone();
        *rows[index].pointer_mut(path).unwrap() = change;
        assert!(replay(steps, &rows).is_err(), "{index} {path}");
    }
    for (path, change) in [
        ("/decision_grade", json!(true)),
        ("/source/export_authorized", json!(true)),
        ("/browser/study_pins/intake", different.clone()),
        ("/browser/external_requests", json!(1)),
        ("/browser/page_errors", json!(false)),
        ("/browser/full", json!(false)),
        ("/browser/capacity/lists/3", json!(22099)),
        ("/source/counts/mode_cases", json!(1005695)),
        ("/source/trucks/national/days", json!(157139)),
        ("/browser/intake/trucks/timing_cases", json!(389)),
        ("/source/sweep_sha256", different.clone()),
        ("/source/trucks/fleet_rows_sha256", different),
    ] {
        let mut rows = clean.clone();
        for i in [1, 3] {
            *rows[i].pointer_mut(path).unwrap() = change.clone();
        }
        assert!(replay(steps, &rows).is_err(), "both reports: {path}");
    }
}
