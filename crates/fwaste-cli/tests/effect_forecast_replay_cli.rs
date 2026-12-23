//! Real-binary CLI tests for:
//! - `fwaste effect status <key> --run <dir>` (BD-015, BD-017, BD-009 `franken-stack.lock` consumer)
//! - `fwaste replay diff --a <dir> --b <dir> [--as-known-at <t>]` (BD-015, BD-021, REF-530/531)
//! - `fwaste forecast register` (`--plan` -> `--commit <plan_digest>` + `--mandate`), `fwaste forecast score`
//!   (preview + `--commit`), and `fwaste forecast leaderboard` (BD-016, REF-206/300/301, INV-P13).
//!
//! Every invocation verifies `FMT-ENV-1`, `envelope_schema()`, `GATE-CLAIM-01` (`claimcheck`), and emits a
//! canonical `ADR-VER-04` line validated by `fwaste_verify::e2e::check_steps`.

use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_ledger::journal::{Intent, Writer};
use fwaste_ledger::{EffectKey, EffectKind, OccurrenceId, PayloadDigest};
use fwaste_verify::e2e::check_steps;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{Envelope, World};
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
        .join("fwaste-efr-cli")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn run_fwaste(
    gate: &str,
    bead: &str,
    step: &str,
    args: &[&str],
    run_id: &str,
    log: &mut String,
) -> (i32, Envelope, Value) {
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
        "gate": gate,
        "bead": bead,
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

fn write_mandate(
    path: &Path,
    principal: &str,
    allowed_verbs: &[&str],
    expires_at_secs: i64,
) -> String {
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&json!({
            "id": format!("mandate.{principal}"),
            "desk": "disposal",
            "world": "sim",
            "principal": principal,
            "allowed_verbs": allowed_verbs,
            "exposure_limits": [],
            "expires_at_secs": expires_at_secs,
            "granted_by": "charter.lead",
            "policy_id": "policy.v1",
            "policy_quarantined": false
        }))
        .unwrap(),
    )
    .unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn effect_status_and_replay_diff_end_to_end() {
    let dir = fresh("effect-replay");
    let run_a = dir.0.join("run-a");
    let run_b = dir.0.join("run-b");
    let bundle_a = dir.0.join("bundle-a");
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "efr-local".into());
    let mut log = String::new();

    let occ1 = OccurrenceId::from_bytes([1u8; 16]);
    let occ2 = OccurrenceId::from_bytes([2u8; 16]);
    let occ_unseen = OccurrenceId::from_bytes([9u8; 16]);
    let p1 = to_canonical_bytes(&json!({"ticket": "t-1", "tons": "10.0"})).unwrap();
    let p2_a = to_canonical_bytes(&json!({"ticket": "t-2", "tons": "20.0"})).unwrap();
    let p2_b = to_canonical_bytes(&json!({"ticket": "t-2", "tons": "21.0"})).unwrap();
    let valid = TimeInterval::new(
        Date::new(2026, 1, 1).unwrap(),
        Date::new(2026, 1, 2).unwrap(),
    )
    .unwrap();
    let t1 = TxTime::from_unix_seconds(1_700_000_000);
    let t2 = TxTime::from_unix_seconds(1_700_000_100);

    let (mut wa, _) = Writer::open(&run_a, "agent-a", t1, 60).unwrap();
    let r1 = wa
        .admit(
            &Intent {
                occurrence: occ1,
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: &p1,
                parents: &[],
                valid,
                expected: None,
            },
            t1,
        )
        .unwrap();
    let _r2a = wa
        .admit(
            &Intent {
                occurrence: occ2,
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: &p2_a,
                parents: &[],
                valid,
                expected: None,
            },
            t2,
        )
        .unwrap();

    // Ledger B shares record 1 identically, then diverges at record 2.
    let (mut wb, _) = Writer::open(&run_b, "agent-a", t1, 60).unwrap();
    let _ = wb
        .admit(
            &Intent {
                occurrence: occ1,
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: &p1,
                parents: &[],
                valid,
                expected: None,
            },
            t1,
        )
        .unwrap();
    let _ = wb
        .admit(
            &Intent {
                occurrence: occ2,
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: &p2_b,
                parents: &[],
                valid,
                expected: None,
            },
            t2,
        )
        .unwrap();

    let run_a_s = run_a.to_str().unwrap();
    let run_b_s = run_b.to_str().unwrap();
    let bundle_a_s = bundle_a.to_str().unwrap();
    let key1_s = r1.key.to_string();

    // 1. effect status on committed key -> exit 0, committed=true, cas:<key> receipt
    let (exit, env, v) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "effect-status-committed",
        &["effect", "status", &key1_s, "--run", run_a_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["status"], "committed");
    assert_eq!(v["result"]["committed"], true);
    assert_eq!(v["result"]["seq"], r1.seq);
    assert_eq!(env.receipts, vec![format!("cas:{key1_s}")]);

    // 2. effect status on uncommitted key -> exit 0, not_committed
    let unseen_key = EffectKey {
        occurrence: occ_unseen,
        payload: PayloadDigest::of(&p1),
    }
    .to_string();
    let (exit, env, v) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "effect-status-uncommitted",
        &["effect", "status", &unseen_key, "--run", run_a_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["status"], "not_committed");
    assert_eq!(v["result"]["committed"], false);
    assert!(env.receipts.is_empty());

    // 3. effect status with same occurrence but changed payload -> FWASTE-REF-532 (exit 6)
    let mismatch_key = EffectKey {
        occurrence: occ1,
        payload: PayloadDigest::of(&p2_a),
    }
    .to_string();
    let (exit, env, _) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "effect-status-ref-532",
        &["effect", "status", &mismatch_key, "--run", run_a_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 6);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-532");

    // 4. effect status with expired mandate (even with backdated --as-of) -> FWASTE-REF-301 (exit 7)
    let expired_mandate = write_mandate(
        &dir.0.join("expired.json"),
        "agent-a",
        &["effect.status"],
        1_000_000_000,
    );
    let (exit, env, _) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "effect-status-expired-mandate-ref-301",
        &[
            "--principal",
            "agent-a",
            "--mandate",
            &expired_mandate,
            "--as-of",
            "1990-01-01T00:00:00Z",
            "effect",
            "status",
            &key1_s,
            "--run",
            run_a_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-301");

    // 5. Export bundle A and run replay diff between ledger A and exported bundle A -> exit 0, match=true
    let (exit, _, _) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "receipt-export-a",
        &["receipt", "export", run_a_s, "--out", bundle_a_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);

    let (exit, _, v) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "replay-diff-match-bundle",
        &["replay", "diff", "--a", run_a_s, "--b", bundle_a_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["match"], true);
    assert_eq!(v["result"]["b_bundle_verified"], true);
    assert_eq!(v["result"]["entries"], 2);

    // 6. replay diff between A and B at cut t1 (before divergence) -> exit 0, match=true (INV-P13)
    let t1_iso = t1.to_rfc3339().unwrap();
    let (exit, _, v) = run_fwaste(
        "GATE-DATA-02",
        "BD-018",
        "replay-diff-cut-before-divergence",
        &[
            "replay",
            "diff",
            "--a",
            run_a_s,
            "--b",
            run_b_s,
            "--as-known-at",
            &t1_iso,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["match"], true);
    assert_eq!(v["result"]["entries"], 1);

    // 7. replay diff between full A and B -> FWASTE-REF-531 (exit 8) naming seq=1
    let (exit, env, _) = run_fwaste(
        "GATE-LEDGER-01",
        "BD-015",
        "replay-diff-mismatch-ref-531",
        &["replay", "diff", "--a", run_a_s, "--b", run_b_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-531");
    assert!(env.refusals[0].evidence.iter().any(|e| e.contains("seq=1")));

    // 8. Tamper with bundle A's receipts.jsonl -> replay diff refuses with FWASTE-REF-530 (exit 8)
    let mut receipts_bytes = std::fs::read(bundle_a.join("receipts.jsonl")).unwrap();
    receipts_bytes.push(b' ');
    std::fs::write(bundle_a.join("receipts.jsonl"), receipts_bytes).unwrap();
    let (exit, env, _) = run_fwaste(
        "GATE-VERIFY-01",
        "BD-021",
        "replay-diff-tampered-bundle-ref-530",
        &["replay", "diff", "--a", run_a_s, "--b", bundle_a_s],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-530");

    let logged = check_steps(&log, &run_id).expect("every ADR-VER-04 line must pass check_steps");
    assert_eq!(logged, 9);
}

#[test]
fn forecast_register_score_and_leaderboard_end_to_end() {
    let dir = fresh("forecast-lifecycle");
    let ledger = dir.0.join("ledger");
    let ledger_s = ledger.to_str().unwrap();
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "fcst-local".into());
    let mut log = String::new();

    let mandate = write_mandate(
        &dir.0.join("mandate.json"),
        "agent-fcst",
        &["forecast.register", "forecast.score"],
        4_102_444_800,
    );

    let model_rec_path = dir.0.join("model_rec.json");
    std::fs::write(
        &model_rec_path,
        serde_json::to_vec_pretty(&json!({
            "estimand": "tonnage.monthly",
            "subject": "site.tx-1",
            "horizon_start": "2099-01-01",
            "horizon_end": "2099-02-01",
            "cut": format!("sha256:{}", "0".repeat(64)),
            "dist": {"kind": "quantiles", "points": [
                {"level": "0.25", "value": "98"},
                {"level": "0.50", "value": "100"},
                {"level": "0.75", "value": "102"}
            ]},
            "rule": {"kind": "crps"},
            "resolution_source": "src.tceq",
            "publication_by": "2099-03-01",
            "target_vintage": {"kind": "first_release"},
            "model": "model.alpha",
            "baseline": "model.base",
            "purpose": "prospective"
        }))
        .unwrap(),
    )
    .unwrap();
    let model_rec_s = model_rec_path.to_str().unwrap();

    let base_rec_path = dir.0.join("base_rec.json");
    std::fs::write(
        &base_rec_path,
        serde_json::to_vec_pretty(&json!({
            "estimand": "tonnage.monthly",
            "subject": "site.tx-1",
            "horizon_start": "2099-01-01",
            "horizon_end": "2099-02-01",
            "cut": format!("sha256:{}", "0".repeat(64)),
            "dist": {"kind": "quantiles", "points": [
                {"level": "0.25", "value": "80"},
                {"level": "0.50", "value": "90"},
                {"level": "0.75", "value": "100"}
            ]},
            "rule": {"kind": "crps"},
            "resolution_source": "src.tceq",
            "publication_by": "2099-03-01",
            "target_vintage": {"kind": "first_release"},
            "model": "model.base",
            "baseline": "model.climatology",
            "purpose": "prospective"
        }))
        .unwrap(),
    )
    .unwrap();
    let base_rec_s = base_rec_path.to_str().unwrap();

    let late_rec_path = dir.0.join("late_rec.json");
    std::fs::write(
        &late_rec_path,
        serde_json::to_vec_pretty(&json!({
            "estimand": "tonnage.monthly",
            "subject": "site.tx-1",
            "horizon_start": "2020-01-01",
            "horizon_end": "2020-02-01",
            "cut": format!("sha256:{}", "0".repeat(64)),
            "dist": {"kind": "quantiles", "points": [
                {"level": "0.50", "value": "100"}
            ]},
            "rule": {"kind": "crps"},
            "resolution_source": "src.tceq",
            "publication_by": "2020-03-01",
            "target_vintage": {"kind": "first_release"},
            "model": "model.alpha",
            "baseline": "model.base",
            "purpose": "prospective"
        }))
        .unwrap(),
    )
    .unwrap();
    let late_rec_s = late_rec_path.to_str().unwrap();

    // 1. Authz guard: forecast register in shadow world -> FWASTE-REF-300 (exit 7)
    let (exit, env, _) = run_fwaste(
        "GATE-AUTH-01",
        "BD-016",
        "forecast-register-shadow-ref-300",
        &[
            "--world",
            "shadow",
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--plan",
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            model_rec_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-300");

    // 2. Prospective horizon already started -> FWASTE-REF-206 (exit 3)
    let (exit, env, _) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-late-horizon-ref-206",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--plan",
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            late_rec_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-206");

    // 3. Plan model.alpha registration (writes NOTHING to ledger)
    let (exit, env, v) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-plan-model",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--plan",
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            model_rec_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert!(
        !ledger.exists(),
        "--plan must not create the ledger directory"
    );
    let model_plan_digest = env.plan_digest.clone().expect("plan_digest set");
    let model_occ = v["result"]["occurrence"].as_str().unwrap().to_string();

    // 4. Commit with wrong plan digest -> exit 2 usage error
    let wrong_digest = format!("sha256:{}", "a".repeat(64));
    let (exit, _, _) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-bad-digest",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--commit",
            &wrong_digest,
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            model_rec_s,
            "--occurrence",
            &model_occ,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 2);

    // 5. Commit model.alpha with matching plan digest -> exit 0, persisted to ledger
    let (exit, env, v) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-commit-model",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--commit",
            &model_plan_digest,
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            model_rec_s,
            "--occurrence",
            &model_occ,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    let model_key = v["result"]["forecast"].as_str().unwrap().to_string();
    let model_seq = v["result"]["seq"].as_u64().unwrap();
    assert_eq!(env.receipts, vec![format!("cas:{model_key}")]);

    // 6. Idempotent retry of same registration returns exact same seq & root
    let (exit, _, v_retry) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-idempotent-retry",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--commit",
            &model_plan_digest,
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            model_rec_s,
            "--occurrence",
            &model_occ,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v_retry["result"]["seq"].as_u64().unwrap(), model_seq);
    assert_eq!(v_retry["result"]["root"], v["result"]["root"]);

    // 7. Register baseline model.base via --plan -> --commit
    let (exit, env_b, v_bp) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-plan-base",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--plan",
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            base_rec_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    let base_plan_digest = env_b.plan_digest.unwrap();
    let base_occ = v_bp["result"]["occurrence"].as_str().unwrap().to_string();
    let (exit, _, v_bc) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-register-commit-base",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--commit",
            &base_plan_digest,
            "forecast",
            "register",
            "--run",
            ledger_s,
            "--record",
            base_rec_s,
            "--occurrence",
            &base_occ,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    let base_key = v_bc["result"]["forecast"].as_str().unwrap().to_string();

    // 8. forecast score with publication BEFORE registration -> FWASTE-REF-206 (exit 3)
    let bad_res_path = dir.0.join("bad_res.json");
    std::fs::write(
        &bad_res_path,
        serde_json::to_vec_pretty(&json!({
            "forecast": model_key,
            "vintage": {"kind": "first_release"},
            "outcome": {"kind": "value", "value": "100"},
            "published": 1_000_000_000i64,
            "retrieved": 1_000_000_010i64
        }))
        .unwrap(),
    )
    .unwrap();
    let (exit, env, _) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-score-early-pub-ref-206",
        &[
            "forecast",
            "score",
            "--run",
            ledger_s,
            "--resolution",
            bad_res_path.to_str().unwrap(),
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-206");

    // 9. Pure read-only forecast score preview, then commit both model & baseline resolutions
    let pub_ts = 4_075_000_000i64; // 2099-02-15T...
    let model_res_path = dir.0.join("model_res.json");
    std::fs::write(
        &model_res_path,
        serde_json::to_vec_pretty(&json!({
            "forecast": model_key,
            "vintage": {"kind": "first_release"},
            "outcome": {"kind": "value", "value": "100"},
            "published": pub_ts,
            "retrieved": pub_ts + 60
        }))
        .unwrap(),
    )
    .unwrap();
    let model_res_s = model_res_path.to_str().unwrap();

    let (exit, env_sp, v_sp) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-score-preview-model",
        &[
            "forecast",
            "score",
            "--run",
            ledger_s,
            "--resolution",
            model_res_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v_sp["result"]["committed"], false);
    assert_eq!(v_sp["result"]["score"]["kind"], "value");
    let model_score_digest = env_sp.plan_digest.unwrap();

    // Committing score without mandate -> FWASTE-REF-301 (exit 7)
    let (exit, env_unauth, _) = run_fwaste(
        "GATE-AUTH-01",
        "BD-016",
        "forecast-score-commit-no-mandate-ref-301",
        &[
            "--commit",
            &model_score_digest,
            "forecast",
            "score",
            "--run",
            ledger_s,
            "--resolution",
            model_res_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 7);
    assert_eq!(env_unauth.refusals[0].code, "FWASTE-REF-301");

    // Commit model.alpha resolution with mandate -> exit 0
    let (exit, _, v_sc) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-score-commit-model",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--commit",
            &model_score_digest,
            "forecast",
            "score",
            "--run",
            ledger_s,
            "--resolution",
            model_res_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v_sc["result"]["committed"], true);

    // Commit baseline resolution so leaderboard computes exact paired excess
    let base_res_path = dir.0.join("base_res.json");
    std::fs::write(
        &base_res_path,
        serde_json::to_vec_pretty(&json!({
            "forecast": base_key,
            "vintage": {"kind": "first_release"},
            "outcome": {"kind": "value", "value": "100"},
            "published": pub_ts,
            "retrieved": pub_ts + 60
        }))
        .unwrap(),
    )
    .unwrap();
    let base_res_s = base_res_path.to_str().unwrap();
    let (exit, env_bp, _) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-score-preview-base",
        &[
            "forecast",
            "score",
            "--run",
            ledger_s,
            "--resolution",
            base_res_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    let base_score_digest = env_bp.plan_digest.unwrap();
    let (exit, _, _) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-score-commit-base",
        &[
            "--principal",
            "agent-fcst",
            "--mandate",
            &mandate,
            "--commit",
            &base_score_digest,
            "forecast",
            "score",
            "--run",
            ledger_s,
            "--resolution",
            base_res_s,
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);

    // 10. forecast leaderboard filtered to model.alpha -> negative excess (beats baseline!)
    let (exit, _, v_lb) = run_fwaste(
        "GATE-FCST-01",
        "BD-016",
        "forecast-leaderboard-alpha",
        &[
            "forecast",
            "leaderboard",
            "--run",
            ledger_s,
            "--model",
            "model.alpha",
            "--vintage",
            "first_release",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v_lb["result"]["count"], 1);
    let row = &v_lb["result"]["rows"][0];
    assert_eq!(row["model"], "model.alpha");
    assert_eq!(row["scored"], 1);
    assert_eq!(row["paired_with_baseline"], 1);
    assert!(
        row["mean_excess_over_baseline"]
            .as_str()
            .unwrap()
            .starts_with('-'),
        "model.alpha should beat model.base (negative excess): {row}"
    );

    // 11. forecast leaderboard at an ancient --as-known-at cut -> 0 rows (INV-P13)
    let (exit, _, v_cut) = run_fwaste(
        "GATE-DATA-02",
        "BD-016",
        "forecast-leaderboard-early-cut",
        &[
            "forecast",
            "leaderboard",
            "--run",
            ledger_s,
            "--as-known-at",
            "2000-01-01T00:00:00Z",
        ],
        &run_id,
        &mut log,
    );
    assert_eq!(exit, 0);
    assert_eq!(v_cut["result"]["count"], 0);

    let logged = check_steps(&log, &run_id).expect("every ADR-VER-04 line must pass check_steps");
    assert_eq!(logged, 16);
}

/// A real ledger and both real readers. A competing baseline, a second
/// registration of the model or a different truth must never pick a winner.
#[test]
fn forecast_paired_readers_use_the_same_observations() {
    use fwaste_ledger::forecast_registry::{ForecastRecord, ResolutionRecord, register, resolve};

    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "pairs-local".into());
    let mut log = String::new();
    let model = ("test", "110", "100");
    let equal = ("base", "100", "100.00");
    let bad = ("base", "130", "100");
    let cases = [
        ("match", vec![model, equal], None),
        ("tie", vec![("test", "100", "100"), equal], None),
        (
            "forward",
            vec![model, equal, bad],
            Some("duplicate_baseline"),
        ),
        (
            "reverse",
            vec![bad, equal, model],
            Some("duplicate_baseline"),
        ),
        (
            "many",
            vec![model, ("test", "107", "100"), equal],
            Some("duplicate_model"),
        ),
        (
            "truth",
            vec![model, ("base", "100", "150")],
            Some("different_observation"),
        ),
        ("missing", vec![model], Some("missing_compatible_baseline")),
    ];
    let at = 1_800_000_000_i64;
    let published = at + 90 * 86400;
    for (name, values, reason) in cases {
        let dir = fresh(name);
        let ledger = dir.0.join("run");
        let run = ledger.to_str().unwrap();
        let monitor = dir.0.join("monitor.json");
        let cfg = json!({
            "model":"test", "baseline":"base", "min_pairs":1, "threshold":"0",
            "vintage":{"kind":"first_release"}
        });
        std::fs::write(&monitor, cfg.to_string()).unwrap();
        let file = monitor.to_str().unwrap();
        let (mut writer, _) =
            Writer::open(&ledger, "w", TxTime::from_unix_seconds(at), 3600).unwrap();
        let mut keys = Vec::new();
        for (i, &(who, estimate, observed)) in values.iter().enumerate() {
            let f: ForecastRecord = serde_json::from_value(json!({
                "estimand": "tonnage.monthly", "subject": "test-only",
                "horizon_start":"2027-02-01", "horizon_end":"2027-03-01",
                "cut":format!("sha256:{}", "0".repeat(64)),
                "dist":{"kind":"quantiles","points":[{
                    "level": if who == "base" {"0.5"} else {"0.50"}, "value":estimate
                }]},
                "rule":{"kind":"crps"}, "resolution_source":"scale",
                "publication_by":"2027-05-01", "target_vintage":{"kind":"first_release"},
                "model":who, "baseline":if who == "test" {"base"} else {"naive"},
                "purpose":"prospective"
            }))
            .unwrap();
            let key = register(
                &mut writer,
                OccurrenceId::from_bytes([1 + i as u8; 16]),
                World::Sim,
                &f,
                TxTime::from_unix_seconds(at),
            )
            .unwrap()
            .forecast;
            keys.push((key, observed));
        }
        for (i, (key, observed)) in keys.iter().enumerate() {
            let resolution: ResolutionRecord = serde_json::from_value(json!({
                "forecast":key.to_string(), "vintage":{"kind":"first_release"},
                "outcome":{"kind":"value","value":observed}, "published":published,
                "retrieved":published+60+i as i64
            }))
            .unwrap();
            // A synthetic calendar may be committed before its simulated release.
            resolve(
                &mut writer,
                OccurrenceId::from_bytes([11 + i as u8; 16]),
                World::Sim,
                &resolution,
                TxTime::from_unix_seconds(at + 1),
            )
            .unwrap();
            if i == 0 {
                std::fs::write(
                    dir.0.join("resolution.json"),
                    to_canonical_bytes(&resolution).unwrap(),
                )
                .unwrap();
            }
        }
        drop(writer);
        let mut read = |label: &str, args: &[&str], expected| {
            let (rc, _, v) = run_fwaste(
                "GATE-FCST-01",
                "BD-016",
                &format!("{name}-{label}"),
                args,
                &run_id,
                &mut log,
            );
            assert_eq!(rc, expected, "{v}");
            v
        };
        let b = read(
            "board",
            &["forecast", "leaderboard", "--run", run, "--model", "test"],
            0,
        );
        let m = read(
            "monitor",
            &["forecast", "monitor", run, "--monitor", file],
            0,
        );
        assert_eq!(b["result"]["count"], 1);
        let row = &b["result"]["rows"][0];
        assert_eq!(m["result"]["comparisons"], json!([row["comparison"]]));
        let obs = row["comparison"]["observations"].as_array().unwrap();
        assert_eq!(obs.len(), values.iter().filter(|r| r.0 == "test").count());
        assert!(obs.iter().all(|o| o["excluded"] == json!(reason)));
        let status = &m["result"]["status"];
        assert_eq!(row["paired_with_baseline"], status["pairs"]);
        if reason.is_some() {
            assert_eq!(status, &json!({"state":"insufficient","pairs":0}));
            assert_eq!(row["mean_excess_over_baseline"], Value::Null);
            assert!(obs.iter().all(|o| o["excess"].is_null()));
        } else {
            let mean = if name == "match" {
                "10.000000000000000000"
            } else {
                "0.000000000000000000"
            };
            assert_eq!(status["pairs"], 1);
            assert_eq!(
                status["state"],
                if name == "match" {
                    "breached"
                } else {
                    "within"
                }
            );
            assert_eq!(status["mean_excess"], mean);
            assert_eq!(row["mean_excess_over_baseline"], mean);
        }
        if name == "match" {
            let before = read(
                "early",
                &[
                    "forecast",
                    "leaderboard",
                    "--run",
                    run,
                    "--model",
                    "test",
                    "--as-known-at",
                    "2027-01-16T00:00:00Z",
                ],
                0,
            );
            let pending = &before["result"]["rows"][0];
            assert_eq!(pending["paired_with_baseline"], 0);
            assert_eq!(pending["unresolved"], 1);
            assert!(pending["mean_score"].is_null());
            let path = dir.0.join("resolution.json");
            let refused = read(
                "historical-preview",
                &[
                    "--as-of",
                    "2000-01-01T00:00:00Z",
                    "forecast",
                    "score",
                    "--run",
                    run,
                    "--resolution",
                    path.to_str().unwrap(),
                ],
                2,
            );
            assert!(refused["result"].is_null());
            assert!(
                refused["next_actions"][0]["why"]
                    .as_str()
                    .unwrap()
                    .contains("--as-known-at")
            );
        }
    }
    assert_eq!(check_steps(&log, &run_id).unwrap(), 16);
}
