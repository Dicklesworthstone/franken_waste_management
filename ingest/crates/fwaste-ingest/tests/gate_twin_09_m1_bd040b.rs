//! BD-040b (`GATE-TWIN-09` M1 arm, Review A16) integration, refusal, boundary, property, and fuzz tests.
//!
//! Covers all 6 `GATE-TWIN-09` M1 identity fixtures, `FWASTE-REF-255` refusals, `FWASTE-REF-231`
//! staleness boundary propagation, `INV-P13` bitemporal shrinking properties, canonical round-trip,
//! and parser defect-corpus fuzzing.

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::identity::{
    DateRange, EntityRef, IdentityEdge, IdentityGrade, IdentityRelation, IdentitySpine,
    JoinEvidence, LegalEntity, ProgramId, SupportLevel,
};
use fwaste_ingest::compile::identity_relations::{
    GateTwin09M1FixtureKind, GateTwin09M1Report, SourceFreshness, authorize_unit_mass_pooling,
    canonical_gate_twin_09_m1_scenario, certify_candidate_independent_edge, certify_point_geometry,
    evaluate_gate_twin_09_m1, forbid_geometry_union, parse_identity_scenario_json,
};
use fwaste_ingest::compile::owners::{DatedOwnerEdge, LegalRole, OwnerAliasTable};
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::claimcheck;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::time::Instant;

struct StepLog<'a> {
    step: &'a str,
    command: &'a str,
    exit_code: u8,
    envelope_bytes: &'a [u8],
    elapsed_ms: u64,
    refusal_codes: &'a [&'a str],
    next_actions: Vec<serde_json::Value>,
}

fn log_step(s: StepLog<'_>) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-TWIN-09",
            "bead": "BD-040b",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": s.step,
            "command": s.command,
            "exit_code": s.exit_code,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(s.envelope_bytes)),
            "duration_ms": s.elapsed_ms,
            "refusal_codes": s.refusal_codes,
            "next_actions": s.next_actions,
        })
    );
}

fn assert_refusal_envelope(
    refusal: &IngestRefusal,
    expected_code: u16,
    expected_exit: u8,
    verb: &str,
    as_of: &str,
) -> Vec<u8> {
    assert_eq!(refusal.code, expected_code);
    let env = refusal.envelope(verb, as_of);
    assert_eq!(env.exit.code(), expected_exit);
    assert_eq!(
        env.refusals[0].code,
        format!("FWASTE-REF-{expected_code:03}")
    );
    let bytes = to_canonical_bytes(&env).expect("canonical envelope");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("parse envelope");
    assert_eq!(validate(&envelope_schema(), &v), Vec::<String>::new());
    assert_eq!(claimcheck::check_envelope(&bytes).unwrap(), Vec::new());
    bytes
}

#[test]
fn gate_twin_09_m1_all_six_identity_fixtures_yield_expected_relations() {
    let t0 = Instant::now();
    let scenario = canonical_gate_twin_09_m1_scenario().expect("canonical scenario");
    let report = evaluate_gate_twin_09_m1(&scenario).expect("evaluate GATE-TWIN-09 M1");

    assert_eq!(report.total_fixtures, 6);
    assert_eq!(report.passed_fixtures, 6);
    assert!(
        report.all_passed,
        "all 6 GATE-TWIN-09 M1 fixtures must pass"
    );
    assert!(report.report_digest.starts_with("sha256:"));

    // Assert every single one of the 6 required fixtures explicitly.
    let by_kind = |k: GateTwin09M1FixtureKind| {
        report
            .outcomes
            .iter()
            .find(|o| o.fixture == k)
            .expect("fixture outcome present")
    };

    let f1 = by_kind(GateTwin09M1FixtureKind::TwoNeighboringSharedOwnerName);
    assert_eq!(f1.yielded_relation, IdentityRelation::CoLocated);
    assert!(!f1.auto_merged);
    assert!(f1.passed);

    let f2 = by_kind(GateTwin09M1FixtureKind::SiteWithMswAndCdUnits);
    assert_eq!(f2.yielded_relation, IdentityRelation::CoversUnit);
    assert_eq!(f2.support, SupportLevel::UnitLevel);
    assert_eq!(
        f2.forbidden_action_refusal.as_deref(),
        Some("FWASTE-REF-255")
    );
    assert_eq!(
        f2.next_action_argv,
        vec![
            "fwaste",
            "twin",
            "link",
            "review",
            "edge:cedar-site-crosswalk",
            "--relation"
        ]
    );
    assert!(f2.passed);

    let f3 = by_kind(GateTwin09M1FixtureKind::LargeParentParcel);
    assert_eq!(f3.yielded_relation, IdentityRelation::CandidateMatch);
    assert!(!f3.auto_merged);
    assert_eq!(
        f3.forbidden_action_refusal.as_deref(),
        Some("FWASTE-REF-255")
    );
    assert!(f3.passed);

    let f4 = by_kind(GateTwin09M1FixtureKind::DuplicatedRegulatoryIds);
    assert_eq!(f4.yielded_relation, IdentityRelation::CandidateMatch);
    assert_eq!(f4.yielded_grade, IdentityGrade::C);
    assert!(!f4.auto_merged);
    assert_eq!(
        f4.forbidden_action_refusal.as_deref(),
        Some("FWASTE-REF-900")
    );
    assert!(f4.passed);

    let f5 = by_kind(GateTwin09M1FixtureKind::CorporateAcquisition);
    assert_eq!(f5.yielded_relation, IdentityRelation::SameLegalEntity);
    assert_eq!(f5.support, SupportLevel::EntityLevel);
    assert!(f5.passed);

    let f6 = by_kind(GateTwin09M1FixtureKind::WrongCandidatePolygon);
    assert_eq!(f6.yielded_relation, IdentityRelation::CandidateMatch);
    assert!(!f6.auto_merged);
    assert_eq!(
        f6.forbidden_action_refusal.as_deref(),
        Some("FWASTE-REF-255")
    );
    assert!(f6.passed);

    // Byte-identical canonical JSON round-trip check.
    let raw1 = to_canonical_bytes(&report).expect("encode report");
    let decoded: GateTwin09M1Report = serde_json::from_slice(&raw1).expect("decode report");
    assert_eq!(decoded, report);
    let raw2 = to_canonical_bytes(&decoded).expect("re-encode report");
    assert_eq!(
        raw1, raw2,
        "GateTwin09M1Report round-trip must be byte-identical"
    );

    log_step(StepLog {
        step: "gate_twin_09_m1_six_fixtures",
        command: "fwaste-mirror twin-identity-relations",
        exit_code: 0,
        envelope_bytes: &raw1,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn unit_ref_255_candidate_parcel_union_and_site_crosswalk_unit_pooling() {
    let t0 = Instant::now();
    let scenario = canonical_gate_twin_09_m1_scenario().unwrap();

    // 1. Site-level crosswalk refused for unit-level mass pooling (`FWASTE-REF-255`, exit 3).
    let err_pool =
        authorize_unit_mass_pooling(&scenario.multi_unit_site_crosswalk, scenario.as_of, None)
            .unwrap_err();
    let ref_pool = err_pool.refusal().expect("typed REF-255");
    let bytes_pool = assert_refusal_envelope(
        ref_pool,
        codes::REF_BAD_GEOM_OR_UNIT_POOL,
        3,
        "twin.link.review",
        "2026-12-03T00:00:00Z",
    );
    assert_eq!(
        ref_pool.next().argv,
        vec![
            "fwaste",
            "twin",
            "link",
            "review",
            "edge:cedar-site-crosswalk",
            "--relation"
        ]
    );

    // 2. Parcel + footprint union refused (`FWASTE-REF-255`, exit 3).
    let err_union =
        forbid_geometry_union(&scenario.parcel_site, "edge:parcel-union-test").unwrap_err();
    let ref_union = err_union.refusal().expect("typed REF-255");
    assert_refusal_envelope(
        ref_union,
        codes::REF_BAD_GEOM_OR_UNIT_POOL,
        3,
        "twin.link.review",
        "2026-12-03T00:00:00Z",
    );

    // 3. Candidate-only edge (even if downgraded to Grade C) refused for certification (`FWASTE-REF-255`, exit 3).
    let mut grade_c_cand = scenario.wrong_polygon_edge.clone();
    grade_c_cand.grade = IdentityGrade::C;
    let err_cand = certify_candidate_independent_edge(
        &grade_c_cand,
        Some((&scenario.wrong_polygon_site, scenario.wrong_polygon_point)),
        scenario.as_of,
        None,
    )
    .unwrap_err();
    let ref_cand = err_cand.refusal().expect("typed REF-255");
    assert_refusal_envelope(
        ref_cand,
        codes::REF_BAD_GEOM_OR_UNIT_POOL,
        3,
        "twin.link.review",
        "2026-12-03T00:00:00Z",
    );

    log_step(StepLog {
        step: "unit_ref_255_unit_pooling_and_candidate_geom",
        command: "fwaste-mirror twin-identity-relations --check-unit-pool",
        exit_code: 3,
        envelope_bytes: &bytes_pool,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-255"],
        next_actions: vec![serde_json::to_value(ref_pool.next()).unwrap()],
    });
}

#[test]
fn boundary_ref_231_staleness_propagates_unchanged() {
    let t0 = Instant::now();
    let mut scenario = canonical_gate_twin_09_m1_scenario().unwrap();
    scenario.source_freshness = Some(SourceFreshness {
        source_id: "epa.lmop".into(),
        last_valid: Date::new(2022, 9, 1).unwrap(),
        max_age_days: 365,
    });
    scenario.as_of = Date::new(2026, 12, 3).unwrap();

    // Propagates unchanged from evaluate_gate_twin_09_m1, certify_point_geometry, and authorize_unit_mass_pooling!
    let err1 = evaluate_gate_twin_09_m1(&scenario).unwrap_err();
    let r1 = err1.refusal().expect("typed REF-231");
    let bytes = assert_refusal_envelope(
        r1,
        codes::REF_STALE_SOURCE,
        4,
        "twin.link.review",
        "2026-12-03T00:00:00Z",
    );
    assert_eq!(
        r1.next().argv,
        vec!["fwaste", "source", "status", "epa.lmop"]
    );

    let err2 = certify_point_geometry(
        &scenario.parcel_site,
        "edge:stale-pt",
        scenario.parcel_only_point,
        scenario.as_of,
        scenario.source_freshness.as_ref(),
    )
    .unwrap_err();
    assert_eq!(err2.refusal().unwrap().code, codes::REF_STALE_SOURCE);

    let err3 = authorize_unit_mass_pooling(
        &scenario.msw_covers_unit_edge,
        scenario.as_of,
        scenario.source_freshness.as_ref(),
    )
    .unwrap_err();
    assert_eq!(err3.refusal().unwrap().code, codes::REF_STALE_SOURCE);

    log_step(StepLog {
        step: "boundary_ref_231_staleness",
        command: "fwaste-mirror twin-identity-relations --as-of 2029-01-01",
        exit_code: 4,
        envelope_bytes: &bytes,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-231"],
        next_actions: vec![serde_json::to_value(r1.next()).unwrap()],
    });
}

#[test]
fn fuzz_identity_scenario_parser_defect_corpus_no_panics() {
    let valid_bytes = to_canonical_bytes(&canonical_gate_twin_09_m1_scenario().unwrap()).unwrap();
    // Valid canonical scenario parses cleanly and round-trips identically.
    let parsed = parse_identity_scenario_json(&valid_bytes).expect("valid scenario parses");
    assert_eq!(to_canonical_bytes(&parsed).unwrap(), valid_bytes);

    let bad_seeds: &[&[u8]] = &[
        b"",
        b"{}",
        b"null",
        b"[1, 2, 3]",
        b"\xff\xfe\xfd",
        b"{\"scenario_id\":\"\"}",
        b"{\"scenario_id\":\"x\",\"unknown_field\":123}",
        &valid_bytes[..valid_bytes.len() / 2],
    ];
    for seed in bad_seeds {
        assert!(
            parse_identity_scenario_json(seed).is_err(),
            "malformed scenario seed must fail cleanly without panic"
        );
    }

    // Mutated adversarial scenario where fixture 2's site crosswalk is swapped to CoversUnit:
    // must NOT panic; must report passed == false cleanly!
    let mut mutated = parsed;
    mutated.multi_unit_site_crosswalk = mutated.msw_covers_unit_edge.clone();
    let rep = evaluate_gate_twin_09_m1(&mutated).expect("must not panic on adversarial scenario");
    assert!(!rep.all_passed, "mutated scenario must fail gate cleanly");
    assert_eq!(rep.passed_fixtures, 5);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// INV-P13: Bitemporal acquisition & split cuts never leak future knowledge into earlier
    /// `known_at` queries, and any planted backdated split is caught with `FWASTE-REF-208`.
    #[test]
    fn prop_inv_p13_bitemporal_acquisitions_and_splits(
        pre_offset in 1i64..1_000_000,
        acq_gap in 1i64..1_000_000,
        backdate_delta in 1i64..500_000,
    ) {
        let base_ts: i64 = 1_600_000_000;
        let k_prior = TxTime::from_unix_seconds(base_ts + pre_offset);
        let k_acq = TxTime::from_unix_seconds(base_ts + pre_offset + acq_gap);
        let k_mid = TxTime::from_unix_seconds(base_ts + pre_offset + (acq_gap - 1));

        let eff = Date::new(2022, 6, 1).unwrap();
        let pre = Date::new(2018, 1, 1).unwrap();

        let mut owners = OwnerAliasTable::empty();
        owners.register_entity(
            LegalEntity {
                id: "e:old".into(),
                canonical_name: "Old Co".into(),
                aliases: vec![],
                parent_id: None,
            },
            &[],
        ).unwrap();
        owners.register_entity(
            LegalEntity {
                id: "e:new".into(),
                canonical_name: "New Co".into(),
                aliases: vec![],
                parent_id: None,
            },
            &[],
        ).unwrap();
        owners.add_edge(DatedOwnerEdge {
            edge_id: "o1".into(),
            site_id: "s1".into(),
            entity_id: "e:old".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(pre),
            known_from: k_prior,
            source_snapshot: "snap:1".into(),
            override_event_id: None,
        }).unwrap();
        owners.add_edge(DatedOwnerEdge {
            edge_id: "o2".into(),
            site_id: "s1".into(),
            entity_id: "e:new".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(eff),
            known_from: k_acq,
            source_snapshot: "snap:2".into(),
            override_event_id: Some("evt:acq".into()),
        }).unwrap();

        // Reading at `k_mid < k_acq` on date `eff` MUST still return `e:old` (zero future leak!).
        let before = owners.owners_as_of("s1", eff, k_mid);
        prop_assert_eq!(before.len(), 1);
        prop_assert_eq!(before[0].entity_id.as_str(), "e:old");

        // Reading at `k_acq` returns `e:new`.
        let after = owners.owners_as_of("s1", eff, k_acq);
        prop_assert_eq!(after.len(), 1);
        prop_assert_eq!(after[0].entity_id.as_str(), "e:new");

        // Reversible split in IdentitySpine: planted backdated split caught with FWASTE-REF-208!
        let mut spine = IdentitySpine::new();
        spine.admit_merge(IdentityEdge {
            id: "edge:m1".into(),
            from: EntityRef::RegRecord { program: ProgramId::Ghgrp, ident: "1001111".into() },
            to: EntityRef::Site { id: "s1".into() },
            grade: IdentityGrade::A,
            relation: IdentityRelation::SamePhysicalComplex,
            support: SupportLevel::SiteLevel,
            evidence: vec![JoinEvidence::SameFrsId { frs_id: "110012345678".into() }],
            reviewed: None,
            valid: DateRange::open_from(pre),
            known_from: k_acq,
            source_snapshot: "snap:1".into(),
        }).unwrap();

        let bad_known = TxTime::from_unix_seconds(k_acq.unix_seconds() - backdate_delta);
        let err = spine.split_edge("edge:m1", eff, bad_known, "planted backdate").unwrap_err();
        prop_assert_eq!(err.refusal().unwrap().code, codes::REF_BACKDATED_KNOWLEDGE);
    }
}
