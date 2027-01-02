//! BD-028 slice 1: the gate runner runs only registered commands, on a clean checkout at a pinned commit, and signs
//! records `fwaste-verify record` accepts. Each test builds a real git repository and a real runner home under
//! `CARGO_TARGET_TMPDIR` and runs real child processes; nothing is mocked.

use fwaste_verify::gates::{LOG, RECORD, Trust, verify_record};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use xtask::gaterun::{
    COMMANDS, INPUT_KIND, KEY, RunError, check_steps, cli, init, open_home, parse_commands,
    run_gate, run_registered,
};

#[path = "gaterun/locks.rs"]
mod locks;
#[path = "gaterun/registrations.rs"]
mod registrations;
#[path = "gaterun/week1.rs"]
mod week1;

/// A registered gate (exit, rung KA, M0) whose row matches the records these tests sign: `fwaste-verify record`
/// holds every record to the gate register (BD-008).
const GATE: &str = "GATE-CORE-01";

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

/// One ADR-VER-04 log line per test. `artifact` is what the step produced: the signed record, or the refusal.
fn step(test: &str, started: Instant, exit: i32, artifact: &[u8]) {
    println!(
        "{}",
        json!({"log": "ADR-VER-04", "bead": "BD-028", "gate": "GATE-VERIFY-01", "step": test,
            "command": format!("cargo test -p xtask --test gaterun {test}"),
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_default(),
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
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
        &std::fs::read(out.join(RECORD)).unwrap(),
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
        &std::fs::read(d.join("out").join(RECORD)).unwrap(),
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
    step(
        "uncommitted_edits_never_reach_the_checkout",
        started,
        4,
        &std::fs::read(d.join("out").join(RECORD)).unwrap(),
    );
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
        &std::fs::read(d.join("out").join(RECORD)).unwrap(),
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
        &std::fs::read(d.join("out").join(RECORD)).unwrap(),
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
    step(
        "only_registered_commands_run",
        started,
        2,
        format!("{e:?}").as_bytes(),
    );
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
    step(
        "an_unknown_or_malformed_commit_is_refused",
        started,
        5,
        format!("{e:?}").as_bytes(),
    );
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
    step("a_record_is_never_written_over", started, 2, &before);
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
        &std::fs::read(hd.join(COMMANDS)).unwrap(),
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
    let mut args = good.clone();
    args["argv"] = json!(["registered-program", "", "one argument"]);
    let parsed = parse_commands(wrap(args).as_bytes()).unwrap();
    assert_eq!(parsed[0].argv, ["registered-program", "", "one argument"]);
    let mut bad: Vec<(&str, Value)> = Vec::new();
    for (k, v) in [
        ("id", json!("gate:GATE-OTHER-02")),
        ("gate", json!("gate-test-01")),
        ("milestone", json!("M10")),
        // A gate's own command whose class, rung or milestone is not a row of the gate register.
        ("class", json!("cap")),
        ("rung", json!("SC")),
        ("milestone", json!("M1")),
        ("class", json!("vibes")),
        ("rung", json!("ZZ")),
        ("argv", json!([])),
        ("argv", json!([""])),
        ("argv", json!(["invalid\0name"])),
        ("argv", json!(["true", "bad\0argument"])),
        ("argv", json!(["sh", 1])),
        ("timeout_secs", json!(0)),
        ("timeout_secs", json!(86_401)),
        ("extra", json!(true)),
    ] {
        let mut c = good.clone();
        c[k] = v;
        bad.push((k, c));
    }
    // A milestone outside the register's, on commands other than a gate's own (whose register row would refuse it
    // anyway): a KA row, an e2e script and a monitor.
    for (id, class, milestone) in [
        ("ka:KA-TEST-01", "exit", "M10"),
        ("e2e:smoke", "exit", "Week 2"),
        ("monitor:lambda-flip", "monitor", "m1"),
    ] {
        let mut c = good.clone();
        c["id"] = json!(id);
        c["class"] = json!(class);
        c["milestone"] = json!("M1");
        assert!(
            parse_commands(wrap(c.clone()).as_bytes()).is_ok(),
            "{id} at M1"
        );
        c["milestone"] = json!(milestone);
        bad.push(("a milestone outside the register", c));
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
    // An unregistered gate's own command; the error names the register.
    let mut nope = good.clone();
    nope["gate"] = json!("GATE-NOPE-01");
    nope["id"] = json!("gate:GATE-NOPE-01");
    let e = parse_commands(wrap(nope).as_bytes()).expect_err("an unregistered gate");
    assert!(e.contains("not in the gate register"), "{e}");
    let mut as_cap = good.clone();
    as_cap["class"] = json!("cap");
    let e = parse_commands(wrap(as_cap).as_bytes()).expect_err("a mislabelled class");
    assert!(e.contains("exit KA M0"), "{e}");
    // Every register milestone can be registered: M1.5, Week 1 and standing gates have commands too.
    for (gate, class, rung, milestone) in [
        ("GATE-KILL-01", "exit", "FI", "M1.5"),
        ("GATE-DATA-03", "exit", "SC", "M0"),
        ("GATE-DATA-03", "exit", "SC", "M1"),
        ("GATE-CLOSE-01", "exit", "KA", "M1"),
        ("GATE-CLOSE-01", "exit", "KA", "M1.5"),
        ("GATE-WALL-01", "exit", "ST", "M1"),
        ("GATE-WALL-01", "exit", "ST", "M1.5"),
        ("GATE-DATA-01", "cap", "SC", "Week 1"),
        ("GATE-FIELD-02", "monitor", "SC", "standing"),
    ] {
        let c = json!({"argv": ["true"], "class": class, "gate": gate, "id": format!("gate:{gate}"),
            "milestone": milestone, "rung": rung});
        let r = parse_commands(wrap(c).as_bytes()).unwrap_or_else(|e| panic!("{gate}: {e}"));
        assert_eq!(r[0].milestone, milestone);
    }
    for (gate, rung, milestone) in [
        ("GATE-DATA-02", "FI", "M0"),
        ("GATE-DATA-03", "SC", "Week 1"),
        ("GATE-CLOSE-01", "KA", "M0"),
        ("GATE-WALL-01", "KA", "M1"),
    ] {
        let c = json!({"argv":["true"], "class":"exit", "gate":gate, "id":format!("gate:{gate}"),
            "milestone":milestone, "rung":rung});
        let err = parse_commands(wrap(c).as_bytes()).expect_err("not an authorized deadline");
        assert!(err.contains("registered as"), "{err}");
    }
    step(
        "malformed_registrations_are_refused",
        started,
        0,
        twice.as_bytes(),
    );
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
        env.to_string().as_bytes(),
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Slice 2: KA rows, e2e scripts and monitors; inputs bound from the checkout; the toolchain identity.
// ---------------------------------------------------------------------------------------------------------------

/// A runner home registering `entries`, each a whole `commands.json` entry.
fn home_with(dir: &Path, entries: Vec<Value>) -> [u8; 32] {
    let key = init(dir, "gaterun-test").expect("init");
    let commands = json!({"commands": entries, "format": "fwaste.gaterun_commands.v1"});
    std::fs::write(dir.join(COMMANDS), commands.to_string()).unwrap();
    key
}

fn entry(id: &str, class: &str, rung: &str, milestone: &str, argv: &[&str]) -> Value {
    json!({"argv": argv, "class": class, "gate": GATE, "id": id, "milestone": milestone, "rung": rung})
}

fn trust_for(key: &[u8; 32], commands: &[&str]) -> Trust {
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let t = json!({"commands": commands, "format": "fwaste.gate_trust.v1",
        "runners": [{"from": "2000-01-01T00:00:00Z", "key": hex, "runner": "gaterun-test",
                     "until": "2100-01-01T00:00:00Z"}]});
    Trust::parse(t.to_string().as_bytes()).expect("a trust file")
}

/// A repository whose one commit holds a lockfile and `files`. Returns the commit.
fn repo_with(dir: &Path, files: &[(&str, &str)]) -> String {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "--quiet"]);
    std::fs::write(dir.join("Cargo.lock"), "# a lockfile\nversion = 4\n").unwrap();
    git(dir, &["add", "Cargo.lock"]);
    for (p, body) in files {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, body).unwrap();
        git(dir, &["add", p]);
    }
    git(dir, &["commit", "--quiet", "-m", "fixture"]);
    git(dir, &["rev-parse", "HEAD"])
}

/// The runner's CLI in process: the checked envelope as JSON, and the exit code.
fn cli_run(args: &[&str]) -> (Value, i32) {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    let (env, code) = cli(&args);
    env.check().expect("a well-formed envelope");
    (
        serde_json::from_slice(&env.to_canonical_bytes().unwrap()).unwrap(),
        code,
    )
}

#[test]
fn a_ka_row_binds_its_inputs_from_the_checkout_and_verifies() {
    let started = Instant::now();
    let d = scratch("ka");
    let row = "id = \"KA-TEST-01\"\nexpected = 1\n";
    let commit = repo_with(&d.join("repo"), &[("ka/KA-TEST-01.toml", row)]);
    // An uncommitted edit to the row never reaches the run or the record.
    std::fs::write(
        d.join("repo/ka/KA-TEST-01.toml"),
        "id = \"KA-TEST-01\"\nexpected = 2\n",
    )
    .unwrap();
    let mut e = entry(
        "ka:KA-TEST-01",
        "exit",
        "KA",
        "M1",
        &["sh", "-c", "grep -q 'expected = 1' ka/KA-TEST-01.toml"],
    );
    e["inputs"] = json!(["ka/KA-TEST-01.toml", "Cargo.lock"]);
    let key = home_with(&d.join("home"), vec![e]);
    let h = open_home(&d.join("home")).unwrap();
    let out = d.join("out");
    let o = run_registered(&h, "ka:KA-TEST-01", &d.join("repo"), None, Some(&out)).expect("ran");
    assert!(o.passed, "{:?}", o.body);
    assert_eq!(o.body["command"], json!("ka:KA-TEST-01"));
    assert_eq!(o.body["checkout"], json!(commit));
    let row_d = fwaste_verify::digest(INPUT_KIND, row.as_bytes());
    let lock_d = fwaste_verify::digest(INPUT_KIND, b"# a lockfile\nversion = 4\n");
    let mut want = vec![row_d.clone(), lock_d.clone()];
    want.sort();
    assert_eq!(o.body["inputs"], json!(want), "the committed bytes, sorted");
    // The signed log names each input with its digest, before the command's own output.
    assert_eq!(
        std::fs::read_to_string(out.join(LOG)).unwrap(),
        format!("input ka/KA-TEST-01.toml {row_d}\ninput Cargo.lock {lock_d}\n")
    );
    let tc = o.body["toolchain"].as_str().unwrap();
    assert!(
        tc.starts_with("rustc ") && tc.contains("; host ") && tc.contains("; cargo "),
        "{tc}"
    );
    let report = verify_record(&out, GATE, &commit, &trust_for(&key, &["ka:KA-TEST-01"]))
        .expect("fwaste-verify accepts a KA record");
    assert!(report.counts);
    // A trust file that does not register the row refuses its record.
    let gate_only = format!("gate:{GATE}");
    assert!(verify_record(&out, GATE, &commit, &trust_for(&key, &[gate_only.as_str()])).is_err());
    // The verb.
    let (env, code) = cli_run(&[
        "ka",
        "run",
        "KA-TEST-01",
        "--repo",
        d.join("repo").to_str().unwrap(),
        "--home",
        d.join("home").to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["result"]["command"], json!("ka:KA-TEST-01"));
    step(
        "a_ka_row_binds_its_inputs_from_the_checkout_and_verifies",
        started,
        0,
        &std::fs::read(out.join(RECORD)).unwrap(),
    );
}

#[test]
fn an_input_missing_from_the_checkout_or_behind_a_link_stops_the_run() {
    let started = Instant::now();
    let d = scratch("inputs");
    let repo = d.join("repo");
    repo_with(&repo, &[("ka/real.toml", "x = 1\n")]);
    std::fs::write(d.join("outside.toml"), "x = 2\n").unwrap();
    std::os::unix::fs::symlink(d.join("outside.toml"), repo.join("ka/link.toml")).unwrap();
    std::os::unix::fs::symlink("ka", repo.join("dirlink")).unwrap();
    git(&repo, &["add", "ka/link.toml", "dirlink"]);
    git(&repo, &["commit", "--quiet", "-m", "links"]);
    let ran = d.join("ran");
    let touch = format!("touch {}", ran.display());
    let mut entries = Vec::new();
    for (n, input) in [
        (1, "ka/absent.toml"),
        (2, "ka/link.toml"),
        (3, "dirlink/real.toml"),
        (4, "ka"),
    ] {
        let mut e = entry(
            &format!("ka:KA-TEST-0{n}"),
            "exit",
            "KA",
            "M1",
            &["sh", "-c", touch.as_str()],
        );
        e["inputs"] = json!([input]);
        entries.push(e);
    }
    home_with(&d.join("home"), entries);
    let h = open_home(&d.join("home")).unwrap();
    let mut errors = String::new();
    for n in 1..=4 {
        let out = d.join(format!("out-{n}"));
        let e =
            run_registered(&h, &format!("ka:KA-TEST-0{n}"), &repo, None, Some(&out)).unwrap_err();
        assert!(
            matches!(&e, RunError::Missing(w) if w.contains("input")),
            "KA-TEST-0{n}: {e:?}"
        );
        assert!(!out.exists(), "KA-TEST-0{n} wrote a record");
        errors.push_str(&format!("{e:?}\n"));
    }
    assert!(!ran.exists(), "a command ran without its inputs");
    assert_eq!(
        std::fs::read_dir(d.join("home").join("work"))
            .unwrap()
            .count(),
        0
    );
    step(
        "an_input_missing_from_the_checkout_or_behind_a_link_stops_the_run",
        started,
        5,
        errors.as_bytes(),
    );
}

const HARNESS_FILES: [(&str, &str); 2] = [
    ("harness.py", include_str!("../../../tests/e2e/harness.py")),
    (
        "step_log.py",
        include_str!("../../../tests/e2e/step_log.py"),
    ),
];

fn logged(name: &str) -> String {
    format!(
        "python3 -I -B harness.py step --gate {GATE} --bead BD-028 --step {name} -- echo {name}"
    )
}

fn expected(name: &str) -> Value {
    json!({"bead":"BD-028","step":name,"command":format!("echo {name}"),"exit_code":0,
           "verb":null,"refusal_codes":[],"next_actions":[]})
}

/// Fault injection only. A syntactically plausible line with no captured payload cannot pass.
fn step_script(run_id: &str, digest: &str, tail: &str) -> String {
    format!(
        "printf '{{\"log\":\"ADR-VER-04\",\"run_id\":\"%s\",\"step\":\"one\",\"command\":\"true\",\"exit_code\":0,\
         \"envelope_digest\":\"{digest}\",\"duration_ms\":1,\"refusal_codes\":[],\"next_actions\":[]}}\\n' \
         \"{run_id}\"; {tail}"
    )
}

#[test]
fn an_e2e_script_passes_only_with_well_formed_steps_under_its_own_run_id() {
    let started = Instant::now();
    let d = scratch("e2e");
    let commit = repo_with(&d.join("repo"), &HARNESS_FILES);
    let good = format!("sha256:{}", "a".repeat(64));
    let scripts = [
        ("good", logged("one")),
        ("silent", "echo all good".to_string()),
        (
            "stale",
            step_script("e2e-good-000000000000-1", &good, "exit 0"),
        ),
        (
            "partial",
            step_script("$FWASTE_E2E_RUN_ID", "sha256:short", "exit 0"),
        ),
        (
            "failing",
            step_script("$FWASTE_E2E_RUN_ID", &good, "exit 3"),
        ),
    ];
    let entries = scripts
        .iter()
        .map(|(n, s)| {
            let mut command = entry(
                &format!("e2e:{n}"),
                "exit",
                "SC",
                "M0",
                &["sh", "-c", s.as_str()],
            );
            command["steps"] = json!([expected("one")]);
            command
        })
        .collect();
    let key = home_with(&d.join("home"), entries);
    let h = open_home(&d.join("home")).unwrap();
    let ids: Vec<String> = scripts.iter().map(|(n, _)| format!("e2e:{n}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let trust = trust_for(&key, &ids);
    let mut detail = std::collections::BTreeMap::new();
    for (n, _) in &scripts {
        let out = d.join(format!("out-{n}"));
        let o = run_registered(
            &h,
            &format!("e2e:{n}"),
            &d.join("repo"),
            Some(&commit),
            Some(&out),
        )
        .expect("ran");
        let (run_id, steps) = o.e2e.clone().expect("an e2e outcome");
        assert!(
            run_id.starts_with(&format!("e2e-{n}-{}-", &commit[..12])),
            "{run_id}"
        );
        // Every outcome is signed and verifies; only a pass counts.
        let report = verify_record(&out, GATE, &commit, &trust).expect("a signed e2e record");
        assert_eq!(report.counts, o.passed);
        let log = std::fs::read_to_string(out.join(LOG)).unwrap();
        detail.insert(
            *n,
            (
                o.passed,
                steps,
                o.body["result"]["detail"].clone(),
                log,
                run_id,
            ),
        );
    }
    let (passed, steps, _, log, run_id) = &detail["good"];
    assert!(*passed && *steps == 1);
    assert!(
        log.contains(&format!("\"run_id\":\"{run_id}\"")),
        "the script saw its run id: {log}"
    );
    let reason = |n: &str| detail[n].2.as_str().unwrap_or("").to_string();
    assert!(
        !detail["silent"].0 && reason("silent").contains("no ADR-VER-04 step"),
        "{}",
        reason("silent")
    );
    assert!(
        !detail["stale"].0 && reason("stale").contains("not this run's"),
        "{}",
        reason("stale")
    );
    assert!(!reason("stale").contains("e2e-good-000000000000-1"));
    let mut changed: Value =
        serde_json::from_str(log.lines().find(|l| l.contains("ADR-VER-04")).unwrap()).unwrap();
    changed["step"] = json!("private-note-must-stay-in-log");
    changed["envelope_digest"] = json!("broken");
    let why = check_steps(&format!("{changed}\n"), run_id).unwrap_err();
    assert!(why.contains("log line 1") && why.contains("envelope_digest"));
    assert!(!why.contains("private-note"));
    assert!(
        !detail["partial"].0 && reason("partial").contains("envelope_digest"),
        "{}",
        reason("partial")
    );
    assert_eq!(
        reason("failing"),
        "exit status 3",
        "a failing script's own exit comes first"
    );
    // Next actions in the envelope's own form, as steps that relay an FMT-ENV-1 envelope log them, count; a
    // malformed one does not.
    let with = |next: Value| {
        let mut v: Value =
            serde_json::from_str(log.lines().find(|l| l.contains("ADR-VER-04")).unwrap()).unwrap();
        v["next_actions"] = next;
        check_steps(&format!("{v}\n"), run_id)
    };
    assert_eq!(
        with(json!([
            {"kind": "cmd", "argv": ["fwaste", "gate", "status"]},
            {"kind": "human", "argv": [], "why": "ask the owner"},
            "fwaste-verify beads audit",
        ])),
        Ok(1)
    );
    for bad in [
        json!([{"kind": "cmd", "argv": []}]),
        json!([{"kind": "magic", "argv": ["x"]}]),
        json!([{"kind": "cmd", "argv": ["x", 1]}]),
        json!([{"kind": "cmd", "argv": ["x"], "extra": true}]),
        json!([{"kind": "cmd", "argv": ["x"], "why": 7}]),
        json!([{"argv": ["x"]}]),
        json!([""]),
        json!([1]),
        json!("fwaste"),
    ] {
        let r = with(bad.clone());
        assert!(
            r.as_ref().is_err_and(|e| e.contains("next_actions")),
            "{bad}: {r:?}"
        );
    }
    // A step line embedded in a test harness's output still counts.
    let line = log.lines().find(|l| l.contains("ADR-VER-04")).unwrap();
    assert_eq!(
        check_steps(&format!("test x ... {line} ok\n"), run_id),
        Ok(1)
    );
    // The verb.
    let (repo_s, home_s) = (d.join("repo"), d.join("home"));
    let (repo_s, home_s) = (repo_s.to_str().unwrap(), home_s.to_str().unwrap());
    let (env, code) = cli_run(&[
        "e2e",
        "good",
        "--repo",
        repo_s,
        "--commit",
        commit.as_str(),
        "--home",
        home_s,
    ]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["result"]["steps"], json!(1));
    let (env, code) = cli_run(&[
        "e2e",
        "silent",
        "--repo",
        repo_s,
        "--commit",
        commit.as_str(),
        "--home",
        home_s,
    ]);
    assert_eq!(code, 4, "{env}");
    step(
        "an_e2e_script_passes_only_with_well_formed_steps_under_its_own_run_id",
        started,
        0,
        &std::fs::read(d.join("out-good").join(RECORD)).unwrap(),
    );
}

#[test]
fn a_runner_attests_only_the_complete_selected_script() {
    let started = Instant::now();
    let d = scratch("registered");
    let repo = d.join("repo");
    let commit = repo_with(&repo, &HARNESS_FILES);
    let first = logged("one");
    let second = logged("two");
    let both = format!("{first} && {second}");
    let mut borrowed = expected("two");
    borrowed["bead"] = json!("BD-027");
    let correct = json!([expected("one"), expected("two")]);
    let required_refusal = json!({"bead":"BD-028","step":"two","verb":"site.show",
            "command":"fwaste site show lmop:24 --point","exit_code":3,
            "refusal_codes":["FWASTE-REF-230"],
            "next_actions":[{"kind":"human","argv":[],"why":"Read the interval."}]});
    let cases = [
        ("complete", both.clone(), correct.clone()),
        // A zero exit and the right line count can still conceal the
        // required negative case. The repeated success is an actual step.
        (
            "duplicate-instead-of-refusal",
            format!("line=$({first}) && printf '%s\\n%s\\n' \"$line\" \"$line\""),
            json!([expected("one"), required_refusal]),
        ),
        ("abbreviated", first.clone(), correct.clone()),
        (
            "no-final-lf",
            format!("{first} && line=$({second}) && printf '%s' \"$line\""),
            correct.clone(),
        ),
        (
            "omitted-middle",
            format!("{first} && {}", logged("last")),
            json!([expected("one"), required_refusal, expected("last")]),
        ),
        ("reordered", format!("{second} && {first}"), correct.clone()),
        ("borrowed", both.clone(), json!([expected("one"), borrowed])),
        ("truncated", format!("{both} && echo '{{'"), correct.clone()),
        (
            "missing",
            format!("{first} | cat && printf '%s\n' 'partial'"),
            correct.clone(),
        ),
        (
            "hidden",
            format!("{both} && {} >/dev/null", logged("extra")),
            correct.clone(),
        ),
        ("last-error", format!("{both} && exit 8"), correct),
        // Replay valid lines alone without exposing the runner's capture directory to either step.
        (
            "no-bytes",
            format!("unset FWASTE_E2E_CAPTURE; {first}"),
            json!([expected("one")]),
        ),
    ];
    let mut commands = Vec::new();
    for (name, script, steps) in &cases {
        let mut cmd = entry(
            &format!("e2e:{name}"),
            "exit",
            "SC",
            "M0",
            &["sh", "-c", script],
        );
        cmd["steps"] = steps.clone();
        commands.push(cmd);
    }
    commands.push(entry("e2e:legacy", "exit", "SC", "M0", &["true"]));
    let key = home_with(&d.join("home"), commands);
    let h = open_home(&d.join("home")).unwrap();
    let missing = run_registered(&h, "e2e:legacy", &repo, Some(&commit), None).unwrap_err();
    assert!(matches!(missing, RunError::Usage(why) if why.contains("no registered steps")));
    let mut evidence = Vec::new();
    for (name, _, _) in &cases {
        let out = d.join(name);
        let id = format!("e2e:{name}");
        let result = run_registered(&h, &id, &repo, Some(&commit), Some(&out)).unwrap();
        assert_eq!(
            result.passed,
            *name == "complete",
            "{name}: {:?}",
            result.body
        );
        let report = verify_record(&out, GATE, &commit, &trust_for(&key, &[&id])).unwrap();
        assert_eq!(report.counts, *name == "complete", "{name}");
        if *name == "duplicate-instead-of-refusal" {
            let detail = report.body["result"]["detail"].as_str().unwrap();
            assert!(
                detail.contains("step 2") && detail.contains("order"),
                "{detail}"
            );
        }
        if matches!(*name, "duplicate-instead-of-refusal" | "omitted-middle") {
            let detail = report.body["result"]["detail"].as_str().unwrap();
            for needle in ["step 2", "BD-028", "exit 3", "FWASTE-REF-230"] {
                assert!(detail.contains(needle), "{detail}");
            }
            assert!(!detail.contains("lmop:24") && !detail.contains("Read the interval."));
        }
        if matches!(*name, "no-final-lf" | "abbreviated") {
            let detail = report.body["result"]["detail"].as_str().unwrap();
            assert!(detail.contains("step 2"), "{detail}");
            if *name == "no-final-lf" {
                assert!(detail.contains("line feed"), "{detail}");
            }
        }
        assert_eq!(
            result.e2e.unwrap().1,
            if *name == "complete" || *name == "last-error" {
                2
            } else {
                0
            },
            "{name}"
        );
        assert!(
            std::fs::read_to_string(out.join(LOG))
                .unwrap()
                .starts_with("registration ")
        );
        evidence.extend_from_slice(&std::fs::read(out.join(RECORD)).unwrap());
    }
    step(
        "a_runner_attests_only_the_complete_selected_script",
        started,
        0,
        &evidence,
    );
}

#[test]
fn changed_inputs_stop_publication_and_leave_the_next_run_possible() {
    let started = Instant::now();
    let d = scratch("moving");
    let repo = d.join("repo");
    let commit = repo_with(
        &repo,
        &[
            ("capture.manifest", "original"),
            ("other.manifest", "second"),
            ("ingest/Cargo.toml", "[workspace]"),
            ("ingest/Cargo.lock", "version = 4"),
            ("web/bun.lock", "a dependency"),
            ("src/lib.rs", "pub fn run() {}"),
        ],
    );
    let mut cmds = Vec::new();
    for (name, program) in [
        ("input", "echo changed >> capture.manifest"),
        (
            "swapped",
            "printf second > capture.manifest; printf original > other.manifest",
        ),
        ("lock", "echo changed >> Cargo.lock"),
        ("ingest", "echo changed >> ingest/Cargo.lock"),
        ("web", "echo changed >> web/bun.lock"),
        ("added", "mkdir oracle && echo added > oracle/Cargo.lock"),
        ("unlisted", "echo changed >> src/lib.rs"),
        ("staged", "echo changed >> src/lib.rs && git add src/lib.rs"),
        ("steady", "cat capture.manifest"),
        ("policy", "printf '\\n' >> ../../commands.json"),
    ] {
        let mut c = entry(
            &format!("ka:KA-{name}"),
            "exit",
            "KA",
            "M0",
            &["sh", "-c", program],
        );
        c["inputs"] = json!(["capture.manifest", "other.manifest"]);
        cmds.push(c);
    }
    let key = home_with(&d.join("home"), cmds);
    let h = open_home(&d.join("home")).unwrap();
    for name in [
        "input", "swapped", "lock", "ingest", "web", "added", "unlisted", "staged", "policy",
    ] {
        let out = d.join(name);
        let err = run_registered(
            &h,
            &format!("ka:KA-{name}"),
            &repo,
            Some(&commit),
            Some(&out),
        )
        .unwrap_err();
        assert!(
            matches!(err, RunError::Missing(ref why) if why.contains("changed")),
            "{name} {err:?}"
        );
        assert!(out.join(LOG).is_file());
        assert!(!out.join(RECORD).exists());
    }
    let fresh = open_home(&d.join("home")).unwrap();
    let out = d.join("new-run");
    let ok = run_registered(&fresh, "ka:KA-steady", &repo, Some(&commit), Some(&out)).unwrap();
    assert!(ok.passed);
    assert!(
        verify_record(&out, GATE, &commit, &trust_for(&key, &["ka:KA-steady"]))
            .unwrap()
            .counts
    );
    step(
        "changed_inputs_stop_publication_and_leave_the_next_run_possible",
        started,
        0,
        &std::fs::read(out.join(RECORD)).unwrap(),
    );
}

#[test]
fn the_approved_candidate_controls_execution_and_offline_acceptance() {
    let started = Instant::now();
    let d = scratch("approved");
    let repo = d.join("repo");
    let hd = d.join("home");
    let marker = d.join("executions");
    let checkout = repo_with(&repo, &[("input", "approved\n"), ("other", "approved\n")]);
    let argv = [
        "sh",
        "-c",
        "echo started >> \"$1\"; cat input",
        "gate",
        marker.to_str().unwrap(),
    ];
    let mut gate = entry(&format!("gate:{GATE}"), "exit", "KA", "M0", &argv);
    gate["inputs"] = json!(["input"]);
    let mut other = entry("ka:KA-dual", "exit", "KA", "M0", &argv);
    other["inputs"] = json!(["input"]);
    let key = home_with(&hd, vec![gate.clone(), other.clone()]);
    let trust_path = d.join("approved.json");
    let trust = json!({"commands":[format!("gate:{GATE}"),"ka:KA-dual"],"format":"fwaste.gate_trust.v1",
        "runners":[{"from":"2000-01-01T00:00:00Z","until":"2100-01-01T00:00:00Z","runner":"gaterun-test",
                    "key":key.iter().map(|b|format!("{b:02x}")).collect::<String>()}]});
    std::fs::write(&trust_path, trust.to_string()).unwrap();
    let call = |args: &[&str], expected: i32| {
        let o = Command::new(env!("CARGO_BIN_EXE_fwaste-gaterun"))
            .args(args)
            .arg("--repo")
            .arg(&repo)
            .arg("--home")
            .arg(&hd)
            .arg("--commit")
            .arg(&checkout)
            .output()
            .unwrap();
        let e = fwaste_wire::envelope::Envelope::<Value>::decode(&o.stdout).unwrap();
        assert_eq!(o.status.code(), Some(expected), "{e:?}");
        assert_eq!(i32::from(e.exit.code()), expected);
        e
    };
    let plan = call(&["gate", GATE, "--plan"], 0);
    let pin = plan.plan_digest.unwrap();
    let selected = plan.result.unwrap();
    assert_eq!(selected["executed"], false);
    assert_eq!(selected["candidate"]["command"], format!("gate:{GATE}"));
    assert_eq!(
        selected["input_files"],
        json!([["input", fwaste_verify::digest(INPUT_KIND, b"approved\n")]])
    );
    assert_eq!(selected["key"], trust["runners"][0]["key"]);
    assert_eq!(
        selected["registration"],
        fwaste_verify::digest("gate_commands", &std::fs::read(hd.join(COMMANDS)).unwrap())
    );
    assert_eq!(selected["candidate"]["inputs"].as_array().unwrap().len(), 2);
    assert_eq!(
        call(&["gate", GATE, "--plan"], 0).plan_digest.as_ref(),
        Some(&pin)
    );
    let alternate = call(&["ka", "run", "KA-dual", "--plan"], 0)
        .plan_digest
        .unwrap();
    assert_ne!(alternate, pin);
    let bad_out = d.join("denied");
    let mismatch = call(
        &[
            "gate",
            GATE,
            "--candidate",
            &alternate,
            "--out",
            bad_out.to_str().unwrap(),
        ],
        7,
    );
    assert_eq!(mismatch.refusals[0].code, "FWASTE-REF-539");
    assert_eq!(mismatch.refusals[0].next, mismatch.next_actions[0]);
    call(&["gate", GATE, "--candidate", &pin, "--plan"], 2);
    assert!(!bad_out.exists());
    assert!(
        !marker.exists(),
        "neither planning nor refusal may launch the command"
    );

    let out = d.join("approved");
    let path = out.to_str().unwrap();
    let run = call(&["gate", GATE, "--out", path, "--candidate", &pin], 0);
    assert_eq!(run.plan_digest.as_ref(), Some(&pin));
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "started\n");
    let offline = |chosen: &str| {
        let args = [
            "record",
            path,
            "--trust",
            trust_path.to_str().unwrap(),
            "--gate",
            GATE,
            "--checkout",
            &checkout,
            "--candidate",
            chosen,
        ]
        .map(String::from);
        let (e, n) = fwaste_verify::cli(&args);
        e.check().unwrap();
        (e, n)
    };
    let (ok, n) = offline(&pin);
    assert_eq!(n, 0, "{ok:?}");
    assert_eq!(ok.plan_digest.as_ref(), Some(&pin));
    assert_eq!(ok.result.unwrap()["counts"], true);
    let (denied, n) = offline(&alternate);
    assert_eq!(n, 8);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-536");
    assert_eq!(offline("bad").1, 2);

    // Close a synthetic task on the actual runner's record, using the approval
    // obtained before launch. A KA plan for this gate cannot fill the gate slot.
    let issued = run.result.unwrap()["record"].as_str().unwrap().to_owned();
    let tracker = d.join("issues.jsonl");
    let task = json!({
        "id":"example", "title":"BD-901 example", "status":"closed", "issue_type":"task",
        "description":format!("## Done when (closing evidence)\n{GATE}\n"),
        "close_reason":format!("gate_record:{issued}")
    });
    std::fs::write(&tracker, format!("{task}\n")).unwrap();
    let audit = |chosen: &str| {
        let plans = d.join("plans.json");
        std::fs::write(&plans, json!({"BD-901":{(GATE):chosen}}).to_string()).unwrap();
        let args = [
            "beads",
            "audit",
            tracker.to_str().unwrap(),
            "--records",
            d.to_str().unwrap(),
            "--trust",
            trust_path.to_str().unwrap(),
            "--plans",
            plans.to_str().unwrap(),
        ]
        .map(String::from);
        let (e, n) = fwaste_verify::cli(&args);
        e.check().unwrap();
        (e, n)
    };
    let (accepted, n) = audit(&pin);
    assert_eq!(n, 0, "{accepted:?}");
    let report = accepted.result.unwrap();
    assert_eq!(report["plans_checked"], true);
    assert_eq!(report["closures"][0]["records"][0]["record"], issued);
    let (denied, n) = audit(&alternate);
    assert_eq!(n, 8);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-537");

    // Same bytes, different registered path. The plain set of input digests cannot tell them apart.
    gate["inputs"] = json!(["other"]);
    std::fs::write(
        hd.join(COMMANDS),
        json!({"format":"fwaste.gaterun_commands.v1","commands":[gate,other]}).to_string(),
    )
    .unwrap();
    let replacement = call(&["gate", GATE, "--plan"], 0).plan_digest.unwrap();
    assert_ne!(replacement, pin);
    call(&["gate", GATE, "--candidate", &pin], 7);
    assert_eq!(std::fs::read_to_string(marker).unwrap(), "started\n");
    assert_eq!(offline(&replacement).1, 8);
    assert_eq!(audit(&replacement).1, 8);
    assert_eq!(audit(&pin).1, 0);
    assert_eq!(
        offline(&pin).1,
        0,
        "an old approval still identifies its own record"
    );
    step(
        "the_approved_candidate_controls_execution_and_offline_acceptance",
        started,
        0,
        &std::fs::read(out.join(RECORD)).unwrap(),
    );
}

#[test]
fn a_passing_subset_is_not_the_m1_matrix() {
    let started = Instant::now();
    let d = scratch("m1-subset");
    let repo = d.join("repo");
    let home = d.join("home");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = [
        xtask::ka::REGISTER,
        xtask::ka::LOCK,
        xtask::verbs::SCOPE_PATH,
        xtask::verbs::TOML_PATH,
        "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md",
    ]
    .map(|path| (path, std::fs::read_to_string(root.join(path)).unwrap()));
    let original = repo_with(
        &repo,
        &files.each_ref().map(|(name, text)| (*name, text.as_str())),
    );
    // A later commit breaks a locked part. The requested revision must control
    // both the run and the comparison, even when the working copy looks valid.
    let text = &files[0].1;
    let changed = text.replace(
        "units = \"MMBtu, USD/MMBtu, USD\"\n",
        "units = \"MMBtu, USD/MMBtu\"\n",
    );
    assert_ne!(text, &changed);
    std::fs::write(repo.join(xtask::ka::REGISTER), changed).unwrap();
    git(&repo, &["commit", "-q", "-am", "alter the units"]);
    let bad = git(&repo, &["rev-parse", "HEAD"]);
    std::fs::write(repo.join(xtask::ka::REGISTER), text).unwrap();

    // Recompute the two balances independently. This checks one committed
    // fixture. Its valid record cannot speak for a second assignment.
    let balance_check = [
        "sh",
        "-c",
        r#"grep -Fq "stock_change_st = \"$((100 - 10 - 5))\", stock_change_st_c = \"$((18 - 2))\"" registries/ka.toml"#,
    ];
    let unit_check = [
        "sh",
        "-c",
        r#"grep -Fq "ug_per_st = \"$((453592370 * 2000))\"" registries/ka.toml"#,
    ];
    let one = "ka:KA-WST-80";
    let gate = "GATE-STREAM-03";
    let mut balance = entry(one, "exit", "KA", "M1", &balance_check);
    balance["gate"] = json!(gate);
    balance["inputs"] = json!([xtask::ka::REGISTER, xtask::ka::LOCK]);
    let key = home_with(
        &home,
        vec![
            balance.clone(),
            entry("ka:KA-TEST-03", "exit", "KA", "M0", &unit_check),
        ],
    );
    let run = |milestone: &str, revision: &str, selected: &Path| {
        cli_run(&[
            "ka",
            "run",
            "--matrix",
            milestone,
            "--commit",
            revision,
            "--repo",
            repo.to_str().unwrap(),
            "--home",
            selected.to_str().unwrap(),
        ])
    };
    let (env, code) = run("M1", &original, &home);
    assert_eq!(code, 8, "{env}");
    assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-541");
    assert_eq!(env["next_actions"][0], env["refusals"][0]["next"]);
    let remedy = &env["next_actions"][0];
    assert_eq!(remedy["kind"], "human");
    assert_eq!(remedy["argv"], json!([]));
    assert!(remedy["why"].as_str().unwrap().contains(original.as_str()));
    assert_eq!(env["ok"], false);
    let result = &env["result"];
    assert_eq!(result["passed"], 1);
    assert_eq!(result["failed"], 0);
    let record = &result["records"][0];
    assert_eq!(record["command"], one);
    assert_eq!(record["checkout"], original);
    let directory = Path::new(record["out"].as_str().unwrap());
    assert!(
        verify_record(directory, gate, &original, &trust_for(&key, &[one]))
            .unwrap()
            .counts
    );
    assert!(
        fwaste_verify::gates::verify_registered(
            directory,
            gate,
            &original,
            &trust_for(&key, &[one])
        )
        .unwrap()
        .counts
    );
    let coverage = &result["coverage"];
    assert_eq!(coverage["required"], 80);
    assert_eq!(coverage["registered"], 1);
    assert_eq!(coverage["offline_verified"], false);
    assert_eq!(coverage["unexpected"], json!([]));
    assert_eq!(coverage["failed"], json!([]));
    // Verify the actual missing identities against the raw active
    // declarations at the requested commit. A count alone misses swaps.
    let registry: toml::Value = toml::from_str(&files[0].1).unwrap();
    let undeclared: Vec<_> = registry["ka"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row.get("milestone").and_then(toml::Value::as_str) == Some("M1"))
        .filter(|row| {
            row["revision"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .get("runner")
                .is_none()
        })
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(coverage["without_runner"], json!(undeclared));
    assert_eq!(coverage["without_runner"].as_array().unwrap().len(), 27);
    let missing = coverage["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 79);
    for omitted in ["KA-WST-61b", "KA-WST-61c", "KA-WST-64b", "KA-WST-64c"] {
        assert!(missing.contains(&json!(omitted)));
    }
    assert!(missing.contains(&json!("KA-WST-01")));
    for absent in ["KA-WST-80", "KA-WST-77", "KA-WST-14"] {
        assert!(!missing.contains(&json!(absent)));
    }
    let other = &coverage["other_m1_requirements"];
    for (family, count) in [
        ("accounting", 3),
        ("exact_oracles", 5),
        ("verb_refusals", 252),
    ] {
        assert_eq!(other[family].as_array().unwrap().len(), count);
    }

    let (damaged, code) = run("M1", &bad, &home);
    assert_eq!(code, 8, "{damaged}");
    assert_eq!(damaged["result"]["records"][0]["checkout"], bad);
    assert_eq!(damaged["refusals"][0]["code"], "FWASTE-REF-538");
    let errors = damaged["refusals"][0]["evidence"].as_array().unwrap();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].as_str().unwrap().contains("KA-WST-77 r1.units"));

    let (m0, code) = run("M0", &original, &home);
    assert_eq!(code, 0, "{m0}");
    assert_eq!(m0["result"]["records"][0]["command"], "ka:KA-TEST-03");
    assert!(m0["result"].get("coverage").is_none());

    let mixed = d.join("mixed");
    home_with(
        &mixed,
        vec![
            balance,
            entry(
                "ka:KA-WST-77",
                "exit",
                "KA",
                "M1",
                &[
                    "grep",
                    "-Fq",
                    "missing input for a negative control",
                    xtask::ka::REGISTER,
                ],
            ),
        ],
    );
    let (failed, code) = run("M1", &original, &mixed);
    assert_eq!(code, 4, "{failed}");
    assert_eq!(failed["result"]["records"].as_array().unwrap().len(), 2);
    assert_eq!(failed["result"]["coverage"]["missing"], coverage["missing"]);
    assert_eq!(
        failed["result"]["coverage"]["unexpected"],
        json!(["KA-WST-77"])
    );
    assert_eq!(failed["result"]["coverage"]["failed"], json!(["KA-WST-77"]));
    assert_eq!(
        failed["result"]["assignment_error"]["code"],
        "FWASTE-REF-541"
    );
    step(
        "a_passing_subset_is_not_the_m1_matrix",
        started,
        0,
        &std::fs::read(directory.join(RECORD)).unwrap(),
    );
}

#[test]
fn monitors_and_the_ka_matrix_run_only_what_is_registered_for_them() {
    let started = Instant::now();
    let d = scratch("matrix");
    let commit = repo_with(&d.join("repo"), &[]);
    home_with(
        &d.join("home"),
        vec![
            entry("ka:KA-TEST-02", "exit", "KA", "M1", &["false"]),
            entry("ka:KA-TEST-01", "exit", "KA", "M1", &["true"]),
            entry("ka:KA-TEST-03", "exit", "KA", "M0", &["true"]),
            entry("monitor:lambda-flip", "monitor", "SC", "M1", &["true"]),
        ],
    );
    let (repo_s, home_s) = (d.join("repo"), d.join("home"));
    let (repo_s, home_s) = (repo_s.to_str().unwrap(), home_s.to_str().unwrap());
    let with = |args: &[&str]| {
        let mut a = args.to_vec();
        a.extend(["--repo", repo_s, "--home", home_s]);
        cli_run(&a)
    };
    let (env, code) = with(&["ka", "run", "--matrix", "M1", "--commit", commit.as_str()]);
    assert_eq!(code, 4, "{env}");
    let records = env["result"]["records"].as_array().unwrap();
    assert_eq!(
        records
            .iter()
            .map(|r| r["command"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["ka:KA-TEST-01", "ka:KA-TEST-02"],
        "the milestone's rows only, in id order"
    );
    for r in records {
        assert!(Path::new(r["out"].as_str().unwrap()).join(RECORD).is_file());
        assert_eq!(r["checkout"], json!(commit));
    }
    assert_eq!(
        (
            env["result"]["passed"].clone(),
            env["result"]["failed"].clone()
        ),
        (json!(1), json!(1))
    );
    assert_eq!(
        with(&["ka", "run", "--matrix", "M3"]).1,
        5,
        "no rows registered"
    );
    assert_eq!(with(&["ka", "run", "--matrix", "M1", "--out", "x"]).1, 2);
    let (env, code) = with(&["monitor", "lambda-flip"]);
    assert_eq!(
        (code, env["result"]["command"].clone()),
        (0, json!("monitor:lambda-flip")),
        "{env}"
    );
    assert_eq!(with(&["ka", "run", "KA-TEST-03"]).1, 0);
    // A registration runs only through its own verb, and each verb checks its argument's form.
    for (args, why) in [
        (&["gate", "lambda-flip"][..], "a monitor through gate"),
        (&["e2e", "lambda-flip"][..], "a monitor through e2e"),
        (&["ka", "run", "ka-test-01"][..], "a malformed KA id"),
        (&["e2e", "Bad_Name"][..], "a malformed name"),
        (&["monitor", "absent"][..], "an unregistered monitor"),
    ] {
        assert_eq!(with(args).1, 2, "{why}");
    }
    step(
        "monitors_and_the_ka_matrix_run_only_what_is_registered_for_them",
        started,
        4,
        env.to_string().as_bytes(),
    );
}

#[test]
fn each_kind_keeps_its_own_rules_at_registration() {
    let started = Instant::now();
    let wrap =
        |c: Value| json!({"commands": [c], "format": "fwaste.gaterun_commands.v1"}).to_string();
    let mut with_inputs = entry("ka:KA-TEST-01", "exit", "KA", "M1", &["true"]);
    with_inputs["inputs"] = json!(["ka/KA-TEST-01.toml", "Cargo.lock"]);
    for c in [
        entry("ka:KA-WST-61b", "exit", "KA", "M1", &["true"]),
        entry("e2e:bd-027", "exit", "SC", "M0", &["true"]),
        entry("monitor:lambda-flip", "monitor", "SC", "M1", &["true"]),
        with_inputs,
    ] {
        assert!(parse_commands(wrap(c.clone()).as_bytes()).is_ok(), "{c}");
    }
    let mut bad: Vec<(&str, Value)> = vec![
        (
            "a KA row off the KA rung",
            entry("ka:KA-TEST-01", "exit", "SC", "M1", &["true"]),
        ),
        (
            "a monitor of another class",
            entry("monitor:x", "exit", "SC", "M1", &["true"]),
        ),
        (
            "an unknown kind",
            entry("bench:x", "exit", "SC", "M1", &["true"]),
        ),
        (
            "a KA id without KA-",
            entry("ka:WST-61", "exit", "KA", "M1", &["true"]),
        ),
        (
            "an upper-case name",
            entry("e2e:Bad_Name", "exit", "SC", "M0", &["true"]),
        ),
        (
            "an empty name",
            entry("e2e:", "exit", "SC", "M0", &["true"]),
        ),
    ];
    for inputs in [
        json!(["../x"]),
        json!(["/etc/passwd"]),
        json!(["a//b"]),
        json!(["./a"]),
        json!(["a\\b"]),
        json!([""]),
        json!([7]),
        json!(["a", "a"]),
        json!("a"),
    ] {
        let mut c = entry("ka:KA-TEST-01", "exit", "KA", "M1", &["true"]);
        c["inputs"] = inputs;
        bad.push(("bad inputs", c));
    }
    let mut errors = String::new();
    for (what, c) in bad {
        let e = parse_commands(wrap(c.clone()).as_bytes()).expect_err(what);
        errors.push_str(&format!("{what}: {e}\n"));
    }
    step(
        "each_kind_keeps_its_own_rules_at_registration",
        started,
        0,
        errors.as_bytes(),
    );
}
