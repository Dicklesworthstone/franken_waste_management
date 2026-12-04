//! BD-008: `fwaste gate status --milestone <m> --records <dir> --trust <file>` (plan §50.4) over real Ed25519-signed
//! gate records. Every record is checked offline against the trust file and the register
//! (`fwaste_verify::gates::verify_registered`); a milestone is `closable` only when each of its exit rows has a
//! record that counts. Here every M0 exit row gets a passing record, and M0 is closable; with one of them failing
//! instead, or missing, it is not. A record that mislabels its gate's class is rejected and never counts, and so is
//! every record signed by a key the trust file does not hold.
//!
//! The test lives in xtask because GATE-SCOPE-01 (§46.2) lets only the runner (xtask) and the verifier
//! (fwaste-verify) take `ed25519-dalek`; the CLI never signs. The verb runs in-process through `fwaste_cli::run`,
//! the function the `fwaste` binary calls; the binary's own path (one canonical line on stdout, exit code from the
//! envelope) is covered for `gate status` by `crates/fwaste-cli/tests/gate_status.rs`.
//!
//! Each run logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use ed25519_dalek::{Signer, SigningKey};
use fwaste_core::gates::{GATES, GateDef};
use fwaste_core::time::TxTime;
use fwaste_verify::digest;
use fwaste_verify::gates::{self, LOG, LOG_KIND, RECORD};
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const RUNNER: &str = "gaterun-1";
const SEED: [u8; 32] = [11; 32];
const CHECKOUT: &str = "89abcdef0123456789abcdef0123456789abcdef";
const LOG_BYTES: &[u8] = b"test result: ok. 1 passed; 0 failed\n";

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
        .join("fwaste-gate-status")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn public(seed: [u8; 32]) -> String {
    hex(&SigningKey::from_bytes(&seed).verifying_key().to_bytes())
}

/// M0's exit rows as the register holds them: M0's and Week 1's.
fn m0_exit_rows() -> Vec<&'static GateDef> {
    GATES
        .iter()
        .filter(|g| (g.milestone == "M0" || g.milestone == "Week 1") && g.class == "exit")
        .collect()
}

/// A trust file that authorizes the key of `seed` for the runner, and the registered command of every gate.
fn write_trust(path: &Path, seed: [u8; 32]) -> String {
    let mut commands: Vec<String> = GATES.iter().map(|g| format!("gate:{}", g.id)).collect();
    commands.sort();
    commands.dedup();
    let t = json!({
        "format": gates::TRUST_FORMAT,
        "runners": [{"runner": RUNNER, "key": public(seed), "from": "2026-12-01T00:00:00Z", "until": "2027-06-01T00:00:00Z"}],
        "commands": commands,
    });
    std::fs::write(path, serde_json::to_vec(&t).unwrap()).unwrap();
    path.to_str().unwrap().to_string()
}

/// Sign a record for `gate` as `def` registers it, except `class`, into `dir/<name>/`.
fn record(dir: &Path, name: &str, def: &GateDef, class: &str, result: Value) {
    let body = json!({
        "at": "2027-01-15T08:00:00Z",
        "checkout": CHECKOUT,
        "class": class,
        "closure": digest("cargo_lock", b"the locked closure"),
        "command": format!("gate:{}", def.id),
        "format": gates::RECORD_FORMAT,
        "gate": def.id,
        "inputs": [],
        "log": digest(LOG_KIND, LOG_BYTES),
        "milestone": def.milestone,
        "result": result,
        "rung": def.rung,
        "runner": RUNNER,
        "toolchain": "rustc 1.95.0 (stable) x86_64-unknown-linux-gnu",
    });
    let sig = SigningKey::from_bytes(&SEED).sign(&gates::signing_message(&body).unwrap());
    let rec = json!({
        "attestation": {"alg": "ed25519", "key": public(SEED), "sig": hex(&sig.to_bytes())},
        "body": body,
    });
    let d = dir.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(RECORD), to_canonical_bytes(&rec).unwrap()).unwrap();
    std::fs::write(d.join(LOG), LOG_BYTES).unwrap();
}

/// A records directory with a passing record for every M0 exit row except `skip`, which gets `skipped` instead
/// (no record when `None`).
fn m0_records(dir: &Path, skip: &str, skipped: Option<Value>) {
    std::fs::create_dir_all(dir).unwrap();
    for (i, g) in m0_exit_rows().into_iter().enumerate() {
        let result = if g.id == skip {
            match &skipped {
                Some(r) => r.clone(),
                None => continue,
            }
        } else {
            json!({"kind": "pass"})
        };
        record(
            dir,
            &format!("{i:02}-{}", g.id.to_lowercase()),
            g,
            g.class,
            result,
        );
    }
}

/// `fwaste gate status --milestone <m> --records <dir> --trust <file> --json`, in-process; returns the exit code
/// and the envelope.
fn status(step: &str, milestone: &str, records: &Path, trust: &str) -> (u8, Value) {
    let started = Instant::now();
    let argv: Vec<String> = [
        "gate",
        "status",
        "--milestone",
        milestone,
        "--records",
        records.to_str().unwrap(),
        "--trust",
        trust,
        "--json",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    // The clock the binary reads.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let env = fwaste_cli::run(&argv, TxTime::from_unix_seconds(now));
    let bytes = env
        .to_canonical_bytes()
        .expect("the envelope passes its own check");
    let exit = env.exit.code();
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-REG-01",
            "bead": "BD-008",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste {}", argv.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&bytes)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, serde_json::from_slice(&bytes).unwrap())
}

#[test]
fn a_milestone_is_closable_only_when_every_exit_row_has_a_record_that_counts() {
    let d = fresh("closable");
    let tf = write_trust(&d.0.join("trust.json"), SEED);
    let skip = "GATE-CORE-02";
    assert!(m0_exit_rows().iter().any(|g| g.id == skip));
    assert_eq!(m0_exit_rows().len(), 21, "M0 owes 21 exit gates");

    // Every M0 exit row passes, and one extra record mislabels GATE-SURF-01 as a cap gate.
    let all = d.0.join("all");
    m0_records(&all, "", None);
    let surf = GATES.iter().find(|g| g.id == "GATE-SURF-01").unwrap();
    record(&all, "zz-surf-as-cap", surf, "cap", json!({"kind": "pass"}));
    let (exit, v) = status("closable", "M0", &all, &tf);
    assert_eq!(exit, 0, "{v}");
    let r = &v["result"];
    assert_eq!(r["records_checked"], json!(true));
    assert_eq!(r["exit_rows_with_record"], json!(21), "{r}");
    assert_eq!(r["closable"], json!(true), "{r}");
    let rejected = r["rejected"].as_array().unwrap();
    assert_eq!(rejected.len(), 1, "{r}");
    assert_eq!(rejected[0]["dir"], "zz-surf-as-cap");
    assert!(rejected[0].to_string().contains("cap"), "{r}");
    assert!(r["not_counting"].as_array().unwrap().is_empty(), "{r}");

    // The same records under M1: none of them is an M1 row, so M1 is not closable.
    let (exit, v) = status("m1-not-closable", "M1", &all, &tf);
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["result"]["exit_rows_with_record"], json!(0));
    assert_eq!(v["result"]["closable"], json!(false));

    // One exit row failed: its record verifies but does not count, and M0 is not closable.
    let failed = d.0.join("failed");
    m0_records(
        &failed,
        skip,
        Some(json!({"kind": "fail", "detail": "human next actions over 25%"})),
    );
    let (exit, v) = status("one-failed", "M0", &failed, &tf);
    assert_eq!(exit, 0, "{v}");
    let r = &v["result"];
    assert_eq!(r["exit_rows_with_record"], json!(20), "{r}");
    assert_eq!(r["closable"], json!(false), "{r}");
    let nc = r["not_counting"].as_array().unwrap();
    assert_eq!(nc.len(), 1, "{r}");
    assert_eq!(nc[0]["gate"], skip);
    let core02 = r["gates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["gate"] == skip)
        .unwrap();
    assert_eq!(core02["records"], json!([]));

    // One exit row has no record at all.
    let missing = d.0.join("missing");
    m0_records(&missing, skip, None);
    let (exit, v) = status("one-missing", "M0", &missing, &tf);
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["result"]["exit_rows_with_record"], json!(20));
    assert_eq!(v["result"]["closable"], json!(false));

    // The trust file holds another key: every record is rejected, none counts.
    let stranger = write_trust(&d.0.join("stranger.json"), [12; 32]);
    let (exit, v) = status("untrusted-key", "M0", &all, &stranger);
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["result"]["exit_rows_with_record"], json!(0));
    assert_eq!(v["result"]["rejected"].as_array().unwrap().len(), 22);
    assert_eq!(v["result"]["closable"], json!(false));
}
