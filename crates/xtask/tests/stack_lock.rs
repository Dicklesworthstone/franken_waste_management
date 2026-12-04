//! BD-009, the structural arm of GATE-SUB-QUAL-01: `franken-stack.lock` holds one qualification row per admitted
//! Consume pin, and `cargo xtask check-stack-lock` binds each row to what the build consumes (ADR-SUB-06, plan H.6).
//! Qualification itself needs a gate-runner record, so the matrix is never reported qualified by this check alone.
//! Each test logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;
use xtask::stack_lock::{
    self, Consumed, Features, Inputs, Pin, Status, evaluate, lock_checksum, parse_lock,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn step(name: &str, started: Instant, exit: i32, artifact: &str) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-SUB-QUAL-01",
            "bead": "BD-009",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": name,
            "command": format!("cargo test -p xtask --test stack_lock {name}"),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact.as_bytes())),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": [],
            "next_actions": [],
        })
    );
}

const COMMIT: &str = "d6364ac476b51b5dea9abeb10d7897d96ac8fba3";
const SUM: &str = "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2";

fn pin() -> Pin {
    Pin {
        krate: "asupersync".into(),
        version: "=0.7.0".into(),
        commit: COMMIT.into(),
        checksum: SUM.into(),
        features: Features {
            default: false,
            enable: vec!["process".into(), "slim-runtime-profile".into()],
        },
        consumer: "fwaste effect status <key>".into(),
        qualification: "GATE-SUB-QUAL-01".into(),
        expires: "2027-03-03".into(),
        posture: "Consume".into(),
        closure: "main".into(),
        fallback: "bounded std supervisor".into(),
        verified: "2026-12-03".into(),
    }
}

fn consumed() -> Consumed {
    Consumed {
        checksum: Some(SUM.into()),
        commit: Some(COMMIT.into()),
        declared: vec![(
            "fwaste-runtime".into(),
            false,
            vec!["process".into(), "slim-runtime-profile".into()],
        )],
    }
}

/// Evaluate `pins` against inputs where `consumed` is what the build resolves; return the failing condition ids.
fn failing(pins: &[Pin], consumed: Consumed, today: &str) -> Vec<String> {
    let c = move |_: &str, _: &str, _: &str| consumed.clone();
    let registered = |w: &[&str]| w == ["effect", "status"];
    let binaries = |closure: &str| {
        if closure == "ingest" {
            vec!["fwaste-mirror".to_string()]
        } else {
            vec!["fwaste".to_string()]
        }
    };
    let r = evaluate(
        pins,
        &Inputs {
            runtime: vec![("asupersync".into(), vec!["main".into()], "=0.7.0".into())],
            consumed: &c,
            registered: &registered,
            binaries: &binaries,
            today: today.into(),
        },
    );
    assert!(!r.qualified, "never qualified without a record");
    assert!(
        r.conditions
            .iter()
            .any(|c| c.id == "qualified" && c.status == Status::Unproven)
            || pins.is_empty()
    );
    r.conditions
        .iter()
        .filter(|c| c.status == Status::Fail)
        .map(|c| c.id.to_string())
        .collect()
}

#[test]
fn the_repository_matrix_matches_what_the_build_consumes() {
    let t = Instant::now();
    let r = stack_lock::check(&root()).unwrap_or_else(|e| panic!("{e}"));
    // Every structural condition passes; expiry is a date, so a lapsed row is reported, not hidden by this test.
    let failed: Vec<_> = r
        .conditions
        .iter()
        .filter(|c| c.status == Status::Fail && c.id != "expiry")
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    let pins: Vec<&str> = r
        .conditions
        .iter()
        .filter(|c| c.id == "qualified")
        .map(|c| c.pin.as_str())
        .collect();
    assert_eq!(pins, ["asupersync/main", "fsqlite/ingest"]);
    assert!(
        r.conditions
            .iter()
            .filter(|c| c.id == "qualified")
            .all(|c| c.status == Status::Unproven)
    );
    assert!(!r.qualified);
    step(
        "repository_matrix",
        t,
        3,
        &serde_json::to_string(&r).unwrap(),
    );
}

#[test]
fn the_binary_reports_the_matrix_and_refuses_while_unqualified() {
    let t = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-stack-lock", "--root"])
        .arg(root())
        .output()
        .expect("run xtask");
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["qualified"], json!(false));
    // One matrix condition, then seven per pin (version, checksum, commit, features, consumer, expiry, qualified).
    assert_eq!(v["conditions"].as_array().unwrap().len(), 1 + 2 * 7, "{v}");
    let usage = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-stack-lock", "--nope"])
        .output()
        .unwrap();
    assert_eq!(usage.status.code(), Some(2));
    step("binary", t, 3, &String::from_utf8_lossy(&out.stdout));
}

#[test]
fn each_planted_drift_is_reported() {
    let t = Instant::now();
    let today = "2026-12-03";
    assert!(failing(&[pin()], consumed(), today).is_empty());
    let mutate = |f: &dyn Fn(&mut Pin)| {
        let mut p = pin();
        f(&mut p);
        vec![p]
    };
    let cases: Vec<(&str, Vec<Pin>, Consumed, &str, &str)> = vec![
        (
            "version bumped in scope only",
            mutate(&|p| p.version = "=0.7.1".into()),
            consumed(),
            today,
            "version",
        ),
        (
            "checksum moved",
            mutate(&|p| p.checksum = "0".repeat(64)),
            consumed(),
            today,
            "checksum",
        ),
        (
            "Cargo.lock lacks the crate",
            vec![pin()],
            Consumed {
                checksum: None,
                ..consumed()
            },
            today,
            "checksum",
        ),
        (
            "commit is a source read, not the package",
            mutate(&|p| p.commit = "1b6db0c1fa92639d6812220dd546c2e9a2334169".into()),
            consumed(),
            today,
            "commit",
        ),
        (
            "no vcs info",
            vec![pin()],
            Consumed {
                commit: None,
                ..consumed()
            },
            today,
            "commit",
        ),
        (
            "a member enables default features",
            vec![pin()],
            Consumed {
                declared: vec![(
                    "fwaste-runtime".into(),
                    true,
                    vec!["process".into(), "slim-runtime-profile".into()],
                )],
                ..consumed()
            },
            today,
            "features",
        ),
        (
            "a member adds a feature",
            vec![pin()],
            Consumed {
                declared: vec![(
                    "x".into(),
                    false,
                    vec![
                        "process".into(),
                        "slim-runtime-profile".into(),
                        "tls".into(),
                    ],
                )],
                ..consumed()
            },
            today,
            "features",
        ),
        (
            "nobody declares it",
            vec![pin()],
            Consumed {
                declared: vec![],
                ..consumed()
            },
            today,
            "features",
        ),
        (
            "unregistered verb",
            mutate(&|p| p.consumer = "fwaste effect frobnicate <key>".into()),
            consumed(),
            today,
            "consumer",
        ),
        (
            "binary the closure does not build",
            mutate(&|p| p.consumer = "fwaste-mirror import-warc <w>".into()),
            consumed(),
            today,
            "consumer",
        ),
        ("expired", vec![pin()], consumed(), "2027-03-03", "expiry"),
        (
            "verified in the future",
            vec![pin()],
            consumed(),
            "2026-12-02",
            "expiry",
        ),
    ];
    for (what, pins, c, day, want) in cases {
        let f = failing(&pins, c, day);
        assert_eq!(f, [want], "{what}");
    }
    // A missing row for an admitted pin, and a row for a pin nobody admits.
    assert_eq!(failing(&[], consumed(), today), ["consume-row"]);
    let mut stray = pin();
    stray.krate = "tokio".into();
    let f = failing(&[pin(), stray], consumed(), today);
    assert!(f.contains(&"consume-row".to_string()), "{f:?}");
    // A binary consumer passes for the closure that builds it: an ingest row nobody admits fails as extra (and on its
    // version), never on its consumer.
    let mut w = pin();
    w.closure = "ingest".into();
    w.consumer = "fwaste-mirror import-warc <warc>".into();
    let f = failing(&[pin(), w], consumed(), today);
    assert_eq!(f, ["consume-row", "version"], "{f:?}");
    step("planted_drift", t, 0, "");
}

#[test]
fn a_malformed_lock_is_refused_and_lockfile_checksums_are_read() {
    let t = Instant::now();
    let row = std::fs::read_to_string(root().join(stack_lock::LOCK)).unwrap();
    assert_eq!(parse_lock(&row).unwrap().len(), 2);
    let one = "[[pin]]\ncrate = \"a\"\nversion = \"=1.0.0\"\ncommit = \"COMMIT\"\nchecksum = \"SUM\"\n\
               features = { default = false, enable = [] }\nconsumer = \"fwaste x\"\nqualification = \"GATE-SUB-QUAL-01\"\n\
               expires = \"2027-01-01\"\nposture = \"Consume\"\nclosure = \"main\"\nfallback = \"f\"\nverified = \"2026-12-01\"\n"
        .replace("COMMIT", COMMIT)
        .replace("SUM", SUM);
    assert_eq!(parse_lock(&one).unwrap().len(), 1);
    for (what, bad) in [
        ("posture", one.replace("Consume", "Borrow")),
        ("short commit", one.replace(COMMIT, "d6364ac4")),
        ("uppercase checksum", one.replace(SUM, &SUM.to_uppercase())),
        ("date", one.replace("2027-01-01", "2027-1-1")),
        (
            "other gate",
            one.replace("GATE-SUB-QUAL-01", "GATE-SUB-SAFE-01"),
        ),
        (
            "empty fallback",
            one.replace("fallback = \"f\"", "fallback = \" \""),
        ),
        ("unknown field", format!("{one}extra = 1\n")),
        ("twice", format!("{one}{one}")),
    ] {
        assert!(parse_lock(&bad).is_err(), "{what}");
    }
    let lock = "[[package]]\nname = \"a\"\nversion = \"1.0.0\"\nchecksum = \"abc\"\n\n[[package]]\nname = \"a\"\nversion = \"2.0.0\"\n";
    assert_eq!(lock_checksum(lock, "a", "1.0.0").as_deref(), Some("abc"));
    assert_eq!(lock_checksum(lock, "a", "2.0.0"), None);
    assert_eq!(lock_checksum(lock, "b", "1.0.0"), None);
    assert_eq!(stack_lock::today().len(), 10);
    step("malformed_lock", t, 0, "");
}
