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

const SECOND: &str = "second ledger";

fn commit(
    writer: &mut Writer,
    n: u8,
    weight: u32,
    time: TxTime,
    parents: &[EffectKey],
) -> EffectKey {
    let payload = to_canonical_bytes(&json!({"ticket": n, "net_ug":weight.to_string()})).unwrap();
    let intent = Intent {
        occurrence: OccurrenceId::from_bytes([n; 16]),
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1",
        payload: &payload,
        parents,
        valid: day("2027-01-15"),
        expected: None,
    };
    writer.admit(&intent, time).unwrap().key
}

fn diagnosis(failed: &Envelope) -> Vec<&str> {
    assert_eq!(failed.exit.code(), 8, "{failed:?}");
    assert_eq!(failed.refusals[0].code, "FWASTE-REF-531");
    assert!(failed.receipts.is_empty() && failed.result.is_none() && failed.plan_digest.is_none());
    assert_eq!(failed.next_actions.len(), 1);
    let action = &failed.next_actions[0];
    assert_eq!(&failed.refusals[0].next, action);
    assert_eq!(action.kind, NextActionKind::Cmd);
    assert_eq!(action.argv[0], "fwaste");
    let args = argv_of(&action.argv);
    assert!(args.contains(&"--common-prefix") && args.contains(&"--read-pin"));
    assert!(
        !args
            .iter()
            .any(|s| matches!(*s, "--plan" | "--commit" | "--as-of"))
    );
    args
}

#[test]
fn recovery_inspects_the_same_approved_cut_and_fails_closed_on_changes() {
    let d = fresh("mismatch");
    let dir = &d.0;
    let now = TxTime::from_unix_seconds(T0);
    let cut = now.to_rfc3339().unwrap();
    let a_path = dir.join(RUN);
    let b_path = dir.join(SECOND);
    let (mut a, _) = Writer::open(&a_path, "review", now, 3600).unwrap();
    let (mut b, _) = Writer::open(&b_path, "review", now, 3600).unwrap();
    commit(&mut a, 1, 350, now, &[]);
    commit(&mut b, 1, 350, now, &[]);
    let root = a.head().0.to_string();
    assert_eq!(b.head().0.to_string(), root);
    let left = commit(&mut a, 2, 610, now, &[]);
    let right = commit(&mut b, 2, 6100, now, &[]);
    let permission = |revoked| {
        std::fs::write(dir.join(GRANT),json!({
        "id":"mandate.compare","desk":"disposal","world":"shadow","principal":"reviewer",
        "allowed_verbs":["replay.diff"],"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
        "granted_by":"charter.lead","policy_id":"policy.compare","policy_quarantined":revoked
    }).to_string()).unwrap()
    };
    permission(false);
    let mut args = vec![
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--mandate",
        GRANT,
        "replay",
        "diff",
        "--a",
        RUN,
        "--b",
        SECOND,
        "--as-known-at",
        cut.as_str(),
    ];
    let compare = inspect(dir, "refuse-divergence", &args, "elsewhere");
    let remedy = diagnosis(&compare);
    for pair in [
        ["--a", RUN],
        ["--b", SECOND],
        ["--as-known-at", &cut],
        ["--world", "shadow"],
        ["--principal", "reviewer"],
        ["--mandate", GRANT],
    ] {
        assert!(remedy.windows(2).any(|p| p == pair), "{remedy:?}");
    }
    let answer = inspect(dir, "inspect-difference", &remedy, "ignored");
    assert!(
        answer.ok && answer.receipts.is_empty() && answer.plan_digest.is_none(),
        "{answer:?}"
    );
    assert_eq!(answer.mandate.as_deref(), Some("mandate.compare"));
    let view = answer.result.unwrap();
    assert_eq!(view["report"], "common_prefix");
    assert_eq!(view["match"], false);
    assert_eq!(view["common"], json!({"entries":1,"head":root}));
    assert_eq!(view["as_known_at"], cut);
    assert_eq!(view["first_difference"]["seq"], 1);
    assert_eq!(view["first_difference"]["kind"], "changed");
    assert!(
        view["first_difference"]["fields"][0]
            .as_str()
            .unwrap()
            .starts_with("payload:")
    );
    for (name, key) in [("a", left), ("b", right)] {
        let side = &view[name];
        assert_eq!(side["first_unmatched"]["seq"], 1);
        assert_eq!(side["first_unmatched"]["prior"], root);
        assert_eq!(side["first_unmatched"]["tx_time"], T0);
        assert_eq!(side["first_unmatched"]["key"], key.to_string());
        assert_eq!(side["unmatched_entries"], 1);
        assert_eq!(side["head"], side["first_unmatched"]["root"]);
    }
    let mut preview_args = args.clone();
    preview_args.push("--plan");
    let rejected = inspect(dir, "refuse-divergent-preview", &preview_args, RUN);
    assert_eq!(diagnosis(&rejected), remedy);
    args.push("--common-prefix");
    let plan = preview(dir, "explicit-diagnosis", &args);
    assert_eq!(argv_of(&plan.next_actions[0].argv), remedy);
    let mut bare = remedy.clone();
    bare.drain(0..6);
    stale(&inspect(dir, "unscoped-diagnosis", &bare, RUN));
    permission(true);
    let quarantine = inspect(dir, "no-longer-authorized", &remedy, RUN);
    assert_eq!(quarantine.exit.code(), 7);
    assert_eq!(quarantine.refusals[0].code, "FWASTE-REF-306");
    assert!(quarantine.result.is_none());
    permission(false);
    commit(&mut a, 3, 440, TxTime::from_unix_seconds(T0 + 1), &[]);
    assert_eq!(
        inspect(dir, "outside-cut", &remedy, RUN).result.unwrap(),
        view
    );
    // A new in-cut entry leaves both the common prefix and the first
    // disagreement intact. Still require a fresh review of that suffix.
    commit(&mut b, 3, 440, now, &[]);
    let changed = inspect(dir, "changed-suffix", &remedy, RUN);
    stale(&changed);
    let next = argv_of(&changed.next_actions[0].argv);
    assert!(next.contains(&"--common-prefix") && next.contains(&"--plan"));
    let confirm = inspect(dir, "review-suffix", &next, RUN);
    assert!(confirm.ok);
    let updated = inspect(
        dir,
        "rechecked-suffix",
        &argv_of(&confirm.next_actions[0].argv),
        RUN,
    );
    assert_eq!(updated.result.unwrap()["b"]["unmatched_entries"], 2);
    assert_eq!(
        inspect(dir, "strict-again", &args[..args.len() - 1], RUN)
            .exit
            .code(),
        8
    );
}

#[test]
fn the_prefix_stops_on_the_first_unmatched_occurrence_in_either_order() {
    let d = fresh("first-unmatched");
    let time = TxTime::from_unix_seconds(T0);
    let runs = [
        ("short", vec![3]),
        ("long", vec![3, 5, 8]),
        ("changed", vec![3, 5, 9]),
        ("other", vec![7, 5, 8]),
    ];
    for (name, weights) in &runs {
        let (mut w, _) = Writer::open(&d.0.join(name), "reader", time, 3600).unwrap();
        for (i, &weight) in weights.iter().enumerate() {
            commit(&mut w, u8::try_from(i + 1).unwrap(), weight, time, &[]);
        }
    }
    for (a, left) in &runs {
        let rows = journal::records(&d.0.join(a)).unwrap();
        for (b, right) in &runs {
            let step = format!("boundary-{a}-{b}");
            let args = ["replay", "diff", "--a", *a, "--b", *b];
            let strict = inspect(&d.0, &step, &args, RUN);
            let mut requested = args.to_vec();
            requested.push("--common-prefix");
            let same = left == right;
            let argv = if same {
                assert!(strict.ok);
                requested
            } else {
                diagnosis(&strict)
            };
            let response = inspect(&d.0, &format!("{step}-read"), &argv, RUN);
            assert!(response.ok, "{response:?}");
            let report = response.result.unwrap();
            let n = left.iter().zip(right).take_while(|(l, r)| l == r).count();
            let head = if n == 0 {
                fwaste_ledger::StateRoot::genesis()
            } else {
                rows[n - 1].1
            };
            assert_eq!(report["match"], same);
            assert_eq!(
                report["common"],
                json!({"entries":n,"head":head.0.to_string()})
            );
            for (field, history) in [("a", left), ("b", right)] {
                assert_eq!(report[field]["entries"], history.len());
                assert_eq!(report[field]["unmatched_entries"], history.len() - n);
                assert_eq!(
                    report[field]["first_unmatched"].is_null(),
                    history.len() == n
                );
            }
            if same {
                assert!(report["first_difference"].is_null());
            } else {
                assert_eq!(report["first_difference"]["seq"], n);
                let kind = if left.len() == n {
                    "only_b"
                } else if right.len() == n {
                    "only_a"
                } else {
                    "changed"
                };
                assert_eq!(report["first_difference"]["kind"], kind);
            }
        }
    }
}

#[test]
fn equally_many_parents_do_not_mean_the_same_lineage() {
    let d = fresh("lineage");
    let now = TxTime::from_unix_seconds(T0);
    let mut selected = Vec::new();
    for (name, id) in [(RUN, 0), (SECOND, 1)] {
        let (mut w, _) = Writer::open(&d.0.join(name), "reader", now, 3600).unwrap();
        let keys = [
            commit(&mut w, 1, 700, now, &[]),
            commit(&mut w, 2, 700, now, &[]),
        ];
        selected.push(keys[id].to_string());
        commit(&mut w, 3, 500, now, &keys[id..=id]);
    }
    let env = inspect(
        &d.0,
        "unequal-lineage",
        &["replay", "diff", "--a", RUN, "--b", SECOND],
        RUN,
    );
    let exact = format!("parents[0]: {} vs {}", selected[0], selected[1]);
    assert!(env.refusals[0].evidence.iter().any(|s| s.contains(&exact)));
    let result = inspect(&d.0, "inspect-lineage", &diagnosis(&env), RUN)
        .result
        .unwrap();
    assert_eq!(result["common"]["entries"], 2);
    assert_eq!(result["first_difference"]["fields"][0], exact);
    assert_eq!(
        result["a"]["first_unmatched"]["key"],
        result["b"]["first_unmatched"]["key"]
    );
    assert_ne!(result["a"]["head"], result["b"]["head"]);
}
