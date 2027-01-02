//! BD-030: the `fwaste` binary end to end. Each step runs the real binary, decodes its stdout as a checked
//! `FMT-ENV-1` envelope, holds the process exit to the envelope's, and logs one ADR-VER-04 line in AGENTS.md's
//! schema (gate, bead, run id from `FWASTE_E2E_RUN_ID`, step, command, exit code, the SHA-256 of the envelope's
//! bytes, duration, refusal codes and next actions).

use fwaste_cli::BUILT;
use fwaste_cli::verbs::{MILESTONE, VERBS};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_ledger::journal::{Intent, Writer};
use fwaste_ledger::{EffectKind, OccurrenceId};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Envelope, NextActionKind, World};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

#[path = "cli/airspace.rs"]
mod airspace;
#[path = "cli/authority.rs"]
mod authority;
#[path = "support/cli_step.rs"]
mod cli_step;
#[path = "cli/geo.rs"]
mod geo;
#[path = "cli/link_review.rs"]
mod link_review;
#[path = "cli/links.rs"]
mod links;
#[path = "cli/read_review.rs"]
mod read_review;
#[path = "cli/receipt_plan.rs"]
mod receipt_plan;
#[path = "cli/register.rs"]
mod register;
#[path = "cli/replay_integrity.rs"]
mod replay_integrity;
#[path = "cli/site.rs"]
mod site;
#[path = "../../../tests/e2e/bd-037/fixture.rs"]
mod source_fixture;
#[path = "cli/state.rs"]
mod state;
#[path = "cli/survey_review.rs"]
mod survey_review;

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
    fwaste_in(step, args, None)
}

fn fwaste_in(step: &str, args: &[&str], cwd: Option<&Path>) -> (i32, Envelope) {
    checked_in("GATE-SURF-01", "BD-030", step, args, cwd)
}

fn checked_in(
    gate: &str,
    bead: &str,
    step: &str,
    args: &[&str],
    cwd: Option<&Path>,
) -> (i32, Envelope) {
    let started = Instant::now();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fwaste"));
    if let Some(dir) = cwd {
        cmd.current_dir(dir)
            .env("HOME", dir)
            .env("FWASTE_WASTEDB_ROOT", dir.join("missing"))
            .env_remove("FWASTE_WASTEDB_EXPECTED_BUNDLE")
            .env_remove("FWASTE_WASTEDB_EXPECTED_SIDECAR")
            .env_remove("FWASTE_CLAIM_STORE")
            .env_remove("FWASTE_RUN");
    }
    let out = cmd.args(args).output().expect("run fwaste");
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let (exit, env, _, _) = cli_step::checked(gate, bead, step, args, &run_id, started, &out);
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
        "fwaste replay <run> [--as-known-at <t>] [--calibrate <file>] [--calibration-pin <digest>] [--ledger-root <digest>]"
    );
    assert_eq!(get("doctor")["built"], true);
    assert_eq!(get("triage")["built"], true);
    assert_eq!(get("site.search")["built"], true);
    assert_eq!(get("site.show")["built"], true);
    assert_eq!(get("owner.show")["built"], true);
    assert_eq!(get("twin.link.review")["built"], true);
    assert_eq!(get("twin.bench")["built"], true);
    assert_eq!(get("twin.card.export")["built"], true);
    assert_eq!(get("twin.forecast.register")["built"], true);
    assert_eq!(get("geo.time")["built"], true);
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
    let card = r["verbs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == "decide.card")
        .expect("M1 lists it");
    assert_eq!(card["built"], BUILT.contains(&"decide.card"));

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
fn a_verb_of_this_milestone_is_missing_only_if_the_list_says_so() {
    // A verb listed as built without a handler panics, and one with a handler that isn't listed says it is missing.
    for verb in VERBS.iter().filter(|v| v.milestone == MILESTONE) {
        let (_, env) = fwaste("bare", verb.words);
        assert_eq!(
            why(&env).contains("does not implement it yet"),
            !BUILT.contains(&verb.id),
            "{}: {}",
            verb.id,
            why(&env)
        );
    }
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

#[test]
fn receipt_export_writes_a_bundle_the_offline_verifier_accepts() {
    let s = fresh("export");
    let run = s.0.join("run-1");
    let head = ledger(&run);
    let run_arg = run.display().to_string();
    let out = s.0.join("bundle");
    let out_arg = out.display().to_string();

    let (exit, env) = fwaste(
        "receipt-export",
        &["receipt", "export", &run_arg, "--out", &out_arg],
    );
    assert_eq!(exit, 0, "{}", why(&env));
    let r = env.result.clone().unwrap();
    assert_eq!(
        (
            r["journal_entries"].as_u64(),
            r["receipts"].as_u64(),
            r["payloads_verified"].as_u64()
        ),
        (Some(3), Some(3), Some(3))
    );
    assert_eq!(r["head"], head.as_str());
    assert_eq!(r["bundle"], out_arg.as_str());
    // The next action is the auditor's: the offline verifier over the bundle.
    assert_eq!(
        cmd_argvs(&env),
        [vec![
            "fwaste-verify".to_string(),
            "bundle".to_string(),
            out_arg.clone()
        ]]
    );

    // The verifier, reading the bundle on disk on its own, agrees: three receipts the journal reproduces.
    let report = fwaste_verify::verify_bundle(&out).unwrap();
    assert_eq!((report.receipts, report.journal_entries), (3, Some(3)));
    assert_eq!(report.head.as_deref(), Some(head.as_str()));
    assert!(report.unattested.is_empty(), "{:?}", report.unattested);
    let receipts = std::fs::read_to_string(out.join(fwaste_verify::RECEIPTS)).unwrap();
    assert_eq!(receipts.lines().count(), 3);

    // The same ledger exports to the same bytes.
    let again = s.0.join("bundle-2");
    let again_arg = again.display().to_string();
    let (exit, _) = fwaste(
        "receipt-export-again",
        &["receipt", "export", &run_arg, "--out", &again_arg],
    );
    assert_eq!(exit, 0);
    let manifest = |d: &Path| std::fs::read(d.join(fwaste_verify::MANIFEST)).unwrap();
    assert_eq!(manifest(&out), manifest(&again));

    // A tampered receipt is caught by the verifier, so the receipts are checked, not merely listed.
    let tampered = receipts.replacen("\"seq\":1", "\"seq\":2", 1);
    assert_ne!(tampered, receipts);
    std::fs::write(again.join(fwaste_verify::RECEIPTS), tampered).unwrap();
    assert!(fwaste_verify::verify_bundle(&again).is_err());
}

#[test]
fn receipt_export_refuses_what_it_cannot_vouch_for() {
    let s = fresh("export-refused");
    let run = s.0.join("run-1");
    ledger(&run);
    let run_arg = run.display().to_string();

    // No --out: the usage error names the flag.
    let (exit, env) = fwaste("receipt-export-no-out", &["receipt", "export", &run_arg]);
    assert_eq!(exit, 2);
    assert!(why(&env).contains("--out"), "{}", why(&env));

    // A destination that is not empty is never written into.
    let full = s.0.join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("keep.txt"), "operator notes").unwrap();
    let full_arg = full.display().to_string();
    let (exit, env) = fwaste(
        "receipt-export-not-empty",
        &["receipt", "export", &run_arg, "--out", &full_arg],
    );
    assert_eq!(exit, 2);
    assert!(why(&env).contains("not empty"), "{}", why(&env));
    assert_eq!(std::fs::read_dir(&full).unwrap().count(), 1);

    // A ledger whose journal was altered is refused with REF-531, not exported.
    let journal = run.join("journal.jsonl");
    let text = std::fs::read_to_string(&journal).unwrap();
    std::fs::write(&journal, text.replacen("cell-1", "cell-9", 1)).unwrap();
    let out_arg = s.0.join("bundle").display().to_string();
    let (exit, env) = fwaste(
        "receipt-export-tampered",
        &["receipt", "export", &run_arg, "--out", &out_arg],
    );
    assert_eq!(exit, 8, "{}", why(&env));
    assert_eq!(env.refusals[0].code, "FWASTE-REF-531");
    assert!(env.result.is_none());
}

#[test]
fn the_refusal_list_names_every_code_and_runs_each_next_action_this_build_can() {
    let (exit, env) = fwaste("refusals", &["robot-docs", "refusals"]);
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    let codes = r["refusals"].as_array().unwrap();
    assert_eq!(codes.len(), fwaste_core::registry::REFUSALS.len());
    assert_eq!(r["registered"].as_u64(), Some(codes.len() as u64));
    let get = |c: &str| {
        codes
            .iter()
            .find(|x| x["code"] == c)
            .cloned()
            .unwrap_or_else(|| panic!("{c} is not listed"))
    };
    let r535 = get("FWASTE-REF-535");
    assert_eq!(r535["exit"], 2);
    assert_eq!(
        (
            r535["next"]["verb"].as_str(),
            r535["next"]["built"].as_bool()
        ),
        (Some("robot-docs.verb.list"), Some(true))
    );
    // Both effect and source inspection now have runnable next actions.
    let r533 = get("FWASTE-REF-533");
    assert_eq!(
        (
            r533["next"]["verb"].as_str(),
            r533["next"]["built"].as_bool()
        ),
        (Some("effect.status"), Some(true))
    );
    let r231 = get("FWASTE-REF-231");
    assert_eq!(
        (
            r231["next"]["verb"].as_str(),
            r231["next"]["built"].as_bool()
        ),
        (Some("source.status"), Some(true))
    );
    assert_eq!(get("FWASTE-REF-100")["next"]["kind"], "human");

    // Real fixtures so every newly built refusal next action executes end-to-end against the real binary.
    let fx = fresh("refusal-next-actions");
    let ledger_dir = fx.0.join("ledger");
    let (mut w, _) = Writer::open(
        &ledger_dir,
        "cli-test",
        TxTime::from_unix_seconds(1_700_000_000),
        60,
    )
    .unwrap();
    let payload = to_canonical_bytes(&json!({"event": "seed"})).unwrap();
    let rec = w
        .admit(
            &Intent {
                occurrence: OccurrenceId::mint(),
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-a",
                payload: &payload,
                parents: &[],
                valid: TimeInterval::new(
                    Date::new(2026, 1, 1).unwrap(),
                    Date::new(2026, 1, 2).unwrap(),
                )
                .unwrap(),
                expected: None,
            },
            TxTime::from_unix_seconds(1_700_000_000),
        )
        .unwrap();
    let committed_key = rec.key.to_string();
    let ledger_str = ledger_dir.to_str().unwrap().to_string();

    let claim_store = fx.0.join("claims.json");
    std::fs::write(
        &claim_store,
        serde_json::to_vec_pretty(&json!({
            "claims": [{
                "id": "claim.ref-test-1",
                "world": "sim",
                "subject": "site.tx-1",
                "measurand": {
                    "id": "mass.disposed",
                    "family": {"family": "world", "operator": "op.scale-house"}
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
                "lineage": [{"event": "obs.scale-1", "citations": ["src.tceq"], "shared_errors": []}],
                "ancestry": [],
                "verification": "source_inspected",
                "basis": {"mass": "as_received", "volume": null, "energy": null, "price": null, "acct": null, "year": null},
                "forecast": null,
                "supersedes": null
            }],
            "sets": [{
                "id": "set.ref-test-1",
                "subject": "site.tx-1",
                "target": "mass.remaining",
                "common_basis": {"mass": "as_received", "volume": null, "energy": null, "price": null, "acct": null, "year": null},
                "members": [
                    {
                        "method": "method.a",
                        "claim": "claim.ref-test-a",
                        "evidence": {"class": "reported", "reporter": "src.tceq", "method": "scales"},
                        "basis": {"mass": "as_received", "volume": null, "energy": null, "price": null, "acct": null, "year": null},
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
                        "lo": {"amount": "100.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "120.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    },
                    {
                        "method": "method.b",
                        "claim": "claim.ref-test-b",
                        "evidence": {"class": "reported", "reporter": "src.ghgrp", "method": "calculated"},
                        "basis": {"mass": "as_received", "volume": null, "energy": null, "price": null, "acct": null, "year": null},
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
                        "lo": {"amount": "110.00", "quantum": "0.01", "unit": "st", "basis": "as_received"},
                        "hi": {"amount": "130.00", "quantum": "0.01", "unit": "st", "basis": "as_received"}
                    }
                ],
                "fusion": {"rule": "union"},
                "coverage": "decision_grade"
            }]
        }))
        .unwrap(),
    )
    .unwrap();
    let claim_store_str = claim_store.to_str().unwrap().to_string();

    let mandate_path = fx.0.join("mandate.json");
    std::fs::write(
        &mandate_path,
        serde_json::to_vec_pretty(&json!({
            "id": "mandate.ref-test",
            "desk": "disposal",
            "world": "sim",
            "principal": "local-agent",
            "allowed_verbs": ["forecast.register"],
            "exposure_limits": [],
            "expires_at_secs": 4_102_444_800i64,
            "granted_by": "charter.lead",
            "policy_id": "policy.v1",
            "policy_quarantined": false
        }))
        .unwrap(),
    )
    .unwrap();
    let mandate_str = mandate_path.to_str().unwrap().to_string();

    let forecast_rec_path = fx.0.join("forecast.json");
    std::fs::write(
        &forecast_rec_path,
        serde_json::to_vec_pretty(&json!({
            "estimand": "tonnage.monthly",
            "subject": "site.tx-1",
            "horizon_start": "2099-01-01",
            "horizon_end": "2099-02-01",
            "cut": format!("sha256:{}", "0".repeat(64)),
            "dist": {"kind": "quantiles", "points": [
                {"level": "0.25", "value": "100"},
                {"level": "0.50", "value": "110"},
                {"level": "0.75", "value": "120"}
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
    let forecast_rec_str = forecast_rec_path.to_str().unwrap().to_string();

    // The registered REF-902 command names the HH-only source literally. Give that
    // synthetic feed its own release instead of aliasing it to HH+TT in production.
    let (mut catalog, mut rights) = source_fixture::expected();
    let mut hh = catalog["snapshots"][0].clone();
    hh["id"] = json!("snap:111111111111111111111111");
    hh["source"] = json!("epa.ghgrp_hh");
    hh["rights_ref"] = json!("rights:epa.ghgrp_hh@test");
    catalog["snapshots"].as_array_mut().unwrap().push(hh);
    let mut policy = rights[source_fixture::PUBLIC_REF].clone();
    policy["source"] = json!("epa.ghgrp_hh");
    policy["release"] = json!("synthetic-hh");
    rights["rights:epa.ghgrp_hh@test"] = policy;
    let policy_bytes = to_canonical_bytes(&rights).unwrap();
    catalog["rights_digest"] = json!(source_fixture::digest(&policy_bytes));
    let catalog_bytes = to_canonical_bytes(&catalog).unwrap();
    std::fs::write(fx.0.join("catalog.json"), &catalog_bytes).unwrap();
    std::fs::write(fx.0.join("rights.json"), policy_bytes).unwrap();

    // Every next action this build runs does run: bound, it exits 0 with a checked envelope.
    let runnable: Vec<&Value> = codes
        .iter()
        .filter(|c| c["next"]["built"] == true)
        .collect();
    assert_eq!(
        r["runnable_next_actions"].as_u64(),
        Some(runnable.len() as u64)
    );
    let empty = fresh("refusal-template-cwd");
    assert_eq!(runnable.len(), 32);
    assert_eq!(r["cmd_next_actions"], 85);
    assert_eq!(r["human_next_actions"], 163);
    assert_eq!(r["human_limit"], 62);
    assert_eq!(r["within_human_limit"], false);
    assert!(
        codes
            .iter()
            .all(|c| c["next"]["built"] == true || c["next"]["template"].is_null())
    );
    for c in runnable {
        let verb_id = c["next"]["verb"].as_str().unwrap();
        // Bind only named slots. Supplying a missing flag here would mask an unusable template.
        let inputs = match verb_id {
            "airspace.auf" | "airspace.status" => airspace::flags().to_vec(),
            "market.catchment.show" => geo::flags(),
            "site.show" | "twin.link.review" => site::flags().to_vec(),
            "twin.conflict.show" | "twin.bench.plan" => state::flags(),
            "source.status" | "source.rights" | "source.drift" => vec![
                "--catalog".into(),
                fx.0.to_str().unwrap().into(),
                "--pin".into(),
                source_fixture::digest(&catalog_bytes),
                "--as-of".into(),
                source_fixture::CUT.into(),
            ],
            _ => Vec::new(),
        };
        let (pairs, unmatched) = inputs.as_chunks::<2>();
        assert!(
            unmatched.is_empty(),
            "{verb_id} has an input without a value"
        );
        let template = c["next"]["template"].as_array().unwrap();
        assert_eq!(template[0], "fwaste");
        let argv: Vec<String> = template
            .iter()
            .skip(1)
            .map(|a| match a.as_str().unwrap() {
                "<m>" => MILESTONE.to_string(),
                "<key>" => committed_key.clone(),
                "<d>" => "gross".to_string(),
                "<id>" if verb_id == "site.show" => "hh:1000001".to_string(),
                "<id>" if verb_id == "twin.conflict.show" => state::TEXAS.to_string(),
                "<id>" => "claim.ref-test-1".to_string(),
                "<edge>" => links::CLEAN.to_string(),
                "<r>" => "union".to_string(),
                "<set>" => "set.ref-test-1".to_string(),
                "<node>" => "north-landfill".to_string(),
                "<src>" => source_fixture::PUBLIC.to_string(),
                "<u>" => "internal_t1_lane".to_string(),
                "<run>" | "<a>" | "<b>" => ledger_str.clone(),
                "<store>" => claim_store_str.clone(),
                "<record>" => forecast_rec_str.clone(),
                "<principal>" => "local-agent".to_string(),
                "<mandate>" => mandate_str.clone(),
                slot if slot.starts_with('<') => pairs
                    .iter()
                    .find(|pair| slot == format!("<{}>", pair[0].trim_start_matches("--")))
                    .unwrap_or_else(|| panic!("{}: missing input {slot}", c["code"]))[1]
                    .clone(),
                other => other.to_string(),
            })
            .collect();
        let args: Vec<&str> = argv.iter().map(String::as_str).collect();
        let step = format!("next-action-of-{}", c["code"].as_str().unwrap());
        let (exit, env) = fwaste_in(&step, &args, Some(&empty.0));
        assert_eq!(exit, 0, "{step}: {}", why(&env));
        assert!(env.refusals.is_empty(), "{step}");
        if verb_id.starts_with("wastedb.") {
            assert_eq!(env.result.unwrap()["source"], "packaged_w0_reference");
        } else {
            assert_eq!(env.verb, verb_id, "{step}");
        }
    }
    assert_eq!(std::fs::read_dir(&empty.0).unwrap().count(), 0);
}

/// Run `fwaste units convert --from <from> --to <to> [extra…]`; the result must pass GATE-CLAIM-01's check.
fn convert(step: &str, from: &str, to: &str, extra: &[&str]) -> (i32, Envelope) {
    let mut args = vec!["units", "convert", "--from", from, "--to", to];
    args.extend_from_slice(extra);
    let (exit, env) = fwaste(step, &args);
    if let Some(r) = &env.result {
        let violations = fwaste_wire::claimcheck::check_result(r);
        assert!(violations.is_empty(), "{step}: {violations:?}");
    }
    (exit, env)
}

#[test]
fn units_convert_is_exact_and_every_result_is_a_checked_claim() {
    // 12.5 st is 11.33980925 t exactly: a point.
    let (exit, env) = convert("st-to-t", "12.5 st", "t", &[]);
    assert_eq!(exit, 0, "{}", why(&env));
    let r = env.result.unwrap();
    assert_eq!(
        (r["kind"].as_str(), r["measurand"].as_str()),
        (Some("value"), Some("mass"))
    );
    let rep = &r["representation"];
    assert_eq!(rep["kind"], "point");
    assert_eq!(
        (
            rep["value"]["amount"].as_str(),
            rep["value"]["quantum"].as_str(),
            rep["value"]["unit"].as_str()
        ),
        (Some("11.33980925"), Some("0.00000001"), Some("t"))
    );
    assert_eq!(r["from"]["amount"], "12.5");
    assert_eq!(r["evidence"]["class"], "derived");
    assert_eq!(r["knowledge"]["estimation"], "known");

    // 1000 kg is 2204.62262184877580… lb: it does not terminate, so it is a certified enclosure one 10⁻¹² wide.
    let (exit, env) = convert("kg-to-lb", "1000 kg dry", "lb", &[]);
    assert_eq!(exit, 0, "{}", why(&env));
    let rep = env.result.unwrap()["representation"].clone();
    assert_eq!(rep["kind"], "interval");
    assert_eq!(rep["interval"]["kind"], "certified_enclosure");
    assert_eq!(rep["lo"]["amount"], "2204.622621848775");
    assert_eq!(rep["hi"]["amount"], "2204.622621848776");
    assert_eq!(rep["lo"]["basis"], "dry");

    // A volume converts within its state: 40 loose cy is 30.58219431936 loose m³.
    let (exit, env) = convert("cy-to-m3", "40 cy loose", "m3", &[]);
    assert_eq!(exit, 0, "{}", why(&env));
    let r = env.result.unwrap();
    assert_eq!(r["representation"]["value"]["amount"], "30.58219431936");
    assert_eq!(
        (r["basis"]["state"].as_str(), r["measurand"].as_str()),
        (Some("loose"), Some("volume"))
    );

    // The unit can be written against the literal, and in words.
    let (exit, env) = convert("compact-literal", "2000lb", "short ton", &[]);
    assert_eq!(exit, 0, "{}", why(&env));
    assert_eq!(
        env.result.unwrap()["representation"]["value"]["amount"],
        "1"
    );
}

#[test]
fn units_convert_refuses_every_conversion_that_crosses_a_basis() {
    let code = |env: &Envelope| {
        env.refusals
            .first()
            .map(|r| r.code.clone())
            .unwrap_or_default()
    };
    // A bare ton (REF-100), on either side.
    let (exit, env) = convert("bare-ton-from", "12.5 ton", "t", &[]);
    assert_eq!((exit, code(&env)), (3, "FWASTE-REF-100".to_string()));
    let (exit, env) = convert("bare-ton-to", "12.5 st", "tons", &[]);
    assert_eq!((exit, code(&env)), (3, "FWASTE-REF-100".to_string()));
    // A volume with no state, or converted into another state (REF-101).
    let (exit, env) = convert("no-state", "40 cy", "m3", &[]);
    assert_eq!((exit, code(&env)), (3, "FWASTE-REF-101".to_string()));
    let (exit, env) = convert("other-state", "40 cy loose", "m3 baled", &[]);
    assert_eq!((exit, code(&env)), (3, "FWASTE-REF-101".to_string()));
    // A change of mass basis is not a unit conversion (REF-103).
    let (exit, env) = convert("basis-swap", "10 t as_received", "st dry", &[]);
    assert_eq!((exit, code(&env)), (3, "FWASTE-REF-103".to_string()));
    // Mass to volume needs a density (REF-906); its next action runs.
    let (exit, env) = convert("mass-to-volume", "10 t", "cy loose", &[]);
    assert_eq!((exit, code(&env)), (3, "FWASTE-REF-906".to_string()));
    let next = cmd_argvs(&env);
    assert_eq!(next, [vec!["fwaste", "robot-docs", "units"]]);
    let (exit, env) = fwaste("ref-906-next-action", &argv_of(&next[0]));
    assert_eq!(exit, 0, "{}", why(&env));
    // A W0 miss cannot fall back to an unrelated claim store.
    let (exit, env) = convert(
        "density-claim",
        "10 t",
        "cy loose",
        &["--density", "claim.density-1"],
    );
    assert_eq!(exit, 2);
    assert!(why(&env).contains("no claim store"), "{}", why(&env));
    // Malformed input is a usage error that points at the grammar.
    for (step, from, to) in [
        ("no-unit", "12.5", "t"),
        ("unknown-unit", "12.5 furlongs", "t"),
        ("bad-literal", "1e3 kg", "t"),
        ("unknown-state", "40 cy fluffy", "m3"),
    ] {
        let (exit, env) = convert(step, from, to, &[]);
        assert_eq!(exit, 2, "{step}: {}", why(&env));
    }
    let (exit, env) = fwaste("no-to", &["units", "convert", "--from", "12.5 st"]);
    assert_eq!(exit, 2);
    assert!(why(&env).contains("--to"), "{}", why(&env));
}

#[test]
fn conversion_preview_uses_the_same_physical_checks_and_preserves_thousands() {
    for (step, from, to, expected) in [
        ("ambiguous-kt", "500 kt", "st", "FWASTE-REF-100"),
        ("target-kt", "500000 t", "KT dry", "FWASTE-REF-100"),
        ("bare", "500 ton", "t", "FWASTE-REF-100"),
        ("state", "2 cy loose", "m3 baled", "FWASTE-REF-101"),
        ("basis", "10 t dry", "st as_received", "FWASTE-REF-103"),
        ("density", "1 t", "cy loose", "FWASTE-REF-906"),
    ] {
        let (exit, read) = convert(&format!("unit-read-{step}"), from, to, &[]);
        assert_eq!(exit, 3);
        assert_eq!(read.refusals[0].code, expected);
        let (exit, plan) = convert(&format!("unit-plan-{step}"), from, to, &["--plan"]);
        assert_eq!(exit, 3);
        assert!(plan.result.is_none());
        assert_eq!(plan.refusals, read.refusals);
        assert_eq!(plan.next_actions, read.next_actions);
        if step.ends_with("-kt") {
            assert!(why(&plan).contains("1000"));
        }
    }
    for (unit, kg) in [("st", "453592370"), ("t", "500000000")] {
        let from = format!("500000 {unit}");
        let (exit, preview) = convert(&format!("explicit-plan-{unit}"), &from, "kg", &["--plan"]);
        assert_eq!(exit, 0);
        let report = preview.result.as_ref().unwrap();
        assert_eq!(report["plan"]["ready"], true);
        assert_eq!(report["plan"]["effects"], json!([]));
        assert_eq!(report["plan"]["commit_supported"], false);
        assert!(report.get("representation").is_none());
        let actions = cmd_argvs(&preview);
        assert_eq!(actions.len(), 1);
        let args = argv_of(&actions[0]);
        assert!(!args.contains(&"--plan") && !args.contains(&"--pin"));
        let (exit, read) = fwaste(&format!("explicit-follow-{unit}"), &args);
        assert_eq!(exit, 0);
        assert_eq!(read.as_of, preview.as_of);
        let claim = read.result.unwrap();
        assert_eq!(claim["representation"]["value"]["unit"], "kg");
        assert_eq!(claim["representation"]["value"]["amount"], kg);
        assert!(fwaste_wire::claimcheck::check_result(&claim).is_empty());
    }
}

#[test]
fn the_units_page_lists_what_the_parsers_accept_and_its_examples_run() {
    let (exit, env) = fwaste("robot-docs-units", &["robot-docs", "units"]);
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    // Every spelling the page lists is one the parser reads, as the unit it is listed under.
    for u in r["mass_units"].as_array().unwrap() {
        for s in u["spellings"].as_array().unwrap() {
            let unit = fwaste_core::units::MassUnit::parse(s.as_str().unwrap()).unwrap();
            assert_eq!(unit.symbol(), u["symbol"]);
        }
    }
    for u in r["volume_units"].as_array().unwrap() {
        for s in u["spellings"].as_array().unwrap() {
            let from = format!("1 {} loose", s.as_str().unwrap());
            let q = fwaste_cli::units::parse_quantity(&from).unwrap();
            assert_eq!(q.unit.symbol(), u["symbol"]);
        }
    }
    for s in r["refused_mass_spellings"].as_array().unwrap() {
        assert!(fwaste_core::units::MassUnit::parse(s.as_str().unwrap()).is_err());
    }
    for st in r["volume_states"].as_array().unwrap() {
        let from = format!("1 cy {}", st.as_str().unwrap());
        assert!(fwaste_cli::units::parse_quantity(&from).is_ok(), "{from}");
    }
    let examples = r["examples"].as_array().unwrap();
    assert!(!examples.is_empty());
    for (i, ex) in examples.iter().enumerate() {
        let argv: Vec<&str> = ex
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .map(|a| a.as_str().unwrap())
            .collect();
        let (exit, env) = fwaste(&format!("units-example-{i}"), &argv);
        assert_eq!(exit, 0, "{argv:?}: {}", why(&env));
    }
}

#[test]
fn the_robot_docs_index_is_where_an_agent_starts_and_every_pointer_runs() {
    let (exit, env) = fwaste("robot-docs", &["robot-docs"]);
    assert_eq!(exit, 0, "{}", why(&env));
    let r = env.result.clone().unwrap();
    let worlds: Vec<(String, bool)> = r["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["world"].as_str().unwrap().to_string(),
                w["in_this_build"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        worlds,
        [
            ("sim".to_string(), true),
            ("replay".to_string(), false),
            ("shadow".to_string(), false),
            ("reality".to_string(), false)
        ]
    );
    // M0 is the first milestone, so "registered by this build's milestone" is the M0 verbs.
    let here: Vec<_> = VERBS.iter().filter(|v| v.milestone == MILESTONE).collect();
    assert_eq!(r["verbs"]["registered"].as_u64(), Some(here.len() as u64));
    assert_eq!(
        r["verbs"]["built"].as_u64(),
        Some(fwaste_cli::BUILT.len() as u64)
    );
    let groups = r["verbs"]["groups"].as_array().unwrap();
    let total: u64 = groups
        .iter()
        .map(|g| g["registered"].as_u64().unwrap())
        .sum();
    assert_eq!(total, here.len() as u64);
    // Every robot-docs topic at this milestone, in id order, each saying whether it is built.
    let topics: Vec<(&str, bool)> = r["topics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["id"].as_str().unwrap(), t["built"].as_bool().unwrap()))
        .collect();
    let want: Vec<(&str, bool)> = here
        .iter()
        .filter(|v| v.words.first() == Some(&"robot-docs"))
        .map(|v| (v.id, fwaste_cli::BUILT.contains(&v.id)))
        .collect();
    assert_eq!(topics, want);
    assert_eq!(
        r["refusals"]["registered"].as_u64(),
        Some(fwaste_core::registry::REFUSALS.len() as u64)
    );
    // Every pointer the index gives runs.
    let next = cmd_argvs(&env);
    assert_eq!(next.len(), 4);
    for (i, argv) in next.iter().enumerate() {
        let (exit, env) = fwaste(&format!("robot-docs-next-{i}"), &argv_of(argv));
        assert_eq!(exit, 0, "{argv:?}: {}", why(&env));
    }
}

mod forecasts {
    //! `fwaste forecast show` and `fwaste forecast monitor` over a registry written by `fwaste_ledger` itself: a
    //! model and its declared baseline for February to April 2027, each resolved at first release, and a labelled
    //! backtest.

    use super::{Scratch, cmd_argvs, fresh, fwaste, why};
    use fwaste_core::time::{Date, TxTime};
    use fwaste_ledger::forecast_registry::{
        Distribution, ForecastRecord, Outcome, Purpose, QuantilePoint, ResolutionRecord,
        ScoringRule, Vintage, VintageRule, register, resolve, store_sample,
    };
    use fwaste_ledger::journal::Writer;
    use fwaste_ledger::{OccurrenceId, StateRoot};
    use fwaste_wire::envelope::World;
    use fwaste_wire::exact::Decimal;
    use serde_json::{Value, json};

    /// 2027-01-05T00:00:00Z: every registration is committed then, before any horizon below starts.
    const T0: i64 = 1_799_107_200;
    /// 2027-05-05T00:00:00Z: the first release of February to April is published then.
    const PUBLISHED: i64 = 1_809_475_200;
    const MODEL: &str = "tonnage-gbm-v3";
    const BASELINE: &str = "seasonal-naive";

    fn record(
        start: Date,
        centre: i128,
        model: &str,
        baseline: &str,
        purpose: Purpose,
    ) -> ForecastRecord {
        let end = start.first_of_month_plus(1).unwrap();
        let q = |level: &str, v: i128| QuantilePoint {
            level: Decimal::parse(level).unwrap(),
            value: Decimal::new(v, 0).unwrap(),
        };
        ForecastRecord {
            estimand: "tonnage.msw.monthly".into(),
            subject: "site:analog-01".into(),
            horizon_start: start,
            horizon_end: end,
            cut: StateRoot::genesis().0.to_string(),
            dist: Distribution::Quantiles {
                points: vec![
                    q("0.05", centre - 100),
                    q("0.5", centre),
                    q("0.95", centre + 100),
                ],
            },
            rule: ScoringRule::Crps,
            resolution_source: "scale-tickets".into(),
            publication_by: end.first_of_month_plus(1).unwrap(),
            target_vintage: VintageRule::FirstRelease,
            model: model.into(),
            baseline: baseline.into(),
            purpose,
        }
    }

    /// The registry; returns the ledger and the model's February forecast key.
    fn registry() -> (Scratch, String) {
        let dir = fresh("forecast");
        let (mut w, _) =
            Writer::open(&dir.0, "cli-test", TxTime::from_unix_seconds(T0), 3600).unwrap();
        let mut n: u8 = 0;
        let mut occ = || {
            n += 1;
            OccurrenceId::from_bytes([n; 16])
        };
        let mut t = T0;
        let mut at = || {
            t += 60;
            TxTime::from_unix_seconds(t)
        };
        let mut resolvable = Vec::new();
        for month in [2u8, 3, 4] {
            let start = Date::new(2027, month, 1).unwrap();
            // The model centres on 10000 and the baseline on the outcome, 12000.
            for (centre, model, baseline) in
                [(10_000, MODEL, BASELINE), (12_000, BASELINE, "climatology")]
            {
                let rec = record(start, centre, model, baseline, Purpose::Prospective);
                let r = register(&mut w, occ(), World::Sim, &rec, at()).unwrap();
                resolvable.push(r.forecast.to_string());
            }
        }
        // A backtest of January, registered after its horizon began, as a backtest may be.
        let jan = record(
            Date::new(2027, 1, 1).unwrap(),
            10_000,
            MODEL,
            BASELINE,
            Purpose::Backtest,
        );
        register(&mut w, occ(), World::Sim, &jan, at()).unwrap();
        let mut t = PUBLISHED + 7_200;
        for key in &resolvable {
            t += 60;
            let res = ResolutionRecord {
                forecast: key.clone(),
                vintage: Vintage::FirstRelease,
                outcome: Outcome::Value {
                    value: Decimal::new(12_000, 0).unwrap(),
                },
                published: PUBLISHED,
                retrieved: PUBLISHED + 3_600,
            };
            resolve(
                &mut w,
                occ(),
                World::Sim,
                &res,
                TxTime::from_unix_seconds(t),
            )
            .unwrap();
        }
        let first = resolvable[0].clone();
        (dir, first)
    }

    fn of_model<'a>(r: &'a Value, model: &str, start: &str) -> &'a Value {
        r["forecasts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["record"]["model"] == model && f["record"]["horizon_start"] == start)
            .unwrap_or_else(|| panic!("no {model} forecast for {start}"))
    }

    #[test]
    fn forecast_show_reads_the_registry_at_a_cut_with_scores_and_claim_rights() {
        let (dir, feb) = registry();
        let run = dir.0.to_str().unwrap();
        let (exit, env) = fwaste("forecast-show", &["forecast", "show", run]);
        assert_eq!(exit, 0, "{}", why(&env));
        let r = env.result.clone().unwrap();
        assert_eq!(r["count"], 7);
        let m = of_model(&r, MODEL, "2027-02-01");
        assert_eq!(m["forecast"], feb.as_str());
        assert_eq!(r["as_known_at"], "head");
        assert_eq!(m["target"]["state"], "resolved");
        assert_eq!(m["target"]["deadline_passed"], Value::Null);
        assert_eq!(m["target"]["published_after_deadline"], true);
        assert_eq!(m["target"]["retrieved_after_deadline"], true);
        assert_eq!(m["target"]["admitted_after_deadline"], true);
        let april = of_model(&r, MODEL, "2027-04-01");
        assert_eq!(april["target"]["published_after_deadline"], false);
        assert_eq!(m["world"], "sim");
        assert_eq!(m["witness"]["strength"]["kind"], "local_sequence");
        assert_eq!(m["witness"]["tx_time"], "2027-01-05T00:01:00Z");
        // CRPS from quantiles 9900, 10000, 10100 at 0.05, 0.5, 0.95 against 12000: (2/3)(105 + 1000 + 1805) = 1940.
        let res = m["resolutions"].as_array().unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0]["vintage"], json!({"kind": "first_release"}));
        assert_eq!(res[0]["published"], "2027-05-05T00:00:00Z");
        assert_eq!(
            res[0]["score"],
            json!({"kind": "value", "score": "1940.000000000000000000", "exact": true})
        );
        // The baseline, centred on the outcome: (2/3)(5 + 0 + 5) = 6.67, which has no exact decimal.
        let b = of_model(&r, BASELINE, "2027-02-01");
        assert_eq!(
            b["resolutions"][0]["score"],
            json!({"kind": "value", "score": "6.666666666666666667", "exact": false})
        );
        // A prospective forecast backs an internal claim; a public one needs an anchor outside the ledger.
        assert_eq!(m["may_back"]["internal"], json!({"allowed": true}));
        assert_eq!(m["may_back"]["public"]["allowed"], false);
        assert_eq!(m["may_back"]["public"]["refusal"], "FWASTE-REF-216");
        // A backtest backs no prospective claim at all.
        let jan = of_model(&r, MODEL, "2027-01-01");
        assert_eq!(jan["record"]["purpose"], "backtest");
        assert_eq!(jan["may_back"]["internal"]["refusal"], "FWASTE-REF-206");
        assert_eq!(jan["resolutions"], json!([]));

        // As known before the first release: every forecast, no resolution (INV-P13).
        let (exit, env) = fwaste(
            "forecast-show-before-release",
            &[
                "forecast",
                "show",
                run,
                "--as-known-at",
                "2027-04-01T00:00:00Z",
            ],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        let r = env.result.clone().unwrap();
        assert_eq!(r["count"], 7);
        assert!(
            r["forecasts"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f["resolutions"] == json!([]))
        );
        // As known before any registration: nothing.
        let (exit, env) = fwaste(
            "forecast-show-before-registration",
            &[
                "forecast",
                "show",
                run,
                "--as-known-at",
                "2027-01-04T00:00:00Z",
            ],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        assert_eq!(env.result.clone().unwrap()["count"], 0);

        // One forecast by key.
        let (exit, env) = fwaste(
            "forecast-show-one",
            &["forecast", "show", run, "--forecast", &feb],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        let r = env.result.clone().unwrap();
        assert_eq!(r["count"], 1);
        assert_eq!(r["forecasts"][0]["forecast"], feb.as_str());
        // A well-formed key the ledger does not hold: missing input, and the listing it points to runs.
        let unknown = format!("{}:sha256:{}", "ab".repeat(16), "0".repeat(64));
        let (exit, env) = fwaste(
            "forecast-show-unknown",
            &["forecast", "show", run, "--forecast", &unknown],
        );
        assert_eq!(exit, 5, "{}", why(&env));
        let next = cmd_argvs(&env);
        assert_eq!(next, [vec!["fwaste", "forecast", "show", run]]);
        let (exit, _) = fwaste("forecast-show-unknown-next", &["forecast", "show", run]);
        assert_eq!(exit, 0);
        // A malformed key, and --as-of on a ledger read, are usage errors.
        let (exit, env) = fwaste(
            "forecast-show-bad-key",
            &["forecast", "show", run, "--forecast", "feb"],
        );
        assert_eq!(exit, 2, "{}", why(&env));
        let (exit, env) = fwaste(
            "forecast-show-as-of",
            &["forecast", "show", run, "--as-of", "2027-04-01T00:00:00Z"],
        );
        assert_eq!(exit, 2);
        assert!(why(&env).contains("--as-known-at"), "{}", why(&env));
    }

    #[test]
    fn publication_on_the_last_second_is_on_time_even_if_seen_the_next_day() {
        let dir = fresh("target-clocks");
        let run = dir.0.to_str().unwrap();
        let registration = TxTime::from_unix_seconds(T0);
        let (mut writer, _) = Writer::open(&dir.0, "cli-test", registration, 3600).unwrap();
        let rec = record(
            Date::new(2027, 2, 1).unwrap(),
            10_000,
            MODEL,
            BASELINE,
            Purpose::Prospective,
        );
        let key = register(
            &mut writer,
            OccurrenceId::from_bytes([1; 16]),
            World::Sim,
            &rec,
            registration,
        )
        .unwrap()
        .forecast;
        let published = TxTime::parse("2027-04-01T23:59:59Z")
            .unwrap()
            .unix_seconds();
        let resolution = ResolutionRecord {
            forecast: key.to_string(),
            vintage: Vintage::FirstRelease,
            outcome: Outcome::Value {
                value: Decimal::new(12_000, 0).unwrap(),
            },
            published,
            retrieved: published + 1,
        };
        let receipt = resolve(
            &mut writer,
            OccurrenceId::from_bytes([2; 16]),
            World::Sim,
            &resolution,
            TxTime::from_unix_seconds(published + 2),
        )
        .unwrap();
        drop(writer);
        for (step, cut, state, passed) in [
            (
                "publication",
                "2027-04-01T23:59:59Z",
                "no_resolution",
                false,
            ),
            ("retrieval", "2027-04-02T00:00:00Z", "no_resolution", true),
            ("admission", "2027-04-02T00:00:01Z", "resolved", true),
        ] {
            let (exit, env) = super::checked_in(
                "GATE-FCST-01",
                "BD-016",
                step,
                &["forecast", "show", run, "--as-known-at", cut],
                None,
            );
            assert_eq!(exit, 0, "{}", why(&env));
            let result = env.result.unwrap();
            assert_eq!(result["as_known_at"], cut);
            let target = &result["forecasts"][0]["target"];
            assert_eq!(target["state"], state);
            assert_eq!(target["deadline_passed"], passed);
            if state == "resolved" {
                assert_eq!(target["published_after_deadline"], false);
                assert_eq!(target["retrieved_after_deadline"], true);
                assert_eq!(target["admitted_after_deadline"], true);
                assert_eq!(target["resolution_seqs"], json!([receipt.seq]));
            } else {
                assert_eq!(target["published_after_deadline"], Value::Null);
                assert_eq!(target["resolution_seqs"], json!([]));
            }
        }
    }

    #[test]
    fn a_correction_keeps_the_other_months_and_baseline_only_releases_visible() {
        use fwaste_ledger::forecast_registry::known_at;

        let (dir, feb) = registry();
        let at = TxTime::from_unix_seconds(PUBLISHED + 86_400);
        let registered = known_at(&dir.0, at).unwrap();
        let key = |month| {
            registered
                .iter()
                .find(|v| v.record.model == BASELINE && v.record.horizon_start.month() == month)
                .unwrap()
                .forecast
                .to_string()
        };
        let recount = Vintage::Named {
            name: "recount".into(),
        };
        let (mut writer, _) = Writer::open(&dir.0, "cli-test", at, 3600).unwrap();
        for (i, (forecast, vintage)) in [
            (feb, Vintage::Final),
            (key(2), Vintage::Final),
            (key(3), recount.clone()),
        ]
        .into_iter()
        .enumerate()
        {
            let res = ResolutionRecord {
                forecast,
                vintage,
                outcome: Outcome::Value {
                    value: Decimal::parse(if i == 0 { "10000" } else { "10000.00" }).unwrap(),
                },
                published: at.unix_seconds(),
                retrieved: at.unix_seconds() + i as i64,
            };
            resolve(
                &mut writer,
                OccurrenceId::from_bytes([50 + i as u8; 16]),
                World::Sim,
                &res,
                at,
            )
            .unwrap();
        }
        drop(writer);
        let run = dir.0.to_str().unwrap();
        let read = |step: &str, args: &[&str]| {
            let (code, env) = super::checked_in("GATE-FCST-01", "BD-016", step, args, None);
            assert_eq!(code, 0, "{}", why(&env));
            env.result.unwrap()
        };
        let board = |step: &str, cut: &str| {
            read(
                step,
                &[
                    "forecast",
                    "leaderboard",
                    "--run",
                    run,
                    "--model",
                    MODEL,
                    "--as-known-at",
                    cut,
                ],
            )
        };
        let early = board("revision-early", "2027-05-06T00:00:01Z");
        let cut = "2027-05-06T00:00:02Z";
        let full = board("revision-board", cut);
        // Three prospective rows plus one first-release row for the
        // January backtest. The later vintages never reach the backtest.
        assert_eq!(early["count"], 3);
        assert_eq!(full["count"], 4);
        for (label, vintage, expected) in
            [("final", Vintage::Final, 1), ("named:recount", recount, 0)]
        {
            let row = full["rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["vintage"] == label)
                .unwrap();
            assert_eq!(row["prospective"], 3);
            assert_eq!(row["paired_with_baseline"], expected);
            assert_eq!(row["unresolved"], 3 - expected);
            let config = dir.0.join(format!("monitor-{expected}.json"));
            let m = json!({
                "model":MODEL, "baseline":BASELINE, "vintage":vintage,
                "threshold":"0", "min_pairs":1
            });
            std::fs::write(&config, m.to_string()).unwrap();
            let monitored = read(
                &format!("revision-monitor-{expected}"),
                &[
                    "forecast",
                    "monitor",
                    run,
                    "--monitor",
                    config.to_str().unwrap(),
                    "--as-known-at",
                    cut,
                ],
            );
            // Requesting a vintage explicitly includes even the January
            // backtest, where no such release was ever published.
            let filtered = read(
                &format!("revision-filtered-{expected}"),
                &[
                    "forecast",
                    "leaderboard",
                    "--run",
                    run,
                    "--model",
                    MODEL,
                    "--vintage",
                    label,
                    "--as-known-at",
                    cut,
                ],
            );
            let groups = monitored["comparisons"].as_array().unwrap();
            assert_eq!(groups.len(), 2);
            let rows = filtered["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            for (filtered_row, group) in rows.iter().zip(groups) {
                assert_eq!(filtered_row["comparison"], *group);
                if group["basis"]["purpose"] == "prospective" {
                    assert_eq!(filtered_row, row);
                } else {
                    assert_eq!(group["basis"]["purpose"], "backtest");
                    assert_eq!(filtered_row["backtest"], 1);
                    assert_eq!(filtered_row["unresolved"], 1);
                    assert_eq!(filtered_row["paired_with_baseline"], 0);
                }
            }
            assert!(rows.contains(row));
            let obs = row["comparison"]["observations"].as_array().unwrap();
            assert_eq!(obs.len(), 3);
            if expected == 1 {
                assert_eq!(obs[0]["horizon_start"], "2027-02-01");
                assert_eq!(
                    obs[0]["paired_loss"]["model"],
                    json!({"num":"20","den":"3"})
                );
                assert_eq!(obs[0]["excess"], json!({"num":"-5800","den":"3"}));
            } else {
                assert_eq!(obs[1]["baseline_resolutions"].as_array().unwrap().len(), 1);
                assert!(
                    obs.iter()
                        .all(|o| o["excluded"] == "missing_model_resolution")
                );
            }
        }
        assert_eq!(board("revision-early-again", "2027-05-06T00:00:01Z"), early);
    }

    #[test]
    fn forecast_monitor_evaluates_a_declared_monitor_at_a_cut() {
        let (dir, _) = registry();
        let run = dir.0.to_str().unwrap();
        let monitor = |name: &str, min_pairs: u32, threshold: &str| {
            let p = dir.0.join(format!("{name}.json"));
            let m = json!({
                "model": MODEL,
                "baseline": BASELINE,
                "vintage": {"kind": "first_release"},
                "min_pairs": min_pairs,
                "threshold": threshold,
            });
            std::fs::write(&p, m.to_string()).unwrap();
            p.to_str().unwrap().to_string()
        };
        // Three pairs; each month the model trails by 1940 − 20/3 = 5800/3.
        let mean = "1933.333333333333333333";
        let strict = monitor("strict", 3, "0");
        let (exit, env) = fwaste(
            "forecast-monitor-breached",
            &["forecast", "monitor", run, "--monitor", &strict],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        let r = env.result.clone().unwrap();
        assert_eq!(
            r["status"],
            json!({"state": "breached", "pairs": 3, "mean_excess": mean})
        );
        assert!(
            r["consequence"]
                .as_str()
                .unwrap()
                .contains("demoted to estimated")
        );
        assert_eq!(r["monitor"]["model"], MODEL);
        for argv in cmd_argvs(&env) {
            assert_eq!(argv, ["fwaste", "forecast", "show", run]);
        }
        let loose = monitor("loose", 3, "2000");
        let (exit, env) = fwaste(
            "forecast-monitor-within",
            &["forecast", "monitor", run, "--monitor", &loose],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        assert_eq!(
            env.result.clone().unwrap()["status"],
            json!({"state": "within", "pairs": 3, "mean_excess": mean})
        );
        let demanding = monitor("demanding", 4, "0");
        let (exit, env) = fwaste(
            "forecast-monitor-insufficient",
            &["forecast", "monitor", run, "--monitor", &demanding],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        assert_eq!(
            env.result.clone().unwrap()["status"],
            json!({"state": "insufficient", "pairs": 3})
        );
        // Before the first release nothing is scored, so nothing can breach.
        let (exit, env) = fwaste(
            "forecast-monitor-before-release",
            &[
                "forecast",
                "monitor",
                run,
                "--monitor",
                &strict,
                "--as-known-at",
                "2027-04-01T00:00:00Z",
            ],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        assert_eq!(
            env.result.clone().unwrap()["status"],
            json!({"state": "insufficient", "pairs": 0})
        );

        // A monitor file that is missing is missing input; one that is not a monitor, or no --monitor, is usage.
        let gone = dir.0.join("gone.json");
        let (exit, _) = fwaste(
            "forecast-monitor-missing-file",
            &[
                "forecast",
                "monitor",
                run,
                "--monitor",
                gone.to_str().unwrap(),
            ],
        );
        assert_eq!(exit, 5);
        let bad = dir.0.join("bad.json");
        std::fs::write(&bad, r#"{"model": "m"}"#).unwrap();
        let (exit, _) = fwaste(
            "forecast-monitor-bad-file",
            &[
                "forecast",
                "monitor",
                run,
                "--monitor",
                bad.to_str().unwrap(),
            ],
        );
        assert_eq!(exit, 2);
        let (exit, env) = fwaste("forecast-monitor-no-flag", &["forecast", "monitor", run]);
        assert_eq!(exit, 2);
        assert!(why(&env).contains("--monitor"), "{}", why(&env));
    }

    #[test]
    fn forecast_monitor_scores_sample_forecasts_from_the_cas() {
        // A model and its baseline for February 2027, each a sample stored in the run's CAS before it registered.
        let dir = fresh("forecast-sample");
        let run = dir.0.to_str().unwrap();
        let (mut w, _) =
            Writer::open(&dir.0, "cli-test", TxTime::from_unix_seconds(T0), 3600).unwrap();
        let start = Date::new(2027, 2, 1).unwrap();
        let dec = |v: i128| Decimal::new(v, 0).unwrap();
        let mut keys = Vec::new();
        for (i, (values, model, baseline)) in [
            (vec![dec(9_900), dec(10_000), dec(10_100)], MODEL, BASELINE),
            (vec![dec(11_900), dec(12_100)], BASELINE, "climatology"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut rec = record(start, 0, model, baseline, Purpose::Prospective);
            rec.dist = store_sample(&w, &values).unwrap();
            assert!(matches!(rec.dist, Distribution::Sample { .. }));
            let at = TxTime::from_unix_seconds(T0 + 60 * (i as i64 + 1));
            let occ = OccurrenceId::from_bytes([1 + i as u8; 16]);
            keys.push(
                register(&mut w, occ, World::Sim, &rec, at)
                    .unwrap()
                    .forecast
                    .to_string(),
            );
        }
        for (i, key) in keys.iter().enumerate() {
            let res = ResolutionRecord {
                forecast: key.clone(),
                vintage: Vintage::FirstRelease,
                outcome: Outcome::Value { value: dec(12_000) },
                published: PUBLISHED,
                retrieved: PUBLISHED + 3_600,
            };
            let at = TxTime::from_unix_seconds(PUBLISHED + 7_200 + 60 * i as i64);
            let occ = OccurrenceId::from_bytes([10 + i as u8; 16]);
            resolve(&mut w, occ, World::Sim, &res, at).unwrap();
        }
        drop(w);
        let strict = dir.0.join("strict.json");
        let m = json!({
            "model": MODEL,
            "baseline": BASELINE,
            "vintage": {"kind": "first_release"},
            "min_pairs": 1,
            "threshold": "0",
        });
        std::fs::write(&strict, m.to_string()).unwrap();

        // Empirical CRPS against 12000. The model: mean |x − y| = 2000, less 800/18 for its spread, so 17600/9.
        // The baseline: 100 − 400/8 = 50. The model trails by 17150/9.
        let (exit, env) = fwaste(
            "forecast-monitor-sample",
            &[
                "forecast",
                "monitor",
                run,
                "--monitor",
                strict.to_str().unwrap(),
            ],
        );
        assert_eq!(exit, 0, "{}", why(&env));
        assert_eq!(
            env.result.clone().unwrap()["status"],
            json!({"state": "breached", "pairs": 1, "mean_excess": "1905.555555555555555556"})
        );
    }
}
