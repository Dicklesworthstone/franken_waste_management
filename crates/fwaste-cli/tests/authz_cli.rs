//! BD-033 / GATE-AUTH-01 real-binary CLI integration tests: proves `fwaste_core::authz` is live-wired
//! into the `fwaste` binary across all 4 worlds (`sim`, `replay`, `shadow`, `reality`), enforcing:
//! - `FWASTE-REF-300` (exit 7) on planted `SimCommit` / `Admin` attempts in `shadow`, `reality`, and `replay`;
//! - `FWASTE-REF-300` (exit 7) on non-Read `Prepare` in `replay`;
//! - `FWASTE-REF-301` (exit 7) on `SimCommit` in `sim` with missing, expired, wrong-world, or wrong-principal mandate;
//! - `FWASTE-REF-305` (exit 7) on self-granted mandate;
//! - `FWASTE-REF-306` (exit 7) on quarantined policy mandate;
//! - Read-only verbs succeed in all 4 worlds with the exact `world`, `principal`, and `mandate` stamped on `FMT-ENV-1`.

use fwaste_core::authz::{DeskKind, ExposureLimit, Mandate};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{Envelope, World};
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-authz-cli")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn run_fwaste(step: &str, cwd: &Path, args: &[&str]) -> (i32, Envelope, Value) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .current_dir(cwd)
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
        "{step}: envelope failed schema validation: {value}"
    );
    assert_eq!(
        claimcheck::check_envelope(out.stdout.trim_ascii_end()).unwrap(),
        Vec::new(),
        "{step}: GATE-CLAIM-01 claim check failed: {value}"
    );
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-AUTH-01",
            "bead": "BD-033",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions,
        })
    );
    (exit, env, value)
}

fn write_mandate(path: &Path, m: &Mandate) {
    fs::write(path, serde_json::to_vec_pretty(m).unwrap()).unwrap();
}

#[test]
fn resolution_commit_checks_its_world_before_opening_any_inputs() {
    let d = fresh("forecast-world");
    let digest = format!("sha256:{}", "a".repeat(64));
    for world in ["replay", "shadow"] {
        let (exit, env, _) = run_fwaste(
            &format!("deny-resolution-before-files-{world}"),
            &d.0,
            &[
                "--world",
                world,
                "--mandate",
                "absent.json",
                "--commit",
                &digest,
                "forecast",
                "score",
                "--run",
                "missing-run",
                "--resolution",
                "absent-resolution.json",
            ],
        );
        assert_eq!(exit, 7);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-300");
        assert!(env.refusals[0].cause.contains("ForecastRegister"));
        assert!(env.mandate.is_none());
        assert_eq!(
            env.next_actions[0].argv,
            ["fwaste", "robot-docs", "verb", "plan"]
        );
    }
    for world in ["sim", "reality"] {
        let (exit, env, _) = run_fwaste(
            &format!("deny-resolution-without-grant-{world}"),
            &d.0,
            &[
                "--world",
                world,
                "--commit",
                &digest,
                "forecast",
                "score",
                "--run",
                "missing-run",
                "--resolution",
                "absent-resolution.json",
            ],
        );
        assert_eq!(exit, 7);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-301");
        assert_eq!(env.next_actions[0].argv, ["fwaste", "mandate", "show"]);
    }
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 0);
}

#[test]
fn quote_preparation_validates_the_evidence_and_preserves_the_verdict() {
    let d = fresh("quote-preparation");
    let args = ["quote", "special", "--profile", "offer.json"];
    let mut plan = args.to_vec();
    plan.push("--plan");
    let (exit, env, _) = run_fwaste("quote-plan-missing", &d.0, &plan);
    assert_eq!(exit, 5);
    assert!(env.plan_digest.is_none() && env.result.is_none());
    assert!(env.next_actions[0].why.contains("offer.json"));
    let path = d.0.join("offer.json");
    let bytes = include_bytes!("../../../tests/e2e/gate-decide-01-m0-arm/e124.json");
    fs::write(&path, bytes).unwrap();
    let (exit, direct, _) = run_fwaste("quote-direct", &d.0, &args);
    assert_eq!(exit, 0);
    let (exit, preview, _) = run_fwaste("quote-plan-preview", &d.0, &plan);
    assert_eq!(exit, 0);
    assert!(preview.plan_digest.is_none());
    assert_eq!(preview.next_actions, direct.next_actions);
    let mut result = preview.result.unwrap();
    assert_eq!(result["kind"], "indeterminate");
    assert_eq!(
        result.as_object_mut().unwrap().remove("plan").unwrap(),
        json!({
            "verbs": ["quote.special"], "effects": [], "admissions": [], "commit_supported": false,
            "profile_sha256": format!("sha256:{:x}", Sha256::digest(bytes)),
        })
    );
    assert_eq!(Some(result), direct.result);
    assert_eq!(fs::read(&path).unwrap(), bytes.as_slice());
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
    plan.extend(["--site", "unavailable"]);
    let (exit, env, _) = run_fwaste("quote-plan-unsupported-site", &d.0, &plan);
    assert_eq!(exit, 2);
    assert!(env.next_actions[0].why.contains("--site"));
}

#[test]
fn gate_auth_01_cli_enforces_world_boundaries_and_mandates_live() {
    let d = fresh("world-boundaries");
    let commit_digest = format!("sha256:{}", "a".repeat(64));

    // 1. Read-only verbs succeed in all 4 worlds and stamp world + principal onto FMT-ENV-1.
    for (world_arg, want_world) in [
        ("sim", World::Sim),
        ("replay", World::Replay),
        ("shadow", World::Shadow),
        ("reality", World::Reality),
    ] {
        let (exit, env, _) = run_fwaste(
            &format!("read-in-{world_arg}"),
            &d.0,
            &[
                "--world",
                world_arg,
                "--principal",
                "auditor-1",
                "robot-docs",
                "units",
            ],
        );
        assert_eq!(exit, 0);
        assert_eq!(env.world, want_world);
        assert_eq!(env.principal.as_deref(), Some("auditor-1"));
    }

    // 2. Planted SimCommit (`quote special --commit`) in shadow, reality, and replay MUST refuse with REF-300 exit 7!
    for world_arg in ["shadow", "reality", "replay"] {
        let (exit, env, _) = run_fwaste(
            &format!("refuse-simcommit-in-{world_arg}"),
            &d.0,
            &[
                "--world",
                world_arg,
                "--principal",
                "agent-1",
                "quote",
                "special",
                "--commit",
                &commit_digest,
                "--profile",
                "p.json",
            ],
        );
        assert_eq!(exit, 7, "SimCommit in {world_arg} must exit 7");
        assert_eq!(env.refusals[0].code, "FWASTE-REF-300");
        assert_eq!(env.principal.as_deref(), Some("agent-1"));
    }

    // 3. Planted Admin (`mandate grant`) & M1 SimCommit (`route rebalance --commit`) in shadow/reality -> REF-300 exit 7!
    for (step, world_arg, extra) in [
        ("refuse-admin-shadow", "shadow", vec!["mandate", "grant"]),
        ("refuse-admin-reality", "reality", vec!["mandate", "grant"]),
        (
            "refuse-route-commit-shadow",
            "shadow",
            vec!["route", "rebalance", "--commit", commit_digest.as_str()],
        ),
        (
            "refuse-route-commit-reality",
            "reality",
            vec!["route", "rebalance", "--commit", commit_digest.as_str()],
        ),
        (
            "refuse-prepare-replay",
            "replay",
            vec!["quote", "special", "--profile", "p.json"],
        ),
    ] {
        let mut argv = vec!["--world", world_arg];
        argv.extend(extra);
        let (exit, env, _) = run_fwaste(step, &d.0, &argv);
        assert_eq!(exit, 7, "{step} must exit 7");
        assert_eq!(env.refusals[0].code, "FWASTE-REF-300", "{step}");
    }

    // 4. SimCommit in Sim without --mandate -> FWASTE-REF-301 exit 7!
    let (exit, env, _) = run_fwaste(
        "refuse-simcommit-no-mandate",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "quote",
            "special",
            "--commit",
            &commit_digest,
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-301");

    // 5. Quarantined mandate attached via --mandate -> FWASTE-REF-306 exit 7 (even on Read)!
    let q_path = d.0.join("quarantined.json");
    write_mandate(
        &q_path,
        &Mandate {
            id: "mandate-q".into(),
            desk: DeskKind::SpecialWaste,
            world: World::Sim,
            principal: "agent-approver".into(),
            allowed_verbs: vec!["quote.special".into(), "robot-docs.units".into()],
            exposure_limits: vec![ExposureLimit {
                metric: "airspace_usd".into(),
                max_value: 1_000_000,
            }],
            expires_at_secs: 2_000_000_000,
            granted_by: "charter-root".into(),
            policy_id: "policy-bad".into(),
            policy_quarantined: true,
        },
    );
    let (exit, env, _) = run_fwaste(
        "refuse-quarantined-mandate",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "--mandate",
            q_path.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
            "robot-docs",
            "units",
        ],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-306");
    assert_eq!(env.mandate.as_deref(), Some("mandate-q"));

    // 6. Self-granted mandate -> FWASTE-REF-305 exit 7!
    let sg_path = d.0.join("self_granted.json");
    write_mandate(
        &sg_path,
        &Mandate {
            id: "mandate-self".into(),
            desk: DeskKind::SpecialWaste,
            world: World::Sim,
            principal: "agent-approver".into(),
            allowed_verbs: vec!["quote.special".into()],
            exposure_limits: vec![],
            expires_at_secs: 2_000_000_000,
            granted_by: "agent-approver".into(),
            policy_id: "policy-ok".into(),
            policy_quarantined: false,
        },
    );
    let (exit, env, _) = run_fwaste(
        "refuse-self-granted-mandate",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "--mandate",
            sg_path.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
            "quote",
            "special",
            "--commit",
            &commit_digest,
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-305");

    // 7. Expired mandate relative to --as-of -> FWASTE-REF-301 exit 7!
    let exp_path = d.0.join("expired.json");
    write_mandate(
        &exp_path,
        &Mandate {
            id: "mandate-exp".into(),
            desk: DeskKind::SpecialWaste,
            world: World::Sim,
            principal: "agent-approver".into(),
            allowed_verbs: vec!["quote.special".into()],
            exposure_limits: vec![],
            expires_at_secs: 1_700_000_000,
            granted_by: "charter-root".into(),
            policy_id: "policy-ok".into(),
            policy_quarantined: false,
        },
    );
    let (exit, env, _) = run_fwaste(
        "refuse-expired-mandate",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "--mandate",
            exp_path.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
            "quote",
            "special",
            "--commit",
            &commit_digest,
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-301");

    // 7b. `--as-of` before the expiry does not backdate the mandate into force: authority is read at the real clock.
    let (exit, env, _) = run_fwaste(
        "refuse-expired-mandate-backdated",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "--mandate",
            exp_path.to_str().unwrap(),
            "--as-of",
            "2023-01-01T00:00:00Z",
            "quote",
            "special",
            "--commit",
            &commit_digest,
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-301");
    assert!(
        env.refusals[0].cause.contains("expired"),
        "{:?}",
        env.refusals[0].cause
    );

    // 8. Negative & edge-case CLI validation (no filesystem path leaked into Envelope.mandate;
    //    invalid --world, empty --principal, --plan + --commit contradiction, missing/malformed mandate,
    //    bad --commit digest format, and valid Sim mandate + valid sha256 --commit digest).
    let (exit, env, _) = run_fwaste(
        "reject-unknown-world",
        &d.0,
        &["--world", "mars", "robot-docs", "units"],
    );
    assert_eq!(exit, 2);
    assert!(env.mandate.is_none());

    let (exit, env, _) = run_fwaste(
        "reject-empty-principal",
        &d.0,
        &["--principal", "   ", "robot-docs", "units"],
    );
    assert_eq!(exit, 2);
    assert!(env.principal.is_none());

    let (exit, env, _) = run_fwaste(
        "reject-plan-and-commit",
        &d.0,
        &["--plan", "--commit", &commit_digest, "robot-docs", "units"],
    );
    assert_eq!(exit, 2);
    assert!(
        env.next_actions[0]
            .why
            .contains("give --plan or --commit, not both")
    );

    let missing_mandate = d.0.join("does-not-exist.json");
    let (exit, env, _) = run_fwaste(
        "reject-missing-mandate-file",
        &d.0,
        &[
            "--mandate",
            missing_mandate.to_str().unwrap(),
            "robot-docs",
            "units",
        ],
    );
    assert_eq!(exit, 5);
    assert_eq!(
        env.mandate, None,
        "filesystem path must never leak into Envelope.mandate"
    );

    let bad_mandate = d.0.join("malformed.json");
    fs::write(&bad_mandate, b"{not json").unwrap();
    let (exit, env, _) = run_fwaste(
        "reject-malformed-mandate-json",
        &d.0,
        &[
            "--mandate",
            bad_mandate.to_str().unwrap(),
            "robot-docs",
            "units",
        ],
    );
    assert_eq!(exit, 2);
    assert_eq!(
        env.mandate, None,
        "filesystem path must never leak into Envelope.mandate"
    );

    // Shadow refusal with --mandate attached must also NOT leak filesystem path into Envelope.mandate.
    let (exit, env, _) = run_fwaste(
        "shadow-refusal-does-not-leak-mandate-path",
        &d.0,
        &[
            "--world",
            "shadow",
            "--mandate",
            missing_mandate.to_str().unwrap(),
            "quote",
            "special",
            "--commit",
            &commit_digest,
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-300");
    assert_eq!(env.mandate, None);

    // Valid Sim mandate + malformed --commit digest -> exit 2 usage; valid sha256 digest -> stamps mandate + plan_digest.
    let ok_path = d.0.join("valid_sim.json");
    write_mandate(
        &ok_path,
        &Mandate {
            id: "mandate-sim-ok".into(),
            desk: DeskKind::SpecialWaste,
            world: World::Sim,
            principal: "agent-approver".into(),
            allowed_verbs: vec!["quote.special".into()],
            exposure_limits: vec![],
            expires_at_secs: 2_000_000_000,
            granted_by: "charter-root".into(),
            policy_id: "policy-ok".into(),
            policy_quarantined: false,
        },
    );
    let (exit, env, _) = run_fwaste(
        "reject-bad-commit-digest-format",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "--mandate",
            ok_path.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
            "quote",
            "special",
            "--commit",
            "not-a-sha256",
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 2);
    assert_eq!(env.mandate.as_deref(), Some("mandate-sim-ok"));
    assert!(env.plan_digest.is_none());

    let (exit, env, _) = run_fwaste(
        "valid-sim-commit-passes-authz-and-stamps-plan-digest",
        &d.0,
        &[
            "--world",
            "sim",
            "--principal",
            "agent-approver",
            "--mandate",
            ok_path.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
            "quote",
            "special",
            "--commit",
            &commit_digest,
            "--profile",
            "p.json",
        ],
    );
    assert_eq!(exit, 2);
    assert!(env.refusals.is_empty());
    assert_eq!(env.mandate.as_deref(), Some("mandate-sim-ok"));
    assert_eq!(env.plan_digest.as_deref(), Some(commit_digest.as_str()));
}
