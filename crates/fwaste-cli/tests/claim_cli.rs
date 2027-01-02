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
    run_with_store(step, args, run_id, log, None)
}

fn run_with_store(
    step: &str,
    args: &[&str],
    run_id: &str,
    log: &mut String,
    store: Option<&str>,
) -> (i32, Envelope, Value) {
    let cwd = fresh("empty");
    let started = Instant::now();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fwaste"));
    cmd.args(args)
        .current_dir(&cwd.0)
        .env_remove("FWASTE_CLAIM_STORE");
    let mut prefix = String::new();
    if let Some(path) = store {
        cmd.env("FWASTE_CLAIM_STORE", path);
        prefix = format!("env FWASTE_CLAIM_STORE='{}' ", path.replace('\'', "'\\''"));
    }
    let out = cmd.output().expect("run fwaste");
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
        "command": format!("{prefix}fwaste {}", args.iter().map(|s| {
            if s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b)) {
                s.to_string()
            } else {
                format!("'{}'", s.replace('\'', "'\\''"))
            }
        }).collect::<Vec<_>>().join(" ")),
        "exit_code": exit,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
        "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
        "next_actions": env.next_actions.iter().map(|n| serde_json::to_value(n).unwrap()).collect::<Vec<_>>(),
    })
    .to_string();
    println!("\n{line}");
    log.push_str(&line);
    log.push('\n');
    (exit, env, value)
}

fn follow(
    step: &str,
    env: &Envelope,
    store: &str,
    command: &[&str],
    run: &str,
    log: &mut String,
) -> Value {
    assert_eq!(env.refusals.len(), 1);
    let action = &env.refusals[0].next;
    assert_eq!(env.next_actions.as_slice(), std::slice::from_ref(action));
    assert!(!action.why.is_empty());
    let pin = format!("sha256:{:x}", Sha256::digest(std::fs::read(store).unwrap()));
    let mut expected = vec!["fwaste"];
    if env.world == fwaste_wire::envelope::World::Shadow {
        expected.extend(["--world", "shadow"]);
    }
    if let Some(principal) = env.principal.as_deref() {
        expected.extend(["--principal", principal]);
    }
    expected.extend(["--as-of", &env.as_of, "claim"]);
    expected.extend_from_slice(command);
    expected.extend(["--store", store, "--pin", &pin]);
    let argv: Vec<_> = action.argv.iter().map(String::as_str).collect();
    assert_eq!(argv, expected);
    let (exit, next, _) = run_fwaste(step, &argv[1..], run, log);
    assert_eq!(exit, 0, "{step}: {next:?}");
    assert_eq!(next.world, env.world);
    assert_eq!(next.principal, env.principal);
    assert_eq!(next.as_of, env.as_of);
    assert_eq!(next.mandate, env.mandate);
    assert!(next.refusals.is_empty());
    next.result.unwrap()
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
    let fields = follow(
        "claim-missing-fields",
        &env,
        &store,
        &["why", "claim.missing-evidence", "--check-fields"],
        &run_id,
        &mut log,
    );
    assert_eq!(fields["missing_fields"], json!(["evidence"]));
    assert!(fields.get("claim").is_none() && fields.get("value").is_none());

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
    let detail = follow(
        "claim-inspect-estimate",
        &env,
        &store,
        &["why", "claim.estimated-2"],
        &run_id,
        &mut log,
    );
    assert_eq!(detail["claim"]["knowledge"]["estimation"], "estimated");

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
    let detail = follow(
        "claim-inspect-source",
        &env,
        &store,
        &["why", "claim.backcast-derived"],
        &run_id,
        &mut log,
    );
    assert_eq!(detail["back_cast_in_ancestry"], true);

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
    let compared = follow(
        "claim-compare-lineage",
        &env,
        &store,
        &["diff", "claim.estimated-2", "claim.measured-1"],
        &run_id,
        &mut log,
    );
    assert_eq!(compared["independent"], false);
    assert_eq!(
        compared["shared_lineage_evidence"],
        json!(env.refusals[0].evidence)
    );
    assert!(!env.refusals[0].evidence.is_empty());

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
    let compared = follow(
        "claim-compare-dependence",
        &env,
        &store,
        &["diff", "claim.measured-1", "claim.estimated-2"],
        &run_id,
        &mut log,
    );
    assert_eq!(compared, v["result"]);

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
    let union = follow(
        "claim-fuse-union-ok",
        &env,
        &store,
        &["fuse", "--rule", "union", "--set", "set.statistical"],
        &run_id,
        &mut log,
    );
    assert_eq!(union["combined"]["lo"]["amount"], "100.00");
    assert_eq!(union["combined"]["hi"]["amount"], "170.00");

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
    let set = follow(
        "claim-fuse-keep-set",
        &env,
        &store,
        &["fuse", "--rule", "intersect", "--set", "set.overlap"],
        &run_id,
        &mut log,
    );
    assert_eq!(set["set"], v["result"]["set"]);
    assert_eq!(set["combined"], v["result"]["combined"]);
    assert_eq!(set["contradiction"], false);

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

    let conflict = follow(
        "claim-fuse-keep-contradiction",
        &env,
        &store,
        &["fuse", "--rule", "intersect", "--set", "set.contradiction"],
        &run_id,
        &mut log,
    );
    assert_eq!(conflict["set"], v["result"]["set"]);
    assert_eq!(conflict["combined"], v["result"]["combined"]);
    assert_eq!(conflict["contradiction"], true);
    let logged = check_steps(&log, &run_id).expect("every ADR-VER-04 line must pass check_steps");
    assert_eq!(logged, 21);
}

#[test]
fn absence_needs_applicability_at_the_original_cut_and_never_means_zero() {
    let dir = fresh("absence and evidence");
    let store = write_claim_store(&dir.0);
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claim-absence".into());
    let mut log = String::new();
    let mut input: Value = serde_json::from_slice(&std::fs::read(&store).unwrap()).unwrap();
    let mut threshold = input["claims"][0].clone();
    threshold["id"] = json!("claim.threshold");
    threshold["measurand"]["id"] = json!("generation.applicability");
    threshold["value"] = json!({"kind":"category","category":"below_threshold"});
    let mut absent = threshold.clone();
    absent["id"] = json!("claim.absent");
    absent["measurand"]["id"] = json!("generation.mass");
    absent["value"] = json!({"kind":"absent","absence":{"class":"a3","source":"epa.ghgrp_hh",
        "effort":null,"expires":null,"applicability":"claim.threshold"}});
    absent["knowledge"]["availability"] =
        json!({"state":"confirmed_censored","applicability":"claim.threshold"});
    absent["knowledge"]["estimation"] = json!("unknown");
    let mut unknown = absent.clone();
    unknown["id"] = json!("claim.unmatched");
    unknown["value"]["absence"]["class"] = json!("a5");
    unknown["value"]["absence"]["applicability"] = Value::Null;
    unknown["knowledge"]["availability"] = json!({"state":"unmatched"});
    input["claims"] = json!([absent, unknown, threshold]);
    let save =
        |data: &Value| std::fs::write(&store, serde_json::to_vec_pretty(data).unwrap()).unwrap();
    save(&input);
    let read = |name: &str, id: &str, reading: &str, log: &mut String| {
        run_fwaste(
            name,
            &[
                "--world",
                "shadow",
                "--principal",
                "inspector",
                "--as-of",
                "2026-12-02T00:00:00Z",
                "claim",
                "show",
                id,
                "--store",
                &store,
                "--read-absence",
                reading,
            ],
            &run,
            log,
        )
    };
    let (exit, _, data) = read("censor-generation", "claim.absent", "censored", &mut log);
    assert_eq!(exit, 0);
    assert_eq!(data["result"]["reading"], "censored");
    assert_eq!(data["result"]["scope"], "generation");
    assert_eq!(data["result"]["threshold_independently_verified"], false);
    assert_eq!(data["result"].get("capacity_bound"), Some(&Value::Null));
    for (name, id, reading, class) in [
        ("no-zero-a3", "claim.absent", "zero", "a3"),
        ("no-zero-a5", "claim.unmatched", "zero", "a5"),
        ("no-censor-a5", "claim.unmatched", "censored", "a5"),
    ] {
        let (exit, env, _) = read(name, id, reading, &mut log);
        assert_eq!(exit, 3);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-217");
        assert!(env.result.is_none());
        let next = follow(
            &format!("{name}-why"),
            &env,
            &store,
            &["why", id],
            &run,
            &mut log,
        );
        assert_eq!(next["absence"]["class"], class);
        assert_eq!(next["claim"]["value"]["kind"], "absent");
        assert_eq!(next["claim"]["knowledge"]["estimation"], "unknown");
    }
    // Reject a record from another site, a later answer, and a dangling pointer.
    for (name, field, new) in [
        ("wrong-site", "subject", "site.tx-2"),
        ("late-applicability", "as_of", "2026-01-02T00:00:01Z"),
        ("missing-applicability", "id", "claim.unrelated"),
    ] {
        let mut changed = input.clone();
        changed["claims"][2][field] = json!(new);
        save(&changed);
        let (exit, env, _) = read(name, "claim.absent", "censored", &mut log);
        assert_eq!(exit, 3);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-217");
        let next = follow(
            &format!("{name}-why"),
            &env,
            &store,
            &["why", "claim.absent"],
            &run,
            &mut log,
        );
        assert_eq!(next["absence"]["applicability"], "claim.threshold");
    }
    assert_eq!(check_steps(&log, &run), Ok(13));
}

#[test]
fn follow_the_faulting_operand_reject_replacement_and_ambiguous_rows() {
    let dir = fresh("store with spaces");
    let store = write_claim_store(&dir.0);
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claim-identity".into());
    let mut log = String::new();
    let mut input: Value = serde_json::from_slice(&std::fs::read(&store).unwrap()).unwrap();
    input["claims"][4].as_object_mut().unwrap().remove("basis");
    let bytes = serde_json::to_vec(&input).unwrap();
    std::fs::write(&store, &bytes).unwrap();
    let (exit, env, _) = run_fwaste(
        "second-operand",
        &[
            "--as-of",
            "2026-01-02T00:00:00Z",
            "claim",
            "diff",
            "claim.measured-1",
            "claim.missing-evidence",
            "--store",
            &store,
        ],
        &run,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-210");
    let next = follow(
        "inventory-missing",
        &env,
        &store,
        &["why", "claim.missing-evidence", "--check-fields"],
        &run,
        &mut log,
    );
    assert_eq!(next["missing_fields"], json!(["evidence", "basis"]));
    assert!(next.get("claim").is_none() && next.get("value").is_none());
    // Even a semantically harmless byte change requires an explicit new review.
    std::fs::write(&store, serde_json::to_vec_pretty(&input).unwrap()).unwrap();
    let argv = env.next_actions[0].argv[1..]
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let (exit, wrong, _) = run_fwaste("replaced-file", &argv, &run, &mut log);
    assert_eq!(exit, 8);
    assert_eq!(wrong.refusals[0].code, "FWASTE-REF-530");
    assert!(wrong.result.is_none());
    assert!(wrong.next_actions[0].argv.is_empty());
    let (exit, hidden, _) = run_fwaste(
        "before-observation",
        &[
            "--as-of",
            "2026-01-01T23:59:59Z",
            "claim",
            "show",
            "claim.measured-1",
            "--store",
            &store,
        ],
        &run,
        &mut log,
    );
    assert_eq!(exit, 5);
    assert!(hidden.result.is_none());
    for (array, name) in [("claims", "duplicate-claim"), ("sets", "duplicate-set")] {
        let mut changed = input.clone();
        let mut other = changed[array][0].clone();
        other["subject"] = json!("site.tx-2");
        changed[array].as_array_mut().unwrap().push(other);
        std::fs::write(&store, serde_json::to_vec(&changed).unwrap()).unwrap();
        for verb in ["show", "lineage"] {
            let (exit, bad, _) = run_fwaste(
                &format!("{name}-{verb}"),
                &["claim", verb, "claim.measured-1", "--store", &store],
                &run,
                &mut log,
            );
            assert_eq!(exit, 2);
            assert!(bad.result.is_none());
            assert!(bad.next_actions[0].why.contains("duplicate"));
        }
    }
    let duplicate = String::from_utf8(bytes).unwrap().replacen(
        r#""evidence":"#,
        r#""evidence":null,"evidence":"#,
        1,
    );
    std::fs::write(&store, duplicate).unwrap();
    let (exit, bad, _) = run_fwaste(
        "duplicate-key",
        &["claim", "show", "claim.measured-1", "--store", &store],
        &run,
        &mut log,
    );
    assert_eq!(exit, 2);
    assert!(bad.result.is_none());
    assert_eq!(check_steps(&log, &run), Ok(9));
}

#[test]
fn a_remedy_neither_drops_the_grant_nor_escapes_quarantine() {
    let dir = fresh("mandate and claims");
    let store = write_claim_store(&dir.0);
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claim-grant".into());
    let mut log = String::new();
    let file = dir.0.join("mandate.json");
    let write = |verbs: &[&str], quarantine, owner: &str| {
        let grant = json!({
            "id":"mandate.inspection", "world":"shadow", "principal":"reviewer",
            "desk":"disposal", "granted_by":owner, "policy_id":"policy.inspection",
            "policy_quarantined":quarantine, "expires_at_secs":4_102_444_800i64,
            "allowed_verbs":verbs, "exposure_limits":[],
        });
        std::fs::write(&file, serde_json::to_vec(&grant).unwrap()).unwrap();
    };
    let context = [
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--mandate",
        file.to_str().unwrap(),
        "--as-of",
        "2026-01-02T00:00:00Z",
    ];
    let request = [
        context.as_slice(),
        &[
            "claim",
            "show",
            "claim.estimated-2",
            "--require-known",
            "--store",
            &store,
        ],
    ]
    .concat();
    write(&["claim.show"], false, "charter.lead");
    let (code, restricted, _) = run_fwaste("why-needs-grant", &request, &run, &mut log);
    assert_eq!(code, 3);
    assert_eq!(restricted.refusals[0].code, "FWASTE-REF-201");
    assert_eq!(restricted.refusals[0].next, restricted.next_actions[0]);
    assert!(restricted.next_actions[0].argv.is_empty());
    assert!(restricted.next_actions[0].why.contains("claim.why"));
    let verbs = &["claim.show", "claim.why"];
    write(verbs, false, "charter.lead");
    let (code, env, _) = run_fwaste("why-with-grant", &request, &run, &mut log);
    assert_eq!(code, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-201");
    let argv: Vec<_> = env.next_actions[0]
        .argv
        .iter()
        .map(String::as_str)
        .collect();
    let digest = format!(
        "sha256:{:x}",
        Sha256::digest(std::fs::read(&store).unwrap())
    );
    assert_eq!(
        argv,
        [
            &["fwaste"][..],
            &context,
            &[
                "claim",
                "why",
                "claim.estimated-2",
                "--store",
                &store,
                "--pin",
                &digest
            ]
        ]
        .concat()
    );
    let (code, detail, _) = run_fwaste("inspect-under-grant", &argv[1..], &run, &mut log);
    assert_eq!(code, 0);
    assert_eq!(detail.mandate.as_deref(), Some("mandate.inspection"));
    assert_eq!(detail.principal, env.principal);
    assert_eq!(detail.world, env.world);
    assert_eq!(detail.as_of, env.as_of);
    for (name, quarantine, owner, refusal) in [
        (
            "quarantined-between-reads",
            true,
            "charter.lead",
            "FWASTE-REF-306",
        ),
        (
            "self-granted-between-reads",
            false,
            "reviewer",
            "FWASTE-REF-305",
        ),
    ] {
        write(verbs, quarantine, owner);
        let (code, denied, _) = run_fwaste(name, &argv[1..], &run, &mut log);
        assert_eq!(code, 7);
        assert_eq!(denied.refusals[0].code, refusal);
        assert!(denied.result.is_none());
        assert_eq!(denied.world, env.world);
        assert_eq!(denied.mandate, env.mandate);
    }
    assert_eq!(check_steps(&log, &run), Ok(5));

    let mut review = String::new();
    write(&["claim.show"], false, "charter.lead");
    let args = [
        context.as_slice(),
        &["claim", "show", "claim.measured-1", "--plan"],
    ]
    .concat();
    let (code, planned, _) =
        run_with_store("granted-preview", &args, &run, &mut review, Some(&store));
    assert_eq!(code, 0, "{planned:?}");
    let argv: Vec<_> = planned.next_actions[0]
        .argv
        .iter()
        .skip(1)
        .map(String::as_str)
        .collect();
    let (code, read, _) = run_fwaste("granted-follow", &argv, &run, &mut review);
    assert_eq!(code, 0);
    assert_eq!(read.world, planned.world);
    assert_eq!(read.as_of, planned.as_of);
    assert_eq!(read.mandate, planned.mandate);
    assert_eq!(read.principal, planned.principal);
    write(&["claim.why"], false, "charter.lead");
    let (code, denied, _) = run_fwaste("granted-revoked", &argv, &run, &mut review);
    assert_eq!(code, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    assert!(denied.result.is_none());
    assert_eq!(check_steps(&review, &run), Ok(3));
}

#[test]
fn preview_binds_the_store_selected_by_the_environment_for_every_claim_read() {
    let dir = fresh("inspected claims");
    let file = write_claim_store(&dir.0);
    let bytes = std::fs::read(&file).unwrap();
    let pin = format!("sha256:{:x}", Sha256::digest(&bytes));
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claim-preview".into());
    let mut log = String::new();
    let mut delayed = Vec::new();
    let at = ["--as-of", "2026-01-02T00:00:00Z", "claim"];
    let reads: [&[&str]; 5] = [
        &[
            "show",
            "claim.measured-1",
            "--require-known",
            "--cite-as-measured",
        ],
        &["why", "claim.missing-evidence", "--check-fields"],
        &[
            "lineage",
            "claim.estimated-2",
            "--against",
            "claim.independent-3",
        ],
        &["diff", "claim.measured-1", "claim.estimated-2"],
        &["fuse", "--set", "set.overlap", "--rule", "intersect"],
    ];
    for words in reads {
        let name = words[0];
        let direct = [at.as_slice(), words, &["--store", &file]].concat();
        let (code, read, _) = run_fwaste(&format!("{name}-explicit"), &direct, &run, &mut log);
        assert_eq!(code, 0, "{read:?}");
        let preview = [at.as_slice(), words, &["--plan"]].concat();
        let (code, env, _) = run_with_store(
            &format!("{name}-preview"),
            &preview,
            &run,
            &mut log,
            Some(&file),
        );
        assert_eq!(code, 0, "{env:?}");
        assert_eq!(env.as_of, read.as_of);
        assert!(env.receipts.is_empty() && env.plan_digest.is_none());
        let result = env.result.unwrap();
        assert_eq!(result.as_object().unwrap().len(), 2);
        assert_eq!(result["kind"], "report");
        assert_eq!(result["plan"]["pin"], pin);
        assert_eq!(result["plan"]["verbs"], json!([read.verb]));
        assert_eq!(result["plan"]["ready"], true);
        assert_eq!(result["plan"]["commit_supported"], false);
        assert_eq!(env.next_actions.len(), 1);
        delayed = env.next_actions[0].argv.clone();
        assert_eq!(delayed[0], "fwaste");
        let args: Vec<_> = delayed.iter().skip(1).map(String::as_str).collect();
        assert!(args.windows(2).any(|w| w == ["--store", file.as_str()]));
        assert!(args.windows(2).any(|w| w == ["--pin", pin.as_str()]));
        assert!(!args.contains(&"--plan"));
        let (code, followed, _) = run_fwaste(&format!("{name}-reopen"), &args, &run, &mut log);
        assert_eq!(code, 0);
        assert_eq!(followed, read);
    }
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    // Even an equivalent JSON document is a different file for review.
    std::fs::write(&file, [bytes.as_slice(), b"\n"].concat()).unwrap();
    let args: Vec<_> = delayed.iter().skip(1).map(String::as_str).collect();
    let (code, changed, _) = run_fwaste("preview-replaced", &args, &run, &mut log);
    assert_eq!(code, 8);
    assert_eq!(changed.refusals[0].code, "FWASTE-REF-530");
    assert!(changed.result.is_none());
    assert_eq!(check_steps(&log, &run), Ok(16));
}

#[test]
fn preview_keeps_claim_failures_and_their_recovery_exact() {
    let dir = fresh("claim exceptions");
    let file = write_claim_store(&dir.0);
    let missing = dir.0.join("unavailable.json");
    let pin = format!("sha256:{}", "0".repeat(64));
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claim-review".into());
    let mut log = String::new();
    let cases: [(&str, &[&str], i32); 6] = [
        ("absent", &["show", "claim.measured-1"], 5),
        ("earlier", &["show", "claim.measured-1"], 5),
        ("pinned", &["show", "claim.measured-1", "--pin", &pin], 8),
        ("fields", &["show", "claim.missing-evidence"], 3),
        (
            "disputed",
            &["fuse", "--set", "set.contradiction", "--point"],
            4,
        ),
        (
            "shared",
            &[
                "diff",
                "claim.measured-1",
                "claim.estimated-2",
                "--assume-independent",
            ],
            3,
        ),
    ];
    for (name, words, want) in cases {
        let cut = if name == "earlier" {
            "2026-01-01T23:59:59Z"
        } else {
            "2026-01-02T00:00:00Z"
        };
        let store = if name == "absent" {
            missing.to_str().unwrap()
        } else {
            &file
        };
        let mut args = [&["--as-of", cut, "claim"][..], words, &["--store", store]].concat();
        let (code, read, _) = run_fwaste(&format!("{name}-read"), &args, &run, &mut log);
        assert_eq!(code, want, "{read:?}");
        args.push("--plan");
        let (code, planned, _) = run_fwaste(&format!("{name}-plan"), &args, &run, &mut log);
        assert_eq!(code, want);
        assert_eq!(planned, read);
    }
    assert_eq!(check_steps(&log, &run), Ok(12));
}
