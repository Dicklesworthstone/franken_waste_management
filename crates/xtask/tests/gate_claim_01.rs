//! GATE-CLAIM-01 (BD-013; plan §8.7): `xtask check-envelopes` passes the claim model's own envelopes and names every
//! planted violation.
//!
//! The KA corpus is not registered yet (BD-024), so the gate runs here over the envelopes BD-013 emits, built by the
//! real claim code: a value result holding a claim, a set result holding a quantity set and its combined interval,
//! a refused point read that returns its set, and one refusal envelope for each code the claim model raises. They are
//! written to disk and checked through the library and through the real binary.

use fwaste_core::claim::*;
use fwaste_core::ids::{ClaimId, MeasurandId, MethodId, ObservationId, RefId, RuleId, SourceId};
use fwaste_core::time::Date;
use fwaste_core::units::{BasisVector, MassBasis};
use fwaste_core::{CoreError, Refusal};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, World};
use fwaste_wire::exact::{Decimal, Exact};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use xtask::envelopes::check_paths;

const AS_OF: &str = "2026-12-01T00:00:00Z";

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("gate-claim-01")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Scratch(d)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rid(s: &str) -> RefId {
    RefId::new(s).unwrap()
}

fn tenths(n: i128) -> Exact {
    Exact::from_quanta(n, Decimal::parse("0.1").unwrap(), "t", "as_received").unwrap()
}

fn basis() -> BasisVector {
    BasisVector {
        mass: Some(MassBasis::AsReceived),
        ..BasisVector::default()
    }
}

fn draft(id: &str) -> ClaimDraft {
    ClaimDraft {
        id: ClaimId::new(id).unwrap(),
        world: World::Reality,
        subject: rid("site.lf-a"),
        measurand: Measurand {
            id: MeasurandId::new("ticket.net_mass").unwrap(),
            family: MeasurandFamily::World {
                operator: rid("scale-ticket"),
            },
        },
        support: rid("ticket"),
        valid_from: Date::new(2026, 3, 1).unwrap(),
        valid_to: Date::new(2026, 3, 2).unwrap(),
        as_of: "2026-03-02T08:00:00Z".to_string(),
        cut: rid("cut-2026-03-02"),
        value: Representation::Point {
            value: tenths(4125),
        },
        evidence: Some(EvidenceClass::Measured {
            instrument: InstrumentClass::CertifiedScale,
        }),
        knowledge: KnowledgeStatus::observed(Estimation::Known),
        lineage: vec![ObservationLineage {
            event: ObservationId::new("ticket-881").unwrap(),
            citations: vec![SourceId::new("op.tickets").unwrap()],
            shared_errors: vec![],
        }],
        ancestry: vec![],
        verification: None,
        basis: basis(),
        forecast: None,
        supersedes: None,
    }
}

fn member(method: &str, lo: i128, hi: i128) -> SetMember {
    SetMember {
        method: MethodId::new(method).unwrap(),
        claim: ClaimId::new(&format!("c-{method}")).unwrap(),
        evidence: EvidenceClass::Measured {
            instrument: InstrumentClass::Survey,
        },
        basis: basis(),
        knowledge: KnowledgeStatus::observed(Estimation::Known),
        semantics: SetSemantics {
            target: MeasurandId::new("remaining.airspace").unwrap(),
            interp: SetInterpretation::CertifiedEnclosure,
            nominal_coverage: None,
            population: rid("lf-a"),
            conditioning: rid("cut-1"),
            assumptions: rid("a-1"),
            dependence: rid("dep-none"),
        },
        lo: tenths(lo),
        hi: tenths(hi),
    }
}

fn set(members: Vec<SetMember>) -> QuantitySet {
    QuantitySet::new(
        rid("set.lf-a.airspace"),
        rid("lf-a"),
        MeasurandId::new("remaining.airspace").unwrap(),
        basis(),
        members,
        FusionRule::Intersect,
        CoverageTier::QuantifiedOneMethod,
    )
    .unwrap()
}

fn envelope(verb: &str, exit: ExitCode, result: Value, refusal: Option<&Refusal>) -> Vec<u8> {
    Envelope {
        fmt: FmtEnv1,
        ok: exit == ExitCode::Ok,
        exit,
        verb: verb.to_string(),
        world: World::Reality,
        mandate: None,
        principal: None,
        plan_digest: None,
        as_of: AS_OF.to_string(),
        determinism: Determinism::Bitwise,
        result: Some(result),
        refusals: refusal.map(|r| vec![r.to_wire()]).unwrap_or_default(),
        next_actions: refusal.map(|r| vec![r.next()]).unwrap_or_default(),
        receipts: Vec::new(),
        no_claim: NoClaimFlags::NONE,
    }
    .to_canonical_bytes()
    .unwrap()
}

fn refusal(e: CoreError) -> Refusal {
    e.refusal().cloned().expect("a refusal")
}

/// Every envelope BD-013 emits today, by file name. Each is built by the claim code it describes.
fn corpus() -> Vec<(&'static str, Vec<u8>)> {
    let c = ClaimRecord::new(draft("c-1")).unwrap();
    let value = envelope(
        "claim.show",
        ExitCode::Ok,
        json!({"kind": "value", "claim": c}),
        None,
    );

    let overlapping = set(vec![
        member("survey", 1000, 3000),
        member("permit", 1500, 4000),
    ]);
    let combined = overlapping.combine().unwrap();
    let set_ok = envelope(
        "set.show",
        ExitCode::Ok,
        json!({"kind": "set", "set": overlapping, "combined": combined}),
        None,
    );
    // A point asked of the set: refused (REF-230), and the set comes back.
    let p = overlapping.point().unwrap_err();
    let point = envelope(
        "site.show",
        p.refusal.exit(),
        json!({"kind": "set", "set": p.set, "combined": p.combined}),
        Some(&p.refusal),
    );

    // One refusal envelope per code, each raised by the real rule.
    let mut est = draft("c-est");
    est.knowledge.estimation = Estimation::Estimated;
    let mut no_ev = draft("c-noev");
    no_ev.evidence = None;
    let mut cast = draft("c-cast");
    cast.evidence = Some(EvidenceClass::Reported {
        reporter: SourceId::new("epa.ghgrp_hh").unwrap(),
        method: MethodFlag::Other,
    });
    let mut shadow = draft("c-shadow");
    shadow.world = World::Shadow;
    let mut stats = member("stat", 1000, 2000);
    stats.semantics.interp = SetInterpretation::StatisticalInterval;
    let refusals = [
        ClaimRecord::new(est).unwrap().require_known().unwrap_err(),
        ClaimRecord::new(no_ev).unwrap_err(),
        set(vec![member("survey", 1000, 3000), stats])
            .combine()
            .unwrap_err(),
        assume_independent(&c, &ClaimRecord::new(draft("c-2")).unwrap()).unwrap_err(),
        read_absent(
            &AbsenceRecord {
                class: AbsenceClass::A5,
                source: SourceId::new("epa.ghgrp_hh").unwrap(),
                effort: None,
                expires: None,
                applicability: None,
            },
            AbsentReading::Zero,
        )
        .unwrap_err(),
        ClaimRecord::new(cast)
            .unwrap()
            .cite_as_measured()
            .unwrap_err(),
        admit(Store::Twin, &ClaimRecord::new(shadow).unwrap()).unwrap_err(),
        check_transfer(
            CoverageIndicator {
                joined: true,
                sub_threshold: false,
            },
            CoverageIndicator {
                joined: false,
                sub_threshold: false,
            },
            &TransferRule {
                id: RuleId::new("transfer.error-scale").unwrap(),
                declares_coverage_indicator: false,
                widened_prior: true,
            },
        )
        .unwrap_err(),
    ];
    let contradiction = set(vec![
        member("ghgrp", 1000, 2000),
        member("state", 2500, 3000),
    ])
    .point()
    .unwrap_err()
    .refusal;
    let mut lines: Vec<u8> = Vec::new();
    for r in refusals
        .into_iter()
        .map(refusal)
        .chain(std::iter::once(contradiction))
    {
        lines.extend(
            r.envelope("claim.show", AS_OF)
                .to_canonical_bytes()
                .unwrap(),
        );
        lines.push(b'\n');
    }
    vec![
        ("value.json", value),
        ("set.json", set_ok),
        ("point-refused.json", point),
        ("refusals.jsonl", lines),
    ]
}

fn write_corpus(dir: &Path) {
    for (name, bytes) in corpus() {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
}

fn run_bin(args: &[&Path]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("check-envelopes")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn the_claim_models_envelopes_pass_gate_claim_01() {
    let s = Scratch::new("pass");
    write_corpus(&s.0);
    let r = check_paths(std::slice::from_ref(&s.0)).unwrap();
    assert_eq!(r.violations, Vec::<String>::new());
    assert_eq!(
        (r.files, r.envelopes),
        (4, 3 + 9),
        "3 results and 9 refusal envelopes"
    );

    let (code, stdout) = run_bin(&[&s.0]);
    assert_eq!(code, 0, "{stdout}");
    let report: Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(report["envelopes"], 12);
    assert_eq!(report["violations"], json!([]));
}

#[test]
fn every_planted_violation_is_named() {
    let s = Scratch::new("planted");
    write_corpus(&s.0);
    let read = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(s.0.join(name)).unwrap()).unwrap()
    };
    let value = read("value.json");
    let set = read("set.json");

    let mut cases: Vec<(&str, Value, &str)> = Vec::new();
    let mut v = value.clone();
    v["result"]["claim"]["tons"] = json!(412);
    cases.push(("a JSON number", v, "bare number"));
    let mut v = value.clone();
    v["result"]["claim"]["tons"] = json!("412.5");
    cases.push(("a numeric string", v, "bare number"));
    for (key, rule) in [
        ("basis", "claim without a basis"),
        ("evidence", "claim without an evidence class"),
        ("knowledge", "claim without its knowledge state"),
    ] {
        let mut v = value.clone();
        v["result"]["claim"].as_object_mut().unwrap().remove(key);
        cases.push((key, v, rule));
    }
    let mut v = value.clone();
    v["result"]["price"] = v["result"]["claim"]["value"]["value"].clone();
    cases.push((
        "an exact outside a claim",
        v,
        "exact quantity outside a claim",
    ));
    let mut v = set.clone();
    v["result"]["set"]["members"][1]["knowledge"]
        .as_object_mut()
        .unwrap()
        .remove("estimation");
    cases.push((
        "a member without estimation",
        v,
        "claim without its knowledge state",
    ));
    let mut v = set.clone();
    v["result"]["combined"]["evidence"] = Value::Null;
    cases.push((
        "a combined interval without evidence",
        v,
        "exact quantity outside a claim",
    ));

    let mut missed = Vec::new();
    for (name, v, rule) in &cases {
        let d = Scratch::new(&format!("case-{}", name.replace(' ', "-")));
        std::fs::write(d.0.join("e.json"), serde_json::to_vec(v).unwrap()).unwrap();
        let r = check_paths(std::slice::from_ref(&d.0)).unwrap();
        if !r.violations.iter().any(|x| x.contains(rule)) {
            missed.push(format!("{name}: expected {rule:?}, got {:?}", r.violations));
        }
        let (code, _) = run_bin(&[&d.0]);
        if code != 3 {
            missed.push(format!("{name}: binary exited {code}, not 3"));
        }
    }
    // A file that is not FMT-ENV-1 is a violation, not a skip.
    let d = Scratch::new("not-an-envelope");
    std::fs::write(d.0.join("e.json"), br#"{"kind": "value"}"#).unwrap();
    let r = check_paths(std::slice::from_ref(&d.0)).unwrap();
    if !r.violations.iter().any(|x| x.contains("not FMT-ENV-1")) {
        missed.push(format!("not an envelope: {:?}", r.violations));
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn checking_nothing_is_never_a_pass() {
    let s = Scratch::new("empty");
    std::fs::write(s.0.join("notes.txt"), "no envelopes here").unwrap();
    assert!(
        check_paths(std::slice::from_ref(&s.0))
            .unwrap_err()
            .contains("no envelope found")
    );
    assert_eq!(run_bin(&[&s.0]).0, 5);
    assert_eq!(run_bin(&[&s.0.join("missing")]).0, 5);
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("check-envelopes")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
