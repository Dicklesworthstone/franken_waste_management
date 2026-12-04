//! Real-binary CLI tests for `fwaste claim show|why|lineage|diff|fuse` (BD-013, plan §8.6, GATE-CLAIM-01).
//!
//! Every invocation runs the compiled `fwaste` binary, checks `FMT-ENV-1` decoding, process-exit parity,
//! JSON Schema validation (`envelope_schema`), `GATE-CLAIM-01` (`claimcheck::check_envelope`), and emits a
//! canonical `ADR-VER-04` step line verified by `fwaste_verify::e2e::check_steps`.

use fwaste_verify::e2e::check_steps;
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::Envelope;
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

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
        .join("fwaste-claim-cli")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn run_fwaste(step: &str, args: &[&str], run_id: &str, log: &mut String) -> (i32, Envelope, Value) {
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
        "{step}: stdout not one line: {text}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: invalid FMT-ENV-1 ({e:?}): {text}"));
    assert_eq!(exit, i32::from(env.exit.code()), "{step}: exit mismatch");
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &value),
        Vec::<String>::new(),
        "{step}: schema validation failed: {value}"
    );
    assert_eq!(
        claimcheck::check_envelope(out.stdout.trim_ascii_end()).unwrap(),
        Vec::new(),
        "{step}: GATE-CLAIM-01 claimcheck failed: {value}"
    );
    let line = json!({
        "log": "ADR-VER-04",
        "gate": "GATE-CLAIM-01",
        "bead": "BD-013",
        "run_id": run_id,
        "step": step,
        "command": format!("fwaste {}", args.join(" ")),
        "exit_code": exit,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
        "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
        "next_actions": env.next_actions.iter().map(|n| serde_json::to_value(n).unwrap()).collect::<Vec<_>>(),
    })
    .to_string();
    println!("{line}");
    log.push_str(&line);
    log.push('\n');
    (exit, env, value)
}

fn mass_basis() -> Value {
    json!({
        "mass": "as_received",
        "volume": null,
        "energy": null,
        "price": null,
        "acct": null,
        "year": null
    })
}

fn write_claim_store(dir: &Path) -> String {
    let store_path = dir.join("claims.json");
    let store = json!({
        "claims": [
            {
                "id": "claim.measured-1",
                "world": "reality",
                "subject": "site.tx-1",
                "measurand": {
                    "id": "mass.disposed",
                    "family": {"family": "world", "operator": "op.scale"}
                },
                "support": "day.2026-01-01",
                "valid_from": "2026-01-01",
                "valid_to": "2026-01-02",
                "as_of": "2026-01-02T00:00:00Z",
                "cut": "cut.head",
                "value": {
                    "kind": "point",
                    "value": {"amount": "12.50", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                },
                "evidence": {"class": "measured", "instrument": "certified_scale"},
                "knowledge": {
                    "availability": {"state": "observed"},
                    "freshness": {"state": "current"},
                    "consistency": {"state": "consistent"},
                    "visibility": {"state": "visible"},
                    "estimation": "known"
                },
                "lineage": [{"event": "obs.scale-1", "citations": ["src.tceq"], "shared_errors": ["err.scale-cal"]}],
                "ancestry": [],
                "verification": "source_inspected",
                "basis": mass_basis(),
                "forecast": null,
                "supersedes": null
            },
            {
                "id": "claim.estimated-2",
                "world": "reality",
                "subject": "site.tx-1",
                "measurand": {
                    "id": "mass.disposed",
                    "family": {"family": "world", "operator": "op.scale"}
                },
                "support": "day.2026-01-01",
                "valid_from": "2026-01-01",
                "valid_to": "2026-01-02",
                "as_of": "2026-01-02T00:00:00Z",
                "cut": "cut.head",
                "value": {
                    "kind": "point",
                    "value": {"amount": "15.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                },
                "evidence": {"class": "modelled_calibrated", "model": "mod.v1", "calibration": "cal.tx-2026"},
                "knowledge": {
                    "availability": {"state": "observed"},
                    "freshness": {"state": "stale", "clock": "clk.annual"},
                    "consistency": {"state": "consistent"},
                    "visibility": {"state": "visible"},
                    "estimation": "estimated"
                },
                "lineage": [{"event": "obs.scale-1", "citations": ["src.ghgrp"], "shared_errors": []}],
                "ancestry": [{"claim": "claim.measured-1", "evidence": {"class": "measured", "instrument": "certified_scale"}, "world": "reality"}],
                "verification": "arithmetic_reproduced",
                "basis": mass_basis(),
                "forecast": null,
                "supersedes": "claim.measured-1"
            },
            {
                "id": "claim.independent-3",
                "world": "reality",
                "subject": "site.tx-1",
                "measurand": {
                    "id": "mass.disposed",
                    "family": {"family": "world", "operator": "op.survey"}
                },
                "support": "day.2026-01-01",
                "valid_from": "2026-01-01",
                "valid_to": "2026-01-02",
                "as_of": "2026-01-02T00:00:00Z",
                "cut": "cut.head",
                "value": {
                    "kind": "point",
                    "value": {"amount": "13.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                },
                "evidence": {"class": "measured", "instrument": "survey"},
                "knowledge": {
                    "availability": {"state": "observed"},
                    "freshness": {"state": "current"},
                    "consistency": {"state": "consistent"},
                    "visibility": {"state": "visible"},
                    "estimation": "known"
                },
                "lineage": [{"event": "obs.lidar-99", "citations": ["src.drone"], "shared_errors": []}],
                "ancestry": [],
                "verification": "source_inspected",
                "basis": mass_basis(),
                "forecast": null,
                "supersedes": null
            },
            {
                "id": "claim.backcast-derived",
                "world": "reality",
                "subject": "site.tx-1",
                "measurand": {
                    "id": "mass.cumulative",
                    "family": {"family": "world", "operator": "op.ghgrp"}
                },
                "support": "year.2010",
                "valid_from": "2010-01-01",
                "valid_to": "2011-01-01",
                "as_of": "2026-01-02T00:00:00Z",
                "cut": "cut.head",
                "value": {
                    "kind": "point",
                    "value": {"amount": "500000", "quantum": "1", "unit": "st", "basis": "as_received"}
                },
                "evidence": {"class": "derived", "derivation": "der.sum"},
                "knowledge": {
                    "availability": {"state": "observed"},
                    "freshness": {"state": "current"},
                    "consistency": {"state": "consistent"},
                    "visibility": {"state": "visible"},
                    "estimation": "estimated"
                },
                "lineage": [{"event": "obs.ghgrp-other", "citations": ["src.ghgrp"], "shared_errors": []}],
                "ancestry": [{"claim": "claim.ghgrp-other", "evidence": {"class": "reported", "reporter": "src.ghgrp", "method": "other"}, "world": "reality"}],
                "verification": null,
                "basis": mass_basis(),
                "forecast": null,
                "supersedes": null
            },
            {
                "id": "claim.missing-evidence",
                "world": "reality",
                "subject": "site.tx-1",
                "measurand": {
                    "id": "mass.disposed",
                    "family": {"family": "world", "operator": "op.scale"}
                },
                "support": "day.2026-01-01",
                "valid_from": "2026-01-01",
                "valid_to": "2026-01-02",
                "as_of": "2026-01-02T00:00:00Z",
                "cut": "cut.head",
                "value": {
                    "kind": "point",
                    "value": {"amount": "12.50", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                },
                "evidence": null,
                "knowledge": {
                    "availability": {"state": "observed"},
                    "freshness": {"state": "current"},
                    "consistency": {"state": "consistent"},
                    "visibility": {"state": "visible"},
                    "estimation": "known"
                },
                "lineage": [],
                "ancestry": [],
                "verification": null,
                "basis": mass_basis(),
                "forecast": null,
                "supersedes": null
            }
        ],
        "sets": [
            {
                "id": "set.overlap",
                "subject": "site.tx-1",
                "target": "mass.remaining",
                "common_basis": mass_basis(),
                "members": [
                    {
                        "method": "method.a",
                        "claim": "claim.m-a",
                        "evidence": {"class": "reported", "reporter": "src.tceq", "method": "scales"},
                        "basis": mass_basis(),
                        "knowledge": {
                            "availability": {"state": "observed"},
                            "freshness": {"state": "current"},
                            "consistency": {"state": "consistent"},
                            "visibility": {"state": "visible"},
                            "estimation": "known"
                        },
                        "semantics": {
                            "target": "mass.remaining",
                            "interp": "certified_enclosure",
                            "nominal_coverage": null,
                            "population": "site.tx-1",
                            "conditioning": "cond.as-is",
                            "assumptions": "asm.v1",
                            "dependence": "dep.none"
                        },
                        "lo": {"amount": "100.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "140.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    },
                    {
                        "method": "method.b",
                        "claim": "claim.m-b",
                        "evidence": {"class": "reported", "reporter": "src.ghgrp", "method": "calculated"},
                        "basis": mass_basis(),
                        "knowledge": {
                            "availability": {"state": "observed"},
                            "freshness": {"state": "current"},
                            "consistency": {"state": "consistent"},
                            "visibility": {"state": "visible"},
                            "estimation": "estimated"
                        },
                        "semantics": {
                            "target": "mass.remaining",
                            "interp": "certified_enclosure",
                            "nominal_coverage": null,
                            "population": "site.tx-1",
                            "conditioning": "cond.as-is",
                            "assumptions": "asm.v1",
                            "dependence": "dep.none"
                        },
                        "lo": {"amount": "120.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "160.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    }
                ],
                "fusion": {"rule": "intersect"},
                "coverage": "decision_grade"
            },
            {
                "id": "set.statistical",
                "subject": "site.tx-1",
                "target": "mass.remaining",
                "common_basis": mass_basis(),
                "members": [
                    {
                        "method": "method.ci1",
                        "claim": "claim.ci-1",
                        "evidence": {"class": "modelled_calibrated", "model": "mod.a", "calibration": "cal.1"},
                        "basis": mass_basis(),
                        "knowledge": {
                            "availability": {"state": "observed"},
                            "freshness": {"state": "current"},
                            "consistency": {"state": "consistent"},
                            "visibility": {"state": "visible"},
                            "estimation": "estimated"
                        },
                        "semantics": {
                            "target": "mass.remaining",
                            "interp": "statistical_interval",
                            "nominal_coverage": "0.95",
                            "population": "site.tx-1",
                            "conditioning": "cond.as-is",
                            "assumptions": "asm.v1",
                            "dependence": "dep.none"
                        },
                        "lo": {"amount": "100.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "150.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    },
                    {
                        "method": "method.ci2",
                        "claim": "claim.ci-2",
                        "evidence": {"class": "modelled_calibrated", "model": "mod.b", "calibration": "cal.2"},
                        "basis": mass_basis(),
                        "knowledge": {
                            "availability": {"state": "observed"},
                            "freshness": {"state": "current"},
                            "consistency": {"state": "consistent"},
                            "visibility": {"state": "visible"},
                            "estimation": "estimated"
                        },
                        "semantics": {
                            "target": "mass.remaining",
                            "interp": "statistical_interval",
                            "nominal_coverage": "0.95",
                            "population": "site.tx-1",
                            "conditioning": "cond.as-is",
                            "assumptions": "asm.v1",
                            "dependence": "dep.none"
                        },
                        "lo": {"amount": "110.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "170.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    }
                ],
                "fusion": {"rule": "intersect"},
                "coverage": "quantified_one_method"
            },
            {
                "id": "set.contradiction",
                "subject": "site.tx-1",
                "target": "mass.remaining",
                "common_basis": mass_basis(),
                "members": [
                    {
                        "method": "method.low",
                        "claim": "claim.low",
                        "evidence": {"class": "reported", "reporter": "src.tceq", "method": "scales"},
                        "basis": mass_basis(),
                        "knowledge": {
                            "availability": {"state": "observed"},
                            "freshness": {"state": "current"},
                            "consistency": {"state": "consistent"},
                            "visibility": {"state": "visible"},
                            "estimation": "known"
                        },
                        "semantics": {
                            "target": "mass.remaining",
                            "interp": "certified_enclosure",
                            "nominal_coverage": null,
                            "population": "site.tx-1",
                            "conditioning": "cond.as-is",
                            "assumptions": "asm.v1",
                            "dependence": "dep.none"
                        },
                        "lo": {"amount": "50.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "80.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    },
                    {
                        "method": "method.high",
                        "claim": "claim.high",
                        "evidence": {"class": "reported", "reporter": "src.ghgrp", "method": "calculated"},
                        "basis": mass_basis(),
                        "knowledge": {
                            "availability": {"state": "observed"},
                            "freshness": {"state": "current"},
                            "consistency": {"state": "consistent"},
                            "visibility": {"state": "visible"},
                            "estimation": "known"
                        },
                        "semantics": {
                            "target": "mass.remaining",
                            "interp": "certified_enclosure",
                            "nominal_coverage": null,
                            "population": "site.tx-1",
                            "conditioning": "cond.as-is",
                            "assumptions": "asm.v1",
                            "dependence": "dep.none"
                        },
                        "lo": {"amount": "120.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "150.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    }
                ],
                "fusion": {"rule": "intersect"},
                "coverage": "decision_grade"
            }
        ]
    });
    std::fs::write(&store_path, serde_json::to_vec_pretty(&store).unwrap()).unwrap();
    store_path.to_str().unwrap().to_string()
}

#[test]
fn claim_verbs_end_to_end_show_why_lineage_diff_fuse_and_refusals() {
    let dir = fresh("claim-e2e");
    let store = write_claim_store(&dir.0);
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claim-cli-local".into());
    let mut log = String::new();

    // 1. claim show (valid value claim)
    let (exit, _, v) = run_fwaste(
        "claim-show-valid",
        &[
            "claim",
            "show",
            "claim.measured-1",
            "--store",
            &store,
            "--require-known",
            "--cite-as-measured",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["kind"], "value");
    assert_eq!(v["result"]["value"]["value"]["amount"], "12.50");

    // 2. claim show missing evidence -> FWASTE-REF-210 (exit 3)
    let (exit, env, _) = run_fwaste(
        "claim-show-ref-210",
        &["claim", "show", "claim.missing-evidence", "--store", &store],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-210");

    // 3. claim show --require-known on Estimated -> FWASTE-REF-201 (exit 3)
    let (exit, env, _) = run_fwaste(
        "claim-show-ref-201",
        &[
            "claim",
            "show",
            "claim.estimated-2",
            "--store",
            &store,
            "--require-known",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-201");

    // 4. claim show --cite-as-measured on derived claim with back-cast ancestor -> FWASTE-REF-232 (exit 4)
    let (exit, env, _) = run_fwaste(
        "claim-show-ref-232",
        &[
            "claim",
            "show",
            "claim.backcast-derived",
            "--store",
            &store,
            "--cite-as-measured",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 4);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-232");

    // 5. claim why flags back-cast & staleness warnings
    let (exit, _, v) = run_fwaste(
        "claim-why-backcast",
        &["claim", "why", "claim.backcast-derived", "--store", &store],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["back_cast_in_ancestry"], true);
    assert!(!v["result"]["warnings"].as_array().unwrap().is_empty());

    // 6. claim lineage walks transitive DAG and detects shared lineage (REF-214) vs independent
    let (exit, _, v) = run_fwaste(
        "claim-lineage-independent",
        &[
            "claim",
            "lineage",
            "claim.estimated-2",
            "--store",
            &store,
            "--against",
            "claim.independent-3",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["independence_checked"], true);
    assert_eq!(v["result"]["nodes"].as_array().unwrap().len(), 2);
    assert!(
        v["result"]["calibrations"]
            .as_array()
            .unwrap()
            .contains(&json!("cal.tx-2026"))
    );

    let (exit, env, _) = run_fwaste(
        "claim-lineage-ref-214",
        &[
            "claim",
            "lineage",
            "claim.estimated-2",
            "--store",
            &store,
            "--against",
            "claim.measured-1",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-214");

    // 7. claim diff computes exact point delta and refuses --assume-independent on shared lineage
    let (exit, _, v) = run_fwaste(
        "claim-diff-delta",
        &[
            "claim",
            "diff",
            "claim.measured-1",
            "claim.estimated-2",
            "--store",
            &store,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["independent"], false);
    assert_eq!(v["result"]["point_delta_b_minus_a"], "2.50 st");

    let (exit, env, _) = run_fwaste(
        "claim-diff-ref-214",
        &[
            "claim",
            "diff",
            "claim.measured-1",
            "claim.estimated-2",
            "--store",
            &store,
            "--assume-independent",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-214");

    // 8. claim fuse: intersect overlapping certified enclosures -> [120.00, 140.00]
    let (exit, _, v) = run_fwaste(
        "claim-fuse-intersect-ok",
        &[
            "claim",
            "fuse",
            "--rule",
            "intersect",
            "--store",
            &store,
            "--set",
            "set.overlap",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["combined"]["result"], "interval");
    assert_eq!(v["result"]["combined"]["lo"]["amount"], "120.00");
    assert_eq!(v["result"]["combined"]["hi"]["amount"], "140.00");

    // 9. claim fuse: intersecting statistical intervals -> FWASTE-REF-213 (exit 3), next action --rule union works
    let (exit, env, _) = run_fwaste(
        "claim-fuse-ref-213",
        &[
            "claim",
            "fuse",
            "--rule",
            "intersect",
            "--store",
            &store,
            "--set",
            "set.statistical",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-213");
    assert_eq!(
        env.refusals[0].next.argv,
        vec!["fwaste", "claim", "fuse", "--rule", "union"]
    );

    let (exit, _, v) = run_fwaste(
        "claim-fuse-union-ok",
        &[
            "claim",
            "fuse",
            "--rule",
            "union",
            "--store",
            &store,
            "--set",
            "set.statistical",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["combined"]["lo"]["amount"], "100.00");
    assert_eq!(v["result"]["combined"]["hi"]["amount"], "170.00");

    // 10. claim fuse --point on overlapping set -> FWASTE-REF-230 (exit 3) returning set
    let (exit, env, v) = run_fwaste(
        "claim-fuse-point-ref-230",
        &[
            "claim",
            "fuse",
            "--rule",
            "intersect",
            "--store",
            &store,
            "--set",
            "set.overlap",
            "--point",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-230");
    assert_eq!(v["result"]["set"]["id"], "set.overlap");

    // 11. claim fuse --point on disjoint set -> FWASTE-REF-904 (exit 4) returning contradiction with both members
    let (exit, env, v) = run_fwaste(
        "claim-fuse-point-ref-904",
        &[
            "claim",
            "fuse",
            "--rule",
            "intersect",
            "--store",
            &store,
            "--set",
            "set.contradiction",
            "--point",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 4);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-904");
    assert_eq!(v["result"]["combined"]["result"], "empty");
    assert_eq!(
        v["result"]["combined"]["contradiction"]["members"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let logged = check_steps(&log, &run_id).expect("every ADR-VER-04 line must pass check_steps");
    assert_eq!(logged, 14);
}
