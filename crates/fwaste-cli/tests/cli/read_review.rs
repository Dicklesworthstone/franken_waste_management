//! Run the exact next action, including authority, paths and the evidence cut.
//! A read preview cannot issue a receipt or authorize a different observation.
use super::*;
use fwaste_ledger::{EffectKey, PayloadDigest, journal};

const RUN: &str = "local ledger";
const GRANT: &str = "review grant.json";

fn inspect(dir: &Path, step: &str, args: &[&str], default: &str) -> Envelope {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("FWASTE_LEDGER_DIR", default)
        .output()
        .unwrap();
    let id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    cli_step::checked("GATE-CORE-02", "BD-014", step, args, &id, started, &out).1
}

fn preview(dir: &Path, step: &str, args: &[&str]) -> Envelope {
    let mut argv = args.to_vec();
    argv.push("--plan");
    let env = inspect(dir, step, &argv, RUN);
    assert!(env.ok, "{step}: {env:?}");
    let body = env.result.as_ref().unwrap();
    assert_eq!(body.as_object().unwrap().len(), 2);
    let plan = &body["plan"];
    assert_eq!(plan["ready"], true);
    assert_eq!(plan["expected_exit"], 0);
    assert_eq!(plan["commit_supported"], false);
    assert_eq!(plan["effects"], json!([]));
    assert_eq!(plan["admissions"], json!([]));
    assert!(env.receipts.is_empty() && env.plan_digest.is_none());
    let pin = plan["read_pin"].as_str().unwrap();
    assert!(pin.starts_with("sha256:") && pin.len() == 71);
    let cmds = cmd_argvs(&env);
    assert_eq!(cmds.len(), 1);
    let next = argv_of(&cmds[0]);
    assert!(next.windows(2).any(|p| p == ["--read-pin", pin]));
    assert!(!next.contains(&"--plan") && !next.contains(&"--commit"));
    env
}

#[test]
fn each_printed_read_repeats_the_result_even_if_the_default_run_changes() {
    let d = fresh("recheck-read");
    let run = d.0.join(RUN);
    ledger(&run);
    let before = std::fs::read(run.join(journal::JOURNAL)).unwrap();
    let key = journal::records(&run).unwrap()[0].0.key().to_string();
    let at = TxTime::from_unix_seconds(T0 + 100).to_rfc3339().unwrap();
    for (name, args) in [
        (
            "gate",
            vec!["gate", "status", "--milestone", "M0", "--as-of", &at],
        ),
        ("effect", vec!["effect", "status", key.as_str()]),
        (
            "diff",
            vec![
                "replay",
                "diff",
                "--a",
                RUN,
                "--b",
                RUN,
                "--as-known-at",
                &at,
            ],
        ),
        (
            "forecasts",
            vec!["forecast", "show", RUN, "--as-known-at", &at],
        ),
        (
            "board",
            vec![
                "forecast",
                "leaderboard",
                "--model",
                "baseline A",
                "--as-known-at",
                &at,
            ],
        ),
    ] {
        let expected = inspect(&d.0, &format!("{name}-ordinary"), &args, RUN);
        assert!(expected.ok, "{expected:?}");
        let review = preview(&d.0, &format!("{name}-review"), &args);
        let plan = &review.result.as_ref().unwrap()["plan"];
        let cmds = cmd_argvs(&review);
        let next = argv_of(&cmds[0]);
        if matches!(name, "effect" | "board") {
            assert!(next.windows(2).any(|p| p == ["--run", RUN]));
        }
        if name == "gate" {
            assert_eq!(plan["records_checked"], false);
            assert_eq!(plan["selection_checked"], false);
            assert_eq!(plan["closable"], false);
            assert!(plan["due_exit_rows"].as_u64().unwrap() > 0);
            assert!(next.windows(2).any(|p| p == ["--as-of", at.as_str()]));
        }
        if args.contains(&"--as-known-at") {
            assert_eq!(plan["as_known_at"], at);
            assert!(next.windows(2).any(|p| p == ["--as-known-at", at.as_str()]));
        }
        let answer = inspect(&d.0, &format!("{name}-repeat"), &next, "changed");
        assert!(answer.ok, "{answer:?}");
        assert_eq!(answer.result, expected.result);
        assert_eq!(answer.receipts, expected.receipts);
        assert_eq!(!answer.receipts.is_empty(), name == "effect");
    }
    assert!(!d.0.join("changed").exists());
    assert_eq!(std::fs::read(run.join(journal::JOURNAL)).unwrap(), before);
}

#[test]
fn invalid_requests_never_preview_as_success() {
    let d = fresh("read-failures");
    ledger(&d.0.join(RUN));
    let other = "absent";
    for (name, mut args) in [
        ("trust", vec!["gate", "status", "--records", other]),
        ("milestone", vec!["gate", "status", "--milestone", "M11"]),
        ("key", vec!["effect", "status", "invalid", "--run", other]),
        ("peer", vec!["replay", "diff", "--a", RUN]),
        ("run", vec!["forecast", "show", other]),
        (
            "selector",
            vec!["forecast", "show", RUN, "--forecast", "invalid"],
        ),
        (
            "resolution",
            vec![
                "forecast",
                "leaderboard",
                "--run",
                RUN,
                "--vintage",
                "unknown",
            ],
        ),
        (
            "cut",
            vec!["forecast", "show", RUN, "--as-of", "2027-01-01T00:00:00Z"],
        ),
    ] {
        let expected = inspect(&d.0, &format!("{name}-error"), &args, RUN);
        assert!(!expected.ok && !expected.next_actions.is_empty(), "{name}");
        args.push("--plan");
        let actual = inspect(&d.0, &format!("{name}-error-review"), &args, RUN);
        assert_eq!(actual.exit, expected.exit);
        assert_eq!(actual.result, expected.result);
        assert_eq!(actual.refusals, expected.refusals);
        assert_eq!(actual.next_actions, expected.next_actions);
        assert!(actual.receipts.is_empty() && actual.plan_digest.is_none());
    }
    assert!(!d.0.join(other).exists());
}

fn permit(dir: &Path, quarantined: bool) {
    std::fs::write(dir.join(GRANT),json!({
        "id":"mandate.read","desk":"disposal","world":"shadow","principal":"reviewer",
        "allowed_verbs":["effect.status"],"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
        "granted_by":"charter.lead","policy_id":"policy.review","policy_quarantined":quarantined
    }).to_string()).unwrap();
}

fn stale(env: &Envelope) {
    assert_eq!(env.exit.code(), 8, "{env:?}");
    assert!(env.result.is_none() && env.receipts.is_empty());
    assert_eq!(env.refusals[0].code, "FWASTE-REF-530");
    assert_eq!(env.next_actions.len(), 1);
    assert_eq!(env.refusals[0].next, env.next_actions[0]);
}

#[test]
fn a_status_change_needs_a_new_review_and_each_step_needs_a_current_grant() {
    let d = fresh("changed-status");
    let run = d.0.join(RUN);
    ledger(&run);
    permit(&d.0, false);
    let payload = to_canonical_bytes(&json!({"ticket":4,"net_ug":"1000000"})).unwrap();
    let occurrence = OccurrenceId::from_bytes([4; 16]);
    let key = EffectKey {
        occurrence,
        payload: PayloadDigest::of(&payload),
    }
    .to_string();
    let args = [
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--mandate",
        GRANT,
        "effect",
        "status",
        &key,
    ];
    let review = preview(&d.0, "open-status", &args);
    let cmds = cmd_argvs(&review);
    let next = argv_of(&cmds[0]);
    let first = inspect(&d.0, "still-open", &next, "changed");
    assert!(first.ok && first.receipts.is_empty());
    assert_eq!(first.result.unwrap()["committed"], false);
    let bare = [
        "effect",
        "status",
        &key,
        "--run",
        RUN,
        "--read-pin",
        review.result.as_ref().unwrap()["plan"]["read_pin"]
            .as_str()
            .unwrap(),
    ];
    stale(&inspect(&d.0, "other-authority", &bare, RUN));
    let at = TxTime::from_unix_seconds(T0 + 300);
    let (mut writer, _) = Writer::open(&run, "cli-test", at, 3600).unwrap();
    let it = Intent {
        occurrence,
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1",
        payload: &payload,
        parents: &[],
        valid: day("2027-01-15"),
        expected: None,
    };
    assert_eq!(writer.admit(&it, at).unwrap().key.to_string(), key);
    drop(writer);
    let changed = inspect(&d.0, "stale-status", &next, "changed");
    stale(&changed);
    let retry = cmd_argvs(&changed);
    let retry = argv_of(&retry[0]);
    assert!(retry.contains(&"--plan") && !retry.contains(&"--read-pin"));
    for pair in [
        ["--mandate", GRANT],
        ["--world", "shadow"],
        ["--principal", "reviewer"],
        ["--run", RUN],
    ] {
        assert!(retry.windows(2).any(|p| p == pair));
    }
    let updated = inspect(&d.0, "review-new-evidence", &retry, "changed");
    assert!(updated.ok && updated.receipts.is_empty());
    let final_cmd = cmd_argvs(&updated);
    let read = argv_of(&final_cmd[0]);
    let now = inspect(&d.0, "confirmed-status", &read, "changed");
    assert_eq!(now.receipts, vec![format!("cas:{key}")]);
    assert_eq!(now.result.unwrap()["committed"], true);
    permit(&d.0, true);
    for (name, argv) in [("old", &next), ("new", &read), ("review", &retry)] {
        let env = inspect(&d.0, &format!("withdrawn-{name}"), argv, "changed");
        assert_eq!(env.exit.code(), 7, "{env:?}");
        assert_eq!(env.refusals[0].code, "FWASTE-REF-306");
        assert!(env.receipts.is_empty() && env.result.is_none());
    }
}
