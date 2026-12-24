//! Signed verifier vectors for BD-017. These tests exercise the reader, not the runtime.
//! Only the independent runner can produce admission evidence for the product checkout.
use ed25519_dalek::{Signer, SigningKey};
use fwaste_verify::{digest, gates};
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use xtask::gaterun::INPUT_KIND;

const GATE: &str = "GATE-SUB-ADMIT-01";
const CMD: &str = "e2e:bd-017-admit";
const CASES: &str = "tests/e2e/gate-sub-admit-01/cases.txt";

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=admission-test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

struct TestTree(PathBuf);
impl Drop for TestTree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tree() -> TestTree {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "admission-{}-{}",
        std::process::id(),
        std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()
    ));
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let copy = |path: &str| {
        let dest = repo.join(path);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(src.join(path), dest).unwrap();
    };
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "ingest/Cargo.toml",
        "ingest/Cargo.lock",
        "registries/scope.toml",
        "crates/fwaste-runtime/src/lib.rs",
        "crates/fwaste-cli/src/main.rs",
        CASES,
    ] {
        copy(path);
    }
    // Parse the whole workspace document. Value::from_str expects an inline TOML value.
    let text = std::fs::read_to_string(src.join("Cargo.toml")).unwrap();
    let manifest: toml::Value = toml::from_str(&text).unwrap();
    for member in manifest["workspace"]["members"].as_array().unwrap() {
        copy(&format!("{}/Cargo.toml", member.as_str().unwrap()));
    }
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "Verifier test inputs"]);
    TestTree(root)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn offline_admission_requires_the_selected_complete_run_on_clean_sources() {
    let scratch = tree();
    let dir = scratch.0.join("record");
    let root = scratch.0.join("repo");
    std::fs::create_dir(&dir).unwrap();
    let revision = git(&root, &["rev-parse", "HEAD"]);
    let signing = SigningKey::from_bytes(&[31; 32]);
    let key = hex(&signing.verifying_key().to_bytes());
    let trust = scratch.0.join("test-trust.json");
    let write_policy = |until: &str| {
        std::fs::write(&trust, json!({"format":gates::TRUST_FORMAT,"commands":[CMD,"e2e:other"],
            "runners":[{"runner":"test-runner","key":key,"from":"2026-01-01T00:00:00Z","until":until}]}).to_string()).unwrap();
    };
    write_policy("2027-01-01T00:00:00Z");
    let input = digest(
        INPUT_KIND,
        &std::fs::read(root.join("ingest/Cargo.lock")).unwrap(),
    );
    let reg = digest("gate_commands", b"BD-017 test policy");
    let files = json!({"registration":reg,"files":[["ingest/Cargo.lock",input]]});
    let manifest = digest("gate_input_manifest", &to_canonical_bytes(&files).unwrap());
    let prefix =
        format!("input ingest/Cargo.lock {input}\nregistration {reg}\nmanifest {manifest}\n");
    let mut inputs = [input, manifest];
    inputs.sort();
    let candidate = json!({
        "format":gates::RECORD_FORMAT, "runner":"test-runner", "command":CMD, "gate":GATE,
        "class":"cap", "rung":"FI", "milestone":"M0", "inputs":inputs, "checkout":revision,
        "toolchain":"rustc 1.100.1; host x86_64-unknown-linux-gnu; cargo 1.100.1",
        "closure":digest("cargo_lock",&std::fs::read(root.join("Cargo.lock")).unwrap()),
    });
    let pin = |plan: &Value| gates::candidate_digest(plan.as_object().unwrap(), &key).unwrap();
    let approved = pin(&candidate);
    let step = json!({
        "log":"ADR-VER-04", "gate":GATE, "bead":"BD-017", "step":"runtime-tests",
        "command":"python3 -I tests/e2e/gate-sub-admit-01/admission.py",
        "run_id":format!("e2e-bd-017-admit-{}-42",&revision[..12]), "duration_ms":82,
        "exit_code":0, "refusal_codes":[], "next_actions":[],
        "envelope_digest":format!("sha256:{:x}",Sha256::digest(std::fs::read(root.join(CASES)).unwrap())),
    });
    let original = format!("{prefix}{step}\n");
    let sign = |plan: &Value, log: &str, result: Value| {
        let mut body = plan.clone();
        body["at"] = json!("2026-07-01T00:00:00Z");
        body["log"] = json!(digest(gates::LOG_KIND, log.as_bytes()));
        body["result"] = result;
        let sig = signing.sign(&gates::signing_message(&body).unwrap());
        let record = json!({"body":body,"attestation":{"alg":gates::ALG,"key":key,"sig":hex(&sig.to_bytes())}});
        std::fs::write(dir.join(gates::LOG), log).unwrap();
        std::fs::write(
            dir.join(gates::RECORD),
            to_canonical_bytes(&record).unwrap(),
        )
        .unwrap();
    };
    let invoke = |id: &str, code: i32| {
        let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["check-stack-use", "--root"])
            .arg(&root)
            .arg("--record")
            .arg(&dir)
            .arg("--trust")
            .arg(&trust)
            .args(["--candidate", id])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        if code == 8 {
            assert_eq!(v["refusals"][0]["code"], "FWASTE-REF-536", "{v}");
            assert_eq!(v["refusals"][0]["next"], v["next_actions"][0]);
        }
        v
    };
    let pass = json!({"kind":"pass"});
    sign(&candidate, &original, pass.clone());
    let report = invoke(&approved, 0);
    assert_eq!(report["admitted"], true);
    let rows = report["conditions"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    let record_id = digest(
        gates::RECORD_KIND,
        &std::fs::read(dir.join(gates::RECORD)).unwrap(),
    );
    for (row, id) in rows.iter().zip([
        "one-runtime-package-id",
        "cx-call-site-reached",
        "one-durable-event-through-retry",
        "native-timeout-and-reap",
        "exact-retry-after-lost-ack",
        "lab-determinism",
    ]) {
        assert_eq!(row["id"], id);
        assert_eq!(row["status"], "pass", "{row}");
        if !matches!(id, "one-runtime-package-id" | "cx-call-site-reached") {
            assert!(row["detail"].as_str().unwrap().contains(&record_id));
        }
    }
    invoke(&digest("gate_candidate", b"another plan"), 8);
    invoke("invalid", 2);
    write_policy("2026-04-01T00:00:00Z");
    invoke(&approved, 8);
    write_policy("2027-01-01T00:00:00Z");
    std::fs::write(dir.join(gates::LOG), format!("{original}\n")).unwrap();
    invoke(&approved, 8);

    for (field, value) in [
        ("step", json!("other")),
        ("bead", json!("BD-018")),
        ("exit_code", json!(3)),
        ("gate", json!("GATE-SUB-STABLE-01")),
        ("run_id", json!("earlier")),
        ("command", json!("cargo test")),
        (
            "envelope_digest",
            json!(format!("sha256:{}", "0".repeat(64))),
        ),
        (
            "envelope_digest",
            json!(format!("sha256:{:x}", Sha256::digest(b"one_test\n"))),
        ),
    ] {
        let mut row = step.clone();
        row[field] = value;
        sign(&candidate, &format!("{prefix}{row}\n"), pass.clone());
        invoke(&approved, 8);
    }
    for log in [
        prefix.clone(),
        format!("{original}{step}\n"),
        original.replace("ingest/Cargo.lock", "other/Cargo.lock"),
    ] {
        sign(&candidate, &log, pass.clone());
        invoke(&approved, 8);
    }
    // Even approving the other plan cannot turn a different command or lock into this gate.
    for (field, value) in [
        ("command", json!("e2e:other")),
        ("closure", json!(digest("cargo_lock", b"other"))),
        ("checkout", json!("b".repeat(40))),
        ("inputs", json!([])),
    ] {
        let mut other = candidate.clone();
        other[field] = value;
        sign(&other, &original, pass.clone());
        invoke(&pin(&other), 8);
    }
    sign(
        &candidate,
        &original,
        json!({"kind":"fail","detail":"test failure"}),
    );
    let failed = invoke(&approved, 3);
    assert_eq!(failed["admitted"], false);
    assert_eq!(
        failed["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["status"] == "unproven")
            .count(),
        4
    );
    sign(&candidate, &original, pass);
    std::fs::write(root.join("ingest/Cargo.lock"), "changed\n").unwrap();
    invoke(&approved, 8);
    git(&root, &["add", "ingest/Cargo.lock"]);
    git(&root, &["commit", "-q", "-m", "Another checkout"]);
    invoke(&approved, 8);
}
