//! BD-028 slice 1: the gate runner runs only registered commands, on a clean checkout at a pinned commit, and signs
//! records `fwaste-verify record` accepts. Each test builds a real git repository and a real runner home under
//! `CARGO_TARGET_TMPDIR` and runs real child processes; nothing is mocked.

use fwaste_verify::gates::{LOG, RECORD, Trust, verify_record};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use xtask::gaterun::{COMMANDS, KEY, RunError, init, open_home, parse_commands, run_gate};

const GATE: &str = "GATE-TEST-01";

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped (AGENTS.md).
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gaterun")
        .join(format!("{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=fwaste-test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A repository with two commits: the first holds `marker`, the second deletes it. Returns (with, without).
fn repo(dir: &Path) -> (String, String) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "--quiet"]);
    std::fs::write(dir.join("Cargo.lock"), "# a lockfile\nversion = 4\n").unwrap();
    std::fs::write(dir.join("marker"), "present\n").unwrap();
    git(dir, &["add", "Cargo.lock", "marker"]);
    git(dir, &["commit", "--quiet", "-m", "with marker"]);
    let with = git(dir, &["rev-parse", "HEAD"]);
    git(dir, &["rm", "--quiet", "marker"]);
    git(dir, &["commit", "--quiet", "-m", "without marker"]);
    let without = git(dir, &["rev-parse", "HEAD"]);
    (with, without)
}

/// A runner home registering `GATE` as "`marker` exists", with `timeout_secs` when given.
fn home(dir: &Path, argv: &[&str], timeout: Option<u64>) -> [u8; 32] {
    let key = init(dir, "gaterun-test").expect("init");
    let mut entry = json!({"argv": argv, "class": "exit", "gate": GATE, "id": format!("gate:{GATE}"),
        "milestone": "M0", "rung": "KA"});
    if let Some(t) = timeout {
        entry["timeout_secs"] = json!(t);
    }
    let commands = json!({"commands": [entry], "format": "fwaste.gaterun_commands.v1"});
    std::fs::write(dir.join(COMMANDS), commands.to_string()).unwrap();
    key
}

fn trust(key: &[u8; 32]) -> Trust {
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let t = json!({"commands": [format!("gate:{GATE}")], "format": "fwaste.gate_trust.v1",
        "runners": [{"from": "2000-01-01T00:00:00Z", "key": hex, "runner": "gaterun-test",
                     "until": "2100-01-01T00:00:00Z"}]});
    Trust::parse(t.to_string().as_bytes()).expect("a trust file")
}

/// One ADR-VER-04 log line per test.
fn step(test: &str, started: Instant, exit: i32) {
    println!(
        "{}",
        json!({"log": "ADR-VER-04", "bead": "BD-028", "gate": "GATE-VERIFY-01", "step": test,
            "command": format!("cargo test -p xtask --test gaterun {test}"),
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_default(),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "exit_code": exit, "refusal_codes": [], "next_actions": []})
    );
}

const MARKER: [&str; 3] = ["sh", "-c", "echo checking; test -f marker"];

#[test]
fn a_passing_gate_is_signed_and_fwaste_verify_accepts_the_record() {
    let started = Instant::now();
    let d = scratch("pass");
    let (with, _) = repo(&d.join("repo"));
    let key = home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    assert_eq!(h.public_key(), key);
    let out = d.join("out");
    let o = run_gate(&h, GATE, &d.join("repo"), Some(&with), Some(&out)).expect("ran");
    assert!(o.passed, "{:?}", o.body);
    assert_eq!(o.body["result"], json!({"kind": "pass"}));
    assert_eq!(o.body["checkout"], json!(with));
    assert_eq!(
        std::fs::read_to_string(out.join(LOG)).unwrap(),
        "checking\n"
    );
    let report =
        verify_record(&out, GATE, &with, &trust(&key)).expect("fwaste-verify accepts the record");
    assert!(report.counts);
    assert_eq!(report.record, o.record);
    // The scratch checkout is gone; only the record and its log remain.
    assert_eq!(
        std::fs::read_dir(d.join("home").join("work"))
            .unwrap()
            .count(),
        0
    );
    step(
        "a_passing_gate_is_signed_and_fwaste_verify_accepts_the_record",
        started,
        0,
    );
}

#[test]
fn a_failing_gate_is_still_signed_but_does_not_count() {
    let started = Instant::now();
    let d = scratch("fail");
    let (_, without) = repo(&d.join("repo"));
    let key = home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    let o = run_gate(&h, GATE, &d.join("repo"), None, Some(&d.join("out"))).expect("ran");
    assert!(!o.passed);
    assert_eq!(
        o.body["checkout"],
        json!(without),
        "the default commit is the repository's HEAD"
    );
    assert_eq!(
        o.body["result"],
        json!({"kind": "fail", "detail": "exit status 1"})
    );
    let report = verify_record(&d.join("out"), GATE, &without, &trust(&key))
        .expect("a signed fail verifies");
    assert!(!report.counts, "only pass counts");
    step(
        "a_failing_gate_is_still_signed_but_does_not_count",
        started,
        4,
    );
}

#[test]
fn uncommitted_edits_never_reach_the_checkout() {
    let started = Instant::now();
    let d = scratch("dirty");
    let (_, without) = repo(&d.join("repo"));
    // The working tree now holds `marker` again, uncommitted: a runner that used the tree would pass.
    std::fs::write(d.join("repo").join("marker"), "planted\n").unwrap();
    home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    let o = run_gate(
        &h,
        GATE,
        &d.join("repo"),
        Some(&without),
        Some(&d.join("out")),
    )
    .expect("ran");
    assert!(!o.passed, "an uncommitted file reached the checkout");
    step("uncommitted_edits_never_reach_the_checkout", started, 4);
}

#[test]
fn a_signed_record_whose_log_changes_no_longer_verifies() {
    let started = Instant::now();
    let d = scratch("tamper");
    let (with, _) = repo(&d.join("repo"));
    let key = home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    run_gate(&h, GATE, &d.join("repo"), Some(&with), Some(&d.join("out"))).expect("ran");
    std::fs::write(d.join("out").join(LOG), "checking!\n").unwrap();
    let e = verify_record(&d.join("out"), GATE, &with, &trust(&key)).expect_err("a changed log");
    assert!(
        format!("{e:?}").contains("FWASTE-REF-536") || format!("{e:?}").contains("Ref536"),
        "{e:?}"
    );
    // And the record verifies only for the commit it names.
    let e = verify_record(&d.join("out"), GATE, &"0".repeat(40), &trust(&key));
    assert!(e.is_err());
    step(
        "a_signed_record_whose_log_changes_no_longer_verifies",
        started,
        0,
    );
}

#[test]
fn a_command_past_its_timeout_is_stopped_and_recorded_as_failed() {
    let started = Instant::now();
    let d = scratch("timeout");
    let (with, _) = repo(&d.join("repo"));
    home(&d.join("home"), &["sh", "-c", "sleep 30"], Some(1));
    let h = open_home(&d.join("home")).unwrap();
    let o = run_gate(&h, GATE, &d.join("repo"), Some(&with), Some(&d.join("out"))).expect("ran");
    assert!(!o.passed);
    assert_eq!(
        o.body["result"]["detail"],
        json!("timed out after 1 s and was stopped")
    );
    assert!(
        started.elapsed().as_secs() < 20,
        "the child was not stopped at its timeout"
    );
    step(
        "a_command_past_its_timeout_is_stopped_and_recorded_as_failed",
        started,
        4,
    );
}

#[test]
fn only_registered_commands_run() {
    let started = Instant::now();
    let d = scratch("unregistered");
    let (with, _) = repo(&d.join("repo"));
    home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    let e = run_gate(
        &h,
        "GATE-OTHER-02",
        &d.join("repo"),
        Some(&with),
        Some(&d.join("out")),
    )
    .unwrap_err();
    assert!(
        matches!(&e, RunError::Usage(w) if w.contains("not registered")),
        "{e:?}"
    );
    assert!(
        !d.join("out").exists(),
        "nothing was written for an unregistered gate"
    );
    let e = run_gate(&h, "not-a-gate", &d.join("repo"), Some(&with), None).unwrap_err();
    assert!(matches!(e, RunError::Usage(_)));
    step("only_registered_commands_run", started, 2);
}

#[test]
fn an_unknown_or_malformed_commit_is_refused() {
    let started = Instant::now();
    let d = scratch("commit");
    repo(&d.join("repo"));
    home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    let e = run_gate(
        &h,
        GATE,
        &d.join("repo"),
        Some(&"0".repeat(40)),
        Some(&d.join("out")),
    )
    .unwrap_err();
    assert!(
        matches!(&e, RunError::Missing(w) if w.contains("holds no commit")),
        "{e:?}"
    );
    let e = run_gate(&h, GATE, &d.join("repo"), Some("HEAD"), None).unwrap_err();
    assert!(
        matches!(e, RunError::Usage(_)),
        "a symbolic ref is not a pinned commit"
    );
    assert_eq!(
        std::fs::read_dir(d.join("home").join("work"))
            .unwrap()
            .count(),
        0
    );
    step("an_unknown_or_malformed_commit_is_refused", started, 5);
}

#[test]
fn a_record_is_never_written_over() {
    let started = Instant::now();
    let d = scratch("over");
    let (with, _) = repo(&d.join("repo"));
    home(&d.join("home"), &MARKER, None);
    let h = open_home(&d.join("home")).unwrap();
    run_gate(&h, GATE, &d.join("repo"), Some(&with), Some(&d.join("out"))).expect("ran");
    let before = std::fs::read(d.join("out").join(RECORD)).unwrap();
    let e = run_gate(&h, GATE, &d.join("repo"), Some(&with), Some(&d.join("out"))).unwrap_err();
    assert!(matches!(e, RunError::Usage(_)));
    assert_eq!(std::fs::read(d.join("out").join(RECORD)).unwrap(), before);
    step("a_record_is_never_written_over", started, 2);
}

#[test]
fn a_home_or_key_others_can_read_is_refused_and_a_key_is_never_replaced() {
    let started = Instant::now();
    let d = scratch("home");
    let hd = d.join("home");
    home(&hd, &MARKER, None);
    let key = std::fs::read(hd.join(KEY)).unwrap();
    assert_eq!(key.len(), 32);
    assert_eq!(
        std::fs::metadata(&hd).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(hd.join(KEY))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert!(matches!(init(&hd, "gaterun-test"), Err(RunError::Usage(_))));
    assert_eq!(
        std::fs::read(hd.join(KEY)).unwrap(),
        key,
        "init replaced a key"
    );
    std::fs::set_permissions(hd.join(KEY), std::fs::Permissions::from_mode(0o640)).unwrap();
    assert!(matches!(open_home(&hd), Err(RunError::Usage(w)) if w.contains("640")));
    std::fs::set_permissions(hd.join(KEY), std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::set_permissions(&hd, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(open_home(&hd), Err(RunError::Usage(w)) if w.contains("755")));
    std::fs::set_permissions(&hd, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(open_home(&hd).is_ok());
    assert!(matches!(
        open_home(&d.join("absent")),
        Err(RunError::Missing(_))
    ));
    assert!(matches!(
        init(&d.join("other"), "Not A Runner"),
        Err(RunError::Usage(_))
    ));
    step(
        "a_home_or_key_others_can_read_is_refused_and_a_key_is_never_replaced",
        started,
        2,
    );
}

#[test]
fn malformed_registrations_are_refused() {
    let started = Instant::now();
    let good = json!({"argv": ["true"], "class": "exit", "gate": GATE, "id": format!("gate:{GATE}"),
        "milestone": "M0", "rung": "KA"});
    let wrap =
        |c: Value| json!({"commands": [c], "format": "fwaste.gaterun_commands.v1"}).to_string();
    assert_eq!(
        parse_commands(wrap(good.clone()).as_bytes()).unwrap().len(),
        1
    );
    let mut bad: Vec<(&str, Value)> = Vec::new();
    for (k, v) in [
        ("id", json!("gate:GATE-OTHER-02")),
        ("gate", json!("gate-test-01")),
        ("milestone", json!("M10")),
        ("class", json!("vibes")),
        ("rung", json!("ZZ")),
        ("argv", json!([])),
        ("argv", json!(["sh", 1])),
        ("timeout_secs", json!(0)),
        ("timeout_secs", json!(86_401)),
        ("extra", json!(true)),
    ] {
        let mut c = good.clone();
        c[k] = v;
        bad.push((k, c));
    }
    let mut missing = good.clone();
    missing.as_object_mut().unwrap().remove("rung");
    bad.push(("rung missing", missing));
    for (what, c) in bad {
        assert!(
            parse_commands(wrap(c).as_bytes()).is_err(),
            "{what} was accepted"
        );
    }
    let twice =
        json!({"commands": [good, good], "format": "fwaste.gaterun_commands.v1"}).to_string();
    assert!(
        parse_commands(twice.as_bytes()).is_err(),
        "a gate registered twice"
    );
    assert!(parse_commands(br#"{"commands":[],"format":"other"}"#).is_err());
    step("malformed_registrations_are_refused", started, 0);
}

/// The binary end to end: init, key, gate (pass then fail), each printing one envelope with the documented exit.
#[test]
fn the_binary_prints_one_envelope_per_verb_with_its_exit_code() {
    let started = Instant::now();
    let d = scratch("bin");
    let (with, without) = repo(&d.join("repo"));
    let hd = d.join("home");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste-gaterun"))
            .args(args)
            .output()
            .expect("runs");
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(text.lines().count(), 1, "one envelope line: {text}");
        let env: Value = serde_json::from_str(&text).unwrap();
        (env, out.status.code().unwrap())
    };
    let home_s = hd.to_str().unwrap();
    let (env, code) = run(&["init", "--runner", "gaterun-test", "--home", home_s]);
    assert_eq!((code, env["ok"].clone()), (0, json!(true)), "{env}");
    let key = env["result"]["key"].as_str().unwrap().to_string();
    let commands = json!({"commands": [{"argv": MARKER, "class": "exit", "gate": GATE, "id": format!("gate:{GATE}"),
        "milestone": "M0", "rung": "KA"}], "format": "fwaste.gaterun_commands.v1"});
    std::fs::write(hd.join(COMMANDS), commands.to_string()).unwrap();
    let (env, code) = run(&["key", "--home", home_s]);
    assert_eq!(
        (code, env["result"]["key"].as_str().unwrap()),
        (0, key.as_str())
    );
    let repo_s = d.join("repo");
    let repo_s = repo_s.to_str().unwrap();
    let out = d.join("out-pass");
    let (env, code) = run(&[
        "gate",
        GATE,
        "--repo",
        repo_s,
        "--commit",
        &with,
        "--out",
        out.to_str().unwrap(),
        "--home",
        home_s,
    ]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["result"]["counts"], json!(true));
    // fwaste-verify's own CLI accepts what the binary signed.
    let trust_file = d.join("trust.json");
    let t = json!({"commands": [format!("gate:{GATE}")], "format": "fwaste.gate_trust.v1",
        "runners": [{"from": "2000-01-01T00:00:00Z", "key": key, "runner": "gaterun-test",
                     "until": "2100-01-01T00:00:00Z"}]});
    std::fs::write(&trust_file, t.to_string()).unwrap();
    let args: Vec<String> = [
        "record",
        out.to_str().unwrap(),
        "--gate",
        GATE,
        "--checkout",
        &with,
        "--trust",
        trust_file.to_str().unwrap(),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    let (venv, vcode) = fwaste_verify::cli(&args);
    assert_eq!(vcode, 0, "{:?}", venv.refusals);
    let out = d.join("out-fail");
    let (env, code) = run(&[
        "gate",
        GATE,
        "--repo",
        repo_s,
        "--commit",
        &without,
        "--out",
        out.to_str().unwrap(),
        "--home",
        home_s,
    ]);
    assert_eq!(
        (code, env["ok"].clone(), env["exit"].clone()),
        (4, json!(false), json!(4)),
        "{env}"
    );
    assert!(
        out.join(RECORD).is_file(),
        "a failed gate still leaves its signed record"
    );
    let (_, code) = run(&["gate", "GATE-OTHER-02", "--repo", repo_s, "--home", home_s]);
    assert_eq!(code, 2);
    let (_, code) = run(&[
        "gate",
        GATE,
        "--repo",
        repo_s,
        "--home",
        d.join("nowhere").to_str().unwrap(),
    ]);
    assert_eq!(code, 5);
    let (_, code) = run(&["frobnicate"]);
    assert_eq!(code, 2);
    step(
        "the_binary_prints_one_envelope_per_verb_with_its_exit_code",
        started,
        0,
    );
}
