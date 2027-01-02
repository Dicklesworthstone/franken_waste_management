//! Preview and copy the same ledger with the actual CLI, reopening all grants and files each time.
use super::{T0, argv_of, checked_in, cmd_argvs, day, fresh, ledger, why};
use fwaste_core::time::TxTime;
use fwaste_ledger::cas::Cas;
use fwaste_ledger::journal::{self, Intent, Writer};
use fwaste_ledger::{EffectKind, OccurrenceId};
use fwaste_wire::envelope::{Envelope, World};
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::Path;

const RUN: &str = "trial run";
const OUT: &str = "new parent/auditor's copy";
const GRANT: &str = "local grant.json";

fn permit(dir: &Path, verbs: &[&str]) {
    let grant = json!({
        "id":"mandate.audit","desk":"disposal","world":"shadow","principal":"agent-audit",
        "allowed_verbs":verbs,"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
        "granted_by":"charter.lead","policy_id":"policy.audit","policy_quarantined":false
    });
    fs::write(dir.join(GRANT), grant.to_string()).unwrap();
}

fn args<'a>(out: &'a str, flags: &[&'a str]) -> Vec<&'a str> {
    let mut v = vec![
        "--world",
        "shadow",
        "--principal",
        "agent-audit",
        "--mandate",
        GRANT,
        "receipt",
        "export",
        RUN,
        "--out",
        out,
    ];
    v.extend_from_slice(flags);
    v
}

fn run(dir: &Path, name: &str, argv: &[&str], wanted: i32) -> Envelope {
    let (exit, env) = checked_in("GATE-AUTH-01", "BD-033", name, argv, Some(dir));
    assert_eq!(exit, wanted, "{name}: {}", why(&env));
    assert_eq!(env.world, World::Shadow);
    assert_eq!(env.principal.as_deref(), Some("agent-audit"));
    assert_eq!(env.mandate.as_deref(), Some("mandate.audit"));
    env
}

#[test]
fn a_spelling_correction_can_only_preview_the_export() {
    let s = fresh("receipt-spelling");
    let dir = &s.0;
    let head = ledger(&dir.join(RUN));
    permit(dir, &["receipt.export"]);
    for (label, flags) in [("planned", vec!["--plan"]), ("unplanned", vec![])] {
        let mut typo = args(OUT, &flags);
        let word = typo.iter_mut().find(|w| **w == "export").unwrap();
        *word = "exprt";
        let (code, env) = checked_in("GATE-AUTH-01", "BD-033", label, &typo, Some(dir));
        assert_eq!(code, 2);
        assert!(env.receipts.is_empty());
        let hints = cmd_argvs(&env);
        assert_eq!(hints.len(), 1);
        let follow = argv_of(&hints[0]);
        assert_eq!(follow, args(OUT, &["--plan"]));
        let preview = run(dir, &format!("preview-{label}"), &follow, 0);
        let plan = &preview.result.unwrap()["plan"];
        assert_eq!(plan["written"], false);
        assert_eq!(plan["head"], head);
        assert!(!dir.join("new parent").exists());
        assert!(preview.receipts.is_empty());
    }
}

#[test]
fn a_completed_copy_survives_a_name_that_looks_like_a_slot_or_a_flag() {
    let s = fresh("receipt-names");
    let dir = &s.0;
    let head = ledger(&dir.join(RUN));
    permit(dir, &["receipt.export"]);
    let literal = "record <batch1>";
    let plan = run(dir, "slot-plan", &args(literal, &["--plan"]), 0);
    assert!(cmd_argvs(&plan).is_empty());
    assert!(!dir.join(literal).exists());
    let copy = run(dir, "slot-copy", &args(literal, &[]), 0);
    assert_eq!(copy.result.as_ref().unwrap()["bundle"], literal);
    assert!(cmd_argvs(&copy).is_empty());
    assert!(why(&copy).contains("result.bundle"));
    let verified = fwaste_verify::verify_bundle(&dir.join(literal)).unwrap();
    assert_eq!(verified.head.as_ref(), Some(&head));

    let mut flags = args("--as-of", &[]);
    flags.truncate(flags.len() - 2);
    flags.push("--out=--as-of");
    let flagged = run(dir, "flag-copy", &flags, 0);
    assert_eq!(flagged.result.as_ref().unwrap()["bundle"], "--as-of");
    let hints = cmd_argvs(&flagged);
    assert_eq!(hints, [vec!["fwaste-verify", "bundle", "./--as-of"]]);
    let verified = fwaste_verify::verify_bundle(&dir.join(&hints[0][2])).unwrap();
    assert_eq!(verified.head, Some(head));
}

#[test]
fn preview_is_a_read_even_with_retention_and_a_torn_tail() {
    let s = fresh("receipt-preview");
    let dir = &s.0;
    let path = dir.join(RUN);
    let head = ledger(&path);
    permit(dir, &["receipt.export"]);
    let records = journal::records(&path).unwrap();
    let at = TxTime::from_unix_seconds(T0 + 300);
    let (mut writer, _) = Writer::open(&path, "cli-test", at, 3600).unwrap();
    writer
        .expire(
            &records[0].0.payload.digest,
            "test.policy",
            "period ended",
            at,
        )
        .unwrap();
    writer
        .hold(&records[1].0.payload.digest, "preserve", true, at)
        .unwrap();
    let filename = path.join("journal.jsonl");
    let prefix = fs::read(&filename).unwrap();
    let mut journal = fs::OpenOptions::new().append(true).open(&filename).unwrap();
    journal.write_all(b"{\"seq\":4").unwrap();
    let before = fs::read(&filename).unwrap();
    let env = run(dir, "preview-checked", &args(OUT, &["--plan"]), 0);
    assert!(!dir.join("new parent").exists());
    assert_eq!(fs::read(&filename).unwrap(), before);
    assert!(env.plan_digest.is_none());
    let plan = &env.result.as_ref().unwrap()["plan"];
    assert_eq!(plan["verbs"], json!(["receipt.export"]));
    assert_eq!(plan["effects"], json!([]));
    assert_eq!(plan["admissions"], json!([]));
    assert_eq!(plan["commit_supported"], false);
    assert_eq!(plan["written"], false);
    assert_eq!(plan["run"], RUN);
    assert_eq!(plan["destination"], OUT);
    assert_eq!(plan["head"], head);
    assert_eq!(plan["journal_entries"], 3);
    assert_eq!(plan["receipts"], 3);
    assert_eq!(plan["payloads_verified"], 2);
    assert_eq!(plan["payloads_expired"], 1);
    assert_eq!(plan["torn_tail_bytes"], before.len() - prefix.len());

    let commands = cmd_argvs(&env);
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0][0], "fwaste");
    assert_eq!(argv_of(&commands[0]), args(OUT, &[]));
    let written = run(dir, "preview-export", &argv_of(&commands[0]), 0);
    let result = written.result.unwrap();
    for field in [
        "head",
        "journal_entries",
        "receipts",
        "payloads_verified",
        "payloads_expired",
    ] {
        assert_eq!(result[field], plan[field], "{field}");
    }
    let bundle = dir.join(OUT);
    let raw = fs::read(bundle.join(fwaste_verify::MANIFEST)).unwrap();
    let pin = format!("sha256:{:x}", <sha2::Sha256 as sha2::Digest>::digest(&raw));
    assert_eq!(result["manifest_digest"], pin);
    let portable = &result["portable_check"];
    assert_eq!(portable["kind"], "cmd");
    assert_eq!(
        portable["argv"],
        json!(["fwaste-verify", "bundle", ".", "--receipt-pin", pin])
    );
    assert!(!portable.to_string().contains(OUT) && !portable.to_string().contains(GRANT));
    assert!(plan.get("portable_check").is_none());
    assert_eq!(fs::read(bundle.join("journal.jsonl")).unwrap(), prefix);
    assert_eq!(fs::read(filename).unwrap(), before);
    let report = fwaste_verify::verify_bundle(&bundle).unwrap();
    assert_eq!(report.head, Some(head));
    assert_eq!((report.receipts, report.payloads_expired), (3, 1));
}

#[test]
fn a_preview_is_neither_a_reservation_nor_authority() {
    let s = fresh("receipt-change");
    let dir = &s.0;
    let path = dir.join(RUN);
    let initial = ledger(&path);
    permit(dir, &["receipt.export"]);
    fs::create_dir_all(dir.join(OUT)).unwrap();
    let env = run(dir, "preview-empty", &args(OUT, &["--plan"]), 0);
    assert_eq!(env.result.as_ref().unwrap()["plan"]["head"], initial);
    assert_eq!(fs::read_dir(dir.join(OUT)).unwrap().count(), 0);
    let commands = cmd_argvs(&env);
    let write = argv_of(&commands[0]);
    permit(dir, &["replay"]);
    for (i, flags) in [&["--plan"][..], &[]].iter().enumerate() {
        let denied = run(dir, &format!("denied-{i}"), &args(OUT, flags), 7);
        assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
        assert!(denied.result.is_none());
    }
    assert_eq!(fs::read_dir(dir.join(OUT)).unwrap().count(), 0);
    permit(dir, &["receipt.export"]);
    let protected = dir.join(OUT).join("other file");
    fs::write(&protected, "keep").unwrap();
    let blocked = run(dir, "changed-after-plan", &write, 2);
    assert!(why(&blocked).contains("not empty"));
    assert_eq!(fs::read_to_string(&protected).unwrap(), "keep");
    assert_eq!(fs::read_dir(dir.join(OUT)).unwrap().count(), 1);

    let plan = run(dir, "plan-before-commit", &args("next", &["--plan"]), 0);
    let at = TxTime::from_unix_seconds(T0 + 320);
    let (mut writer, _) = Writer::open(&path, "cli-test", at, 3600).unwrap();
    writer
        .admit(
            &Intent {
                occurrence: OccurrenceId::from_bytes([4; 16]),
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: br#"{"ticket":3}"#,
                parents: &[],
                valid: day("2027-01-15"),
                expected: None,
            },
            at,
        )
        .unwrap();
    let changed = run(dir, "copy-later-head", &argv_of(&cmd_argvs(&plan)[0]), 0);
    let actual = changed.result.unwrap();
    assert_eq!(actual["receipts"], 4);
    assert_ne!(actual["head"], initial);
    assert_eq!(actual["head"], writer.head().0.to_string());
    assert_eq!(
        fwaste_verify::verify_bundle(&dir.join("next"))
            .unwrap()
            .receipts,
        4
    );
}

#[test]
fn no_historical_export_and_no_replay_beyond_the_grant() {
    let s = fresh("receipt-history");
    let dir = &s.0;
    ledger(&dir.join(RUN));
    let cut = TxTime::from_unix_seconds(T0 + 150).to_rfc3339().unwrap();
    permit(dir, &["receipt.export", "replay"]);
    for (i, flags) in [
        &["--as-of", cut.as_str(), "--plan"][..],
        &["--as-of", cut.as_str()],
    ]
    .iter()
    .enumerate()
    {
        let refused = run(dir, &format!("historical-export-{i}"), &args(OUT, flags), 2);
        assert!(why(&refused).contains("--as-known-at"));
        assert!(refused.result.is_none());
        let commands = cmd_argvs(&refused);
        assert_eq!(commands.len(), 1);
        let read = run(
            dir,
            &format!("historical-read-{i}"),
            &argv_of(&commands[0]),
            0,
        );
        let then = read.result.unwrap();
        assert_eq!(then["as_known_at"], cut);
        assert_eq!(then["entries"], 2);
    }
    permit(dir, &["receipt.export"]);
    let limited = run(dir, "no-replay", &args(OUT, &["--as-of", &cut]), 2);
    assert!(cmd_argvs(&limited).is_empty());
    assert!(why(&limited).contains("replay access"));
    let no_commit = run(
        dir,
        "not-a-commit",
        &args(OUT, &["--commit", "sha256:00"]),
        2,
    );
    assert!(why(&no_commit).contains("drop --commit"));
    assert!(!dir.join("new parent").exists());
}

#[test]
fn competing_exports_cannot_both_claim_the_same_destination() {
    use std::sync::Barrier;
    use std::thread;
    let scratch = fresh("receipt-race");
    let path = scratch.0.join(RUN);
    let head = ledger(&path);
    for trial in 0..8 {
        let dest = scratch.0.join(format!("auditor-{trial}"));
        let start = Barrier::new(2);
        // Both exporters observed a free destination. The second may encounter
        // a nonempty directory or lose the exclusive create after that check.
        fwaste_cli::export::preview(&path, &dest).unwrap();
        let copy = || {
            start.wait();
            fwaste_cli::export::export(&path, &dest)
        };
        let (first, second) = thread::scope(|s| {
            let worker = s.spawn(copy);
            let other = copy();
            (worker.join().unwrap(), other)
        });
        assert_ne!(first.is_ok(), second.is_ok(), "{first:?} {second:?}");
        let verified = fwaste_verify::verify_bundle(&dest).unwrap();
        assert_eq!(verified.head.as_deref(), Some(head.as_str()));
        assert_eq!(verified.receipts, 3);
    }
}

#[test]
fn neither_path_writes_to_the_run_or_replaces_existing_content() {
    let s = fresh("receipt-path");
    let dir = &s.0;
    let source = dir.join(RUN);
    ledger(&source);
    permit(dir, &["receipt.export"]);
    fs::create_dir(dir.join("full")).unwrap();
    fs::write(dir.join("full/keep"), "preserve").unwrap();
    let mut blocked = vec![
        "full",
        "full/keep",
        "full/keep/child",
        "trial run/inside",
        "trial run/cas/objects/more",
        "absent/../trial run/new",
    ];
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        fs::create_dir(dir.join("empty")).unwrap();
        symlink("empty", dir.join("link")).unwrap();
        symlink(RUN, dir.join("alias")).unwrap();
        symlink("missing", dir.join("dangling")).unwrap();
        blocked.extend(["link", "link/", "alias/refused", "dangling"]);
    }
    for (i, out) in blocked.into_iter().enumerate() {
        for (j, flags) in [&["--plan"][..], &[]].iter().enumerate() {
            let env = run(dir, &format!("destination-{i}-{j}"), &args(out, flags), 2);
            assert!(why(&env).contains("destination"), "{}", why(&env));
            assert!(env.result.is_none());
        }
    }
    assert_eq!(
        fs::read_to_string(dir.join("full/keep")).unwrap(),
        "preserve"
    );
    assert_eq!(fs::read_dir(dir.join("full")).unwrap().count(), 1);
    for absent in ["inside", "cas/objects/more", "new", "refused"] {
        assert!(!source.join(absent).exists());
    }
    assert!(!dir.join("absent").exists());
    #[cfg(unix)]
    assert_eq!(fs::read_dir(dir.join("empty")).unwrap().count(), 0);
}

#[test]
fn a_missing_run_or_damaged_evidence_cannot_promise_an_export() {
    let s = fresh("receipt-checks");
    let dir = &s.0;
    let path = dir.join(RUN);
    permit(dir, &["receipt.export"]);
    for (i, flags) in [&["--plan"][..], &[]].iter().enumerate() {
        let missing = run(dir, &format!("missing-run-{i}"), &args(OUT, flags), 2);
        assert!(why(&missing).contains("no ledger"));
        assert!(!path.exists());
    }
    ledger(&path);
    let object = Cas::at(&path).object_path(&journal::records(&path).unwrap()[0].0.payload.digest);
    let journal = path.join("journal.jsonl");
    for (fault, code) in [("missing", "530"), ("corrupt", "530"), ("chain", "531")] {
        match fault {
            "missing" => fs::rename(&object, dir.join("kept")).unwrap(),
            "corrupt" => fs::write(&object, b"wrong payload").unwrap(),
            _ => {
                let changed = fs::read_to_string(&journal)
                    .unwrap()
                    .replacen("cell-1", "cell-8", 1);
                fs::write(&journal, changed).unwrap();
            }
        }
        for (i, flags) in [&["--plan"][..], &[]].iter().enumerate() {
            let failed = run(dir, &format!("receipt-{fault}-{i}"), &args(OUT, flags), 8);
            assert_eq!(failed.refusals[0].code, format!("FWASTE-REF-{code}"));
            assert!(failed.result.is_none());
            assert!(!dir.join("new parent").exists());
        }
    }
}
