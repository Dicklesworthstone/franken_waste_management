//! BD-030: the `fwaste` binary end to end. Each step runs the real binary, decodes its stdout as a checked
//! `FMT-ENV-1` envelope, holds the process exit to the envelope's, and logs one ADR-VER-04 line (step, argv, exit,
//! envelope digest, duration, refusal codes, next actions).

use fwaste_cli::verbs::{MILESTONE, VERBS};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_ledger::journal::{Intent, Writer};
use fwaste_ledger::{Digest, EffectKind, OccurrenceId};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Envelope, NextActionKind, World};
use serde_json::{Value, json};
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
        .join("fwaste-cli")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

/// Run `fwaste args…`; return its exit and its decoded, checked envelope.
fn fwaste(step: &str, args: &[&str]) -> (i32, Envelope) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .output()
        .expect("run fwaste");
    let exit = out.status.code().unwrap_or(-1);
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end()).unwrap_or_else(|e| {
        panic!(
            "{step}: stdout is not a checked envelope ({e:?}): {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(
        exit,
        i32::from(env.exit.code()),
        "{step}: process exit and envelope exit differ"
    );
    println!(
        "{}",
        json!({
            "step": step,
            "argv": args,
            "exit": exit,
            "envelope": Digest::of("envelope", 1, &out.stdout).to_string(),
            "duration_ms": started.elapsed().as_millis() as u64,
            "refusals": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, env)
}

fn why(env: &Envelope) -> String {
    env.next_actions
        .iter()
        .map(|n| n.why.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

fn cmd_argvs(env: &Envelope) -> Vec<Vec<String>> {
    env.next_actions
        .iter()
        .filter(|n| n.kind == NextActionKind::Cmd)
        .map(|n| n.argv.clone())
        .collect()
}

fn argv_of(v: &[String]) -> Vec<&str> {
    v.iter().skip(1).map(String::as_str).collect()
}

#[test]
fn the_verb_list_reports_every_verb_registered_by_a_milestone() {
    let (exit, env) = fwaste("verb-list", &["robot-docs", "verb", "list"]);
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    assert_eq!(
        (r["kind"].as_str(), r["milestone"].as_str()),
        (Some("report"), Some(MILESTONE))
    );
    let at_m0 = VERBS.iter().filter(|v| v.milestone == "M0").count();
    let verbs = r["verbs"].as_array().unwrap();
    assert_eq!(
        (r["registered"].as_u64(), verbs.len()),
        (Some(at_m0 as u64), at_m0)
    );
    assert!(verbs.iter().all(|v| v["milestone"] == "M0"));
    let get = |id: &str| {
        verbs
            .iter()
            .find(|v| v["id"] == id)
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(get("replay")["built"], true);
    assert_eq!(
        get("replay")["command"],
        "fwaste replay <run> [--as-known-at <t>]"
    );
    assert_eq!(get("doctor")["built"], false);
    assert_eq!(r["built"].as_u64(), Some(fwaste_cli::BUILT.len() as u64));
    assert_eq!(
        get("decide.card"),
        Value::Null,
        "an M1 verb is not listed at M0"
    );

    // Global flags stand anywhere; a later milestone lists more.
    let (exit, env) = fwaste(
        "verb-list-m1",
        &["--json", "robot-docs", "verb", "list", "--milestone", "M1"],
    );
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    assert!(r["registered"].as_u64().unwrap() > at_m0 as u64);
    assert!(
        r["verbs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == "decide.card")
    );

    let (exit, env) = fwaste(
        "verb-list-bad-milestone",
        &["robot-docs", "verb", "list", "--milestone", "M9"],
    );
    assert_eq!(exit, 2);
    assert!(
        why(&env).contains("--milestone takes one of M0, M1"),
        "{}",
        why(&env)
    );

    // --plan prints the plan of a read: the verb alone, no effects.
    let (exit, env) = fwaste("verb-list-plan", &["robot-docs", "verb", "list", "--plan"]);
    assert_eq!(exit, 0);
    assert_eq!(
        env.result.unwrap()["plan"],
        json!({"verbs": ["robot-docs.verb.list"], "effects": [], "admissions": []})
    );
}

#[test]
fn a_verb_registered_for_a_later_milestone_is_refused_with_535_and_its_next_action_runs() {
    let (exit, env) = fwaste(
        "later-milestone",
        &["decide", "card", "special-waste-acceptance"],
    );
    assert_eq!(exit, 2);
    assert_eq!(env.verb, "decide.card");
    assert_eq!(env.refusals.len(), 1);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-535");
    assert!(
        env.refusals[0].cause.contains("registered for M1"),
        "{}",
        env.refusals[0].cause
    );
    let next = &env.refusals[0].next;
    assert_eq!(
        next.argv,
        [
            "fwaste",
            "robot-docs",
            "verb",
            "list",
            "--milestone",
            MILESTONE
        ]
    );
    // GATE-CORE-02: the refusal's `cmd` next action runs and exits 0.
    let (exit, _) = fwaste("later-milestone-next", &argv_of(&next.argv));
    assert_eq!(exit, 0);
    // The milestone check comes before argument binding: a bare later verb is still REF-535, not a usage error.
    let (exit, env) = fwaste("later-milestone-bare", &["world", "open"]);
    assert_eq!((exit, env.refusals[0].code.as_str()), (2, "FWASTE-REF-535"));
}

#[test]
fn a_registered_verb_this_build_lacks_says_so_and_points_at_the_list() {
    let (exit, env) = fwaste("unbuilt-m0", &["doctor"]);
    assert_eq!(exit, 2);
    assert!(env.refusals.is_empty());
    assert!(
        why(&env).contains("does not implement it yet"),
        "{}",
        why(&env)
    );
    assert!(why(&env).contains("plan §44.5"), "{}", why(&env));
    assert!(cmd_argvs(&env).contains(&vec![
        "fwaste".into(),
        "robot-docs".into(),
        "verb".into(),
        "list".into()
    ]));
}

#[test]
fn unknown_words_get_a_runnable_did_you_mean() {
    let (exit, env) = fwaste("did-you-mean", &["robot-docs", "verb", "lst"]);
    assert_eq!(exit, 2);
    assert_eq!(env.verb, "robot-docs.verb");
    assert!(why(&env).contains("did you mean `list`?"), "{}", why(&env));
    let fixed = cmd_argvs(&env)[0].clone();
    assert_eq!(fixed, ["fwaste", "robot-docs", "verb", "list"]);
    let (exit, _) = fwaste("did-you-mean-fixed", &argv_of(&fixed));
    assert_eq!(exit, 0, "the suggested command runs");

    let (exit, env) = fwaste("group", &["robot-docs", "verb"]);
    assert_eq!(exit, 2);
    assert!(
        why(&env).contains("add one of: list, plan"),
        "{}",
        why(&env)
    );

    let (exit, env) = fwaste("no-suggestion", &["qqqqqqq"]);
    assert_eq!((exit, env.verb.as_str()), (2, "fwaste"));
    assert_eq!(
        cmd_argvs(&env),
        vec![vec!["fwaste", "robot-docs", "verb", "list"]]
    );

    let (exit, env) = fwaste(
        "bad-as-of",
        &["--as-of", "yesterday", "robot-docs", "verb", "list"],
    );
    assert_eq!(exit, 2);
    assert!(why(&env).contains("YYYY-MM-DDTHH:MM:SSZ"), "{}", why(&env));
}

const T0: i64 = 1_800_000_000;

fn day(d: &str) -> TimeInterval {
    let start = Date::parse(d).unwrap();
    TimeInterval::new(
        start,
        Date::new(start.year(), start.month(), start.day() + 1).unwrap(),
    )
    .unwrap()
}

/// A ledger of three effects committed at T0, T0+100 and T0+200; returns the head after them.
fn ledger(dir: &Path) -> String {
    let (mut w, _) = Writer::open(dir, "cli-test", TxTime::from_unix_seconds(T0), 3600).unwrap();
    for n in 0..3u8 {
        let payload = to_canonical_bytes(&json!({"ticket": n, "net_ug": "1000000"})).unwrap();
        let it = Intent {
            occurrence: OccurrenceId::from_bytes([n + 1; 16]),
            kind: EffectKind::CustodyMove,
            world: World::Sim,
            cell: "cell-1",
            payload: &payload,
            parents: &[],
            valid: day("2027-01-15"),
            expected: None,
        };
        w.admit(&it, TxTime::from_unix_seconds(T0 + 100 * i64::from(n)))
            .unwrap();
    }
    w.head().0.to_string()
}

#[test]
fn replay_re_derives_a_real_ledger_and_reads_it_as_known_at_a_cut() {
    let s = fresh("replay");
    let run = s.0.join("run-1");
    let head = ledger(&run);
    let run_arg = run.display().to_string();

    let (exit, env) = fwaste("replay", &["replay", &run_arg]);
    assert_eq!(exit, 0, "{}", why(&env));
    let r = env.result.unwrap();
    assert_eq!(r["entries"], 3);
    assert_eq!(r["head"], head.as_str());
    assert_eq!(
        (
            r["payloads_verified"].as_u64(),
            r["torn_tail_bytes"].as_u64()
        ),
        (Some(3), Some(0))
    );

    // What the ledger held at T0+150: the first two commits, and the head after them.
    let cut = TxTime::from_unix_seconds(T0 + 150).to_rfc3339().unwrap();
    let (exit, env) = fwaste(
        "replay-as-known-at",
        &["replay", &run_arg, "--as-known-at", &cut],
    );
    assert_eq!(exit, 0, "{}", why(&env));
    let r = env.result.unwrap();
    assert_eq!(r["entries"], 2);
    let seqs: Vec<u64> = r["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["seq"].as_u64().unwrap())
        .collect();
    assert_eq!(seqs, [0, 1]);
    assert_eq!(r["head"], r["records"][1]["root"]);
    assert_ne!(r["head"], head.as_str());
    assert_eq!(r["records"][0]["kind"], "custody_move");

    // Tamper with the second record's body: replay refuses with REF-531 (exit 8).
    let journal = run.join("journal.jsonl");
    let text = std::fs::read_to_string(&journal).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let tampered = lines[1].replacen("cell-1", "cell-2", 1);
    assert_ne!(tampered, lines[1]);
    std::fs::write(
        &journal,
        format!("{}\n{}\n{}\n", lines[0], tampered, lines[2]),
    )
    .unwrap();
    let (exit, env) = fwaste("replay-tampered", &["replay", &run_arg]);
    assert_eq!(exit, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-531");
}

#[test]
fn replay_usage_errors_name_the_fix() {
    let s = fresh("replay-usage");
    let missing = s.0.join("no-such-run").display().to_string();
    let (exit, env) = fwaste("replay-missing-run", &["replay", &missing]);
    assert_eq!(exit, 2);
    assert!(why(&env).contains("no ledger at"), "{}", why(&env));
    let (exit, env) = fwaste("replay-no-arg", &["replay"]);
    assert_eq!(exit, 2);
    assert!(why(&env).contains("add <run>"), "{}", why(&env));
    let (exit, _) = fwaste("replay-extra-arg", &["replay", "a", "b"]);
    assert_eq!(exit, 2);
    let (exit, env) = fwaste(
        "replay-as-of",
        &["replay", &missing, "--as-of", "2027-01-01T00:00:00Z"],
    );
    assert_eq!(exit, 2);
    assert!(why(&env).contains("--as-known-at"), "{}", why(&env));
    let (exit, _) = fwaste(
        "replay-bad-cut",
        &["replay", &missing, "--as-known-at", "noon"],
    );
    assert_eq!(exit, 2);
    let (exit, env) = fwaste(
        "replay-commit",
        &["replay", &missing, "--commit", "sha256:00"],
    );
    assert_eq!(exit, 2);
    assert!(why(&env).contains("drop --commit"), "{}", why(&env));
    // --plan reads nothing, so it answers even for a run that does not exist.
    let (exit, env) = fwaste("replay-plan", &["replay", &missing, "--plan"]);
    assert_eq!(exit, 0);
    assert_eq!(env.result.unwrap()["plan"]["effects"], json!([]));
}
