//! BD-031 / GATE-SURF-01 real-binary integration tests for bare `fwaste` (`triage`) and `fwaste doctor`:
//! - Bare `fwaste` returns valid `FMT-ENV-1` triage in <= 1000 ms on the M0 fixture (`GATE-SURF-01` triage arm);
//! - Prints world, mandate, season, holds, open obligations, forecasts awaiting resolution, quarantined policies,
//!   and 3 highest-value runnable `next_actions` explicitly labelled with the `ProcurementPriority` heuristic;
//! - Deterministic bitwise-identical output at a fixed `--as-of`;
//! - Bitemporal `INV-P13` invariant across cuts over a live `fwaste-ledger` forecast fixture: later commits and
//!   resolutions never alter earlier `--as-of` cuts;
//! - Boundary context refusals (`FWASTE-REF-305`, `FWASTE-REF-306`, `FWASTE-REF-513`) propagate unchanged;
//! - `fwaste doctor` verifies install/authz parity (0 unclassified verbs), W0 `wastedb` pins, mirror freshness,
//!   sealer config, and `fwaste-runtime` `LabRuntime` obligation-leak detection, and fails closed (exit 8) on
//!   planted broken pins/mirror/sealer fixtures.

use fwaste_core::authz::{DeskKind, Mandate};
use fwaste_core::time::{Date, TxTime};
use fwaste_ledger::OccurrenceId;
use fwaste_ledger::StateRoot;
use fwaste_ledger::forecast_registry::{
    Distribution, ForecastRecord, Outcome, Purpose, QuantilePoint, ResolutionRecord, ScoringRule,
    Vintage, VintageRule, register, resolve,
};
use fwaste_ledger::journal::Writer;
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{Envelope, World};
use fwaste_wire::exact::Decimal;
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
        .join("fwaste-bd031")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run_fwaste_env(
    step: &str,
    cwd: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> (i32, Envelope, Value, u64, Vec<u8>) {
    let started = Instant::now();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fwaste"));
    cmd.args(args).current_dir(cwd);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("run fwaste");
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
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
    let cmd_str = if args.is_empty() {
        "fwaste".to_string()
    } else {
        format!("fwaste {}", args.join(" "))
    };
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-SURF-01",
            "bead": "BD-031",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": cmd_str,
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": elapsed_ms,
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, env, value, elapsed_ms, out.stdout)
}

#[test]
fn bare_fwaste_triage_runs_under_1s_deterministically_and_every_next_action_runs() {
    let root = repo_root();

    // Bare `fwaste` on the M0 fixture must succeed in <= 1000 ms (GATE-SURF-01 triage arm).
    let (exit, env, val, elapsed_ms, _) = run_fwaste_env("triage-bare", &root, &[], &[]);
    assert_eq!(exit, 0);
    assert_eq!(env.verb, "triage");
    assert!(
        elapsed_ms <= 1000,
        "GATE-SURF-01 requires bare fwaste triage <= 1000 ms, took {elapsed_ms} ms"
    );

    let r = &val["result"];
    assert_eq!(r["kind"], "report");
    assert_eq!(r["world"], "sim");
    assert_eq!(r["season"], "M0-bootstrap");
    assert_eq!(r["wastedb"]["status"], "ok");
    assert_eq!(r["wastedb"]["within_sidecar_cap"], true);
    assert!(
        r["ranking_method"]
            .as_str()
            .unwrap()
            .contains("ProcurementPriority")
    );
    assert!(r["ranking_method"].as_str().unwrap().contains("heuristic"));
    assert_eq!(r["ranked_next_actions"].as_array().unwrap().len(), 3);
    assert_eq!(env.next_actions.len(), 3);

    // Every recommended next_action runs and exits 0.
    for (idx, action) in env.next_actions.iter().enumerate() {
        assert_eq!(action.argv.first().map(String::as_str), Some("fwaste"));
        let args: Vec<&str> = action.argv[1..].iter().map(String::as_str).collect();
        let (c, _, _, _, _) =
            run_fwaste_env(&format!("triage-next-action-{idx}"), &root, &args, &[]);
        assert_eq!(
            c, 0,
            "triage next_action {idx} ({:?}) must exit 0",
            action.argv
        );
    }

    // Determinism: identical --as-of produces byte-identical envelopes.
    let (_, _, _, _, raw1) = run_fwaste_env(
        "triage-det-1",
        &root,
        &["--as-of", "2027-01-15T00:00:00Z"],
        &[],
    );
    let (_, _, _, _, raw2) = run_fwaste_env(
        "triage-det-2",
        &root,
        &["--as-of", "2027-01-15T00:00:00Z"],
        &[],
    );
    assert_eq!(
        raw1, raw2,
        "bare fwaste triage must be bitwise deterministic"
    );
}

#[test]
fn triage_respects_bitemporal_cuts_inv_p13_over_live_forecast_ledger() {
    let d = fresh("triage-bitemporal");
    let ledger_dir = d.0.join("ledger");
    fs::create_dir_all(&ledger_dir).unwrap();

    // T0 = 2027-01-10T00:00:00Z
    let t0 = TxTime::parse("2027-01-10T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let (mut w, _) =
        Writer::open(&ledger_dir, "bd031", TxTime::from_unix_seconds(t0), 3600).unwrap();

    let mk_rec = |month: u8| {
        let start = Date::new(2027, month, 1).unwrap();
        let end = start.first_of_month_plus(1).unwrap();
        let q = |l: &str, v: i128| QuantilePoint {
            level: Decimal::parse(l).unwrap(),
            value: Decimal::new(v, 0).unwrap(),
        };
        ForecastRecord {
            estimand: "tonnage.msw.monthly".into(),
            subject: "site:m0-fixture".into(),
            horizon_start: start,
            horizon_end: end,
            cut: StateRoot::genesis().0.to_string(),
            dist: Distribution::Quantiles {
                points: vec![q("0.1", 9000), q("0.5", 10000), q("0.9", 11000)],
            },
            rule: ScoringRule::Crps,
            resolution_source: "scale-tickets".into(),
            publication_by: end.first_of_month_plus(1).unwrap(),
            target_vintage: VintageRule::FirstRelease,
            model: "m0-model".into(),
            baseline: "m0-baseline".into(),
            purpose: Purpose::Prospective,
        }
    };

    // Register forecast 1 at T0+60 (2027-01-10T00:01:00Z) and forecast 2 at T0+3600 (2027-01-10T01:00:00Z).
    let f1 = register(
        &mut w,
        OccurrenceId::from_bytes([1; 16]),
        World::Sim,
        &mk_rec(2),
        TxTime::from_unix_seconds(t0 + 60),
    )
    .unwrap();
    let f2 = register(
        &mut w,
        OccurrenceId::from_bytes([2; 16]),
        World::Sim,
        &mk_rec(3),
        TxTime::from_unix_seconds(t0 + 3600),
    )
    .unwrap();

    // Resolve forecast 1 at 2027-03-05T00:00:00Z, leave forecast 2 unresolved until 2027-04-05T00:00:00Z.
    let res1_ts = TxTime::parse("2027-03-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let res2_ts = TxTime::parse("2027-04-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    for (occ, key, ts) in [
        ([3u8; 16], f1.forecast.to_string(), res1_ts),
        ([4u8; 16], f2.forecast.to_string(), res2_ts),
    ] {
        let res = ResolutionRecord {
            forecast: key,
            vintage: Vintage::FirstRelease,
            outcome: Outcome::Value {
                value: Decimal::new(10_200, 0).unwrap(),
            },
            published: ts - 3600,
            retrieved: ts - 60,
        };
        resolve(
            &mut w,
            OccurrenceId::from_bytes(occ),
            World::Sim,
            &res,
            TxTime::from_unix_seconds(ts),
        )
        .unwrap();
    }
    // Four more forecasts arrive after the original five cuts. An unrelated
    // release, a censored value and two first releases all still need review.
    let registered = TxTime::parse("2027-05-02T00:00:00Z").unwrap();
    let named = Vintage::Named {
        name: "second".into(),
    };
    let mut keys = Vec::new();
    for (i, target_vintage) in [
        VintageRule::NamedVintage {
            name: "second".into(),
        },
        VintageRule::FirstRelease,
        VintageRule::FirstRelease,
        VintageRule::FinalizationRule {
            rule: "final".into(),
        },
    ]
    .into_iter()
    .enumerate()
    {
        let rec = ForecastRecord {
            target_vintage,
            ..mk_rec(6 + i as u8)
        };
        let key = register(
            &mut w,
            OccurrenceId::from_bytes([5 + i as u8; 16]),
            World::Sim,
            &rec,
            registered,
        )
        .unwrap()
        .forecast;
        keys.push(key.to_string());
    }
    let at = TxTime::parse("2027-10-02T00:00:00Z").unwrap();
    let value = || Outcome::Value {
        value: Decimal::new(10000, 0).unwrap(),
    };
    for (i, (key, vintage, outcome, delay)) in [
        (0, Vintage::FirstRelease, value(), 0),
        (
            1,
            Vintage::FirstRelease,
            Outcome::Unresolved {
                reason: "not published".into(),
            },
            0,
        ),
        (2, Vintage::FirstRelease, value(), 0),
        (2, Vintage::FirstRelease, value(), 0),
        (3, Vintage::Final, value(), 0),
        (0, named, value(), 60),
    ]
    .into_iter()
    .enumerate()
    {
        let resolution = ResolutionRecord {
            forecast: keys[key].clone(),
            vintage,
            outcome,
            published: at.unix_seconds(),
            retrieved: at.unix_seconds() + delay,
        };
        resolve(
            &mut w,
            OccurrenceId::from_bytes([10 + i as u8; 16]),
            World::Sim,
            &resolution,
            at,
        )
        .unwrap();
    }
    drop(w);

    let ledger_str = ledger_dir.to_str().unwrap();
    let envs = [("FWASTE_TRIAGE_LEDGER", ledger_str)];

    // Later registrations and resolutions cannot leak into earlier cuts.
    for (step, cut, want_total, want_awaiting) in [
        ("triage-cut-before-all", "2027-01-09T00:00:00Z", 0u64, 0u64),
        ("triage-cut-after-f1", "2027-01-10T00:30:00Z", 1, 1),
        ("triage-cut-after-both-reg", "2027-02-01T00:00:00Z", 2, 2),
        ("triage-cut-after-res1", "2027-03-10T00:00:00Z", 2, 1),
        ("triage-cut-after-res2", "2027-05-01T00:00:00Z", 2, 0),
        ("triage-before-target", "2027-10-02T00:00:59Z", 6, 3),
        ("triage-target-retrieved", "2027-10-02T00:01:00Z", 6, 2),
    ] {
        let (exit, env, val, _, _) = run_fwaste_env(step, &repo_root(), &["--as-of", cut], &envs);
        assert_eq!(exit, 0, "{step}");
        assert_eq!(
            val["result"]["ledger"]["forecasts_total"],
            json!(want_total),
            "{step}"
        );
        assert_eq!(
            val["result"]["forecasts_awaiting_resolution"]
                .as_array()
                .unwrap()
                .len() as u64,
            want_awaiting,
            "{step}"
        );
        if want_total == 6 {
            let waiting = val["result"]["forecasts_awaiting_resolution"]
                .as_array()
                .unwrap();
            assert_eq!(
                val["result"]["ledger"]["awaiting_past_publication_day"],
                want_awaiting
            );
            for (i, reason) in ["other_vintage_only", "unresolved", "ambiguous_resolutions"]
                .into_iter()
                .enumerate()
            {
                let item = waiting.iter().find(|r| r["forecast"] == keys[i]);
                if i == 0 && want_awaiting == 2 {
                    assert!(item.is_none());
                } else {
                    let item = item.unwrap();
                    assert_eq!(item["reason"], reason);
                    assert_eq!(item["target"]["state"], reason);
                    assert_eq!(item["target"]["vintage"], item["target_vintage"]);
                    assert_eq!(item["target"]["deadline_passed"], true);
                    assert_eq!(item["target"]["published_after_deadline"], Value::Null);
                    assert_eq!(
                        item["target"]["resolution_seqs"].as_array().unwrap().len(),
                        i
                    );
                    if i == 1 {
                        assert_eq!(item["target"]["unresolved_reason"], "not published");
                    }
                }
            }
            assert!(!waiting.iter().any(|r| r["forecast"] == keys[3]));
        }
        if want_awaiting > 0 {
            assert_eq!(
                env.next_actions[0].argv,
                vec![
                    "fwaste",
                    "forecast",
                    "show",
                    ledger_str,
                    "--as-known-at",
                    cut
                ],
                "{step}: rank 1 action should point at forecast show at the exact --as-of cut"
            );
            let args: Vec<&str> = env.next_actions[0].argv[1..]
                .iter()
                .map(String::as_str)
                .collect();
            let (c, _, shown, _, _) =
                run_fwaste_env(&format!("{step}-follow-next"), &repo_root(), &args, &[]);
            assert_eq!(c, 0);
            assert_eq!(shown["result"]["count"], want_total);
            assert_eq!(shown["result"]["as_known_at"], cut);
            for waiting in val["result"]["forecasts_awaiting_resolution"]
                .as_array()
                .unwrap()
            {
                let details = shown["result"]["forecasts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["forecast"] == waiting["forecast"])
                    .unwrap();
                assert_eq!(waiting["target"], details["target"]);
            }
            if want_total == 6 {
                let target = shown["result"]["forecasts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["forecast"] == keys[0])
                    .unwrap();
                assert_eq!(
                    target["resolutions"].as_array().unwrap().len(),
                    if want_awaiting == 3 { 1 } else { 2 }
                );
                if want_awaiting == 2 {
                    assert_eq!(target["target"]["state"], "resolved");
                    assert_eq!(target["target"]["published_after_deadline"], true);
                }
            }
        }
    }

    // The June target is due through August 1 UTC. A ledger head includes
    // simulated releases and is not a deadline check at the maximum timestamp.
    for (step, cut, past_due) in [
        ("deadline-day", "2027-08-01T23:59:59Z", 0),
        ("deadline-passed", "2027-08-02T00:00:00Z", 1),
    ] {
        let (exit, _, reply, _, _) = run_fwaste_env(step, &repo_root(), &["--as-of", cut], &envs);
        assert_eq!(exit, 0);
        let result = &reply["result"];
        assert_eq!(result["ledger"]["awaiting_past_publication_day"], past_due);
        assert_eq!(result["ledger"]["forecasts_awaiting_resolution"], 4);
        let june = &result["forecasts_awaiting_resolution"][0];
        assert_eq!(june["forecast"], keys[0]);
        assert_eq!(june["target"]["state"], "no_resolution");
        assert_eq!(june["target"]["deadline_passed"], past_due == 1);
        assert_eq!(june["target"]["resolution_seqs"], json!([]));
    }
    let (exit, _, head, _, _) = run_fwaste_env("deadline-head", &repo_root(), &[], &envs);
    assert_eq!(exit, 0);
    assert_eq!(head["result"]["ledger"]["forecasts_awaiting_resolution"], 2);
    assert_eq!(
        head["result"]["ledger"]["awaiting_past_publication_day"],
        Value::Null
    );
}

#[test]
fn recommendations_keep_the_permitted_world_and_recheck_the_grant() {
    let d = fresh("triage-allowed");
    let root = repo_root();
    let grant = d.0.join("authority for triage.json");
    let permit = |verbs: &[&str]| {
        let record = json!({
            "id":"mandate.limited","desk":"disposal","world":"shadow","principal":"reader",
            "allowed_verbs":verbs,"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
            "granted_by":"charter.lead","policy_id":"policy.read","policy_quarantined":false
        });
        fs::write(&grant, record.to_string()).unwrap();
    };
    let cut = "2026-12-03T00:00:00Z";
    let args = [
        "--world",
        "shadow",
        "--principal",
        "reader",
        "--mandate",
        grant.to_str().unwrap(),
        "--as-of",
        cut,
    ];
    permit(&["triage", "doctor", "wastedb.bundle.check"]);
    let (exit, env, val, _, _) = run_fwaste_env("restricted-triage", &root, &args, &[]);
    assert_eq!(exit, 0);
    let ranked = val["result"]["ranked_next_actions"].as_array().unwrap();
    assert_eq!(ranked.len(), 3);
    for (row, action) in ranked.iter().zip(&env.next_actions) {
        assert_eq!(row["argv"], json!(action.argv));
        assert_eq!(row["kind"], json!(action.kind));
    }
    assert_eq!(ranked[2]["kind"], "human");
    assert!(env.next_actions[2].why.contains("robot-docs.tour"));
    let next: Vec<&str> = env.next_actions[0].argv[1..]
        .iter()
        .map(String::as_str)
        .collect();
    let (exit, doc, _, _, _) = run_fwaste_env("authorized-doctor", &root, &next, &[]);
    assert_eq!(exit, 0);
    assert_eq!(doc.verb, "doctor");
    assert_eq!(doc.world, World::Shadow);
    assert_eq!(doc.mandate.as_deref(), Some("mandate.limited"));
    assert_eq!(doc.principal.as_deref(), Some("reader"));
    assert_eq!(doc.as_of, cut);
    let back: Vec<&str> = doc.next_actions[0].argv[1..]
        .iter()
        .map(String::as_str)
        .collect();
    let (exit, again, _, _, _) = run_fwaste_env("back-to-triage", &root, &back, &[]);
    assert_eq!(exit, 0);
    assert_eq!(again, env);
    permit(&["triage"]);
    let (exit, denied, _, _, _) = run_fwaste_env("doctor-no-longer-allowed", &root, &next, &[]);
    assert_eq!(exit, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    let (exit, blocked, _, _, _) = run_fwaste_env("triage-only", &root, &args, &[]);
    assert_eq!(exit, 0);
    assert_eq!(blocked.next_actions.len(), 3);
    assert!(blocked.next_actions.iter().all(|a| a.argv.is_empty()));
    for (action, target) in
        blocked
            .next_actions
            .iter()
            .zip(["doctor", "wastedb.bundle.check", "robot-docs.tour"])
    {
        assert!(action.why.contains(target));
    }
    let (exit, missing, _, _, _) = run_fwaste_env(
        "triage-missing",
        &root,
        &args,
        &[("FWASTE_WASTEDB_ROOT", d.0.to_str().unwrap())],
    );
    assert_eq!(exit, 8);
    assert_eq!(missing.refusals[0].code, "FWASTE-REF-205");
    assert_eq!(missing.refusals[0].next, missing.next_actions[0]);
    assert!(missing.next_actions[0].argv.is_empty());
    assert!(missing.next_actions[0].why.contains("wastedb.bundle.check"));
}

#[test]
fn triage_propagates_boundary_context_refusals_unchanged() {
    let d = fresh("triage-refusals");
    let root = repo_root();

    // 1. Self-granted mandate -> FWASTE-REF-305 (exit 7) propagates unchanged with its next action.
    let self_grant = d.0.join("self_grant.json");
    let m_self = Mandate {
        id: "mandate-self-triage".into(),
        desk: DeskKind::SpecialWaste,
        world: World::Sim,
        principal: "agent-1".into(),
        allowed_verbs: vec!["triage".into()],
        exposure_limits: vec![],
        expires_at_secs: 2_000_000_000,
        granted_by: "agent-1".into(),
        policy_id: "policy-1".into(),
        policy_quarantined: false,
    };
    fs::write(&self_grant, serde_json::to_vec_pretty(&m_self).unwrap()).unwrap();
    let (exit, env, _, _, _) = run_fwaste_env(
        "triage-ref-305",
        &root,
        &[
            "--principal",
            "agent-1",
            "--mandate",
            self_grant.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
        ],
        &[],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-305");
    assert!(!env.refusals[0].next.why.is_empty());

    // 2. Quarantined mandate -> FWASTE-REF-306 (exit 7) propagates unchanged.
    let quarantined = d.0.join("quarantined.json");
    let m_q = Mandate {
        granted_by: "charter-root".into(),
        policy_quarantined: true,
        ..m_self
    };
    fs::write(&quarantined, serde_json::to_vec_pretty(&m_q).unwrap()).unwrap();
    let (exit, env, _, _, _) = run_fwaste_env(
        "triage-ref-306",
        &root,
        &[
            "--principal",
            "agent-1",
            "--mandate",
            quarantined.to_str().unwrap(),
            "--as-of",
            "2026-12-03T00:00:00Z",
        ],
        &[],
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-306");
}

#[test]
fn doctor_verifies_healthy_workspace_and_fails_closed_on_planted_defects() {
    let root = repo_root();
    let d = fresh("doctor");

    // 1. Healthy workspace -> exit 0, all 5 checks ok, every next_action runs.
    let (exit, env, val, _, _) = run_fwaste_env("doctor-healthy", &root, &["doctor"], &[]);
    assert_eq!(exit, 0);
    assert_eq!(env.verb, "doctor");
    let r = &val["result"];
    assert_eq!(r["healthy"], true);
    assert_eq!(r["checks"]["install"]["ok"], true);
    assert_eq!(r["checks"]["install"]["bootstrap_evidence_dir_found"], true);
    assert!(
        !r["checks"]["install"]["bootstrap_bundles"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        r["checks"]["install"]["unclassified_verbs"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(r["checks"]["pins"]["ok"], true);
    assert_eq!(r["checks"]["mirror"]["ok"], true);
    assert_eq!(r["checks"]["sealer"]["ok"], true);
    assert_eq!(r["checks"]["runtime"]["ok"], true);
    assert_eq!(r["checks"]["runtime"]["lab_quiescent"], true);
    assert_eq!(r["checks"]["runtime"]["lab_invariant_violations"], 0);
    assert_eq!(r["checks"]["runtime"]["lab_final_balance"], 1_000);
    assert_eq!(r["checks"]["runtime"]["planted_leak_detected"], true);
    for (idx, action) in env.next_actions.iter().enumerate() {
        let args: Vec<&str> = action.argv[1..].iter().map(String::as_str).collect();
        let (c, _, _, _, _) = run_fwaste_env(&format!("doctor-next-{idx}"), &root, &args, &[]);
        assert_eq!(
            c, 0,
            "doctor next_action {idx} ({:?}) must exit 0",
            action.argv
        );
    }

    // 2. Planted pin mismatch -> exit 8 + FWASTE-REF-513 propagated!
    let bad_pin = format!("sha256:{}", "f".repeat(64));
    let (exit, env, val, _, _) = run_fwaste_env(
        "doctor-bad-pin",
        &root,
        &["doctor"],
        &[("FWASTE_WASTEDB_EXPECTED_BUNDLE", bad_pin.as_str())],
    );
    assert_eq!(exit, 8);
    assert_eq!(val["result"]["healthy"], false);
    assert_eq!(val["result"]["checks"]["pins"]["ok"], false);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-513");

    // 3. Planted missing mirror root -> exit 8!
    let missing_mirror = d.0.join("no-such-mirror");
    let (exit, _, val, _, _) = run_fwaste_env(
        "doctor-missing-mirror",
        &root,
        &["doctor"],
        &[("FWASTE_MIRROR_ROOT", missing_mirror.to_str().unwrap())],
    );
    assert_eq!(exit, 8);
    assert_eq!(val["result"]["healthy"], false);
    assert_eq!(val["result"]["checks"]["mirror"]["ok"], false);

    // 4. Planted invalid sealer URLs (bad scheme and empty host with port) -> exit 8!
    for (step, bad_url) in [
        ("doctor-bad-sealer-url", "ftp://not-allowed.invalid"),
        ("doctor-empty-host-sealer-url", "https://:8080"),
    ] {
        let (exit, _, val, _, _) =
            run_fwaste_env(step, &root, &["doctor"], &[("FWASTE_SEALER_URL", bad_url)]);
        assert_eq!(exit, 8, "{step}");
        assert_eq!(val["result"]["healthy"], false, "{step}");
        assert_eq!(val["result"]["checks"]["sealer"]["ok"], false, "{step}");
    }
}
