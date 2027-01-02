//! GATE-VERIFY-02 (BD-022): `fwaste-verify beads audit` lists every closed bead without evidence that counts, and
//! refuses with FWASTE-REF-537; a self-written PASS is recorded as `pass_self_verified` and not counted (PM-8).
//!
//! - The repository's own tracker export: every closure so far stands on its bootstrap bundle, each checked against
//!   its manifest. This test is ignored by default, because rch does not sync `.beads/` to build workers.
//! - Then a planted tracker: one bead per way a closure can stand or fail, with real bundles and records signed by
//!   real Ed25519 keys (a runner key the trust file authorizes, and an author key it does not).
//!
//! Each step logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use ed25519_dalek::{Signer, SigningKey};
use fwaste_verify::beads::{self, Audit, BOOTSTRAP_CLAUSE, Records, Standing, audit};
use fwaste_verify::gates::{self, LOG, LOG_KIND, RECORD, RECORD_KIND, Trust};
use fwaste_verify::{VerifyError, digest};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Envelope, NextActionKind};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[path = "beads_audit/bootstrap.rs"]
mod bootstrap;
#[path = "beads_audit/history.rs"]
mod history;
#[path = "beads_audit/links.rs"]
mod links;
#[path = "beads_audit/scenarios.rs"]
mod scenarios;
#[path = "beads_audit/selection.rs"]
mod selection;

const RUNNER: &str = "gaterun-1";
const RUNNER_SEED: [u8; 32] = [7; 32];
const AUTHOR_SEED: [u8; 32] = [9; 32];
const CHECKOUT: &str = "0123456789abcdef0123456789abcdef01234567";
const LOG_BYTES: &[u8] = b"test result: ok. 3 passed; 0 failed\n";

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
        .join("beads-audit")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Run `fwaste-verify args…`; return its exit and its checked envelope, and log one ADR-VER-04 line.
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
            "gate": "GATE-VERIFY-02",
            "bead": "BD-022",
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

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Ignored by default: it reads `.beads/issues.jsonl`, and rch never syncs `.beads/` to build workers (it is in rch's
/// transfer excludes). Where the checkout has the export: `cargo test -p fwaste-verify --test beads_audit -- --ignored`.
#[test]
#[ignore = "reads .beads/issues.jsonl, which rch does not sync to build workers"]
fn the_repositorys_closures_stand_on_their_bootstrap_bundles() {
    let issues = root().join(".beads/issues.jsonl");
    let a = audit(&issues, &root(), None).unwrap();
    assert!(a.beads > 150, "{} beads", a.beads);
    assert!(a.closed.len() >= 6, "{} closed", a.closed.len());
    let bad: Vec<String> = a
        .unsupported()
        .iter()
        .map(|x| format!("{} {:?}", x.id, x.standing))
        .collect();
    assert!(bad.is_empty(), "unsupported closures:\n{}", bad.join("\n"));
    for x in &a.closed {
        if let Standing::Bootstrap {
            bundle, revision, ..
        } = &x.standing
        {
            assert_eq!(
                bundle,
                &format!("evidence/bootstrap/{}/", x.plan_id.as_deref().unwrap())
            );
            assert!(revision.is_some(), "{bundle} names no revision");
        }
    }
    let (exit, env) = verify(
        "repository-audit",
        &["beads", "audit", s(&issues), "--root", s(&root())],
    );
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    assert_eq!(r["report"], "beads_audit");
    assert_eq!(r["closed"], json!(a.closed.len()));
    assert_eq!(r["unsupported"], json!([]));
    println!("awaiting a GateRecord: {}", r["awaiting_gate_record"]);
}

// ---- The planted tracker. ----

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn public(seed: [u8; 32]) -> String {
    hex(&SigningKey::from_bytes(&seed).verifying_key().to_bytes())
}

const COMMANDS: [&str; 7] = [
    "gate:GATE-VERIFY-01",
    "gate:GATE-VERIFY-02",
    "gate:GATE-SUB-QUAL-01",
    "gate:GATE-SUB-SAFE-01",
    "gate:GATE-DECIDE-01",
    "ka:KA-WST-61",
    "ka:KA-WST-62",
];

fn trust() -> Trust {
    let t = json!({
        "format": gates::TRUST_FORMAT,
        "runners": [{"runner": RUNNER, "key": public(RUNNER_SEED), "from": "2026-12-01T00:00:00Z", "until": "2027-06-01T00:00:00Z"}],
        "commands": COMMANDS,
    });
    Trust::parse(&serde_json::to_vec(&t).unwrap()).unwrap()
}

/// Write a record signed with `seed` into `records/<name>/`; return its id.
/// A record on the requested gate's M0 or day-one row.
fn record(
    records: &Path,
    name: &str,
    gate: &str,
    command: &str,
    result: Value,
    seed: [u8; 32],
) -> String {
    let when = (CHECKOUT, "2027-01-15T08:00:00Z");
    record_at(records, name, gate, command, result, seed, when)
}

fn record_at(
    records: &Path,
    name: &str,
    gate: &str,
    command: &str,
    result: Value,
    seed: [u8; 32],
    (checkout, at): (&str, &str),
) -> String {
    let milestone = if gate == "GATE-DATA-01" {
        "Week 1"
    } else {
        "M0"
    };
    let row = fwaste_core::gates::rows(gate)
        .find(|g| g.milestone == milestone)
        .unwrap_or_else(|| panic!("{gate} has no {milestone} row"));
    let body = json!({
        "at": at,
        "checkout": checkout,
        "class": row.class,
        "closure": digest("cargo_lock", b"the locked closure"),
        "command": command,
        "format": gates::RECORD_FORMAT,
        "gate": gate,
        "inputs": [],
        "log": digest(LOG_KIND, LOG_BYTES),
        "milestone": milestone,
        "result": result,
        "rung": row.rung,
        "runner": RUNNER,
        "toolchain": "rustc 1.95.0 (stable) x86_64-unknown-linux-gnu",
    });
    signed(records, name, body, seed)
}

fn signed(records: &Path, name: &str, body: Value, seed: [u8; 32]) -> String {
    signed_with_log(records, name, body, seed, LOG_BYTES)
}

fn signed_with_log(records: &Path, name: &str, body: Value, seed: [u8; 32], log: &[u8]) -> String {
    let sig = SigningKey::from_bytes(&seed).sign(&gates::signing_message(&body).unwrap());
    let rec = json!({
        "attestation": {"alg": "ed25519", "key": public(seed), "sig": hex(&sig.to_bytes())},
        "body": body,
    });
    let dir = records.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let bytes = to_canonical_bytes(&rec).unwrap();
    std::fs::write(dir.join(RECORD), &bytes).unwrap();
    std::fs::write(dir.join(LOG), log).unwrap();
    digest(RECORD_KIND, &bytes)
}

/// Write a bootstrap bundle for `bd` with `files`, and its manifest over `listed` (default: all of them).
fn bundle(root: &Path, bd: &str, files: &[(&str, String)], listed: Option<&[&str]>) {
    let dir = root.join("evidence/bootstrap").join(bd);
    std::fs::create_dir_all(&dir).unwrap();
    let mut manifest = String::new();
    for (name, body) in files {
        std::fs::write(dir.join(name), body).unwrap();
    }
    let names: Vec<&str> = match listed {
        Some(l) => l.to_vec(),
        None => files.iter().map(|(n, _)| *n).collect(),
    };
    for name in names {
        let bytes = std::fs::read(dir.join(name)).unwrap_or_default();
        manifest.push_str(&format!("{:x}  {name}\n", Sha256::digest(&bytes)));
    }
    std::fs::write(dir.join("MANIFEST.sha256"), manifest).unwrap();
}

/// Use the archived command, revision and real ADR-VER-04 rows. The planted
/// tracker and its shortened manifests are controls, never independent runs.
fn archived(bd: &str) -> [(&'static str, String); 3] {
    let dir = root().join(beads::BOOTSTRAP_DIR).join(bd);
    beads::BUNDLE_REQUIRED.map(|name| (name, std::fs::read_to_string(dir.join(name)).unwrap()))
}

fn bead(
    id: &str,
    title: &str,
    status: &str,
    gates: &str,
    bootstrap: bool,
    reason: &str,
    parent: Option<&str>,
) -> Value {
    let clause = if bootstrap {
        format!("\n\n{BOOTSTRAP_CLAUSE} as amended).** This bead may close on a bundle.")
    } else {
        String::new()
    };
    let mut b = json!({
        "id": id,
        "title": title,
        "status": status,
        "issue_type": "task",
        "description": format!("**Plan ID:** x\n\n## Done when (closing evidence)\n{gates}{clause}\n\n## Why\n- GATE-NOT-THIS-01 is named elsewhere\n"),
    });
    if !reason.is_empty() {
        b["close_reason"] = json!(reason);
    }
    if let Some(p) = parent {
        b["dependencies"] = json!([{"issue_id": id, "depends_on_id": p, "type": "parent-child"}]);
    }
    b
}

struct Planted {
    _dir: Scratch,
    root: PathBuf,
    issues: PathBuf,
    records: PathBuf,
    trust_file: PathBuf,
}

fn planted() -> Planted {
    let dir = fresh("planted");
    let root = dir.0.clone();
    let records = root.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let pass = record(
        &records,
        "pass",
        "GATE-VERIFY-02",
        "gate:GATE-VERIFY-02",
        json!({"kind": "pass"}),
        RUNNER_SEED,
    );
    // These independent controls must not supersede the passing run above.
    // Conflicting outcomes on the same build are exercised in history.rs.
    let selfp = record_at(
        &records,
        "self",
        "GATE-VERIFY-02",
        "gate:GATE-VERIFY-02",
        json!({"kind": "pass_self_verified"}),
        RUNNER_SEED,
        (CHECKOUT, "2027-01-15T07:59:59Z"),
    );
    let author = record(
        &records,
        "author",
        "GATE-VERIFY-02",
        "gate:GATE-VERIFY-02",
        json!({"kind": "pass"}),
        AUTHOR_SEED,
    );
    let failed = record_at(
        &records,
        "failed",
        "GATE-VERIFY-02",
        "gate:GATE-VERIFY-02",
        json!({"kind": "fail", "detail": "2 failed"}),
        RUNNER_SEED,
        (CHECKOUT, "2027-01-15T07:59:58Z"),
    );
    let ka = record(
        &records,
        "ka",
        "GATE-DECIDE-01",
        "ka:KA-WST-61",
        json!({"kind": "pass"}),
        RUNNER_SEED,
    );
    for bd in ["BD-011", "BD-010", "BD-012", "BD-030"] {
        bundle(&root, bd, &archived(bd), None);
    }
    std::fs::write(
        root.join("evidence/bootstrap/BD-012/e2e.jsonl"),
        "{\"edited\":true}\n",
    )
    .unwrap();
    bundle(
        &root,
        "BD-015",
        &archived("BD-015"),
        Some(&["command.txt", "e2e.jsonl"][..]),
    );
    let m = root.join("evidence/bootstrap/BD-030/MANIFEST.sha256");
    let mut text = std::fs::read_to_string(&m).unwrap();
    text.push_str(&format!(
        "{:x}  ../BD-011/command.txt\n",
        Sha256::digest(std::fs::read(root.join("evidence/bootstrap/BD-011/command.txt")).unwrap())
    ));
    std::fs::write(&m, text).unwrap();

    let zero = format!("sha256:{}", "0".repeat(64));
    let rows = vec![
        bead(
            "t-900",
            "BD-011 boot",
            "closed",
            "GATE-X-01",
            true,
            "Bootstrap closure: evidence/bootstrap/BD-011/ at abc",
            Some("e-2"),
        ),
        bead(
            "t-901",
            "BD-901 nothing",
            "closed",
            "GATE-X-01",
            true,
            "done",
            None,
        ),
        bead(
            "t-902",
            "BD-010 not granted",
            "closed",
            "GATE-X-01",
            false,
            "evidence/bootstrap/BD-010/",
            None,
        ),
        bead(
            "t-903",
            "BD-903 borrowed",
            "closed",
            "GATE-X-01",
            true,
            "evidence/bootstrap/BD-011/",
            None,
        ),
        bead(
            "t-904",
            "BD-012 tampered",
            "closed",
            "GATE-X-01",
            true,
            "evidence/bootstrap/BD-012/",
            None,
        ),
        bead(
            "t-905",
            "BD-905 record",
            "closed",
            "GATE-VERIFY-02",
            false,
            &format!("GateRecord gate_record:{pass}."),
            None,
        ),
        bead(
            "t-906",
            "BD-906 self",
            "closed",
            "GATE-VERIFY-02",
            false,
            &format!("gate_record:{selfp}"),
            None,
        ),
        bead(
            "t-907",
            "BD-907 author",
            "closed",
            "GATE-VERIFY-02",
            false,
            &format!("gate_record:{author}"),
            None,
        ),
        bead(
            "t-908",
            "BD-908 other gate",
            "closed",
            "GATE-VERIFY-01 (verifier arm)",
            false,
            &format!("gate_record:{pass}"),
            None,
        ),
        bead(
            "t-909",
            "BD-909 missing",
            "closed",
            "GATE-VERIFY-02",
            false,
            &format!("gate_record:{zero}"),
            None,
        ),
        bead(
            "t-910",
            "BD-910 ka",
            "closed",
            "KA-WST-61 and KA-WST-62",
            false,
            &format!("gate_record:{ka}"),
            None,
        ),
        bead(
            "t-911",
            "BD-911 failed",
            "closed",
            "GATE-VERIFY-02",
            false,
            &format!("gate_record:{failed}"),
            None,
        ),
        bead(
            "t-912",
            "BD-912 open child",
            "open",
            "GATE-X-01",
            false,
            "",
            Some("e-1"),
        ),
        bead(
            "t-913",
            "BD-913 open",
            "in_progress",
            "GATE-X-01",
            false,
            "",
            None,
        ),
        bead(
            "t-914",
            "BD-015 short manifest",
            "closed",
            "GATE-X-01",
            true,
            "evidence/bootstrap/BD-015/",
            None,
        ),
        bead(
            "t-915",
            "BD-030 escape",
            "closed",
            "GATE-X-01",
            true,
            "evidence/bootstrap/BD-030/",
            None,
        ),
        json!({"id": "e-1", "title": "WP-1 epic", "status": "closed", "issue_type": "epic"}),
        json!({"id": "e-2", "title": "WP-2 epic", "status": "closed", "issue_type": "epic"}),
    ];
    let issues = root.join(".beads/issues.jsonl");
    std::fs::create_dir_all(issues.parent().unwrap()).unwrap();
    let lines: Vec<String> = rows.iter().map(Value::to_string).collect();
    std::fs::write(&issues, lines.join("\n") + "\n").unwrap();
    let trust_file = root.join("trust.json");
    let t = json!({
        "format": gates::TRUST_FORMAT,
        "runners": [{"runner": RUNNER, "key": public(RUNNER_SEED), "from": "2026-12-01T00:00:00Z", "until": "2027-06-01T00:00:00Z"}],
        "commands": COMMANDS,
    });
    std::fs::write(&trust_file, serde_json::to_vec(&t).unwrap()).unwrap();
    Planted {
        _dir: dir,
        root,
        issues,
        records,
        trust_file,
    }
}

fn standing<'a>(a: &'a Audit, id: &str) -> &'a Standing {
    &a.closed
        .iter()
        .find(|x| x.id == id)
        .unwrap_or_else(|| panic!("{id} not audited"))
        .standing
}

#[track_caller]
fn unsupported(a: &Audit, id: &str, needle: &str) {
    match standing(a, id) {
        Standing::Unsupported { why } => {
            assert!(why.contains(needle), "{id}: {why:?} lacks {needle:?}")
        }
        other => panic!("{id}: expected unsupported ({needle}), got {other:?}"),
    }
}

#[test]
fn each_planted_closure_is_judged_for_its_own_reason() {
    let p = planted();
    let t = trust();
    let a = audit(
        &p.issues,
        &p.root,
        Some(Records {
            dir: &p.records,
            trust: &t,
        }),
    )
    .unwrap();
    assert_eq!(a.beads, 18);
    // Open beads are not audited; every closed one is.
    assert_eq!(a.closed.len(), 16);
    assert!(a.closed.iter().all(|x| x.id != "t-912" && x.id != "t-913"));

    assert!(matches!(
        standing(&a, "t-900"),
        Standing::Bootstrap {
            files: 3,
            revision: Some(_),
            ..
        }
    ));
    assert!(
        matches!(standing(&a, "t-905"), Standing::Record { records, .. } if records[0].0 == "GATE-VERIFY-02")
    );
    // It closes on two known answers and cites a record of one.
    unsupported(&a, "t-910", "no passing record is cited for KA-WST-62");
    assert!(matches!(
        standing(&a, "t-906"),
        Standing::PassSelfVerified { .. }
    ));
    assert!(matches!(
        standing(&a, "e-2"),
        Standing::Epic { children: 1 }
    ));
    unsupported(&a, "t-901", "cites no gate_record");
    unsupported(&a, "t-902", "not granted the bootstrap route");
    unsupported(&a, "t-903", "not this bead's own bundle");
    unsupported(&a, "t-904", "e2e.jsonl does not match");
    unsupported(&a, "t-907", "does not verify");
    unsupported(&a, "t-908", "not a gate or KA row this bead closes on");
    unsupported(&a, "t-909", "which no record under");
    unsupported(&a, "t-911", "does not count");
    unsupported(&a, "t-914", "does not list source_revision.txt");
    unsupported(&a, "t-915", "not inside the bundle");
    unsupported(&a, "e-1", "open children: t-912");

    // The outcome refuses with FWASTE-REF-537 and names every closure that does not count, and only those.
    let bad: Vec<&str> = a.unsupported().iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        bad,
        [
            "t-901", "t-902", "t-903", "t-904", "t-906", "t-907", "t-908", "t-909", "t-910",
            "t-911", "t-914", "t-915", "e-1"
        ]
    );
    match beads::outcome(&a) {
        Err(VerifyError::Refused(r)) => {
            assert_eq!(r.code.code(), "FWASTE-REF-537");
            assert_eq!(r.evidence.len(), bad.len());
            assert!(
                r.evidence
                    .iter()
                    .any(|e| e.starts_with("t-906 BD-906: record")
                        && e.contains("pass_self_verified"))
            );
        }
        other => panic!("expected REF-537, got {other:?}"),
    }

    // Without --records, a record citation cannot be checked and does not count.
    let without = audit(&p.issues, &p.root, None).unwrap();
    unsupported(&without, "t-905", "no --records and --trust");
    assert!(matches!(
        standing(&without, "t-900"),
        Standing::Bootstrap { .. }
    ));
}

/// Audit closed beads `(plan id, closes on, bootstrap, close reason)` and return each standing.
fn judge(
    p: &Planted,
    rows: &[(&str, &str, bool, String)],
) -> std::collections::BTreeMap<String, Standing> {
    let issues = p.root.join("complete.jsonl");
    let lines: Vec<String> = rows
        .iter()
        .map(|(bd, gates, boot, reason)| {
            let title = format!("{bd} x");
            bead(bd, &title, "closed", gates, *boot, reason, None).to_string()
        })
        .collect();
    std::fs::write(&issues, lines.join("\n") + "\n").unwrap();
    let (dir, t) = (&p.records, trust());
    let a = audit(&issues, &p.root, Some(Records { dir, trust: &t })).unwrap();
    a.closed.into_iter().map(|c| (c.id, c.standing)).collect()
}

#[test]
fn a_closure_needs_every_check_at_one_checkout() {
    let p = planted();
    let pass = || json!({"kind": "pass"});
    let other = "f".repeat(40);
    let at = "2027-01-15T08:00:00Z";
    let make = |name: &str, gate: &str, command: &str, checkout: &str| {
        let when = (checkout, at);
        let id = record_at(&p.records, name, gate, command, pass(), RUNNER_SEED, when);
        format!("gate_record:{id}")
    };
    let qual = make("q", "GATE-SUB-QUAL-01", "gate:GATE-SUB-QUAL-01", CHECKOUT);
    let safe = make("s", "GATE-SUB-SAFE-01", "gate:GATE-SUB-SAFE-01", CHECKOUT);
    let safe_elsewhere = make("so", "GATE-SUB-SAFE-01", "gate:GATE-SUB-SAFE-01", &other);
    let ka61 = make("k61", "GATE-DECIDE-01", "ka:KA-WST-61", CHECKOUT);
    let ka62 = make("k62", "GATE-DECIDE-01", "ka:KA-WST-62", CHECKOUT);
    let decide = make("d", "GATE-DECIDE-01", "gate:GATE-DECIDE-01", CHECKOUT);
    let both = "GATE-SUB-QUAL-01, GATE-SUB-SAFE-01";
    let rows = [
        ("BD-1", both, false, format!("{qual} {safe}")),
        ("BD-2", both, false, format!("{safe} {qual}")),
        ("BD-3", both, false, qual.clone()),
        ("BD-4", both, false, format!("{qual} {safe_elsewhere}")),
        (
            "BD-5",
            both,
            false,
            format!("{safe_elsewhere} {qual} {safe}"),
        ),
        ("BD-6", "KA-61/62 exact", false, format!("{ka62} {ka61}")),
        ("BD-7", "KA-61–62 exact", false, format!("{ka61} {ka62}")),
        (
            "BD-8",
            "GATE-DECIDE-01 closed form (M0 arm)",
            false,
            decide.clone(),
        ),
        (
            "BD-9",
            "GATE-DECIDE-01 λ-certified (M1 arm)",
            false,
            decide.clone(),
        ),
        ("BD-10", "GATE-DECIDE-01", false, decide.clone()),
        (
            "BD-11",
            "GATE-DECIDE-01 closed form (M0 arm)",
            false,
            ka61.clone(),
        ),
        (
            "BD-12",
            "Filed with cross-references",
            false,
            decide.clone(),
        ),
        ("BD-13", "KA-999 exact", false, ka61.clone()),
        (
            "BD-14",
            "GATE-SUB-QUAL-01; KA-61",
            false,
            format!("{qual} {ka61}"),
        ),
        ("BD-15", "GATE-SUB-QUAL-01; KA-61", false, qual.clone()),
    ];
    let found = judge(&p, &rows);
    let full = |id: &str| match &found[id] {
        Standing::Record {
            checkout,
            closure,
            toolchain,
            records,
        } => {
            assert_eq!(checkout, CHECKOUT, "{id}");
            assert_eq!(
                closure,
                &digest("cargo_lock", b"the locked closure"),
                "{id}"
            );
            assert_eq!(
                toolchain, "rustc 1.95.0 (stable) x86_64-unknown-linux-gnu",
                "{id}"
            );
            records.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>()
        }
        other => panic!("{id}: {other:?}"),
    };
    assert_eq!(full("BD-1"), ["GATE-SUB-QUAL-01", "GATE-SUB-SAFE-01"]);
    assert_eq!(
        found["BD-1"], found["BD-2"],
        "citation order changed the answer"
    );
    assert_eq!(
        found["BD-1"], found["BD-5"],
        "an extra checkout changed the answer"
    );
    assert_eq!(full("BD-6"), ["KA-WST-61", "KA-WST-62"]);
    assert_eq!(full("BD-8"), ["GATE-DECIDE-01 (M0 arm)"]);
    assert_eq!(full("BD-14"), ["GATE-SUB-QUAL-01", "KA-WST-61"]);
    for (id, needle) in [
        ("BD-3", "no passing record is cited for GATE-SUB-SAFE-01"),
        ("BD-4", "no passing record is cited for GATE-SUB-QUAL-01"),
        // The range takes the lettered rows between its ends.
        (
            "BD-7",
            "no passing record is cited for KA-WST-61b, KA-WST-61c",
        ),
        ("BD-9", "not a gate or KA row this bead closes on"),
        ("BD-10", "does not say which arm: M0 arm, M1 arm"),
        ("BD-11", "not a gate or KA row this bead closes on"),
        ("BD-12", "no registered gate or known answer"),
        ("BD-13", "KA 999 is not in registries/ka.toml"),
        ("BD-15", "no passing record is cited for KA-WST-61"),
    ] {
        match &found[id] {
            Standing::Unsupported { why } => assert!(why.contains(needle), "{id}: {why}"),
            other => panic!("{id}: {other:?}"),
        }
    }
}

#[test]
fn a_bundle_falls_when_the_runners_latest_rerun_fails() {
    let p = planted();
    for bd in ["BD-021", "BD-010"] {
        bundle(&p.root, bd, &archived(bd), None);
    }
    let rerun = |name: &str, at: &str, result: Value| {
        let (gate, command) = ("GATE-VERIFY-01", "gate:GATE-VERIFY-01");
        let when = (CHECKOUT, at);
        record_at(&p.records, name, gate, command, result, RUNNER_SEED, when)
    };
    let cites = |bd: &str| format!("evidence/bootstrap/{bd}/");
    let rows = [
        (
            "BD-021",
            "GATE-VERIFY-01 (verifier arm)",
            true,
            cites("BD-021"),
        ),
        ("BD-010", "GATE-SUB-QUAL-01", true, cites("BD-010")),
    ];
    let stands = |id: &str| judge(&p, &rows)[id].stands();
    rerun("r1", "2027-01-10T00:00:00Z", json!({"kind": "pass"}));
    assert!(stands("BD-021"));
    let failed = json!({"kind": "fail", "detail": "1 failed"});
    let id = rerun("r2", "2027-01-11T00:00:00Z", failed);
    match &judge(&p, &rows)["BD-021"] {
        Standing::Unsupported { why } => {
            assert!(
                why.contains(&id) && why.contains("is fail, not a pass"),
                "{why}"
            );
        }
        other => panic!("a stale bundle still stands: {other:?}"),
    }
    assert!(
        stands("BD-010"),
        "another bead's rerun took this bundle down"
    );
    rerun("r3", "2027-01-12T00:00:00Z", json!({"kind": "pass"}));
    assert!(stands("BD-021"), "a later pass did not restore it");
}

#[test]
fn an_epic_with_no_children_does_not_stand() {
    let dir = fresh("empty-epic");
    let issues = dir.0.join("issues.jsonl");
    let epic = json!({"id": "e-9", "title": "WP-9", "status": "closed", "issue_type": "epic"});
    std::fs::write(&issues, format!("{epic}\n")).unwrap();
    let a = audit(&issues, &dir.0, None).unwrap();
    unsupported(&a, "e-9", "no children");
}

#[test]
fn the_binary_refuses_an_unsupported_closure_and_passes_a_clean_tracker() {
    let p = planted();
    let (exit, env) = verify(
        "planted-audit",
        &[
            "beads",
            "audit",
            s(&p.issues),
            "--root",
            s(&p.root),
            "--records",
            s(&p.records),
            "--trust",
            s(&p.trust_file),
        ],
    );
    assert_eq!(exit, 8);
    assert_eq!(env.refusals.len(), 1);
    let r = &env.refusals[0];
    assert_eq!(r.code, "FWASTE-REF-537");
    assert_eq!(r.next.kind, NextActionKind::Cmd);
    assert_eq!(r.next.argv, ["fwaste-verify", "beads", "audit"]);
    assert!(r.evidence.iter().any(|e| e.starts_with("t-901 ")));

    // Only the closures that stand: exit 0, with the bootstrap one awaiting its GateRecord.
    let text = std::fs::read_to_string(&p.issues).unwrap();
    let keep: Vec<&str> = text
        .lines()
        .filter(|l| {
            ["\"t-900\"", "\"t-905\"", "\"e-2\"", "\"t-913\""]
                .iter()
                .any(|id| l.contains(id))
        })
        .collect();
    let clean = p.root.join(".beads/clean.jsonl");
    std::fs::write(&clean, keep.join("\n") + "\n").unwrap();
    let (exit, env) = verify(
        "clean-audit",
        &[
            "beads",
            "audit",
            s(&clean),
            "--root",
            s(&p.root),
            "--records",
            s(&p.records),
            "--trust",
            s(&p.trust_file),
        ],
    );
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    assert_eq!(
        (r["closed"].clone(), r["standing"].clone()),
        (json!(3), json!(3))
    );
    assert_eq!(r["awaiting_gate_record"], json!(["BD-011"]));

    for (step, args) in [
        ("usage-no-path", vec!["beads", "audit"]),
        ("usage-no-audit", vec!["beads", s(&clean)]),
        (
            "usage-records-without-trust",
            vec!["beads", "audit", s(&clean), "--records", s(&p.records)],
        ),
        (
            "usage-missing-file",
            vec!["beads", "audit", "/nonexistent/issues.jsonl"],
        ),
    ] {
        let (exit, env) = verify(step, &args);
        assert_eq!(exit, 2, "{step}");
        assert!(env.refusals.is_empty() && env.result.is_none(), "{step}");
    }
}
