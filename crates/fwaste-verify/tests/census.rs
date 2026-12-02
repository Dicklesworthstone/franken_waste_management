//! GATE-VERIFY-01, verifier arm (BD-021): folds, census manifests and inclusion proofs (ADR-LEDGER-04, review A13).
//!
//! Folds, manifests and proofs here are built by the real ledger (`fwaste_ledger::census`) and written into a bundle.
//! The verifier re-derives every digest on its own. The completeness defects GATE-LEDGER-01 names (an omitted
//! ticket, an aliased duplicate, a ticket moved across the month boundary, a dropped reversal) and altered contents
//! are each folded honestly by the ledger, so every inclusion proof still passes. The verifier must still refuse each
//! as incomplete for its census (FWASTE-REF-509), and must agree with the ledger's own `check_census` on every case.

use fwaste_core::refusal::RefCode;
use fwaste_core::time::Date;
use fwaste_ledger::Digest;
use fwaste_ledger::census::{CensusManifest, Fold, Month, Ticket, check_census};
use fwaste_verify::census::verify_census;
use fwaste_verify::{Report, VerifyError, verify_bundle};
use fwaste_wire::canonical::to_canonical_bytes;
use proptest::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const JAN: Month = Month {
    year: 2027,
    month: 1,
};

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

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("census")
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
            "command": format!("cargo test -p fwaste-verify --test census {test}"),
            "exit_code": 0,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
            "duration_ms": started.elapsed().as_millis() as u64,
            "refusal_codes": codes.iter().map(|c| c.code()).collect::<Vec<_>>(),
            "next_actions": [],
        })
    );
}

fn tk(id: &str, date: &str, net: i128, reverses: Option<&str>) -> Ticket {
    Ticket {
        id: id.into(),
        date: Date::parse(date).unwrap(),
        net_ug: net,
        reverses: reverses.map(str::to_string),
    }
}

/// The source population: four January tickets (one a reversal) and one in February.
fn population() -> Vec<Ticket> {
    vec![
        tk("t-001", "2027-01-03", 12_500_000_000, None),
        tk("t-002", "2027-01-17", 9_000_000_000, None),
        tk("t-003", "2027-01-31", 7_250_000_000, None),
        tk("t-004", "2027-01-31", -9_000_000_000, Some("t-002")),
        tk("t-005", "2027-02-01", 4_000_000_000, None),
    ]
}

fn manifest() -> CensusManifest {
    let cut = Digest::of("test-cut", 1, b"journal head");
    CensusManifest::build("site-7/msw", JAN, cut, (0, 4), &population(), vec![]).unwrap()
}

fn fold_json(f: &Fold) -> Value {
    json!({
        "month": f.month.to_string(),
        "root": f.root,
        "count": f.count,
        "net_ug": f.net_ug.to_string(),
        "tickets": f.tickets,
    })
}

fn proof_json(name: &str, f: &Fold, i: usize) -> Value {
    let p = f.prove(i).unwrap();
    json!({
        "fold": name,
        "index": i,
        "path": p.path.iter().map(|(left, d)| json!({"left": left, "sibling": d})).collect::<Vec<_>>(),
        "ticket": f.tickets[i],
    })
}

/// Write `files` (canonical JSON) into a fresh bundle with its `MANIFEST.sha256`.
fn bundle(name: &str, files: &[(String, Value)]) -> Scratch {
    let d = fresh(name);
    let mut lines = Vec::new();
    for (rel, v) in files {
        let path = d.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bytes = to_canonical_bytes(v).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        lines.push(format!("{:x}  {rel}", Sha256::digest(&bytes)));
    }
    lines.sort_by(|a, b| a[66..].cmp(&b[66..]));
    std::fs::write(d.join("MANIFEST.sha256"), lines.join("\n") + "\n").unwrap();
    d
}

/// A bundle holding `fold` as `jan`, its census (when given) and a proof for every ticket.
fn fold_bundle(name: &str, fold: &Fold, census: Option<&CensusManifest>) -> Scratch {
    let mut files = vec![("folds/jan.json".to_string(), fold_json(fold))];
    if let Some(m) = census {
        files.push(("census/jan.json".into(), serde_json::to_value(m).unwrap()));
    }
    for i in 0..fold.tickets.len() {
        files.push((format!("proofs/jan-{i}.json"), proof_json("jan", fold, i)));
    }
    bundle(name, &files)
}

#[track_caller]
fn refused(outcome: Result<Report, VerifyError>, code: RefCode, needle: &str) -> Vec<String> {
    let r = match outcome {
        Err(VerifyError::Refused(r)) => r,
        other => panic!("expected {code:?} ({needle}), got {other:?}"),
    };
    assert_eq!(r.code, code, "{r:?}");
    assert!(
        r.evidence.iter().any(|e| e.contains(needle)),
        "no finding contains {needle:?}: {:?}",
        r.evidence
    );
    r.next().argv
}

#[test]
fn a_complete_fold_and_its_proofs_verify_and_the_digests_agree_with_the_ledger() {
    let t = Instant::now();
    let fold = Fold::build(JAN, population()[..4].to_vec());
    let m = manifest();
    check_census(&fold, Some(&m)).unwrap();
    let d = fold_bundle("complete", &fold, Some(&m));
    let report = verify_bundle(&d).unwrap();
    assert_eq!((report.folds_complete, report.proofs_verified), (1, 4));
    assert_eq!(report.to_json()["folds_complete"], 1);

    // `census <manifest>` on its own, with the ledger's own manifest id and fold root.
    let c = verify_census(&d.join("census/jan.json")).unwrap();
    assert_eq!(c.manifest, m.digest().to_string());
    assert_eq!(c.root, fold.root.to_string());
    assert_eq!(
        (c.month.as_str(), c.scope.as_str(), c.count),
        ("2027-01", "site-7/msw", 4)
    );
    step(
        "a_complete_fold_and_its_proofs_verify_and_the_digests_agree_with_the_ledger",
        t,
        &serde_json::to_vec(&c.to_json()).unwrap(),
        &[],
    );
}

#[test]
fn inclusion_is_not_completeness() {
    let t = Instant::now();
    let p = population();
    let m = manifest();
    let mut moved = p[2].clone();
    moved.date = Date::parse("2027-02-01").unwrap();
    let mut altered = p[0].clone();
    altered.net_ug += 1;
    let cases: Vec<(&str, Vec<Ticket>, &str)> = vec![
        (
            "omitted",
            vec![p[0].clone(), p[1].clone(), p[3].clone()],
            "the fold holds 3 tickets",
        ),
        (
            "aliased",
            vec![
                p[0].clone(),
                p[0].clone(),
                p[1].clone(),
                p[2].clone(),
                p[3].clone(),
            ],
            "appears more than once",
        ),
        (
            "moved",
            vec![p[0].clone(), p[1].clone(), moved, p[3].clone()],
            "outside 2027-01",
        ),
        (
            "dropped-reversal",
            p[..3].to_vec(),
            "control total reversals",
        ),
        (
            "altered",
            vec![altered, p[1].clone(), p[2].clone(), p[3].clone()],
            "ticket contents differ",
        ),
    ];
    for (name, tickets, needle) in cases {
        let fold = Fold::build(JAN, tickets);
        // The ledger agrees the fold is incomplete, and every proof still reaches the root.
        assert!(
            check_census(&fold, Some(&m)).is_err(),
            "{name}: the ledger accepts it"
        );
        let d = fold_bundle(name, &fold, Some(&m));
        let argv = refused(verify_bundle(&d), RefCode::Ref509, needle);
        assert_eq!(argv[..2], ["fwaste-verify", "census"]);
        assert_eq!(argv[2], d.join("census/jan.json").display().to_string());
        // The next action names the check on its own, which refuses for the same reason.
        match verify_census(&d.join("census/jan.json")) {
            Err(VerifyError::Refused(r)) => {
                assert_eq!(r.code, RefCode::Ref509);
                assert!(
                    r.evidence.iter().any(|e| e.contains(needle)),
                    "{name}: {:?}",
                    r.evidence
                );
            }
            other => panic!("{name}: census gave {other:?}"),
        }
    }
    step("inclusion_is_not_completeness", t, b"", &[RefCode::Ref509]);
}

#[test]
fn a_fold_without_a_census_or_misstating_itself_is_not_complete() {
    let t = Instant::now();
    let fold = Fold::build(JAN, population()[..4].to_vec());
    let d = fold_bundle("no-census", &fold, None);
    refused(verify_bundle(&d), RefCode::Ref509, "has no census manifest");

    // A fold whose stated root and count are not its tickets' own.
    let other = Fold::build(JAN, population()[..2].to_vec());
    let mut lying = fold_json(&fold);
    lying["root"] = json!(other.root);
    lying["count"] = json!(9);
    let m = serde_json::to_value(manifest()).unwrap();
    let d = bundle(
        "misstated",
        &[
            ("folds/jan.json".into(), lying),
            ("census/jan.json".into(), m.clone()),
        ],
    );
    refused(verify_bundle(&d), RefCode::Ref509, "the fold states root");

    // A census with no fold.
    let d = bundle("orphan", &[("census/jan.json".into(), m)]);
    let argv = refused(verify_bundle(&d), RefCode::Ref509, "a census with no fold");
    assert!(argv[2].ends_with("census/jan.json"));
    step(
        "a_fold_without_a_census_or_misstating_itself_is_not_complete",
        t,
        b"",
        &[RefCode::Ref509],
    );
}

#[test]
fn a_proof_that_does_not_reach_its_root_is_refused() {
    let t = Instant::now();
    let fold = Fold::build(JAN, population()[..4].to_vec());
    let m = serde_json::to_value(manifest()).unwrap();
    let mut forged = proof_json("jan", &fold, 1);
    forged["ticket"]["net_ug"] = json!("9000000001");
    let mut flipped = proof_json("jan", &fold, 2);
    flipped["path"][0]["left"] = json!(!flipped["path"][0]["left"].as_bool().unwrap());
    let stray = proof_json("feb", &fold, 0);
    for (name, proof, needle) in [
        ("forged-ticket", forged, "not the fold root"),
        ("flipped-side", flipped, "not the fold root"),
        ("absent-fold", stray, "not in the bundle"),
    ] {
        let d = bundle(
            name,
            &[
                ("folds/jan.json".into(), fold_json(&fold)),
                ("census/jan.json".into(), m.clone()),
                ("proofs/p.json".into(), proof),
            ],
        );
        refused(verify_bundle(&d), RefCode::Ref530, needle);
    }
    step(
        "a_proof_that_does_not_reach_its_root_is_refused",
        t,
        b"",
        &[RefCode::Ref530],
    );
}

#[test]
fn fold_files_are_read_only_when_the_manifest_attests_them() {
    let t = Instant::now();
    let fold = Fold::build(JAN, population()[..4].to_vec());
    let d = fold_bundle("unlisted", &fold, Some(&manifest()));
    std::fs::write(
        d.join("folds/extra.json"),
        to_canonical_bytes(&fold_json(&fold)).unwrap(),
    )
    .unwrap();
    refused(
        verify_bundle(&d),
        RefCode::Ref530,
        "folds/extra.json: present but not in the manifest",
    );
    // An edited fold no longer matches its manifest line.
    let d = fold_bundle("edited", &fold, Some(&manifest()));
    let mut v = fold_json(&fold);
    v["net_ug"] = json!("1");
    std::fs::write(d.join("folds/jan.json"), to_canonical_bytes(&v).unwrap()).unwrap();
    refused(
        verify_bundle(&d),
        RefCode::Ref530,
        "folds/jan.json: SHA-256 is",
    );
    step(
        "fold_files_are_read_only_when_the_manifest_attests_them",
        t,
        b"",
        &[RefCode::Ref530],
    );
}

#[test]
fn the_census_verb_runs_from_the_binary() {
    let t = Instant::now();
    let fold = Fold::build(JAN, population()[..4].to_vec());
    let good = fold_bundle("bin-good", &fold, Some(&manifest()));
    let bad = fold_bundle(
        "bin-bad",
        &Fold::build(JAN, population()[..3].to_vec()),
        Some(&manifest()),
    );
    let run = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
            .args(args)
            .output()
            .unwrap();
        let env: Value = serde_json::from_slice(&out.stdout).unwrap();
        (out.status.code().unwrap(), env)
    };
    let g = good.join("census/jan.json");
    let (code, env) = run(&["census", g.to_str().unwrap()]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["verb"], "verify.census");
    assert_eq!(env["result"]["complete"], true);
    let b = bad.join("census/jan.json");
    let (code, env) = run(&["census", b.to_str().unwrap()]);
    assert_eq!(code, 8, "{env}");
    assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-509");
    let (code, _) = run(&["census", good.join("folds/jan.json").to_str().unwrap()]);
    assert_eq!(code, 2, "a fold path is not a census manifest path");
    let (code, env) = run(&["bundle", bad.to_str().unwrap()]);
    assert_eq!(code, 8, "{env}");
    step(
        "the_census_verb_runs_from_the_binary",
        t,
        &serde_json::to_vec(&env).unwrap(),
        &[RefCode::Ref509],
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Over generated January populations: the honest fold verifies with every proof, and dropping any one ticket
    /// leaves every remaining proof valid and the fold refused as incomplete.
    #[test]
    fn dropping_any_ticket_is_caught_by_the_census(
        nets in prop::collection::vec(-1_000_000_000_000i128..1_000_000_000_000, 1..12),
        drop in any::<prop::sample::Index>(),
    ) {
        let tickets: Vec<Ticket> = nets
            .iter()
            .enumerate()
            .map(|(i, &n)| tk(&format!("t-{i:03}"), &format!("2027-01-{:02}", 1 + i % 28), n, None))
            .collect();
        let cut = Digest::of("test-cut", 1, b"head");
        let m = CensusManifest::build("s", JAN, cut, (0, 99), &tickets, vec![]).unwrap();
        let honest = Fold::build(JAN, tickets.clone());
        let d = fold_bundle("prop-honest", &honest, Some(&m));
        let r = verify_bundle(&d).unwrap();
        prop_assert_eq!((r.folds_complete, r.proofs_verified), (1, tickets.len() as u64));

        let mut short = tickets.clone();
        short.remove(drop.index(tickets.len()));
        let d = fold_bundle("prop-short", &Fold::build(JAN, short.clone()), Some(&m));
        match verify_bundle(&d) {
            Err(VerifyError::Refused(r)) => prop_assert_eq!(r.code, RefCode::Ref509),
            other => prop_assert!(false, "a fold missing one ticket gave {:?}", other),
        }
    }
}
