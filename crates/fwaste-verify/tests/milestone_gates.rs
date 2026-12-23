//! BD-008 in the verifier: records are held to the gate register (`fwaste_core::gates`), and `fwaste-verify gates`
//! shows which of a milestone's gates have a record that counts.
//!
//! Records are signed with real Ed25519 keys: a runner key the trust file authorizes. Each step logs one ADR-VER-04
//! line (run id from `FWASTE_E2E_RUN_ID`).

use ed25519_dalek::{Signer, SigningKey};
use fwaste_core::gates::GATES;
use fwaste_verify::gates::{self, LOG, LOG_KIND, RECORD, Trust, verify_record, verify_registered};
use fwaste_verify::{VerifyError, digest};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const RUNNER: &str = "gaterun-1";
const SEED: [u8; 32] = [7; 32];
const CHECKOUT: &str = "0123456789abcdef0123456789abcdef01234567";
const LOG_BYTES: &[u8] = b"test result: ok. 3 passed; 0 failed\n";
const COMMANDS: [&str; 6] = [
    "gate:GATE-VERIFY-01",
    "gate:GATE-CORE-01",
    "gate:GATE-CORE-02",
    "gate:GATE-SURF-01",
    "gate:GATE-KILL-01",
    "gate:GATE-STREAM-01",
];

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
        .join("milestone-gates")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn public() -> String {
    hex(&SigningKey::from_bytes(&SEED).verifying_key().to_bytes())
}

fn trust_json() -> Value {
    json!({
        "format": gates::TRUST_FORMAT,
        "runners": [{"runner": RUNNER, "key": public(), "from": "2026-12-01T00:00:00Z", "until": "2027-06-01T00:00:00Z"}],
        "commands": COMMANDS,
    })
}

fn trust() -> Trust {
    Trust::parse(&serde_json::to_vec(&trust_json()).unwrap()).unwrap()
}

/// Sign a record for `gate` with `class`, `rung` and `milestone` into `dir/<name>/`.
fn record(
    dir: &Path,
    name: &str,
    gate: &str,
    class: &str,
    rung: &str,
    milestone: &str,
    result: Value,
) -> PathBuf {
    let body = json!({
        "at": "2027-01-15T08:00:00Z",
        "checkout": CHECKOUT,
        "class": class,
        "closure": digest("cargo_lock", b"the locked closure"),
        "command": format!("gate:{gate}"),
        "format": gates::RECORD_FORMAT,
        "gate": gate,
        "inputs": [],
        "log": digest(LOG_KIND, LOG_BYTES),
        "milestone": milestone,
        "result": result,
        "rung": rung,
        "runner": RUNNER,
        "toolchain": "rustc 1.95.0 (stable) x86_64-unknown-linux-gnu",
    });
    let sig = SigningKey::from_bytes(&SEED).sign(&gates::signing_message(&body).unwrap());
    let rec = json!({
        "attestation": {"alg": "ed25519", "key": public(), "sig": hex(&sig.to_bytes())},
        "body": body,
    });
    let d = dir.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(RECORD), to_canonical_bytes(&rec).unwrap()).unwrap();
    std::fs::write(d.join(LOG), LOG_BYTES).unwrap();
    d
}

fn pass() -> Value {
    json!({"kind": "pass"})
}

fn verify(step: &str, args: &[&str]) -> (i32, Envelope) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .args(args)
        .output()
        .expect("run fwaste-verify");
    let exit = out.status.code().unwrap_or(-1);
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end()).unwrap_or_else(|e| {
        panic!(
            "{step}: not a checked envelope ({e:?}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    assert_eq!(exit, i32::from(env.exit.code()), "{step}");
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-REG-01",
            "bead": "BD-008",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste-verify {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, env)
}

#[test]
fn a_records_class_rung_and_milestone_select_one_register_row() {
    let mut seen = BTreeSet::new();
    for g in GATES {
        assert!(
            seen.insert((g.id, g.class, g.rung, g.milestone)),
            "{} {:?}: two rows share class, rung and milestone",
            g.id,
            g.arm
        );
    }
    assert_eq!(seen.len(), 158);
}

#[test]
fn records_are_held_to_the_gate_register() {
    let d = fresh("register");
    let t = trust();
    // Agreeing with the register: it verifies and counts.
    let ok = record(&d.0, "ok", "GATE-VERIFY-01", "exit", "SC", "M0", pass());
    assert!(
        verify_registered(&ok, "GATE-VERIFY-01", CHECKOUT, &t)
            .unwrap()
            .counts
    );
    // An M1.5 gate's record: the body check used to accept only two-character milestones.
    let m15 = record(&d.0, "m15", "GATE-KILL-01", "exit", "FI", "M1.5", pass());
    assert!(
        verify_registered(&m15, "GATE-KILL-01", CHECKOUT, &t)
            .unwrap()
            .counts
    );
    // Mislabelled: signed by the runner, but the register says otherwise. The plain integrity check accepts it; the
    // registered check does not.
    for (name, gate, class, rung, milestone, needle) in [
        (
            "as-cap",
            "GATE-SURF-01",
            "cap",
            "SC",
            "M0",
            "the record says class cap, rung SC, milestone M0",
        ),
        (
            "wrong-rung",
            "GATE-CORE-01",
            "exit",
            "SC",
            "M0",
            "the register says class exit, rung KA, milestone M0",
        ),
        (
            "early",
            "GATE-STREAM-01",
            "exit",
            "KA",
            "M0",
            "milestone M1",
        ),
    ] {
        let dir = record(&d.0, name, gate, class, rung, milestone, pass());
        assert!(verify_record(&dir, gate, CHECKOUT, &t).is_ok(), "{name}");
        match verify_registered(&dir, gate, CHECKOUT, &t) {
            Err(VerifyError::Refused(r)) => {
                assert_eq!(r.code.code(), "FWASTE-REF-536", "{name}");
                assert!(
                    r.evidence.iter().any(|e| e.contains(needle)),
                    "{name}: {:?}",
                    r.evidence
                );
            }
            other => panic!("{name}: expected REF-536, got {other:?}"),
        }
    }
    // A gate the register does not have.
    let body = json!({"gate": "GATE-NOPE-01", "class": "exit", "rung": "SC", "milestone": "M0"});
    let f = gates::register_findings(body.as_object().unwrap());
    assert_eq!(
        f,
        ["GATE-NOPE-01 is not in the gate register (registries/gates.toml)"]
    );
    // A milestone outside the register's list is a body defect.
    let bad = record(&d.0, "m10", "GATE-VERIFY-01", "exit", "SC", "M10", pass());
    assert!(verify_record(&bad, "GATE-VERIFY-01", CHECKOUT, &t).is_err());

    // The CLI's `record` verb holds records to the register too.
    let tf = write_trust(&d.0);
    let dir = d.0.join("as-cap");
    let (exit, env) = verify(
        "record-mislabelled",
        &[
            "record",
            dir.to_str().unwrap(),
            "--gate",
            "GATE-SURF-01",
            "--checkout",
            CHECKOUT,
            "--trust",
            tf.as_str(),
        ],
    );
    assert_eq!(exit, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
}

fn write_trust(dir: &Path) -> String {
    let p = dir.join("trust.json");
    std::fs::write(&p, serde_json::to_vec(&trust_json()).unwrap()).unwrap();
    p.to_str().unwrap().to_string()
}

/// A record for a register row at a chosen checkout, signed by the runner.
fn record_for(
    records: &Path,
    name: &str,
    gate: &str,
    milestone: &str,
    command: &str,
    checkout: &str,
) {
    let g = fwaste_core::gates::rows(gate)
        .find(|g| g.milestone == milestone)
        .unwrap();
    let dir = record(records, name, gate, g.class, g.rung, g.milestone, pass());
    let mut rec: Value = serde_json::from_slice(&std::fs::read(dir.join(RECORD)).unwrap()).unwrap();
    rec["body"]["checkout"] = json!(checkout);
    rec["body"]["command"] = json!(command);
    let key = SigningKey::from_bytes(&SEED);
    let sig = key.sign(&gates::signing_message(&rec["body"]).unwrap());
    rec["attestation"]["sig"] = json!(hex(&sig.to_bytes()));
    std::fs::write(dir.join(RECORD), to_canonical_bytes(&rec).unwrap()).unwrap();
}

#[test]
fn a_milestone_closes_on_one_checkout_and_never_on_an_empty_list() {
    let d = fresh("candidates");
    let records = d.0.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let m3: Vec<&str> = GATES
        .iter()
        .filter(|g| g.milestone == "M3" && g.class == "exit")
        .map(|g| g.id)
        .collect();
    assert_eq!(m3.len(), 2, "M3 owes two exit gates");
    let mut trust = trust_json();
    trust["commands"] = json!([
        format!("gate:{}", m3[0]),
        format!("gate:{}", m3[1]),
        "ka:KA-WST-61"
    ]);
    let trust = Trust::parse(&serde_json::to_vec(&trust).unwrap()).unwrap();
    let view = |m: &str| gates::gates_view(Some(m), Some((&records, &trust))).unwrap();

    // Plan §55.2: M4 owes no exit gate. It closes on a decision, not on an empty directory.
    let m4 = view("M4");
    assert_eq!(
        (&m4["exit_rows"], &m4["closable"]),
        (&json!(0), &json!(false))
    );
    assert!(m4["needs_decision"].as_str().unwrap().contains("M4"));
    assert_eq!(view("M3")["needs_decision"], Value::Null);
    assert_eq!(view("M3")["closable"], false);

    let (one, two) = ("a".repeat(40), "b".repeat(40));
    let gate = |id: &str| format!("gate:{id}");
    record_for(&records, "first", m3[0], "M3", &gate(m3[0]), &one);
    record_for(
        &records,
        "second-elsewhere",
        m3[1],
        "M3",
        &gate(m3[1]),
        &two,
    );
    let v = view("M3");
    assert_eq!(
        v["exit_rows_with_record"], 2,
        "both rows have a record somewhere"
    );
    assert_eq!(v["closable"], false, "two checkouts were added together");
    assert_eq!(
        v["candidates"],
        json!([
            {"checkout": one, "exit_rows_with_record": 1, "missing": [m3[1]],
             "closure":digest("cargo_lock", b"the locked closure"),"toolchain":"rustc 1.95.0 (stable) x86_64-unknown-linux-gnu","due_exit_rows_with_record":1},
            {"checkout": two, "exit_rows_with_record": 1, "missing": [m3[0]],
             "closure":digest("cargo_lock", b"the locked closure"),"toolchain":"rustc 1.95.0 (stable) x86_64-unknown-linux-gnu","due_exit_rows_with_record":1},
        ])
    );
    // One known answer under the gate's name is not a run of the gate.
    record_for(&records, "ka", m3[1], "M3", "ka:KA-WST-61", &one);
    let v = view("M3");
    assert_eq!(v["closable"], false);
    assert_eq!(v["not_counting"][0]["command"], "ka:KA-WST-61");
    record_for(&records, "second", m3[1], "M3", &gate(m3[1]), &one);
    let v = view("M3");
    assert_eq!(v["closable"], true, "{v}");
    assert_eq!(v["candidates"][0]["missing"], json!([]));
}

#[test]
fn the_gates_view_shows_which_of_a_milestones_exit_gates_have_a_record_that_counts() {
    let d = fresh("view");
    let records = d.0.join("records");
    std::fs::create_dir_all(&records).unwrap();
    record(
        &records,
        "a-verify-01",
        "GATE-VERIFY-01",
        "exit",
        "SC",
        "M0",
        pass(),
    );
    record(
        &records,
        "b-core-01-self",
        "GATE-CORE-01",
        "exit",
        "KA",
        "M0",
        json!({"kind": "pass_self_verified"}),
    );
    record(
        &records,
        "c-core-02-fail",
        "GATE-CORE-02",
        "exit",
        "SC",
        "M0",
        json!({"kind": "fail", "detail": "cap"}),
    );
    record(
        &records,
        "d-surf-01-as-cap",
        "GATE-SURF-01",
        "cap",
        "SC",
        "M0",
        pass(),
    );
    record(
        &records,
        "e-stream-01",
        "GATE-STREAM-01",
        "exit",
        "KA",
        "M1",
        pass(),
    );
    let tf = write_trust(&d.0);
    let trust_file = tf.as_str();
    let r = records.to_str().unwrap();

    // The register alone: M0's rows (with Week 1's), 21 of them exit gates, as the bead generator lists M0's exits.
    let (exit, env) = verify("gates-m0", &["gates", "--milestone", "M0"]);
    assert_eq!(exit, 0);
    let v = env.result.unwrap();
    let m0 = GATES
        .iter()
        .filter(|g| g.milestone == "M0" || g.milestone == "Week 1")
        .count();
    assert_eq!(v["rows"], json!(m0));
    assert_eq!(v["exit_rows"], json!(21));
    assert_eq!(v["due_exit_rows"], 22);
    assert_eq!(v["early_exits"][0]["gate"], "GATE-DATA-03");
    assert_eq!(v["exit_assessment"], "inventory");
    assert_eq!(v["records_checked"], json!(false));
    assert_eq!(v["closable"], json!(false));
    assert!(
        v["gates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["gate"] == "GATE-DATA-01")
    );

    // With records: only the verified, passing, register-matching record counts.
    let (exit, env) = verify(
        "gates-m0-records",
        &[
            "gates",
            "--milestone",
            "M0",
            "--records",
            r,
            "--trust",
            trust_file,
        ],
    );
    assert_eq!(exit, 0);
    let v = env.result.unwrap();
    assert_eq!(v["exit_rows_with_record"], json!(1));
    assert_eq!(v["closable"], json!(false));
    let row = |id: &str| {
        v["gates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["gate"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        row("GATE-VERIFY-01")["records"].as_array().unwrap().len(),
        1
    );
    for id in ["GATE-CORE-01", "GATE-CORE-02", "GATE-SURF-01"] {
        assert_eq!(row(id)["records"], json!([]), "{id}");
    }
    let not_counting: Vec<&str> = v["not_counting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["dir"].as_str().unwrap())
        .collect();
    assert_eq!(not_counting, ["b-core-01-self", "c-core-02-fail"]);
    let rejected = v["rejected"].as_array().unwrap();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["dir"], "d-surf-01-as-cap");
    // The M1 record is not in M0's view, and counts in M1's.
    let (_, env) = verify(
        "gates-m1-records",
        &[
            "gates",
            "--milestone",
            "M1",
            "--records",
            r,
            "--trust",
            trust_file,
        ],
    );
    let v = env.result.unwrap();
    let stream = v["gates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["gate"] == "GATE-STREAM-01")
        .unwrap()
        .clone();
    assert_eq!(stream["records"].as_array().unwrap().len(), 1);

    for (step, args) in [
        ("gates-bad-milestone", vec!["gates", "--milestone", "M9"]),
        ("gates-records-without-trust", vec!["gates", "--records", r]),
        ("gates-unknown-flag", vec!["gates", "--milestones", "M0"]),
    ] {
        let (exit, env) = verify(step, &args);
        assert_eq!(exit, 2, "{step}");
        assert!(env.result.is_none(), "{step}");
    }
}
