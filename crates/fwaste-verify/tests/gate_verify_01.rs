//! GATE-VERIFY-01, verifier arm (BD-021), first slice: `fwaste-verify bundle` on real bundles.
//!
//! Bundles here are written by the real ledger (`fwaste_ledger::journal::backup`) plus a manifest and receipts, and
//! the committed bootstrap evidence bundles under `evidence/bootstrap/`. Each planted defect is applied to a fresh
//! copy of a bundle that verifies, and must be refused for its own reason. The binary is run as a process for the
//! envelope and exit code. Not covered yet: `GateRecord`s and runner attestations (REF-536), `census`, `plan check`.

use fwaste_core::refusal::RefCode;
use fwaste_core::time::TxTime;
use fwaste_ledger::journal::{self, Receipt};
use fwaste_ledger::{EffectKey, EffectKind, Intent, OccurrenceId, PayloadDigest, Writer};
use fwaste_verify::{Report, VerifyError, envelope, verify_bundle, verify_bundle_with};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Envelope, NextActionKind, World};
use fwaste_wire::exact::Decimal;
use proptest::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[path = "gate_verify_01/links.rs"]
mod links;
#[path = "gate_verify_01/transfer.rs"]
mod transfer;

const T0: i64 = 1_800_000_000;
const AS_OF: &str = "2027-01-15T08:00:00Z";

fn at(s: i64) -> TxTime {
    TxTime::from_unix_seconds(T0 + s)
}

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped (AGENTS.md: on a worker the temp directory
/// sits inside the synced project, so tests clean up what they create).
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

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
        .join("gate-verify-01")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn step(test: &str, started: Instant, artifact: &[u8], codes: &[RefCode]) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-VERIFY-01",
            "bead": "BD-021",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": test,
            "command": format!("cargo test -p fwaste-verify --test gate_verify_01 {test}"),
            "exit_code": 0,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
            "duration_ms": started.elapsed().as_millis() as u64,
            "refusal_codes": codes.iter().map(|c| c.code()).collect::<Vec<_>>(),
            "next_actions": [],
        })
    );
}

fn ticket(n: u8) -> Vec<u8> {
    to_canonical_bytes(
        &json!({"net_ug": format!("{}", 1_000_000 * u64::from(n)), "ticket": format!("t-{n:03}")}),
    )
    .unwrap()
}

fn occ(n: u8) -> OccurrenceId {
    OccurrenceId::from_bytes([n; 16])
}

/// Every regular file under `dir` but the manifest, as sorted relative paths.
fn files(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out);
    out.remove(fwaste_verify::MANIFEST);
    out.into_iter().collect()
}

/// `shasum -a 256` lines for every file in `dir`.
fn write_manifest(dir: &Path) {
    let mut m = String::new();
    for f in files(dir) {
        let bytes = std::fs::read(dir.join(&f)).unwrap();
        m.push_str(&format!("{:x}  {f}\n", Sha256::digest(&bytes)));
    }
    std::fs::write(dir.join(fwaste_verify::MANIFEST), m).unwrap();
}

fn write_receipts(dir: &Path, receipts: &[Receipt]) {
    let mut out = Vec::new();
    for r in receipts {
        out.extend(
            to_canonical_bytes(
                &json!({"key": r.key.to_string(), "root": r.root.0.to_string(), "seq": r.seq}),
            )
            .unwrap(),
        );
        out.push(b'\n');
    }
    std::fs::write(dir.join(fwaste_verify::RECEIPTS), out).unwrap();
}

struct Exported {
    bundle: PathBuf,
    _scratch: Scratch,
    head: String,
    receipts: Vec<Receipt>,
}

/// A real ledger with four effects (one naming a parent) and one expired payload, exported with its receipts.
fn export(name: &str) -> Exported {
    let root = fresh(name);
    let ledger = root.join("ledger");
    let (mut w, _) = Writer::open(&ledger, "w", at(1), 3600).unwrap();
    let mut receipts = Vec::new();
    for n in 1..=4u8 {
        let p = ticket(n);
        let parents: Vec<EffectKey> = receipts
            .last()
            .map(|r: &Receipt| r.key)
            .into_iter()
            .collect();
        let it = Intent {
            occurrence: occ(n),
            kind: if n % 2 == 0 {
                EffectKind::AirspaceDebit
            } else {
                EffectKind::CustodyMove
            },
            world: World::Sim,
            cell: "cell-1",
            payload: &p,
            parents: if n == 3 { &parents[..] } else { &[] },
            valid: fwaste_core::time::TimeInterval::new(
                fwaste_core::time::Date::new(2027, 1, n).unwrap(),
                fwaste_core::time::Date::new(2027, 1, n + 1).unwrap(),
            )
            .unwrap(),
            expected: None,
        };
        receipts.push(w.admit(&it, at(i64::from(n) + 1)).unwrap());
    }
    w.expire(
        &PayloadDigest::of(&ticket(2)).0,
        "privacy-officer",
        "consent withdrawn",
        at(9),
    )
    .unwrap();
    let bundle = root.join("bundle");
    journal::backup(&ledger, &bundle).unwrap();
    write_receipts(&bundle, &receipts);
    write_manifest(&bundle);
    Exported {
        bundle,
        _scratch: root,
        head: w.head().0.to_string(),
        receipts,
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

fn refusal_of(r: Result<Report, VerifyError>) -> fwaste_core::refusal::Refusal {
    match r {
        Err(VerifyError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `r` is `code` at exit 8, in a checked envelope whose next action is a runnable `fwaste-verify` command.
fn check_refused(r: Result<Report, VerifyError>, code: RefCode) -> fwaste_core::refusal::Refusal {
    let outcome = r.clone();
    let refusal = refusal_of(r);
    assert_eq!(refusal.code, code, "{refusal:?}");
    let (env, exit) = envelope(&outcome, AS_OF);
    env.check().unwrap();
    assert_eq!((exit, env.refusals[0].code.as_str()), (8, code.code()));
    let next = &env.next_actions[0];
    assert_eq!(next.kind, NextActionKind::Cmd);
    assert!(next.argv.iter().all(|a| !a.contains('<')), "{next:?}");
    refusal
}

#[test]
fn a_ledger_export_verifies_offline() {
    let t = Instant::now();
    let e = export("good");
    let report = verify_bundle(&e.bundle).unwrap();
    assert_eq!(report.journal_entries, Some(4));
    assert_eq!(report.head.as_deref(), Some(e.head.as_str()));
    assert_eq!(
        (
            report.payloads_verified,
            report.payloads_expired,
            report.receipts
        ),
        (3, 1, 4)
    );
    assert_eq!(report.files, files(&e.bundle).len() as u64);
    assert!(report.unattested.is_empty(), "{:?}", report.unattested);
    // The real binary, as a process: exit 0 and a checked envelope carrying the report.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .args(["bundle", e.bundle.to_str().unwrap(), "--as-of", AS_OF])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let line = out.stdout.strip_suffix(b"\n").unwrap();
    let env: Envelope = from_canonical_json(line).unwrap();
    env.check().unwrap();
    assert!(env.ok);
    assert_eq!(env.result.unwrap()["head"], json!(e.head));
    step("a_ledger_export_verifies_offline", t, line, &[]);
}

type Plant = fn(&Path, &[Receipt]);

fn rewrite(bundle: &Path, rel: &str, f: impl FnOnce(&mut Vec<u8>)) {
    let p = bundle.join(rel);
    let mut b = std::fs::read(&p).unwrap();
    f(&mut b);
    std::fs::write(p, b).unwrap();
}

/// Where the bundle keeps ticket `n`'s payload.
fn object_of(n: u8) -> String {
    let d = PayloadDigest::of(&ticket(n)).0.to_string();
    let h = &d["sha256:".len()..];
    format!("{}/{}/{}", fwaste_verify::OBJECTS, &h[..2], &h[2..])
}

/// Re-chain the bundle's journal after `change`, with the ledger's own encoder, so that every root verifies.
fn rechain(bundle: &Path, change: impl Fn(usize, &mut journal::CommitBody), extra: Option<usize>) {
    let mut recs: Vec<journal::CommitBody> = journal::records(bundle)
        .unwrap()
        .into_iter()
        .map(|(b, _)| b)
        .collect();
    if let Some(i) = extra {
        let mut dup = recs[i].clone();
        dup.seq = recs.len() as u64;
        recs.push(dup);
    }
    let mut out = Vec::new();
    let mut prior = fwaste_ledger::StateRoot::genesis();
    for (i, mut b) in recs.into_iter().enumerate() {
        change(i, &mut b);
        b.prior = prior;
        let (line, root) = journal::encode_line(&b);
        out.extend(line);
        prior = root;
    }
    std::fs::write(bundle.join(journal::JOURNAL), out).unwrap();
}

#[test]
fn the_offline_reader_follows_sample_references_even_after_a_new_manifest() {
    use fwaste_ledger::cas::Cas;
    use fwaste_ledger::forecast_registry::{
        ForecastRecord, SAMPLE_KIND, register, sample_bytes, store_sample,
    };
    let root = fresh("samples");
    let ledger = root.join("ledger");
    let (mut writer, _) = Writer::open(&ledger, "forecast", at(0), 3600).unwrap();
    let draws = ["9.50", "10", "11"].map(|s| Decimal::parse(s).unwrap());
    let bytes = sample_bytes(&draws).unwrap();
    let sample = Cas::address(SAMPLE_KIND, &bytes);
    let mut rec: ForecastRecord = serde_json::from_value(json!({
        "estimand":"net_t", "subject":"site:analog-1",
        "horizon_start":"2027-02-01", "horizon_end":"2027-03-01",
        "cut":writer.head().0.to_string(), "dist":store_sample(&writer, &draws).unwrap(),
        "rule":{"kind":"crps"}, "publication_by":"2027-04-01", "resolution_source":"scale",
        "target_vintage":{"kind":"first_release"}, "purpose":"prospective",
        "model":"monthly", "baseline":"seasonal"
    }))
    .unwrap();
    let first = register(&mut writer, occ(1), World::Sim, &rec, at(1)).unwrap();
    rec.model = "monthly-v2".into();
    register(&mut writer, occ(2), World::Sim, &rec, at(2)).unwrap();
    let good = root.join("good");
    journal::export_committed(&ledger, &good).unwrap();
    write_manifest(&good);
    let mut handed_over = Vec::new();
    let report = verify_bundle_with(&good, |d, _| handed_over.push(d.to_owned())).unwrap();
    assert_eq!(
        (report.journal_entries, report.payloads_verified),
        (Some(2), 3)
    );
    assert_eq!(handed_over.len(), 2);
    assert!(!handed_over.contains(&sample.digest.to_string()));

    let reject = |dir: &Path, reason: &str| {
        write_manifest(dir);
        let refusal = check_refused(verify_bundle(dir), RefCode::Ref530);
        assert!(
            refusal.evidence.iter().any(|e| e.contains(reason)),
            "{reason}: {refusal:?}"
        );
    };
    // Copy only the journal and its direct payloads, as a broken exporter might.
    let missing = root.join("missing");
    let incomplete = Cas::open(&missing).unwrap();
    std::fs::copy(good.join(journal::JOURNAL), missing.join(journal::JOURNAL)).unwrap();
    for (body, _) in journal::records(&good).unwrap() {
        let direct = journal::load_payload(&good, &body.payload).unwrap();
        assert_eq!(
            incomplete.put("effect-payload", &direct).unwrap(),
            body.payload
        );
    }
    reject(&missing, "neither in the bundle nor recorded as expired");
    // A digest by itself is not an expiry.
    std::fs::write(
        missing.join("retention.jsonl"),
        format!("{}\n", json!({"digest":sample.digest.to_string()})),
    )
    .unwrap();
    reject(&missing, "needs authority, reason and time");
    let changed = root.join("changed");
    copy_dir(&good, &changed);
    std::fs::write(
        Cas::at(&changed).object_path(&sample.digest),
        br#"["9.50","10","12"]"#,
    )
    .unwrap();
    reject(&changed, "the bytes address to");

    // Even a correctly re-chained, re-addressed registration must match the stored array.
    for (name, n, reason) in [
        ("count", 4, "draws, expected 4"),
        ("conflict", 2, "conflicting draw counts"),
        ("zero", 0, "invalid forecast sample count"),
    ] {
        let dir = root.join(name);
        copy_dir(&good, &dir);
        let mut altered = serde_json::to_value(&rec).unwrap();
        altered["dist"]["n"] = json!(n);
        let parent = Cas::at(&dir)
            .put("effect-payload", &to_canonical_bytes(&altered).unwrap())
            .unwrap();
        rechain(
            &dir,
            |i, b| {
                if i == 1 || name != "conflict" {
                    b.payload = parent.clone();
                }
            },
            None,
        );
        reject(&dir, reason);
    }
    let malformed = root.join("malformed");
    copy_dir(&good, &malformed);
    let values = Cas::at(&malformed).put(SAMPLE_KIND, b"[9,10,11]").unwrap();
    let mut altered = serde_json::to_value(&rec).unwrap();
    altered["dist"]["digest"] = json!(values.digest.to_string());
    let parent = Cas::at(&malformed)
        .put("effect-payload", &to_canonical_bytes(&altered).unwrap())
        .unwrap();
    rechain(
        &malformed,
        |_, b| {
            if b.payload.digest == first.forecast.payload.0 {
                b.payload = parent.clone();
            }
        },
        None,
    );
    reject(&malformed, "canonical array of decimals");

    writer
        .expire(&sample.digest, "custodian", "term ended", at(3))
        .unwrap();
    let expired = root.join("expired");
    journal::export_committed(&ledger, &expired).unwrap();
    write_manifest(&expired);
    let report = verify_bundle(&expired).unwrap();
    assert_eq!((report.payloads_verified, report.payloads_expired), (2, 1));
    Cas::at(&expired).put(SAMPLE_KIND, &bytes).unwrap();
    reject(&expired, "is still in the bundle");
}

#[test]
fn every_planted_defect_is_refused_for_its_own_reason() {
    let t = Instant::now();
    let good = export("plant-base");
    verify_bundle(&good.bundle).unwrap();
    // (name, plant, re-manifest afterwards, refusal, the finding it must report)
    let cases: Vec<(&str, Plant, bool, RefCode, &str)> = vec![
        (
            "journal byte, stale manifest",
            |b, _| rewrite(b, "journal.jsonl", |j| j[20] ^= 1),
            false,
            RefCode::Ref530,
            "journal.jsonl: SHA-256 is",
        ),
        (
            "journal byte, re-manifested",
            |b, _| rewrite(b, "journal.jsonl", |j| j[40] ^= 1),
            true,
            RefCode::Ref530,
            "journal.jsonl line 1",
        ),
        // Each of the next three is caught by exactly one journal check: delete that check and the defect is either
        // accepted or refused for another reason (REF-531, from the receipts).
        (
            "cell renamed, root not recomputed (still canonical JSON)",
            |b, _| {
                rewrite(b, "journal.jsonl", |j| {
                    let s = String::from_utf8(j.clone()).unwrap();
                    *j = s
                        .replacen("\"cell\":\"cell-1\"", "\"cell\":\"cell-2\"", 1)
                        .into_bytes();
                })
            },
            true,
            RefCode::Ref530,
            "journal.jsonl line 1: the body hashes to",
        ),
        (
            "prior forged, line re-hashed",
            |b, _| {
                let mut out = Vec::new();
                for (i, (mut body, _)) in journal::records(b).unwrap().into_iter().enumerate() {
                    if i == 2 {
                        body.prior = fwaste_ledger::StateRoot::genesis();
                    }
                    out.extend(journal::encode_line(&body).0);
                }
                std::fs::write(b.join(journal::JOURNAL), out).unwrap();
            },
            true,
            RefCode::Ref530,
            "journal.jsonl line 3: prior",
        ),
        (
            "seq skips, re-chained",
            |b, _| {
                rechain(
                    b,
                    |i, c| {
                        if i == 1 {
                            c.seq = 7
                        }
                    },
                    None,
                )
            },
            true,
            RefCode::Ref530,
            "journal.jsonl line 2: seq 7 at position 1",
        ),
        (
            "journal torn",
            |b, _| {
                rewrite(b, "journal.jsonl", |j| {
                    j.pop();
                })
            },
            true,
            RefCode::Ref530,
            "torn",
        ),
        (
            "object byte",
            |b, _| rewrite(b, &object_of(1), |o| o[3] ^= 1),
            true,
            RefCode::Ref530,
            "the bytes address to",
        ),
        (
            "object truncated",
            |b, _| {
                rewrite(b, &object_of(3), |o| {
                    o.pop();
                })
            },
            true,
            RefCode::Ref530,
            "bytes, the journal says",
        ),
        (
            "object removed",
            |b, _| std::fs::remove_file(b.join(object_of(4))).unwrap(),
            true,
            RefCode::Ref530,
            "neither in the bundle nor recorded as expired",
        ),
        (
            "listed file missing",
            |b, _| std::fs::remove_file(b.join(object_of(1))).unwrap(),
            false,
            RefCode::Ref530,
            "in the manifest but missing",
        ),
        (
            "unlisted object",
            |b, _| {
                std::fs::create_dir_all(b.join("cas/objects/00")).unwrap();
                std::fs::write(b.join("cas/objects/00/ff"), b"{}").unwrap();
            },
            false,
            RefCode::Ref530,
            "this tool reads it",
        ),
        (
            "symbolic link",
            |b, _| std::os::unix::fs::symlink("/etc/hosts", b.join("hosts")).unwrap(),
            false,
            RefCode::Ref530,
            "a symbolic link",
        ),
        (
            "manifest path escapes",
            |b, _| {
                let mut m = std::fs::read_to_string(b.join("MANIFEST.sha256")).unwrap();
                m.push_str(&format!("{}  ../outside\n", "0".repeat(64)));
                std::fs::write(b.join("MANIFEST.sha256"), m).unwrap();
            },
            false,
            RefCode::Ref530,
            "not a plain relative path",
        ),
        (
            "tx steps back, re-chained",
            |b, _| {
                rechain(
                    b,
                    |i, c| {
                        if i == 2 {
                            c.tx_time = T0
                        }
                    },
                    None,
                )
            },
            true,
            RefCode::Ref530,
            "is before the previous record",
        ),
        (
            "occurrence twice, re-chained",
            |b, _| rechain(b, |_, _| {}, Some(0)),
            true,
            RefCode::Ref530,
            "is committed twice",
        ),
        (
            "valid time empty, re-chained",
            |b, _| {
                rechain(
                    b,
                    |i, c| {
                        if i == 1 {
                            c.valid_end = c.valid_start
                        }
                    },
                    None,
                )
            },
            true,
            RefCode::Ref530,
            "is empty",
        ),
        (
            "receipt names another root",
            |b, r| {
                let mut r = r.to_vec();
                r[0].root = r[1].root;
                write_receipts(b, &r);
            },
            true,
            RefCode::Ref531,
            "receipt seq 0",
        ),
        (
            "receipt beyond the journal",
            |b, r| {
                let mut r = r.to_vec();
                r[3].seq = 9;
                write_receipts(b, &r);
            },
            true,
            RefCode::Ref531,
            "receipt seq 9",
        ),
    ];
    let mut log = Vec::new();
    let mut missed = Vec::new();
    for (name, plant, remanifest, code, finding) in cases {
        let scratch = fresh("plant");
        let b = scratch.join("bundle");
        copy_dir(&good.bundle, &b);
        plant(&b, &good.receipts);
        if remanifest {
            write_manifest(&b);
        }
        // Every case runs, and every miss is reported, before the test fails.
        let outcome = verify_bundle(&b);
        match &outcome {
            Err(VerifyError::Refused(r))
                if r.code == code && r.evidence.iter().any(|e| e.contains(finding)) =>
            {
                check_refused(outcome, code);
            }
            other => missed.push(format!(
                "{name}: wanted {} with {finding:?}, got {other:?}",
                code.code()
            )),
        }
        log.extend(name.bytes());
    }
    assert!(
        missed.is_empty(),
        "{} planted defect(s) missed:\n{}",
        missed.len(),
        missed.join("\n")
    );
    step(
        "every_planted_defect_is_refused_for_its_own_reason",
        t,
        &log,
        &[RefCode::Ref530, RefCode::Ref531],
    );
}

fn evidence_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../evidence/bootstrap")
}

#[test]
fn the_committed_bootstrap_bundles_verify_and_a_tampered_copy_does_not() {
    let t = Instant::now();
    let mut seen = Vec::new();
    // A bootstrap run (tests/e2e/bootstrap.sh) writes its own bundle around this suite, so that one bundle cannot be
    // complete while the suite runs; the harness names it, and only it is skipped. Every other bundle is checked.
    let writing = std::env::var("FWASTE_BOOTSTRAP_BEAD").ok();
    for e in std::fs::read_dir(evidence_root()).unwrap() {
        let dir = e.unwrap().path();
        let name = dir.file_name().unwrap().to_str().unwrap().to_string();
        if writing.as_deref() == Some(name.as_str()) {
            println!("{name}: being written by this bootstrap run; not checked here");
            continue;
        }
        let report = verify_bundle(&dir).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(
            report.files >= 4 && report.journal_entries.is_none(),
            "{name}: {report:?}"
        );
        // BD-000 carries RFC 3161 tokens over its manifest and a later check's log; nothing else is unattested.
        if name == "BD-000" {
            assert_eq!(report.unattested.len(), 7, "{:?}", report.unattested);
            assert!(
                report
                    .unattested
                    .iter()
                    .all(|f| f.starts_with("timestamps/") || f == "verify-week1-20261201.jsonl")
            );
        } else {
            assert!(
                report.unattested.is_empty(),
                "{name}: {:?}",
                report.unattested
            );
        }
        seen.push(name);
    }
    seen.sort();
    assert!(
        seen.len() >= 5 && seen.contains(&"BD-015".to_string()),
        "{seen:?}"
    );
    let scratch = fresh("tampered");
    let copy = scratch.join("BD-015");
    copy_dir(&evidence_root().join("BD-015"), &copy);
    rewrite(&copy, "e2e.jsonl", |b| {
        b.extend_from_slice(b"{\"tampered\":true}\n")
    });
    let r = check_refused(verify_bundle(&copy), RefCode::Ref530);
    assert!(
        r.evidence
            .iter()
            .any(|e| e.starts_with("e2e.jsonl: SHA-256 is")),
        "{r:?}"
    );
    step(
        "the_committed_bootstrap_bundles_verify_and_a_tampered_copy_does_not",
        t,
        seen.join(",").as_bytes(),
        &[RefCode::Ref530],
    );
}

/// GATE-LEDGER-01's wire condition, the offline-verifier leg: 2^53 − 1, 2^53, 2^53 + 1 and the i128 extrema, stored
/// as a payload by the ledger, come through the verifier byte for byte and as the same exact values.
#[test]
fn the_wire_extrema_round_trip_through_the_offline_verifier() {
    let t = Instant::now();
    let fixture: &[u8] = include_bytes!("../../fwaste-ledger/tests/fixtures/wire_extrema.json");
    let root = fresh("extrema");
    let ledger = root.join("ledger");
    let (mut w, _) = Writer::open(&ledger, "w", at(1), 3600).unwrap();
    let it = Intent {
        occurrence: occ(1),
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1",
        payload: fixture,
        parents: &[],
        valid: fwaste_core::time::TimeInterval::new(
            fwaste_core::time::Date::new(2027, 1, 1).unwrap(),
            fwaste_core::time::Date::new(2027, 1, 2).unwrap(),
        )
        .unwrap(),
        expected: None,
    };
    w.admit(&it, at(2)).unwrap();
    let bundle = root.join("bundle");
    journal::backup(&ledger, &bundle).unwrap();
    write_manifest(&bundle);
    let mut through: Vec<Vec<u8>> = Vec::new();
    verify_bundle_with(&bundle, |_, bytes| through.push(bytes.to_vec())).unwrap();
    assert_eq!(through, [fixture.to_vec()]);
    let v: Value = from_canonical_json(&through[0]).unwrap();
    let want = [
        ("2^53-1", "9007199254740991"),
        ("2^53", "9007199254740992"),
        ("2^53+1", "9007199254740993"),
        ("i128::MIN", "-170141183460469231731687303715884105728"),
        ("i128::MAX", "170141183460469231731687303715884105727"),
    ];
    let got: Vec<(String, String)> = v["extrema"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let amount = e["value"]["amount"]
                .as_str()
                .expect("a decimal string, not a JSON number");
            assert_eq!(Decimal::parse(amount).unwrap().to_string(), amount);
            (e["label"].as_str().unwrap().to_string(), amount.to_string())
        })
        .collect();
    assert_eq!(got, want.map(|(l, a)| (l.to_string(), a.to_string())));
    step(
        "the_wire_extrema_round_trip_through_the_offline_verifier",
        t,
        &through[0],
        &[],
    );
}

#[test]
fn usage_errors_exit_2_and_the_binary_refuses_with_exit_8() {
    let t = Instant::now();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
            .args(args)
            .output()
            .unwrap();
        let env: Envelope = from_canonical_json(out.stdout.strip_suffix(b"\n").unwrap()).unwrap();
        env.check().unwrap();
        (out.status.code().unwrap(), env)
    };
    let (code, env) = run(&["bundle", "/nonexistent/bundle", "--as-of", AS_OF]);
    assert_eq!(
        (code, env.ok, env.next_actions[0].kind),
        (2, false, NextActionKind::Human)
    );
    assert!(
        env.next_actions[0].why.contains("/nonexistent/bundle"),
        "{env:?}"
    );
    let (code, _) = run(&["bundle"]);
    assert_eq!(code, 2);
    let (code, _) = run(&["bundle", ".", "--as-of", "yesterday"]);
    assert_eq!(code, 2);
    let e = export("binary-refuses");
    rewrite(&e.bundle, "receipts.jsonl", |b| b[10] ^= 1);
    let (code, env) = run(&["bundle", e.bundle.to_str().unwrap(), "--as-of", AS_OF]);
    assert_eq!((code, env.refusals[0].code.as_str()), (8, "FWASTE-REF-530"));
    assert_eq!(env.next_actions[0].argv, ["fwaste-verify", "bundle"]);
    step(
        "usage_errors_exit_2_and_the_binary_refuses_with_exit_8",
        t,
        &to_canonical_bytes(&env).unwrap(),
        &[RefCode::Ref530],
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// No single changed byte in a bundle verifies: without a new manifest, anywhere; with one, in any file this
    /// tool reads (the journal, the receipts, the payloads).
    #[test]
    fn no_single_changed_byte_verifies(
        file in any::<prop::sample::Index>(),
        at_byte in any::<prop::sample::Index>(),
        v in any::<u8>(),
        remanifest in any::<bool>(),
    ) {
        // A fresh export per case: a bundle that verifies, changed in place.
        let e = export("prop");
        let b = &e.bundle;
        let all = files(b);
        let read: Vec<&String> = all.iter().filter(|f| f.starts_with("journal") || f.starts_with("receipts") || f.starts_with("cas/objects/")).collect();
        let rel = if remanifest { read[file.index(read.len())].clone() } else { all[file.index(all.len())].clone() };
        let mut bytes = std::fs::read(b.join(&rel)).unwrap();
        let i = at_byte.index(bytes.len());
        prop_assume!(bytes[i] != v);
        bytes[i] = v;
        std::fs::write(b.join(&rel), &bytes).unwrap();
        if remanifest {
            write_manifest(b);
        }
        let r = verify_bundle(b);
        prop_assert!(r.is_err(), "{} byte {} -> {} verified: {:?}", rel, i, v, r);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    /// INV-P13 over generated journals: transaction time never steps back. Any non-decreasing sequence of
    /// transaction times verifies; the same journal with one record moved before its predecessor is refused.
    #[test]
    fn transaction_time_never_steps_back(
        steps in prop::collection::vec(0i64..86_400, 4),
        back in any::<prop::sample::Index>(),
        by in 1i64..86_400,
    ) {
        let e = export("prop-tx");
        let b = &e.bundle;
        // Re-chaining changes every root, so the receipts no longer apply; this property is about the journal.
        std::fs::remove_file(b.join(fwaste_verify::RECEIPTS)).unwrap();
        let times: Vec<i64> = steps
            .iter()
            .scan(T0, |t, s| {
                *t += s;
                Some(*t)
            })
            .collect();
        rechain(b, |i, c| c.tx_time = times[i.min(times.len() - 1)], None);
        write_manifest(b);
        let honest = verify_bundle(b);
        prop_assert!(honest.is_ok(), "non-decreasing times {:?} refused: {:?}", times, honest);

        let k = 1 + back.index(times.len() - 1);
        rechain(
            b,
            |i, c| c.tx_time = if i == k { times[k - 1] - by } else { times[i.min(times.len() - 1)] },
            None,
        );
        write_manifest(b);
        match verify_bundle(b) {
            Err(VerifyError::Refused(r)) => {
                prop_assert_eq!(r.code, RefCode::Ref530);
                prop_assert!(r.evidence.iter().any(|x| x.contains("is before the previous record")), "{:?}", r.evidence);
            }
            other => prop_assert!(false, "record {} stepped back by {} s and gave {:?}", k, by, other),
        }
    }
}
