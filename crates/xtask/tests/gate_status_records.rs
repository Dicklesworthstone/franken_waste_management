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
    record_with(dir, name, def, class, result, |_| {});
}

fn record_with(
    dir: &Path,
    name: &str,
    def: &GateDef,
    class: &str,
    result: Value,
    edit: impl FnOnce(&mut Value),
) {
    let mut body = json!({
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
    edit(&mut body);
    write_signed(dir, name, &body, SEED);
}

fn write_signed(dir: &Path, name: &str, body: &Value, seed: [u8; 32]) {
    let sig = SigningKey::from_bytes(&seed).sign(&gates::signing_message(body).unwrap());
    let rec = json!({
        "attestation": {"alg": "ed25519", "key": public(seed), "sig": hex(&sig.to_bytes())},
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
    with_selection(step, milestone, records, trust, None)
}

fn with_selection(
    step: &str,
    milestone: &str,
    records: &Path,
    trust: &str,
    selected: Option<&Path>,
) -> (u8, Value) {
    let mut argv: Vec<String> = [
        "gate",
        "status",
        "--milestone",
        milestone,
        "--records",
        records.to_str().unwrap(),
        "--trust",
        trust,
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    if let Some(path) = selected {
        argv.extend(["--selected".to_owned(), path.to_str().unwrap().to_owned()]);
    }
    argv.push("--json".into());
    let env = gate_call(step, &argv);
    let mut verify_args = vec!["gates".to_string()];
    verify_args.extend_from_slice(&argv[2..argv.len() - 1]);
    let (offline, rc) = fwaste_verify::cli(&verify_args);
    assert_eq!(rc, i32::from(env.exit.code()), "{step}");
    assert_eq!(offline.result, env.result, "{step}");
    assert_eq!(offline.refusals, env.refusals, "{step}");
    offline
        .to_canonical_bytes()
        .expect("valid verifier envelope");
    (
        env.exit.code(),
        serde_json::from_slice(&env.to_canonical_bytes().unwrap()).unwrap(),
    )
}

fn gate_call(step: &str, argv: &[String]) -> fwaste_wire::envelope::Envelope {
    let started = Instant::now();
    // The clock the binary reads.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let env = fwaste_cli::run(argv, TxTime::from_unix_seconds(now));
    let bytes = env
        .to_canonical_bytes()
        .expect("the envelope passes its own check");
    let exit = env.exit.code();
    println!(
        "\n{}",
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
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "why":n.why, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    env
}

/// Specify the approved inputs separately, before opening a signed result.
/// The record id then binds that plan to the particular attempt we chose.
fn selected_reply(path: &Path, g: &GateDef, trust: &str, checkout: &str) -> String {
    selected_for(path, g, trust, checkout, SEED)
}

fn selected_for(path: &Path, g: &GateDef, trust: &str, checkout: &str, seed: [u8; 32]) -> String {
    let planned = json!({
        "candidate":{
            "checkout":checkout,"class":"exit","closure":digest("cargo_lock", b"the locked closure"),
            "command":format!("gate:{}",g.id),"format":gates::RECORD_FORMAT,"gate":g.id,
            "inputs":[],"milestone":g.milestone,"rung":g.rung,"runner":RUNNER,
            "toolchain":"rustc 1.95.0 (stable) x86_64-unknown-linux-gnu"
        },
        "key":public(seed),
    });
    let pin = digest("gate_candidate", &to_canonical_bytes(&planned).unwrap());
    let argv = [
        "record",
        path.to_str().unwrap(),
        "--gate",
        g.id,
        "--checkout",
        checkout,
        "--candidate",
        &pin,
        "--trust",
        trust,
        "--as-of",
        "2027-01-25T12:00:00Z",
    ]
    .map(str::to_owned);
    let (reply, exit) = fwaste_verify::cli(&argv);
    assert_eq!(exit, 0, "{reply:?}");
    assert_eq!(reply.result.as_ref().unwrap()["counts"], true);
    String::from_utf8(reply.to_canonical_bytes().unwrap()).unwrap()
}

#[test]
fn the_operator_selects_every_due_exit_including_the_early_deadline() {
    let d = fresh("selected-deadline");
    let trust = write_trust(&d.0.join("trust"), SEED);
    let dir = d.0.join("runs");
    let early = GateDef {
        milestone: "M0",
        ..*GATES.iter().find(|g| g.id == "GATE-DATA-03").unwrap()
    };
    let due: Vec<_> = m0_exit_rows().into_iter().copied().chain([early]).collect();
    assert_eq!(due.len(), 22);
    let mut lines = Vec::new();
    for g in &due {
        record(&dir, g.id, g, "exit", json!({"kind":"pass"}));
        lines.push(selected_reply(&dir.join(g.id), g, &trust, CHECKOUT));
    }
    let check = |step: &str, picked: &[String]| {
        let path = d.0.join(step);
        std::fs::write(&path, picked.join("\n") + "\n").unwrap();
        with_selection(step, "M0", &dir, &trust, Some(&path))
    };
    let (exit, all) = check("all", &lines);
    assert_eq!(exit, 0, "{all}");
    assert_eq!(all["result"]["closable"], true);
    assert_eq!(all["result"]["selection"]["missing"], json!([]));
    assert_eq!(
        all["result"]["selection"]["requested"]
            .as_object()
            .unwrap()
            .len(),
        22
    );
    let reverse: Vec<_> = lines.iter().rev().cloned().collect();
    let (code, ordered) = check("reversed", &reverse);
    assert_eq!(code, 0);
    assert_eq!(ordered["result"], all["result"]);
    // Check each omission individually. The signed directory is still complete.
    for (i, g) in due.iter().enumerate() {
        let mut partial = lines.clone();
        partial.remove(i);
        let (exit, blocked) = check(&format!("omit-{i}"), &partial);
        assert_eq!(exit, 8);
        assert_eq!(blocked["refusals"][0]["code"], "FWASTE-REF-536");
        assert_eq!(blocked["result"]["closable"], false);
        assert_eq!(blocked["result"]["selection"]["missing"], json!([g.id]));
        assert_eq!(blocked["result"]["due_exit_rows_with_record"], 21);
    }
    let away = GATES
        .iter()
        .find(|g| g.milestone == "M3" && g.class == "exit")
        .unwrap();
    record(&dir, away.id, away, "exit", json!({"kind":"pass"}));
    let mut extra = lines.clone();
    extra.push(selected_reply(&dir.join(away.id), away, &trust, CHECKOUT));
    let (rc, rejected) = check("other-milestone", &extra);
    assert_eq!(rc, 8);
    assert_eq!(rejected["result"]["selection"]["outside"], json!([away.id]));
    assert_eq!(rejected["result"]["closable"], false);
    assert_eq!(rejected["result"]["due_exit_rows_with_record"], 22);
    lines.push(lines[0].clone());
    assert_eq!(check("repeat", &lines).0, 2);
    assert_eq!(check("truncated", &["{".into()]).0, 2);
    let (ordinary, inventory) = status("unselected", "M0", &dir, &trust);
    assert_eq!(ordinary, 0);
    assert_eq!(inventory["result"]["closable"], true);
    assert!(inventory["result"].get("selection").is_none());
}

#[test]
fn recheck_the_approved_signer_against_the_supplied_trust_intervals() {
    let d = fresh("selected-keys");
    let dir = d.0.join("runs");
    let second = [36; 32];
    let trust = write_trust(&d.0.join("trust"), SEED);
    let mut policy: Value = serde_json::from_slice(&std::fs::read(&trust).unwrap()).unwrap();
    let mut backup = policy["runners"][0].clone();
    backup["key"] = json!(public(second));
    backup["from"] = json!("2027-01-15T08:00:00Z");
    policy["runners"].as_array_mut().unwrap().push(backup);
    std::fs::write(&trust, policy.to_string()).unwrap();
    let mut gates = GATES
        .iter()
        .filter(|g| g.milestone == "M3" && g.class == "exit");
    let (a, b) = (gates.next().unwrap(), gates.next().unwrap());
    assert!(gates.next().is_none());
    for g in [a, b] {
        record(&dir, g.id, g, "exit", json!({"kind":"pass"}));
    }
    let original = selected_reply(&dir.join(a.id), a, &trust, CHECKOUT);
    let other = selected_reply(&dir.join(b.id), b, &trust, CHECKOUT);
    let signed: Value =
        serde_json::from_slice(&std::fs::read(dir.join(a.id).join(RECORD)).unwrap()).unwrap();
    let alternate = d.0.join("rotated");
    write_signed(&alternate, "new", &signed["body"], second);
    record(&alternate, "same", b, "exit", json!({"kind":"pass"}));
    let new = selected_for(&alternate.join("new"), a, &trust, CHECKOUT, second);
    let test = |name: &str, left: &str, trust: &str| {
        let path = d.0.join(name);
        std::fs::write(&path, format!("{left}\n{other}\n")).unwrap();
        with_selection(name, "M3", &alternate, trust, Some(&path))
    };
    assert_eq!(test("new-authorized", &new, &trust).0, 0);
    let approved = d.0.join("new-authorized");
    let request = [
        "gate",
        "status",
        "--milestone",
        "M3",
        "--records",
        alternate.to_str().unwrap(),
        "--trust",
        &trust,
        "--selected",
        approved.to_str().unwrap(),
        "--plan",
    ]
    .map(str::to_owned);
    let preview = gate_call("review-signed", &request);
    assert!(preview.ok && preview.receipts.is_empty() && preview.plan_digest.is_none());
    let plan = &preview.result.as_ref().unwrap()["plan"];
    assert_eq!(plan["closable"], true);
    assert_eq!(plan["selection_checked"], true);
    assert_eq!(plan["records_checked"], true);
    assert_eq!(plan["due_exit_rows_with_record"], 2);
    let read = &preview.next_actions[0].argv[1..];
    let repeat = gate_call("repeat-signed", read);
    assert!(repeat.ok);
    assert_eq!(repeat.result.unwrap()["closable"], true);
    assert_eq!(test("old-approval", &original, &trust).0, 8);
    // The two signatures cover identical bodies. Supply the correct replacement
    // record id but with approval for the old signer.
    let old: Value = serde_json::from_str(&original).unwrap();
    let mut substituted: Value = serde_json::from_str(&new).unwrap();
    assert_ne!(substituted["plan_digest"], old["plan_digest"]);
    substituted["plan_digest"] = old["plan_digest"].clone();
    let (rc, mismatch) = test("key-substitution", &substituted.to_string(), &trust);
    assert_eq!(rc, 8);
    assert_eq!(mismatch["result"]["selection"]["missing"], json!([a.id]));
    assert_eq!(mismatch["result"]["rejected"], json!([]));
    // The original key is valid up to but excluding the exact instant of the run.
    policy["runners"][0]["until"] = json!("2027-01-15T08:00:00Z");
    let reduced = d.0.join("retired");
    std::fs::write(&reduced, policy.to_string()).unwrap();
    let (rc, expired) = test("expired", &new, reduced.to_str().unwrap());
    assert_eq!(rc, 8);
    assert_eq!(expired["result"]["selection"]["missing"], json!([b.id]));
    assert_eq!(expired["result"]["rejected"][0]["dir"], "same");
    assert_eq!(expired["result"]["due_exit_rows_with_record"], 1);
    // Change the contents at the original path after preview. Both paths
    // must withhold the invalid signature and report which exit is missing.
    std::fs::write(&trust, policy.to_string()).unwrap();
    for (step, args) in [
        ("review-retired", request.as_slice()),
        ("repeat-retired", read),
    ] {
        let failure = gate_call(step, args);
        assert_eq!(failure.exit.code(), 8);
        assert_eq!(failure.refusals[0].code, "FWASTE-REF-536");
        assert_eq!(failure.result.as_ref(), Some(&expired["result"]));
        assert!(failure.receipts.is_empty() && failure.plan_digest.is_none());
    }
}

#[test]
fn a_selection_is_bound_to_the_plan_the_attempt_and_the_full_rerun_history() {
    let d = fresh("selected-runs");
    let trust = write_trust(&d.0.join("trust"), SEED);
    let dir = d.0.join("history");
    let gates: Vec<_> = GATES
        .iter()
        .filter(|g| g.class == "exit" && g.milestone == "M3")
        .collect();
    assert_eq!(gates.len(), 2);
    let (a, b) = (gates[0], gates[1]);
    let pass = json!({"kind":"pass"});
    for g in [a, b] {
        record(&dir, g.id, g, "exit", pass.clone());
    }
    let left = selected_reply(&dir.join(a.id), a, &trust, CHECKOUT);
    let right = selected_reply(&dir.join(b.id), b, &trust, CHECKOUT);
    let check = |step: &str, directory: &Path, first: &str, second: &str, expected: u8| {
        let path = d.0.join(format!("pick-{step}"));
        std::fs::write(&path, format!("{first}\n{second}\n")).unwrap();
        let (rc, answer) = with_selection(step, "M3", directory, &trust, Some(&path));
        assert_eq!(rc, expected, "{step}: {answer}");
        if expected == 8 {
            assert_eq!(answer["refusals"][0]["code"], "FWASTE-REF-536");
            assert_eq!(answer["result"]["closable"], false);
        }
        answer["result"].clone()
    };
    let before = check("pass", &dir, &left, &right, 0);
    assert_eq!(before["closable"], true);
    for (n, (pointer, replacement)) in [
        (
            "/plan_digest",
            json!(digest("gate_candidate", b"foreign plan")),
        ),
        ("/result/result/kind", json!("fail")),
        ("/result/inputs", json!([digest("manifest", b"new")])),
        (
            "/result/record",
            json!(digest("gate_record", b"substitute")),
        ),
        ("/result/counts", json!(false)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut edited: Value = serde_json::from_str(&left).unwrap();
        *edited.pointer_mut(pointer).unwrap() = replacement;
        let r = check(&format!("edited-{n}"), &dir, &edited.to_string(), &right, 8);
        assert_eq!(r["selection"]["missing"], json!([a.id]));
    }
    let mut unpinned: Value = serde_json::from_str(&left).unwrap();
    unpinned["plan_digest"] = Value::Null;
    check("no-plan", &dir, &unpinned.to_string(), &right, 2);
    let mut wrong_command: Value = serde_json::from_str(&left).unwrap();
    wrong_command["result"]["command"] = json!("e2e:bd-200");
    check("partial-run", &dir, &wrong_command.to_string(), &right, 2);
    // This replacement is a genuine signed success for exactly the same plan.
    let replaced = d.0.join("replaced");
    record_with(&replaced, "earlier", a, "exit", pass.clone(), |v| {
        v["at"] = json!("2027-01-14T08:00:00Z")
    });
    record(&replaced, "unchanged", b, "exit", pass.clone());
    assert_eq!(
        status("older-unselected", "M3", &replaced, &trust).1["result"]["closable"],
        true
    );
    let old = check("substituted", &replaced, &left, &right, 8);
    assert_eq!(old["selection"]["missing"], json!([a.id]));
    let alternative = "b".repeat(40);
    record_with(&dir, "other-build", a, "exit", pass.clone(), |v| {
        v["checkout"] = json!(alternative)
    });
    let mixed = selected_reply(&dir.join("other-build"), a, &trust, &alternative);
    let rejected = check("mixed", &dir, &mixed, &right, 8);
    assert_eq!(rejected["selection"]["missing"], json!([]));
    assert_eq!(rejected["due_exit_rows_with_record"], 2);
    check("unrelated-build", &dir, &left, &right, 0);
    record_with(&dir, "input-change", a, "exit", pass.clone(), |v| {
        v["at"] = json!("2027-01-16T08:00:00Z");
        v["inputs"] = json!([digest("manifest", b"different")]);
    });
    let changed = check("changed-input", &dir, &left, &right, 8);
    assert!(
        changed["not_counting"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["dir"] == "input-change"
                && r["why"] == "different candidate from the selected plan")
    );
    record_with(&dir, "new-pass", a, "exit", pass.clone(), |v| {
        v["at"] = json!("2027-01-17T08:00:00Z")
    });
    let new = selected_reply(&dir.join("new-pass"), a, &trust, CHECKOUT);
    check("approved-again", &dir, &new, &right, 0);
    let fail = json!({"kind":"fail","detail":"later failure"});
    record_with(&dir, "tie", a, "exit", fail.clone(), |v| {
        v["at"] = json!("2027-01-17T08:00:00Z")
    });
    check("tie-failure", &dir, &new, &right, 8);
    record_with(&dir, "next", a, "exit", fail, |v| {
        v["at"] = json!("2027-01-18T08:00:00Z")
    });
    check("later-failure", &dir, &new, &right, 8);
    record_with(&dir, "recovered", a, "exit", pass, |v| {
        v["at"] = json!("2027-01-19T08:00:00Z")
    });
    let recovered = selected_reply(&dir.join("recovered"), a, &trust, CHECKOUT);
    check("recovered", &dir, &recovered, &right, 0);
    // A malformed attempt cannot be silently dropped in selection mode.
    std::fs::write(dir.join("next").join(LOG), b"wrong log").unwrap();
    let damaged = check("tamper", &dir, &recovered, &right, 8);
    assert_eq!(damaged["rejected"].as_array().unwrap().len(), 1);
}

#[test]
fn a_milestone_is_closable_only_when_every_exit_row_has_a_record_that_counts() {
    let d = fresh("closable");
    let tf = write_trust(&d.0.join("trust.json"), SEED);
    let skip = "GATE-CORE-02";
    assert!(m0_exit_rows().iter().any(|g| g.id == skip));
    assert_eq!(m0_exit_rows().len(), 21, "§51 lists 21 nominal M0 exits");

    let dialect = GateDef {
        milestone: "M0",
        ..*GATES.iter().find(|g| g.id == "GATE-DATA-03").unwrap()
    };
    let nominal = d.0.join("nominal");
    m0_records(&nominal, "", None);
    let (exit, v) = status("only-early-missing", "M0", &nominal, &tf);
    assert_eq!(exit, 0);
    let r = &v["result"];
    assert_eq!(r["exit_rows_with_record"], 21);
    assert_eq!(r["due_exit_rows"], 22);
    assert_eq!(r["due_exit_rows_with_record"], 21);
    assert_eq!(r["candidates"][0]["missing"], json!(["GATE-DATA-03"]));
    assert_eq!(r["closable"], false);
    assert_eq!(r["exit_assessment"], "incomplete");
    record_with(
        &nominal,
        "different-checkout",
        &dialect,
        "exit",
        json!({"kind":"pass"}),
        |b| b["checkout"] = json!("b".repeat(40)),
    );
    let (exit, v) = status("early-elsewhere", "M0", &nominal, &tf);
    assert_eq!(exit, 0);
    assert_eq!(v["result"]["due_exit_rows_with_record"], 22);
    assert_eq!(v["result"]["closable"], false);

    // Every M0 exit row passes, and one extra record mislabels GATE-SURF-01 as a cap gate.
    let all = d.0.join("all");
    m0_records(&all, "", None);
    record(&all, "early", &dialect, "exit", json!({"kind":"pass"}));
    let surf = GATES.iter().find(|g| g.id == "GATE-SURF-01").unwrap();
    record(&all, "zz-surf-as-cap", surf, "cap", json!({"kind": "pass"}));
    let (exit, v) = status("closable", "M0", &all, &tf);
    assert_eq!(exit, 0, "{v}");
    let r = &v["result"];
    assert_eq!(r["records_checked"], json!(true));
    assert_eq!(r["exit_rows_with_record"], json!(21), "{r}");
    assert_eq!(r["due_exit_rows_with_record"], 22);
    assert_eq!(r["exit_assessment"], "complete");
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
    assert_eq!(v["result"]["due_exit_rows"], 46);
    assert_eq!(v["result"]["closable"], json!(false));

    // One exit row failed: its record verifies but does not count, and M0 is not closable.
    let failed = d.0.join("failed");
    m0_records(
        &failed,
        skip,
        Some(json!({"kind": "fail", "detail": "human next actions over 25%"})),
    );
    record(&failed, "early", &dialect, "exit", json!({"kind":"pass"}));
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
    record(&missing, "early", &dialect, "exit", json!({"kind":"pass"}));
    let (exit, v) = status("one-missing", "M0", &missing, &tf);
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["result"]["exit_rows_with_record"], json!(20));
    assert_eq!(v["result"]["closable"], json!(false));

    // The trust file holds another key: every record is rejected, none counts.
    let stranger = write_trust(&d.0.join("stranger.json"), [12; 32]);
    let (exit, v) = status("untrusted-key", "M0", &all, &stranger);
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["result"]["exit_rows_with_record"], json!(0));
    let rejected = v["result"]["rejected"].as_array().unwrap();
    assert_eq!(rejected.iter().filter(|r| r["dir"] != "early").count(), 22);
    assert_eq!(rejected.len(), 23);
    assert_eq!(v["result"]["due_exit_rows_with_record"], 0);
    assert_eq!(v["result"]["closable"], json!(false));
}

#[test]
fn both_m1_deadlines_are_extra_and_do_not_authorize_the_later_runs() {
    let d = fresh("m1");
    let tf = write_trust(&d.0.join("trust.json"), SEED);
    let dir = d.0.join("records");
    std::fs::create_dir_all(&dir).unwrap();
    let read = |step: &str, m: &str| {
        let (rc, v) = status(step, m, &dir, &tf);
        assert_eq!(rc, 0);
        assert_eq!(v["result"]["rejected"], json!([]));
        v["result"].clone()
    };
    let empty = read("m1-empty", "M1");
    assert_eq!(empty["exit_assessment"], "incomplete");
    assert_eq!(empty["records_checked"], true);
    assert_eq!(empty["candidates"], json!([]));
    assert_eq!(empty["closable"], false);
    for g in GATES
        .iter()
        .filter(|g| g.class == "exit" && g.milestone == "M1")
    {
        record(&dir, g.id, g, g.class, json!({"kind":"pass"}));
    }
    let rows = read("m1-nominal", "M1");
    assert_eq!(rows["exit_rows_with_record"], 44);
    assert_eq!(rows["due_exit_rows"], 46);
    assert_eq!(
        rows["candidates"][0]["missing"],
        json!(["GATE-CLOSE-01", "GATE-WALL-01"])
    );
    assert_eq!(rows["closable"], false);
    let early = |gate: &str| GateDef {
        milestone: "M1",
        ..*GATES.iter().find(|g| g.id == gate).unwrap()
    };
    record(
        &dir,
        "early-close",
        &early("GATE-CLOSE-01"),
        "exit",
        json!({"kind":"pass"}),
    );
    let partial = read("m1-without-wall", "M1");
    assert_eq!(partial["candidates"][0]["missing"], json!(["GATE-WALL-01"]));
    assert_eq!(partial["closable"], false);
    record(
        &dir,
        "early-wall",
        &early("GATE-WALL-01"),
        "exit",
        json!({"kind":"pass"}),
    );
    let complete = read("m1-due", "M1");
    assert_eq!(complete["due_exit_rows_with_record"], 46);
    assert_eq!(complete["closable"], true);
    assert_eq!(read("m1-must-rerun", "M1.5")["exit_rows_with_record"], 0);
    assert_eq!(read("m1-not-m0", "M0")["due_exit_rows_with_record"], 0);
}

#[test]
fn a_later_failure_supersedes_a_pass_only_on_the_same_build() {
    // M3 has just two exit rows. Hold the commit fixed in every case.
    let d = fresh("rerun");
    let tf = write_trust(&d.0.join("trust.json"), SEED);
    let dir = d.0.join("records");
    let rows: Vec<_> = GATES
        .iter()
        .filter(|g| g.class == "exit" && g.milestone == "M3")
        .collect();
    assert_eq!(rows.len(), 2);
    let (a, b) = (rows[0], rows[1]);
    let check = |step: &str, expected: bool| {
        let (rc, v) = status(step, "M3", &dir, &tf);
        assert_eq!(rc, 0);
        let r = &v["result"];
        assert_eq!(r["rejected"], json!([]));
        assert_eq!(r["closable"], expected, "{step}: {r}");
        r.clone()
    };
    let pass = json!({"kind":"pass"});
    let fail = json!({"kind":"fail","detail":"synthetic test failure"});
    record(&dir, "one", a, "exit", pass.clone());
    for (key, value) in [
        ("closure", digest("cargo_lock", b"different dependency set")),
        ("toolchain", "a different compiler".to_string()),
    ] {
        record_with(&dir, key, b, "exit", pass.clone(), |r| {
            r[key] = json!(value)
        });
    }
    let split = check("m3-split", false);
    assert_eq!(split["candidates"].as_array().unwrap().len(), 3);
    assert_eq!(split["exit_rows_with_record"], 2);
    record(&dir, "two", b, "exit", pass.clone());
    check("m3-same-build", true);
    // Deliberately sort the later failure first and the older success last.
    let at = |name: &str, second: u8, result: Value| {
        record_with(&dir, name, a, "exit", result, |r| {
            r["at"] = json!(format!("2027-01-15T08:00:{second:02}Z"))
        });
    };
    at("a-fail", 2, fail.clone());
    at("zz-pass", 1, pass.clone());
    let stale = check("m3-superseded", false);
    assert_eq!(stale["not_counting"].as_array().unwrap().len(), 3);
    assert_eq!(stale["exit_rows_with_record"], 1);
    at("tied", 2, pass.clone());
    check("m3-equal-time", false);
    at("repaired", 3, pass.clone());
    check("m3-repaired", true);
    record_with(&dir, "foreign", a, "exit", fail, |r| {
        r["closure"] = json!(digest("cargo_lock", b"unrelated build"));
        r["at"] = json!("2027-01-15T08:00:04Z");
    });
    check("m3-other-failure", true);
    at("self", 5, json!({"kind":"pass_self_verified"}));
    check("m3-self", false);
    at("real", 6, pass);
    check("m3-verified", true);
    at(
        "pending",
        7,
        json!({"kind":"pending","reason":"FWASTE-REF-536"}),
    );
    check("m3-pending", false);
}
