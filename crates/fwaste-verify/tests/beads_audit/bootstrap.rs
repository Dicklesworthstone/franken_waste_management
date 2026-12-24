//! Re-check the seven archives without depending on a worker's local tracker.
//! Then change the claim, rebuild the manifest, and check the actual CLI.
use super::*;

fn claim(task: &str) -> Value {
    bead(
        task,
        task,
        "closed",
        "GATE-CORE-03",
        true,
        &format!("evidence/bootstrap/{task}/"),
        None,
    )
}

#[test]
fn archived_bundles_bind_one_run_to_their_own_task() {
    let d = fresh("archive");
    let issues = d.0.join("archived.jsonl");
    let tasks = [
        "BD-000", "BD-010", "BD-011", "BD-012", "BD-015", "BD-021", "BD-030",
    ];
    let rows = tasks.map(|task| claim(task).to_string());
    std::fs::write(&issues, rows.join("\n")).unwrap();
    let checked = audit(&issues, &root(), None).unwrap();
    assert_eq!(checked.closed.len(), tasks.len());
    for task in tasks {
        let Standing::Bootstrap {
            files,
            revision: Some(rev),
            ..
        } = standing(&checked, task)
        else {
            panic!("{task} archive lost: {:?}", standing(&checked, task));
        };
        assert!(*files >= 3 && gates::is_commit(rev));
    }
    let (exit, env) = verify(
        "archive",
        &["beads", "audit", s(&issues), "--root", s(&root())],
    );
    assert_eq!(exit, 0, "{env:?}");
    assert_eq!(env.result.unwrap()["awaiting_gate_record"], json!(tasks));
}

#[test]
fn a_heading_and_a_rehashed_log_cannot_grant_an_owner_filing() {
    let d = fresh("unsigned");
    let issues = d.0.join("claim.jsonl");
    let tasks = ["BD-152", "BD-014", "BD-008"];
    std::fs::write(&issues, tasks.map(|id| claim(id).to_string()).join("\n")).unwrap();
    let original = archived("BD-011");
    // The filing and the compiler are not on the tools' bootstrap route.
    // Even relabelling the borrowed rows and recomputing the hashes cannot
    // authorize them. The refusal registry is eligible but the log is wrong.
    for task in tasks {
        let mut copy = original.clone();
        if task != "BD-014" {
            copy[2].1 = copy[2].1.replace("BD-011", task);
        }
        bundle(&d.0, task, &copy, None);
    }
    let checked = audit(&issues, &d.0, None).unwrap();
    unsupported(&checked, "BD-152", "not granted the bootstrap route");
    unsupported(&checked, "BD-008", "not granted the bootstrap route");
    unsupported(&checked, "BD-014", "e2e.jsonl line 1");
    let (exit, env) = verify(
        "unsigned",
        &["beads", "audit", s(&issues), "--root", s(&d.0)],
    );
    assert_eq!(exit, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-537");
    assert_eq!(env.refusals[0].evidence.len(), tasks.len());
}

#[test]
fn the_exception_ends_only_when_both_tools_have_closed() {
    let d = fresh("sunset");
    let issues = d.0.join("closures.jsonl");
    for (runner, verifier) in [("open", "closed"), ("closed", "open"), ("closed", "closed")] {
        let mut rows = ["BD-011", "BD-028", "BD-021"].map(claim);
        rows[1]["status"] = json!(runner);
        rows[2]["status"] = json!(verifier);
        std::fs::write(&issues, rows.map(|r| r.to_string()).join("\n")).unwrap();
        let a = audit(&issues, &root(), None).unwrap();
        if runner == "closed" && verifier == "closed" {
            unsupported(&a, "BD-011", "after BD-021 and BD-028 close");
        } else {
            assert!(matches!(standing(&a, "BD-011"), Standing::Bootstrap { .. }));
        }
    }
}

#[test]
fn a_valid_manifest_cannot_rescue_missing_or_incoherent_steps() {
    let d = fresh("bad-archive");
    let task = "BD-011";
    let dir = d.0.join(beads::BOOTSTRAP_DIR).join(task);
    let files = archived(task);
    let check = |why: &str| {
        let error = beads::check_bundle(&dir).unwrap_err();
        assert!(error.contains(why), "{error} does not name {why}");
    };
    bundle(
        &d.0,
        task,
        &files,
        Some(&["command.txt", "source_revision.txt"]),
    );
    check("does not list e2e.jsonl");
    let log = &files[2].1;
    let (first, rest) = log.split_once('\n').unwrap();
    let mut row: Value = serde_json::from_str(first).unwrap();
    row["run_id"] = json!("different");
    let mixed = format!("{row}\n{rest}");
    row["duration_ms"] = json!(-1);
    for (index, value, why) in [
        (0, "# comment only".into(), "no command"),
        (1, "revision uncommitted".into(), "commit id"),
        (2, "".into(), "no steps"),
        (2, format!("{log}trailing garbage\n"), "e2e.jsonl line"),
        (2, mixed, "run id"),
        (2, row.to_string(), "duration_ms"),
        (
            2,
            first.replacen('{', "{\"step\":\"other\",", 1),
            "e2e.jsonl line",
        ),
    ] {
        let mut changed = files.clone();
        changed[index].1 = value;
        bundle(&d.0, task, &changed, None);
        check(why);
    }
    bundle(
        &d.0,
        task,
        &files,
        Some(&[
            "command.txt",
            "command.txt",
            "source_revision.txt",
            "e2e.jsonl",
        ]),
    );
    check("lists command.txt twice");
}
