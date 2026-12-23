//! BD-013's claim model: each refusal it raises, its invariants as property tests, and its wire form.
//!
//! - Refusals REF-201, 210, 213, 214, 217, 230, 232, 705, 904 and 907: each is triggered, and its exit code, its
//!   code in a checked `FMT-ENV-1` envelope and its runnable next action are asserted.
//! - INV-CLAIM-1 (no value without basis and evidence class), INV-CLAIM-2 (no synthetic claim in the twin or Shadow
//!   store) and INV-CLAIM-3 (no joined-site error scale on an unjoined site without coverage and a widened prior)
//!   are checked over generated inputs, each with a planted violation.
//! - Claims round-trip byte for byte through their canonical encoding, which contains no JSON number.

use fwaste_core::claim::*;
use fwaste_core::ids::{
    ClaimId, MeasurandId, MethodId, ModelId, ObservationId, PrincipalId, RefId, RuleId, SourceId,
};
use fwaste_core::time::{Date, YearBasis};
use fwaste_core::units::{BasisVector, MassBasis};
use fwaste_core::{CoreError, RefCode};
use fwaste_wire::envelope::{Envelope, NextActionKind, World};
use fwaste_wire::exact::{Decimal, Exact};
use proptest::prelude::*;
use serde_json::Value;

// ------------------------------------------------------------------------------------------------------ helpers

fn rid(s: &str) -> RefId {
    RefId::new(s).unwrap()
}

fn cid(s: &str) -> ClaimId {
    ClaimId::new(s).unwrap()
}

/// `amount` tonnes (quantum 0.1 t) on the as-received basis.
fn t(amount: &str) -> Exact {
    Exact::new(
        Decimal::parse(amount).unwrap(),
        Decimal::parse("0.1").unwrap(),
        "t",
        "as_received",
    )
    .unwrap()
}

fn tenths(n: i64) -> Exact {
    Exact::from_quanta(
        i128::from(n),
        Decimal::parse("0.1").unwrap(),
        "t",
        "as_received",
    )
    .unwrap()
}

fn mass_basis() -> BasisVector {
    BasisVector {
        mass: Some(MassBasis::AsReceived),
        ..BasisVector::default()
    }
}

fn measured() -> EvidenceClass {
    EvidenceClass::Measured {
        instrument: InstrumentClass::CertifiedScale,
    }
}

fn back_cast() -> EvidenceClass {
    EvidenceClass::Reported {
        reporter: SourceId::new("epa.ghgrp_hh").unwrap(),
        method: MethodFlag::Other,
    }
}

fn synthetic() -> EvidenceClass {
    EvidenceClass::Synthetic {
        world: rid("sim-1"),
    }
}

/// A well-formed Reality claim: a measured point of 412.5 t on 2026-03-01.
fn draft(id: &str) -> ClaimDraft {
    ClaimDraft {
        id: cid(id),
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
        value: Representation::Point { value: t("412.5") },
        evidence: Some(measured()),
        knowledge: KnowledgeStatus::observed(Estimation::Known),
        lineage: vec![ObservationLineage {
            event: ObservationId::new("ticket-881").unwrap(),
            citations: vec![SourceId::new("op.tickets").unwrap()],
            shared_errors: vec![],
        }],
        ancestry: vec![],
        verification: Some(VerificationLevel::SourceInspected),
        basis: mass_basis(),
        forecast: None,
        supersedes: None,
    }
}

fn claim(id: &str) -> ClaimRecord {
    ClaimRecord::new(draft(id)).unwrap()
}

/// Assert `err` is a refusal with `code`, with the registry's exit, that crosses the wire in a checked envelope
/// whose next action is runnable (a resolved `fwaste` argv, or a human step with none). Returns the refusal.
fn refused(code: RefCode, err: CoreError) -> fwaste_core::Refusal {
    let CoreError::Refused(r) = err else {
        panic!("expected {code}, got {err:?}");
    };
    assert_eq!(r.code, code, "{r}");
    assert_eq!(r.exit().code(), code.def().exit, "{code}: exit");
    let bytes = r
        .envelope("claim.show", "2026-12-01T00:00:00Z")
        .to_canonical_bytes()
        .unwrap_or_else(|e| panic!("{code}: envelope fails FMT-ENV-1: {e}"));
    let env: Envelope = Envelope::decode(&bytes).unwrap();
    assert!(!env.ok);
    assert_eq!(env.exit.code(), code.def().exit);
    assert_eq!(env.refusals.len(), 1);
    assert_eq!(env.refusals[0].code, code.code());
    let next = &env.next_actions[0];
    match next.kind {
        NextActionKind::Cmd => {
            assert_eq!(next.argv[0], "fwaste", "{code}: {next:?}");
            assert!(
                next.argv.iter().all(|a| !a.contains('<')),
                "{code}: {next:?}"
            );
        }
        NextActionKind::Human => assert!(next.argv.is_empty() && !next.why.is_empty()),
    }
    r
}

fn member(
    method: &str,
    interp: SetInterpretation,
    assumptions: &str,
    lo: i64,
    hi: i64,
) -> SetMember {
    SetMember {
        method: MethodId::new(method).unwrap(),
        claim: cid(&format!("c-{method}")),
        evidence: measured(),
        basis: mass_basis(),
        knowledge: KnowledgeStatus::observed(Estimation::Known),
        semantics: SetSemantics {
            target: MeasurandId::new("remaining.airspace").unwrap(),
            interp,
            nominal_coverage: None,
            population: rid("lf-a"),
            conditioning: rid("cut-1"),
            assumptions: rid(assumptions),
            dependence: rid("dep-none"),
        },
        lo: tenths(lo),
        hi: tenths(hi),
    }
}

fn set(members: Vec<SetMember>, fusion: FusionRule) -> QuantitySet {
    QuantitySet::new(
        rid("set.lf-a.airspace"),
        rid("lf-a"),
        MeasurandId::new("remaining.airspace").unwrap(),
        mass_basis(),
        members,
        fusion,
        CoverageTier::QuantifiedOneMethod,
    )
    .unwrap()
}

/// A combined interval's bounds.
fn bounds(c: Combined) -> (Exact, Exact) {
    match c {
        Combined::Interval { lo, hi, .. } => (lo, hi),
        other => panic!("expected an interval, got {other:?}"),
    }
}

fn invalid(r: CoreResult) -> String {
    match r {
        Err(CoreError::Invalid(m)) => m,
        other => panic!("expected an invalid-input error, got {other:?}"),
    }
}

type CoreResult = Result<(), CoreError>;

// ----------------------------------------------------------------------------------------- refusals, one each

#[test]
fn ref_201_an_estimated_value_exceeds_a_known_only_ceiling() {
    assert!(claim("c-1").require_known().is_ok());
    let mut d = draft("c-2");
    d.knowledge.estimation = Estimation::Estimated;
    let r = refused(
        RefCode::Ref201,
        ClaimRecord::new(d).unwrap().require_known().unwrap_err(),
    );
    assert!(r.cause.contains("c-2"));
    let mut d = draft("c-3");
    d.knowledge.estimation = Estimation::Unknown;
    invalid(ClaimRecord::new(d).unwrap().require_known());
}

#[test]
fn ref_210_a_claim_without_evidence_class_or_basis_is_refused() {
    let mut d = draft("c-1");
    d.evidence = None;
    let r = refused(RefCode::Ref210, ClaimRecord::new(d).unwrap_err());
    assert_eq!(r.next().argv, ["fwaste", "claim", "why", "c-1"]);

    let mut d = draft("c-1");
    d.basis = BasisVector::default();
    refused(RefCode::Ref210, ClaimRecord::new(d).unwrap_err());

    // The same through the decoder: a producer that drops either key is refused, not defaulted.
    let good = claim("c-1").to_canonical_bytes().unwrap();
    for key in ["evidence", "basis"] {
        let mut v: Value = serde_json::from_slice(&good).unwrap();
        v.as_object_mut().unwrap().remove(key);
        let bytes = serde_json::to_vec(&v).unwrap();
        refused(RefCode::Ref210, ClaimRecord::decode(&bytes).unwrap_err());
    }
    let mut v: Value = serde_json::from_slice(&good).unwrap();
    v["basis"] = serde_json::json!({"mass": null, "volume": null, "energy": null, "price": null, "acct": null, "year": null});
    refused(
        RefCode::Ref210,
        ClaimRecord::decode(&serde_json::to_vec(&v).unwrap()).unwrap_err(),
    );
    // A missing knowledge status is malformed input.
    let mut v: Value = serde_json::from_slice(&good).unwrap();
    v.as_object_mut().unwrap().remove("knowledge");
    assert!(matches!(
        ClaimRecord::decode(&serde_json::to_vec(&v).unwrap()),
        Err(CoreError::Invalid(_))
    ));
}

#[test]
fn ref_213_statistical_or_structural_members_are_not_intersected() {
    use SetInterpretation::*;
    // Three 95% intervals: their intersection would cover the truth with probability 0.95³ = 0.857375.
    let stats = set(
        vec![
            member("survey", StatisticalInterval, "a-1", 10, 30),
            member("ghgrp", StatisticalInterval, "a-1", 15, 35),
            member("state", StatisticalInterval, "a-1", 12, 28),
        ],
        FusionRule::Intersect,
    );
    let r = refused(RefCode::Ref213, stats.combine().unwrap_err());
    assert_eq!(
        r.next().argv,
        ["fwaste", "claim", "fuse", "--rule", "union"]
    );
    assert_eq!(r.evidence.len(), 3);
    // Structural alternatives likewise; and enclosures under two different assumption sets.
    for members in [
        vec![
            member("m1", StructuralAlternative, "a-1", 10, 30),
            member("m2", CertifiedEnclosure, "a-1", 15, 35),
        ],
        vec![
            member("m1", CertifiedEnclosure, "a-1", 10, 30),
            member("m2", CertifiedEnclosure, "a-2", 15, 35),
        ],
    ] {
        refused(
            RefCode::Ref213,
            set(members, FusionRule::Intersect).combine().unwrap_err(),
        );
    }
    // The same statistical members combine as a union, and a point read of the set is still refused.
    let union = set(stats.members().to_vec(), FusionRule::Union);
    assert_eq!(bounds(union.combine().unwrap()), (tenths(10), tenths(35)));
    let p = stats.point().unwrap_err();
    assert_eq!(p.refusal.code, RefCode::Ref213);
}

#[test]
fn ref_214_shared_ancestry_is_never_assumed_independent() {
    let a = claim("c-a");
    let mut d = draft("c-b");
    d.lineage[0].event = ObservationId::new("ticket-882").unwrap();
    let b = ClaimRecord::new(d).unwrap();
    assert!(assume_independent(&a, &b).is_ok());

    // One survey cited twice is one event.
    let mut d = draft("c-c");
    d.lineage[0].citations = vec![SourceId::new("state.report").unwrap()];
    let r = refused(
        RefCode::Ref214,
        assume_independent(&a, &ClaimRecord::new(d).unwrap()).unwrap_err(),
    );
    assert_eq!(r.next().argv, ["fwaste", "claim", "lineage", "c-a"]);
    assert!(r.evidence[0].contains("ticket-881"));

    // A shared common-mode error, and a calibration shared through a derived claim's ancestry.
    let mut d = draft("c-d");
    d.lineage = vec![ObservationLineage {
        event: ObservationId::new("survey-2025").unwrap(),
        citations: vec![],
        shared_errors: vec![rid("gps-datum-shift")],
    }];
    let d1 = ClaimRecord::new(d.clone()).unwrap();
    d.id = cid("c-e");
    d.lineage[0].event = ObservationId::new("survey-2026").unwrap();
    refused(
        RefCode::Ref214,
        assume_independent(&d1, &ClaimRecord::new(d).unwrap()).unwrap_err(),
    );

    let calibrated = EvidenceClass::ModelledCalibrated {
        model: ModelId::new("settlement-v2").unwrap(),
        calibration: rid("cal-2025"),
    };
    let mut x = draft("c-x");
    x.lineage.clear();
    x.evidence = Some(calibrated.clone());
    let mut y = draft("c-y");
    y.lineage.clear();
    y.evidence = Some(EvidenceClass::Derived {
        derivation: rid("life-from-airspace"),
    });
    y.ancestry = vec![Ancestor {
        claim: cid("c-z"),
        evidence: calibrated,
        world: World::Reality,
    }];
    let r = refused(
        RefCode::Ref214,
        assume_independent(&ClaimRecord::new(x).unwrap(), &ClaimRecord::new(y).unwrap())
            .unwrap_err(),
    );
    assert!(r.evidence.iter().any(|e| e.contains("cal-2025")));
}

#[test]
fn ref_217_an_absent_row_is_not_a_censored_value_or_a_zero() {
    let rec = |class, applicability: Option<&str>| AbsenceRecord {
        class,
        source: SourceId::new("epa.ghgrp_hh").unwrap(),
        effort: Some("searched RY2010-2023".to_string()),
        expires: Some(Date::new(2027, 1, 1).unwrap()),
        applicability: applicability.map(cid),
    };
    assert!(
        read_absent(
            &rec(AbsenceClass::A3, Some("c-threshold")),
            AbsentReading::Censored
        )
        .is_ok()
    );
    for (class, app, reading) in [
        (AbsenceClass::A3, Some("c-threshold"), AbsentReading::Zero),
        (AbsenceClass::A5, None, AbsentReading::Censored),
        (AbsenceClass::A5, None, AbsentReading::Zero),
        (AbsenceClass::A1, None, AbsentReading::Censored),
        (AbsenceClass::A2, None, AbsentReading::Zero),
        (AbsenceClass::A4, None, AbsentReading::Censored),
        (AbsenceClass::A0, None, AbsentReading::Zero),
    ] {
        let r = refused(
            RefCode::Ref217,
            read_absent(&rec(class, app), reading).unwrap_err(),
        );
        assert!(!r.evidence.is_empty(), "{class:?}");
    }
    // An A3 record without its applicability claim, or an A2 without expiry, is not a valid claim value.
    let mut d = draft("c-1");
    d.value = Representation::Absent {
        absence: rec(AbsenceClass::A3, None),
    };
    invalid(ClaimRecord::new(d.clone()).map(|_| ()));
    let mut a2 = rec(AbsenceClass::A2, None);
    a2.expires = None;
    d.value = Representation::Absent { absence: a2 };
    invalid(ClaimRecord::new(d).map(|_| ()));
}

#[test]
fn confirmed_absence_checks_the_link_period_and_knowledge_at_the_original_cut() {
    let mut a = draft("missing-row");
    let rec = |class, link: Option<&str>| Representation::Absent {
        absence: AbsenceRecord {
            class,
            source: SourceId::new("epa.ghgrp_hh").unwrap(),
            effort: None,
            expires: None,
            applicability: link.map(cid),
        },
    };
    let confirmed = |id| Availability::ConfirmedCensored {
        applicability: cid(id),
    };
    a.value = rec(AbsenceClass::A3, Some("threshold"));
    a.knowledge.estimation = Estimation::Unknown;
    for state in [
        Availability::Observed,
        Availability::MissingUnknown,
        confirmed("unrelated"),
    ] {
        a.knowledge.availability = state;
        invalid(ClaimRecord::new(a.clone()).map(|_| ()));
    }
    a.knowledge.availability = confirmed("threshold");
    let row = ClaimRecord::new(a.clone()).unwrap();
    let mut proof = draft("threshold");
    proof.measurand.id = MeasurandId::new("generation.applicability").unwrap();
    proof.value = Representation::Category {
        category: "below_threshold".into(),
    };
    let good = ClaimRecord::new(proof.clone()).unwrap();
    row.check_absence_reading(AbsentReading::Censored, Some(&good))
        .unwrap();
    refused(
        RefCode::Ref217,
        row.check_absence_reading(AbsentReading::Zero, Some(&good))
            .unwrap_err(),
    );
    refused(
        RefCode::Ref217,
        row.check_absence_reading(AbsentReading::Censored, None)
            .unwrap_err(),
    );
    for i in 0..10 {
        let mut wrong = proof.clone();
        match i {
            0 => wrong.id = cid("other"),
            1 => wrong.world = World::Shadow,
            2 => wrong.subject = rid("site.lf-b"),
            3 => wrong.as_of = "2026-03-02T08:00:01Z".into(),
            4 => {
                wrong.valid_from = Date::new(2026, 2, 28).unwrap();
                wrong.valid_to = a.valid_from;
            }
            5 => wrong.knowledge.estimation = Estimation::Estimated,
            6 => {
                wrong.knowledge.freshness = Freshness::Stale {
                    clock: rid("annual"),
                }
            }
            7 => {
                wrong.knowledge.visibility = Visibility::Redacted {
                    scope: rid("tenant"),
                }
            }
            8 => {
                wrong.knowledge.consistency = Consistency::Conflicted {
                    contradiction: rid("two"),
                }
            }
            _ => wrong.knowledge.availability = Availability::Unmatched,
        }
        let wrong = ClaimRecord::new(wrong).unwrap();
        refused(
            RefCode::Ref217,
            row.check_absence_reading(AbsentReading::Censored, Some(&wrong))
                .unwrap_err(),
        );
    }
    a.knowledge.availability = confirmed("missing-row");
    a.value = rec(AbsenceClass::A3, Some("missing-row"));
    invalid(ClaimRecord::new(a.clone()).map(|_| ()));
    a.value = rec(AbsenceClass::A5, None);
    invalid(ClaimRecord::new(a.clone()).map(|_| ()));
    for state in [Availability::MissingUnknown, Availability::Unmatched] {
        a.knowledge.availability = state;
        let unknown = ClaimRecord::new(a.clone()).unwrap();
        refused(
            RefCode::Ref217,
            unknown
                .check_absence_reading(AbsentReading::Censored, Some(&good))
                .unwrap_err(),
        );
    }
    a.value = rec(AbsenceClass::A5, Some("threshold"));
    invalid(ClaimRecord::new(a).map(|_| ()));
}

#[test]
fn ref_230_a_point_of_a_set_only_quantity_returns_the_set() {
    use SetInterpretation::*;
    let s = set(
        vec![
            member("survey", CertifiedEnclosure, "a-1", 100, 300),
            member("permit", PartialIdentification, "a-1", 150, 400),
        ],
        FusionRule::Intersect,
    );
    let p = s.point().unwrap_err();
    let r = refused(
        RefCode::Ref230,
        fwaste_core::CoreError::Refused(p.refusal.clone()),
    );
    assert_eq!(r.next().argv, ["fwaste", "site", "show", "lf-a", "--set"]);
    assert_eq!(p.set, s, "the refusal returns the whole set");
    assert_eq!(bounds(p.combined.clone()), (tenths(150), tenths(300)));
    // A member request by method is exempt: it is that method's claim, not the quantity's point.
    let m = s.member(&MethodId::new("permit").unwrap()).unwrap();
    assert_eq!((m.lo.clone(), m.hi.clone()), (tenths(150), tenths(400)));
    assert!(s.member(&MethodId::new("nope").unwrap()).is_none());
}

#[test]
fn ref_232_back_cast_history_is_not_a_measurement() {
    assert!(claim("c-1").cite_as_measured().is_ok());
    let mut d = draft("c-2");
    d.evidence = Some(back_cast());
    let r = refused(
        RefCode::Ref232,
        ClaimRecord::new(d).unwrap().cite_as_measured().unwrap_err(),
    );
    assert_eq!(r.next().argv, ["fwaste", "claim", "why", "c-2"]);
    // A derived wrapper does not hide a back-cast ancestor.
    let mut d = draft("c-3");
    d.evidence = Some(EvidenceClass::Derived {
        derivation: rid("sum-2010-2023"),
    });
    d.ancestry = vec![Ancestor {
        claim: cid("c-hist"),
        evidence: back_cast(),
        world: World::Reality,
    }];
    let r = refused(
        RefCode::Ref232,
        ClaimRecord::new(d).unwrap().cite_as_measured().unwrap_err(),
    );
    assert!(r.cause.contains("c-hist"));
    // Other reported methods are reported, not measured.
    let mut d = draft("c-4");
    d.evidence = Some(EvidenceClass::Reported {
        reporter: SourceId::new("epa.ghgrp_hh").unwrap(),
        method: MethodFlag::Scales,
    });
    assert!(
        invalid(ClaimRecord::new(d).unwrap().cite_as_measured()).contains("cite it as reported")
    );
}

#[test]
fn ref_705_shadow_data_never_reach_the_twin() {
    assert!(admit(Store::Twin, &claim("c-1")).is_ok());
    let mut d = draft("c-2");
    d.world = World::Shadow;
    let shadow = ClaimRecord::new(d).unwrap();
    refused(RefCode::Ref705, admit(Store::Twin, &shadow).unwrap_err());
    assert!(admit(Store::Shadow, &shadow).is_ok());
    // A Reality claim derived from Shadow data is still Shadow data.
    let mut d = draft("c-3");
    d.ancestry = vec![Ancestor {
        claim: cid("c-2"),
        evidence: measured(),
        world: World::Shadow,
    }];
    refused(
        RefCode::Ref705,
        admit(Store::Twin, &ClaimRecord::new(d).unwrap()).unwrap_err(),
    );
}

#[test]
fn ref_904_a_contradiction_is_shown_never_averaged() {
    use SetInterpretation::*;
    let s = set(
        vec![
            member("ghgrp", CertifiedEnclosure, "a-1", 100, 200),
            member("state", CertifiedEnclosure, "a-1", 250, 300),
        ],
        FusionRule::Intersect,
    );
    let Combined::Empty { contradiction } = s.combine().unwrap() else {
        panic!("disjoint enclosures must not intersect");
    };
    assert_eq!(contradiction.members.len(), 2);
    let p = s.point().unwrap_err();
    let r = refused(
        RefCode::Ref904,
        fwaste_core::CoreError::Refused(p.refusal.clone()),
    );
    assert_eq!(
        r.next().argv,
        ["fwaste", "twin", "conflict", "show", "set.lf-a.airspace"]
    );
    assert_eq!(
        r.evidence,
        ["ghgrp: [10.0, 20.0] t", "state: [25.0, 30.0] t"]
    );
    // Touching bounds intersect in a single value; they do not contradict.
    let touching = set(
        vec![
            member("ghgrp", CertifiedEnclosure, "a-1", 100, 250),
            member("state", CertifiedEnclosure, "a-1", 250, 300),
        ],
        FusionRule::Intersect,
    );
    assert_eq!(
        bounds(touching.combine().unwrap()),
        (tenths(250), tenths(250))
    );
}

#[test]
fn ref_907_inv_claim_3_every_transfer_case() {
    // All 64 combinations: refused exactly when a joined, above-threshold reference class reaches an unjoined or
    // sub-threshold site under a rule that lacks the coverage indicator or the widened prior.
    let mut refusals = 0;
    for bits in 0u8..64 {
        let b = |i: u8| bits & (1 << i) != 0;
        let from = CoverageIndicator {
            joined: b(0),
            sub_threshold: b(1),
        };
        let to = CoverageIndicator {
            joined: b(2),
            sub_threshold: b(3),
        };
        let rule = TransferRule {
            id: RuleId::new("transfer.error-scale").unwrap(),
            declares_coverage_indicator: b(4),
            widened_prior: b(5),
        };
        let expect = from.joined
            && !from.sub_threshold
            && (!to.joined || to.sub_threshold)
            && !(rule.declares_coverage_indicator && rule.widened_prior);
        match check_transfer(from, to, &rule) {
            Ok(()) => assert!(!expect, "{bits:06b} allowed"),
            Err(e) => {
                assert!(expect, "{bits:06b} refused");
                refused(RefCode::Ref907, e);
                refusals += 1;
            }
        }
    }
    assert_eq!(
        refusals, 9,
        "1 reference class × 3 weaker targets × 3 incomplete rules"
    );
}

// --------------------------------------------------------------------------------------- constructors, edges

#[test]
fn constructors_reject_invalid_states() {
    // OPEN-CLAIM-1: elicited claims are not allowed in v1.
    let mut d = draft("c-1");
    d.evidence = Some(EvidenceClass::Elicited {
        panel: rid("panel-1"),
    });
    assert!(invalid(ClaimRecord::new(d).map(|_| ())).contains("OPEN-CLAIM-1"));
    // A synthetic claim exists only in a Sim world.
    let mut d = draft("c-1");
    d.evidence = Some(synthetic());
    invalid(ClaimRecord::new(d.clone()).map(|_| ()));
    d.world = World::Sim;
    assert!(ClaimRecord::new(d).is_ok());
    // Empty valid time, a bad transaction time, crossed or mismatched interval bounds, an empty category.
    let mut d = draft("c-1");
    d.valid_to = d.valid_from;
    invalid(ClaimRecord::new(d).map(|_| ()));
    let mut d = draft("c-1");
    d.as_of = "2026-03-02 08:00".to_string();
    invalid(ClaimRecord::new(d).map(|_| ()));
    for (lo, hi) in [
        (t("5.0"), t("4.9")),
        (
            t("1.0"),
            Exact::new(
                Decimal::parse("2.0").unwrap(),
                Decimal::parse("0.1").unwrap(),
                "st",
                "as_received",
            )
            .unwrap(),
        ),
    ] {
        let mut d = draft("c-1");
        d.value = Representation::Interval {
            interval: IntervalKind::CertifiedEnclosure,
            lo,
            hi,
        };
        invalid(ClaimRecord::new(d).map(|_| ()));
    }
    let mut d = draft("c-1");
    d.value = Representation::Category {
        category: " ".to_string(),
    };
    invalid(ClaimRecord::new(d).map(|_| ()));

    // Sets: two or more members, one per method, each on the set's measurand.
    use SetInterpretation::*;
    let new = |members| {
        QuantitySet::new(
            rid("s"),
            rid("lf-a"),
            MeasurandId::new("remaining.airspace").unwrap(),
            mass_basis(),
            members,
            FusionRule::Union,
            CoverageTier::Catalogue,
        )
        .map(|_| ())
    };
    invalid(new(vec![member("m1", CertifiedEnclosure, "a", 1, 2)]));
    invalid(new(vec![
        member("m1", CertifiedEnclosure, "a", 1, 2),
        member("m1", CertifiedEnclosure, "a", 1, 3),
    ]));
    let mut other = member("m2", CertifiedEnclosure, "a", 1, 2);
    other.semantics.target = MeasurandId::new("design.capacity").unwrap();
    invalid(new(vec![
        member("m1", CertifiedEnclosure, "a", 1, 2),
        other,
    ]));
    let mut elicited = member("m2", CertifiedEnclosure, "a", 1, 2);
    elicited.evidence = EvidenceClass::Elicited { panel: rid("p") };
    invalid(new(vec![
        member("m1", CertifiedEnclosure, "a", 1, 2),
        elicited,
    ]));
}

#[test]
fn intersection_is_computed_only_on_a_common_basis() {
    use SetInterpretation::*;
    let mut dry = member("lab", CertifiedEnclosure, "a-1", 100, 200);
    dry.basis = BasisVector {
        mass: Some(MassBasis::Dry),
        ..BasisVector::default()
    };
    let s = set(
        vec![member("survey", CertifiedEnclosure, "a-1", 100, 300), dry],
        FusionRule::Intersect,
    );
    assert!(matches!(
        s.combine().unwrap(),
        Combined::NotComputable { .. }
    ));
    // Model-indexed and named-fusion sets are read member by member.
    for fusion in [
        FusionRule::ModelIndexed,
        FusionRule::NamedFusion {
            procedure: rid("bayes-v1"),
            calibration: rid("cal-1"),
        },
    ] {
        let s = set(
            vec![
                member("m1", StructuralAlternative, "a-1", 1, 2),
                member("m2", StructuralAlternative, "a-2", 3, 4),
            ],
            fusion,
        );
        assert!(matches!(
            s.combine().unwrap(),
            Combined::NotComputable { .. }
        ));
        assert_eq!(s.point().unwrap_err().refusal.code, RefCode::Ref230);
    }
}

#[test]
fn a_combined_interval_is_a_derived_claim_with_its_members_weakest_knowledge() {
    use SetInterpretation::*;
    let mut weak = member("permit", PartialIdentification, "a-1", 150, 400);
    weak.knowledge.estimation = Estimation::Estimated;
    weak.knowledge.freshness = Freshness::Stale {
        clock: rid("permit-renewal"),
    };
    let s = set(
        vec![member("survey", CertifiedEnclosure, "a-1", 100, 300), weak],
        FusionRule::Intersect,
    );
    let Combined::Interval {
        evidence,
        basis,
        knowledge,
        ..
    } = s.combine().unwrap()
    else {
        panic!("overlapping enclosures intersect");
    };
    assert_eq!(
        evidence,
        EvidenceClass::Derived {
            derivation: rid("set.lf-a.airspace")
        }
    );
    assert_eq!(basis, mass_basis());
    assert_eq!(knowledge.estimation, Estimation::Estimated);
    assert_eq!(
        knowledge.freshness,
        Freshness::Stale {
            clock: rid("permit-renewal")
        }
    );
    assert_eq!(knowledge.visibility, Visibility::Visible);
}

#[test]
fn a_twin_claim_enters_a_sim_world_only_relabelled() {
    let twin = claim("c-1");
    invalid(admit(Store::Sim, &twin));
    let sim = relabel_for_sim(&twin, cid("c-1.sim"), rid("world-7")).unwrap();
    assert_eq!(sim.world(), World::Sim);
    assert_eq!(sim.evidence().name(), "synthetic");
    assert_eq!(sim.ancestry().last().unwrap().claim, cid("c-1"));
    assert!(admit(Store::Sim, &sim).is_ok());
    invalid(admit(Store::Twin, &sim));
    invalid(admit(Store::Shadow, &sim));
}

#[test]
fn year_bases_cross_the_wire_as_strings() {
    for (b, s) in [
        (YearBasis::Calendar, "\"calendar\""),
        (YearBasis::Reporting, "\"reporting\""),
        (YearBasis::fiscal(9).unwrap(), "\"fiscal-09\""),
        (YearBasis::fiscal(12).unwrap(), "\"fiscal-12\""),
    ] {
        assert_eq!(serde_json::to_string(&b).unwrap(), s);
        assert_eq!(serde_json::from_str::<YearBasis>(s).unwrap(), b);
    }
    for bad in [
        "\"fiscal-01\"",
        "\"fiscal-13\"",
        "\"fiscal-9\"",
        "\"fiscal\"",
        "\"Calendar\"",
        "9",
    ] {
        assert!(serde_json::from_str::<YearBasis>(bad).is_err(), "{bad}");
    }
}

// ----------------------------------------------------------------------------------------------- properties

fn arb_evidence() -> impl Strategy<Value = EvidenceClass> {
    prop_oneof![
        Just(measured()),
        Just(EvidenceClass::Measured {
            instrument: InstrumentClass::Survey
        }),
        Just(back_cast()),
        Just(EvidenceClass::Reported {
            reporter: SourceId::new("state.ar").unwrap(),
            method: MethodFlag::Calculated
        }),
        Just(EvidenceClass::Derived {
            derivation: rid("d-1")
        }),
        Just(EvidenceClass::ModelledAuthority { set: rid("caa-l0") }),
        Just(EvidenceClass::ModelledUncalibrated {
            model: ModelId::new("landgem").unwrap()
        }),
        Just(EvidenceClass::Assumed {
            by: PrincipalId::new("analyst-1").unwrap(),
            reason: rid("r-1")
        }),
        Just(EvidenceClass::Assertion {
            by: PrincipalId::new("agent-2").unwrap()
        }),
        Just(synthetic()),
    ]
}

fn arb_world() -> impl Strategy<Value = World> {
    prop_oneof![
        Just(World::Sim),
        Just(World::Replay),
        Just(World::Shadow),
        Just(World::Reality)
    ]
}

fn arb_knowledge() -> impl Strategy<Value = KnowledgeStatus> {
    (0u8..6, any::<bool>(), any::<bool>(), any::<bool>(), 0u8..3).prop_map(|(a, f, c, v, e)| {
        KnowledgeStatus {
            availability: match a {
                0 => Availability::Observed,
                1 => Availability::NotObservableInLane { lane: Lane::Public },
                2 => Availability::MissingUnknown,
                3 => Availability::Unmatched,
                4 => Availability::ConfirmedCensored {
                    applicability: cid("c-app"),
                },
                _ => Availability::NotApplicable,
            },
            freshness: if f {
                Freshness::Stale {
                    clock: rid("lmop-wip"),
                }
            } else {
                Freshness::Current
            },
            consistency: if c {
                Consistency::Conflicted {
                    contradiction: rid("x-1"),
                }
            } else {
                Consistency::Consistent
            },
            visibility: if v {
                Visibility::Redacted {
                    scope: rid("tenant-a"),
                }
            } else {
                Visibility::Visible
            },
            estimation: [
                Estimation::Known,
                Estimation::Estimated,
                Estimation::Unknown,
            ][usize::from(e)],
        }
    })
}

fn arb_value() -> impl Strategy<Value = Representation> {
    prop_oneof![
        (any::<i64>()).prop_map(|n| Representation::Point { value: tenths(n) }),
        (any::<i32>(), 0u32..1_000_000).prop_map(|(lo, w)| Representation::Interval {
            interval: IntervalKind::PartialIdentification,
            lo: tenths(i64::from(lo)),
            hi: tenths(i64::from(lo) + i64::from(w)),
        }),
        "[a-z]{1,12}".prop_map(|category| Representation::Category { category }),
        Just(Representation::Set { set: rid("set-1") }),
    ]
}

fn arb_basis() -> impl Strategy<Value = BasisVector> {
    (any::<bool>(), any::<bool>(), 2u8..13).prop_map(|(mass, year, m)| BasisVector {
        mass: if mass || !year {
            Some(MassBasis::Dry)
        } else {
            None
        },
        year: if year {
            Some(YearBasis::fiscal(m).unwrap())
        } else {
            None
        },
        ..BasisVector::default()
    })
}

/// Every JSON number in `v`, by path.
fn numbers(v: &Value, path: String, out: &mut Vec<String>) {
    match v {
        Value::Number(_) => out.push(path),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, x)| numbers(x, format!("{path}[{i}]"), out)),
        Value::Object(o) => o
            .iter()
            .for_each(|(k, x)| numbers(x, format!("{path}.{k}"), out)),
        _ => {}
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// INV-CLAIM-1: every claim's wire form carries its basis, evidence class and knowledge status beside the value,
    /// holds no JSON number, and round-trips byte for byte. Dropping the evidence class or basis is refused.
    #[test]
    fn inv_claim_1_no_value_without_basis_and_evidence(
        evidence in arb_evidence(),
        knowledge in arb_knowledge(),
        value in arb_value(),
        basis in arb_basis(),
        drop in 0usize..3,
    ) {
        let mut d = draft("c-p");
        d.world = if matches!(evidence, EvidenceClass::Synthetic { .. }) { World::Sim } else { World::Reality };
        d.evidence = Some(evidence.clone());
        d.knowledge = knowledge.clone();
        d.value = value.clone();
        d.basis = basis;
        let c = ClaimRecord::new(d).unwrap();
        let r = c.reading();
        prop_assert_eq!((r.value, r.basis, r.evidence, r.knowledge), (&value, &basis, &evidence, &knowledge));

        let bytes = c.to_canonical_bytes().unwrap();
        let back = ClaimRecord::decode(&bytes).unwrap();
        prop_assert_eq!(&back, &c);
        prop_assert_eq!(back.to_canonical_bytes().unwrap(), bytes.clone());

        let v: Value = serde_json::from_slice(&bytes).unwrap();
        let mut found = Vec::new();
        numbers(&v, String::new(), &mut found);
        prop_assert!(found.is_empty(), "bare numbers at {:?}", found);
        prop_assert!(v["evidence"]["class"].is_string());
        prop_assert!(v["basis"].as_object().unwrap().values().any(|b| !b.is_null()));
        for k in ["availability", "freshness", "consistency", "visibility", "estimation"] {
            prop_assert!(!v["knowledge"][k].is_null(), "knowledge.{}", k);
        }

        // Planted violation: the same bytes with the evidence class or basis removed, or the basis emptied.
        let mut planted = v.clone();
        match drop {
            0 => { planted.as_object_mut().unwrap().remove("evidence"); }
            1 => { planted.as_object_mut().unwrap().remove("basis"); }
            _ => { planted["basis"] = serde_json::json!({"mass": null, "volume": null, "energy": null, "price": null, "acct": null, "year": null}); }
        }
        let err = ClaimRecord::decode(&serde_json::to_vec(&planted).unwrap()).unwrap_err();
        prop_assert_eq!(err.refusal().map(|r| r.code), Some(RefCode::Ref210));
    }

    /// INV-CLAIM-2: the twin and Shadow stores admit a claim exactly when neither it nor any ancestor is synthetic
    /// (and the world fits the store); Shadow data never reach the twin.
    #[test]
    fn inv_claim_2_no_synthetic_claim_in_the_twin_or_shadow_store(
        world in arb_world(),
        evidence in arb_evidence(),
        ancestry in prop::collection::vec((arb_world(), arb_evidence()), 0..4),
    ) {
        let mut d = draft("c-p");
        d.world = world;
        d.evidence = Some(evidence.clone());
        d.ancestry = ancestry.iter().enumerate().map(|(i, (w, e))| Ancestor {
            claim: cid(&format!("c-anc-{i}")),
            evidence: e.clone(),
            world: *w,
        }).collect();
        let c = match ClaimRecord::new(d) {
            Ok(c) => c,
            Err(_) => {
                // Only a synthetic claim outside a Sim world is unconstructible.
                prop_assert!(
                    matches!(evidence, EvidenceClass::Synthetic { .. }) && world != World::Sim,
                    "only a synthetic claim outside a Sim world is unconstructible"
                );
                return Ok(());
            }
        };
        let synthetic = matches!(evidence, EvidenceClass::Synthetic { .. })
            || ancestry.iter().any(|(_, e)| matches!(e, EvidenceClass::Synthetic { .. }));
        let shadow = world == World::Shadow || ancestry.iter().any(|(w, _)| *w == World::Shadow);
        let twin = admit(Store::Twin, &c);
        prop_assert_eq!(twin.is_ok(), !synthetic && !shadow && world == World::Reality);
        if !synthetic && shadow {
            prop_assert_eq!(twin.unwrap_err().refusal().map(|r| r.code), Some(RefCode::Ref705));
        }
        prop_assert_eq!(
            admit(Store::Shadow, &c).is_ok(),
            !synthetic && matches!(world, World::Shadow | World::Reality)
        );
        prop_assert_eq!(admit(Store::Sim, &c).is_ok(), world == World::Sim);
    }

    /// Intersection: jointly valid members intersect to the interval inside every member, or to a contradiction
    /// that shows every member; a union is the hull; a point is never given.
    #[test]
    fn intersection_and_union_are_exact(spans in prop::collection::vec((-1_000i64..1_000, 0i64..500), 2..6)) {
        use SetInterpretation::*;
        let members: Vec<SetMember> = spans.iter().enumerate().map(|(i, (lo, w))| {
            member(&format!("m{i}"), if i % 2 == 0 { CertifiedEnclosure } else { PartialIdentification }, "a-1", *lo, lo + w)
        }).collect();
        let max_lo = spans.iter().map(|(lo, _)| *lo).max().unwrap();
        let min_hi = spans.iter().map(|(lo, w)| lo + w).min().unwrap();
        let s = set(members.clone(), FusionRule::Intersect);
        match s.combine().unwrap() {
            Combined::Interval { lo, hi, .. } => {
                prop_assert!(max_lo <= min_hi);
                prop_assert_eq!((lo, hi), (tenths(max_lo), tenths(min_hi)));
                prop_assert_eq!(s.point().unwrap_err().refusal.code, RefCode::Ref230);
            }
            Combined::Empty { contradiction } => {
                prop_assert!(max_lo > min_hi);
                prop_assert_eq!(contradiction.members, members.clone());
                prop_assert_eq!(s.point().unwrap_err().refusal.code, RefCode::Ref904);
            }
            other => prop_assert!(false, "{:?}", other),
        }
        let min_lo = spans.iter().map(|(lo, _)| *lo).min().unwrap();
        let max_hi = spans.iter().map(|(lo, w)| lo + w).max().unwrap();
        prop_assert_eq!(
            bounds(set(members, FusionRule::Union).combine().unwrap()),
            (tenths(min_lo), tenths(max_hi))
        );
    }
}

#[test]
fn inv_claim_2_planted_a_derived_wrapper_does_not_hide_synthetic_ancestry() {
    let mut d = draft("c-wrap");
    d.evidence = Some(EvidenceClass::Derived {
        derivation: rid("sum"),
    });
    d.ancestry = vec![Ancestor {
        claim: cid("c-sim"),
        evidence: synthetic(),
        world: World::Sim,
    }];
    let c = ClaimRecord::new(d).unwrap();
    assert!(invalid(admit(Store::Twin, &c)).contains("INV-CLAIM-2"));
    invalid(admit(Store::Shadow, &c));
}
