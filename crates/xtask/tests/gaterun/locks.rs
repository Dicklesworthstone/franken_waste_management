//! Cross-workspace gate identity on real, independent checkouts.
use super::*;
use fwaste_verify::{digest, gates::verify_candidate};

fn plan(hd: &Path, repo: &Path, expected: i32) -> Value {
    let (env, exit) = cli_run(&[
        "gate",
        GATE,
        "--home",
        hd.to_str().unwrap(),
        "--repo",
        repo.to_str().unwrap(),
        "--plan",
    ]);
    assert_eq!(exit, expected, "{env}");
    env
}

#[test]
fn a_plan_and_signed_run_bind_all_the_checked_out_dependency_locks() {
    let started = Instant::now();
    let d = scratch("locks");
    let hd = d.join("home");
    let repo = d.join("repo");
    let name = format!("gate:{GATE}");
    let key = home_with(
        &hd,
        vec![entry(&name, "exit", "KA", "M0", &["cat", "Cargo.lock"])],
    );
    let original = repo_with(&repo, &[]);
    let first = plan(&hd, &repo, 0);
    let main = digest("cargo_lock", b"# a lockfile\nversion = 4\n");
    assert_eq!(first["result"]["candidate"]["closure"], main);
    let files = [
        ("ingest/Cargo.toml", "[workspace]\n"),
        ("ingest/Cargo.lock", "# a lockfile\nversion = 4\n"),
        ("franken-stack.lock", "qualified"),
        ("web/package.json", "{}"),
        ("web/bun.lock", "bun locks"),
    ];
    let commit = repo_with(&repo, &files);
    assert_ne!(original, commit);
    let env = plan(&hd, &repo, 0);
    let locks = json!({
        "Cargo.lock":main, "franken-stack.lock":digest("stack_lock", b"qualified"),
        "ingest/Cargo.lock":main, "web/bun.lock":digest("bun_lock", b"bun locks")
    });
    assert_eq!(env["result"]["dependency_locks"], locks);
    let closure = digest(
        "gate_dependency_locks",
        &serde_json::to_vec(&locks).unwrap(),
    );
    assert_ne!(closure, main);
    assert_eq!(env["result"]["candidate"]["closure"], closure);
    let approved = env["plan_digest"].as_str().unwrap();
    let out = d.join("record");
    // A dirty source tree is not what the registered program sees.
    std::fs::write(repo.join("ingest/Cargo.lock"), "uncommitted").unwrap();
    assert_eq!(plan(&hd, &repo, 0)["plan_digest"], approved);
    let (issued, exit) = cli_run(&[
        "gate",
        GATE,
        "--home",
        hd.to_str().unwrap(),
        "--repo",
        repo.to_str().unwrap(),
        "--candidate",
        approved,
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(exit, 0, "{issued}");
    let trust = trust_for(&key, &[&name]);
    let checked = verify_candidate(&out, GATE, &commit, &trust, approved).unwrap();
    assert!(checked.counts);
    assert_eq!(checked.body["closure"], closure);

    git(&repo, &["commit", "-qam", "change only the ingest closure"]);
    let changed = plan(&hd, &repo, 0);
    assert_ne!(changed["result"]["candidate"]["closure"], closure);
    assert!(
        verify_candidate(
            &out,
            GATE,
            &commit,
            &trust,
            changed["plan_digest"].as_str().unwrap()
        )
        .is_err()
    );
    step(
        "a_plan_and_signed_run_bind_all_the_checked_out_dependency_locks",
        started,
        0,
        &std::fs::read(out.join(RECORD)).unwrap(),
    );
}

#[test]
fn incomplete_or_linked_workspaces_never_become_root_only_builds() {
    let started = Instant::now();
    let d = scratch("incomplete");
    let hd = d.join("home");
    home_with(
        &hd,
        vec![entry(
            &format!("gate:{GATE}"),
            "exit",
            "KA",
            "M0",
            &["cat", "Cargo.lock"],
        )],
    );
    let mut failures = Vec::new();
    for (dir, manifest) in [
        ("ingest", "Cargo.toml"),
        ("mcp", "Cargo.toml"),
        ("oracle", "Cargo.toml"),
        ("web", "package.json"),
    ] {
        let repo = d.join(dir);
        repo_with(&repo, &[(&format!("{dir}/{manifest}"), "workspace")]);
        failures.push(plan(&hd, &repo, 5));
    }
    let repo = d.join("linked");
    repo_with(&repo, &[("ingest/Cargo.toml", "workspace")]);
    std::os::unix::fs::symlink("../Cargo.lock", repo.join("ingest/Cargo.lock")).unwrap();
    git(&repo, &["add", "ingest/Cargo.lock"]);
    git(&repo, &["commit", "-qm", "linked workspace lock"]);
    failures.push(plan(&hd, &repo, 5));
    let linked_dir = d.join("linked-dir");
    repo_with(&linked_dir, &[]);
    std::os::unix::fs::symlink("absent", linked_dir.join("oracle")).unwrap();
    git(&linked_dir, &["add", "oracle"]);
    git(&linked_dir, &["commit", "-qm", "unreadable workspace"]);
    failures.push(plan(&hd, &linked_dir, 5));
    let empty = d.join("empty");
    repo_with(&empty, &[("ingest/Cargo.lock", "")]);
    failures.push(plan(&hd, &empty, 5));
    assert!(failures.iter().all(|e| e["plan_digest"].is_null()));
    step(
        "incomplete_or_linked_workspaces_never_become_root_only_builds",
        started,
        0,
        &serde_json::to_vec(&failures).unwrap(),
    );
}
