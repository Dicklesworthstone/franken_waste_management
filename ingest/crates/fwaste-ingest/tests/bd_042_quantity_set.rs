//! BD-042 integration test suite: `QuantitySet` compiler (members, `SetSemantics`-checked intersections,
//! contradictions, `CoverageTier` third-lineage rule, `CapacityEnvelope` staleness & `KA-WST-89`,
//! `KA-WST-64/64b/64c/65`, `REF-213/904/492/230/251`, boundary `REF-408`, and `INV-P4`).

use fwaste_core::ratio::Ratio;
use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::TaskValue;
use fwaste_ingest::compile::cumulative::{
    ContradictionKind, IntervalOrder, MethodMember, MethodScope, ObservationLineage, QtyMethod,
    QuantityInterval, RationalInterval, compare_life_intervals, compute_remaining_and_life,
    convert_volume_to_mass_with_auf,
};
use fwaste_ingest::compile::quantity_set::{
    CapacityEnvelope, CoverageTier, EnvelopeEvent, EnvelopeEventKind, FusionRule, LineageClass,
    ProcurementTask, QuantitySet, SetInterpretation, SetMember, SetResult, SetSemantics,
    TwinMeasurand, check_capacity_wording, check_prospective_twin_registration,
    compile_quantity_set_fused, compile_quantity_set_intersect,
};
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::claimcheck;
use fwaste_wire::exact::Decimal;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::time::Instant;

fn dec(s: &str) -> Decimal {
    Decimal::parse(s).unwrap()
}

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
            "gate": "BD-042",
            "bead": "BD-042",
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
    let raw = to_canonical_bytes(&env).unwrap();
    let val: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(validate(&envelope_schema(), &val), Vec::<String>::new());
    assert_eq!(claimcheck::check_envelope(&raw).unwrap(), Vec::new());
    raw
}

#[allow(clippy::too_many_arguments)]
fn mk_member(
    site_id: &str,
    lo: &str,
    hi: &str,
    reporter: &str,
    sub: &str,
    method: QtyMethod,
    lineage_class: LineageClass,
    interpretation: SetInterpretation,
    assumption_set: &str,
) -> SetMember {
    SetMember {
        member: MethodMember {
            site_id: site_id.into(),
            interval: QuantityInterval::new(dec(lo), dec(hi), "Mt", "as_disposed").unwrap(),
            lineage: ObservationLineage {
                reporter: reporter.into(),
                submission_id: sub.into(),
                source_snapshot: format!("snap:{reporter}"),
                method,
                scope: MethodScope::SiteDirect,
                vintage_year: 2023,
                t3_isolated: false,
            },
        },
        semantics: SetSemantics {
            target: "remaining_capacity".into(),
            interpretation,
            assumption_set: assumption_set.into(),
            dependence_model: "independent_lineage".into(),
        },
        lineage_class,
        is_tenant_overlay: false,
    }
}

#[test]
fn ka_wst_64_64b_64c_65_and_ka_wst_89_exact() {
    let started = Instant::now();
    let as_of = "2026-12-03T00:00:00Z";

    // KA-WST-64: State 2.0 Mcy x [0.50, 0.90] = [1.0, 1.8] Mt; GHGRP C=[18, 22], W=18.6 -> phys [0, 3.4] Mt.
    // Intersection = [1.0, 1.8] Mt; A3 = 0.2 Mt/yr -> life [5.0, 9.0] yr.
    let state_mass_64 = convert_volume_to_mass_with_auf(
        RationalInterval::exact_decimal(dec("2.0")).unwrap(),
        Some(RationalInterval::from_decimals(dec("0.50"), dec("0.90")).unwrap()),
        false,
    )
    .unwrap();
    let (ghgrp_64, _, _) = compute_remaining_and_life(
        "site:ka64",
        RationalInterval::from_decimals(dec("18.0"), dec("22.0")).unwrap(),
        RationalInterval::exact_decimal(dec("18.6")).unwrap(),
        RationalInterval::exact_decimal(dec("0.2")).unwrap(),
        "Mt",
        "as_disposed",
        2,
    )
    .unwrap();
    let g_phys = ghgrp_64.physical_remaining.unwrap();
    let g_mem = mk_member(
        "site:ka64",
        &g_phys.lo.to_string(),
        &g_phys.hi.to_string(),
        "epa.ghgrp",
        "hh-2023-ka64",
        QtyMethod::GhgrpCapacityMinusCumulative,
        LineageClass::GhgrpCapacityMinusCumulative,
        SetInterpretation::CertifiedEnclosure,
        "ka64-shared",
    );
    let s_q = state_mass_64
        .to_quantity_interval(2, "Mt", "as_disposed")
        .unwrap();
    let s_mem = mk_member(
        "site:ka64",
        &s_q.lo.to_string(),
        &s_q.hi.to_string(),
        "tx.tceq",
        "as187-2023-ka64",
        QtyMethod::StateReported,
        LineageClass::StateRemaining,
        SetInterpretation::PartialIdentification,
        "ka64-shared",
    );

    let q64 = compile_quantity_set_intersect(
        "site:ka64",
        TwinMeasurand::RemainingCapacity,
        vec![g_mem.clone(), s_mem],
        2,
    )
    .unwrap();
    let iv64 = q64.require_non_empty_interval().unwrap();
    assert_eq!(iv64.lo.to_string(), "1.00");
    assert_eq!(iv64.hi.to_string(), "1.80");
    // Only 2 lineages (GHGRP + StateRemaining) without a third lineage -> NOT DecisionGrade yet (ADR-TWIN-02)!
    assert_eq!(q64.coverage_tier, CoverageTier::QuantifiedOneMethod);
    assert!(!q64.has_third_capacity_lineage);
    let life64 = iv64
        .as_rational()
        .unwrap()
        .checked_div_positive(RationalInterval::exact_decimal(dec("0.2")).unwrap())
        .unwrap()
        .to_quantity_interval(2, "yr", "interval_life")
        .unwrap();
    assert_eq!(life64.lo.to_string(), "5.00");
    assert_eq!(life64.hi.to_string(), "9.00");

    // KA-WST-64b: state 6.0 Mcy -> [0, 3.4] ∩ [3.0, 5.4] = [3.0, 3.4] Mt!
    let s_64b = mk_member(
        "site:ka64",
        "3.00",
        "5.40",
        "tx.tceq",
        "as187-2023-ka64b",
        QtyMethod::StateReported,
        LineageClass::StateRemaining,
        SetInterpretation::PartialIdentification,
        "ka64-shared",
    );
    let q64b = compile_quantity_set_intersect(
        "site:ka64",
        TwinMeasurand::RemainingCapacity,
        vec![g_mem.clone(), s_64b],
        2,
    )
    .unwrap();
    let iv64b = q64b.require_non_empty_interval().unwrap();
    assert_eq!(iv64b.lo.to_string(), "3.00");
    assert_eq!(iv64b.hi.to_string(), "3.40");

    // KA-WST-64c: state 9.0 Mcy -> [0, 3.4] ∩ [4.5, 8.1] = ∅ -> EmptyContradiction & FWASTE-REF-904 (exit 4)!
    let s_64c = mk_member(
        "site:ka64",
        "4.50",
        "8.10",
        "tx.tceq",
        "as187-2023-ka64c",
        QtyMethod::StateReported,
        LineageClass::StateRemaining,
        SetInterpretation::PartialIdentification,
        "ka64-shared",
    );
    let q64c = compile_quantity_set_intersect(
        "site:ka64",
        TwinMeasurand::RemainingCapacity,
        vec![g_mem, s_64c],
        2,
    )
    .unwrap();
    assert!(matches!(q64c.result, SetResult::EmptyContradiction { .. }));
    assert_eq!(q64c.contradictions.len(), 1);
    assert_eq!(
        q64c.contradictions[0].kind,
        ContradictionKind::EmptyIntersection
    );
    let err904 = q64c.require_non_empty_interval().unwrap_err();
    let ref904 = err904.refusal().unwrap();
    let raw904 = assert_refusal_envelope(
        ref904,
        codes::REF_EMPTY_INTERSECTION,
        4,
        "twin.conflict",
        as_of,
    );
    assert_eq!(ref904.evidence.len(), 2);
    assert_eq!(
        ref904.next().argv,
        vec!["fwaste", "twin", "conflict", "show", "site:ka64"]
    );

    // KA-WST-65: [5, 9] vs [10, 14] -> StrictlyLess; [5, 9] vs [8, 12] -> Indeterminate.
    assert_eq!(
        compare_life_intervals(
            RationalInterval::from_decimals(dec("5"), dec("9")).unwrap(),
            RationalInterval::from_decimals(dec("10"), dec("14")).unwrap(),
        ),
        IntervalOrder::StrictlyLess
    );
    assert_eq!(
        compare_life_intervals(
            RationalInterval::from_decimals(dec("5"), dec("9")).unwrap(),
            RationalInterval::from_decimals(dec("8"), dec("12")).unwrap(),
        ),
        IntervalOrder::Indeterminate
    );

    // Byte-identical canonical JSON round-trip of QuantitySet (both intersection and empty contradiction).
    let raw64 = to_canonical_bytes(&q64).unwrap();
    let dec64: QuantitySet = from_canonical_json(&raw64).unwrap();
    assert_eq!(to_canonical_bytes(&dec64).unwrap(), raw64);
    let raw64c = to_canonical_bytes(&q64c).unwrap();
    let dec64c: QuantitySet = from_canonical_json(&raw64c).unwrap();
    assert_eq!(to_canonical_bytes(&dec64c).unwrap(), raw64c);

    log_step(StepLog {
        step: "ka-wst-64-64b-64c-65-exact",
        command: "quantity_set::compile_quantity_set_intersect (KA-64/64b/64c/65)",
        exit_code: 4,
        envelope_bytes: &raw904,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-904"],
        next_actions: vec![serde_json::to_value(ref904.next()).unwrap()],
    });

    // KA-WST-89 (ADJ-20 / ADR-TWIN-14): 10 Mcy remaining; +5 Mcy expansion approved after last snapshot!
    // Stale card says 10 Mcy; after weekly SWIS diff lands, true value is 15 Mcy (+50.00% change).
    let started_89 = Instant::now();
    let d_base = Date::new(2026, 1, 1).unwrap();
    let t_base = TxTime::parse("2026-01-02T00:00:00Z").unwrap();
    let d_exp = Date::new(2026, 6, 1).unwrap();
    let t_exp_known = TxTime::parse("2026-06-08T00:00:00Z").unwrap(); // weekly SWIS diff

    let env = CapacityEnvelope {
        site_id: "site:ka89".into(),
        base_capacity: QuantityInterval::new(dec("10.00"), dec("10.00"), "Mcy", "airspace")
            .unwrap(),
        base_as_of: d_base,
        base_known_from: t_base,
        staleness_bps_per_year: 500, // +-5% per year since last envelope event
        events: vec![EnvelopeEvent {
            event_id: "swis-diff:ka89:2026-06".into(),
            site_id: "site:ka89".into(),
            kind: EnvelopeEventKind::SwisSnapshotDiff,
            delta_capacity: dec("5.00"),
            effective: d_exp,
            known_from: t_exp_known,
            source_snapshot: "snap:swis-2026-06-08".into(),
        }],
    };

    // Stale cut BEFORE weekly SWIS diff landed (known_at = 2026-06-05): still 10.00 Mcy!
    let stale_snap = env
        .evaluate_as_of(d_exp, TxTime::parse("2026-06-05T00:00:00Z").unwrap(), 2)
        .unwrap();
    assert_eq!(stale_snap.event_adjusted_capacity.lo.to_string(), "10.00");
    assert_eq!(stale_snap.event_adjusted_capacity.hi.to_string(), "10.00");
    assert!(stale_snap.applied_event_ids.is_empty());
    // Staleness widened the stale card strictly beyond [10.00, 10.00]!
    assert!(
        Ratio::from_decimal(stale_snap.staleness_widened_capacity.lo).unwrap()
            < Ratio::int(10).unwrap()
    );
    assert!(
        Ratio::from_decimal(stale_snap.staleness_widened_capacity.hi).unwrap()
            > Ratio::int(10).unwrap()
    );

    // Updated cut AFTER weekly SWIS diff lands (known_at = 2026-06-08): 15.00 Mcy (+50%) and zero staleness on event day!
    let fresh_snap = env.evaluate_as_of(d_exp, t_exp_known, 2).unwrap();
    assert_eq!(fresh_snap.event_adjusted_capacity.lo.to_string(), "15.00");
    assert_eq!(fresh_snap.event_adjusted_capacity.hi.to_string(), "15.00");
    assert_eq!(fresh_snap.staleness_half_width.to_string(), "0.0000");
    assert_eq!(fresh_snap.applied_event_ids, vec!["swis-diff:ka89:2026-06"]);

    // 1 year later without a new event (2027-06-01): staleness widens 15.00 by +-5% -> [14.25, 15.75]!
    let aged_snap = env
        .evaluate_as_of(Date::new(2027, 6, 1).unwrap(), t_exp_known, 2)
        .unwrap();
    assert_eq!(aged_snap.staleness_half_width.to_string(), "0.0500");
    assert_eq!(aged_snap.staleness_widened_capacity.lo.to_string(), "14.25");
    assert_eq!(aged_snap.staleness_widened_capacity.hi.to_string(), "15.75");

    // Duplicate EnvelopeEvent id MUST be rejected (prevents double-applying a +5 Mcy expansion)!
    let mut dup_env = env;
    dup_env.events.push(dup_env.events[0].clone());
    assert!(dup_env.evaluate_as_of(d_exp, t_exp_known, 2).is_err());

    let raw89 = to_canonical_bytes(&fresh_snap).unwrap();
    log_step(StepLog {
        step: "ka-wst-89-envelope-staleness",
        command: "quantity_set::CapacityEnvelope::evaluate_as_of (KA-WST-89: 10 Mcy -> 15 Mcy +50% + staleness widening)",
        exit_code: 0,
        envelope_bytes: &raw89,
        elapsed_ms: started_89.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn bd_042_refusals_213_492_230_251_boundary_408_and_third_lineage_decision_grade() {
    let as_of = "2026-12-03T00:00:00Z";
    let started = Instant::now();

    // 1. ADR-CLAIM-05 / FWASTE-REF-213 (exit 3): intersecting statistical 95% CIs is REFUSED!
    let stat_a = mk_member(
        "site:stat",
        "1.00",
        "3.00",
        "epa.ghgrp",
        "s-1",
        QtyMethod::GhgrpCapacityMinusCumulative,
        LineageClass::GhgrpCapacityMinusCumulative,
        SetInterpretation::StatisticalInterval {
            nominal_coverage_bps: 9500,
        },
        "shared",
    );
    let stat_b = mk_member(
        "site:stat",
        "1.50",
        "3.50",
        "tx.tceq",
        "s-2",
        QtyMethod::StateReported,
        LineageClass::StateRemaining,
        SetInterpretation::StatisticalInterval {
            nominal_coverage_bps: 9500,
        },
        "shared",
    );
    let err213 = compile_quantity_set_intersect(
        "site:stat",
        TwinMeasurand::RemainingCapacity,
        vec![stat_a.clone(), stat_b.clone()],
        2,
    )
    .unwrap_err();
    let ref213 = err213.refusal().unwrap();
    let raw213 = assert_refusal_envelope(
        ref213,
        codes::REF_INVALID_INTERSECTION_SEMANTICS,
        3,
        "claim.fuse",
        as_of,
    );
    assert_eq!(
        ref213.next().argv,
        vec!["fwaste", "claim", "fuse", "--rule", "union"]
    );

    // Differing assumption sets also refuse with FWASTE-REF-213!
    let a1 = mk_member(
        "site:assump",
        "1.00",
        "3.00",
        "epa.ghgrp",
        "a-1",
        QtyMethod::GhgrpCapacityMinusCumulative,
        LineageClass::GhgrpCapacityMinusCumulative,
        SetInterpretation::CertifiedEnclosure,
        "assumption-A",
    );
    let a2 = mk_member(
        "site:assump",
        "1.50",
        "3.50",
        "tx.tceq",
        "a-2",
        QtyMethod::StateReported,
        LineageClass::StateRemaining,
        SetInterpretation::PartialIdentification,
        "assumption-B",
    );
    assert_eq!(
        compile_quantity_set_intersect(
            "site:assump",
            TwinMeasurand::RemainingCapacity,
            vec![a1, a2],
            2,
        )
        .unwrap_err()
        .refusal()
        .unwrap()
        .code,
        codes::REF_INVALID_INTERSECTION_SEMANTICS
    );

    // Safe non-intersection fusion via UnionHull SUCCEEDS and yields outer hull [1.00, 3.50]!
    let fused = compile_quantity_set_fused(
        "site:stat",
        TwinMeasurand::RemainingCapacity,
        vec![stat_a, stat_b],
        FusionRule::UnionHull,
        2,
    )
    .unwrap();
    let hull = fused.require_non_empty_interval().unwrap();
    assert_eq!(hull.lo.to_string(), "1.00");
    assert_eq!(hull.hi.to_string(), "3.50");
    // Demanding a point scalar from QuantitySet refuses with FWASTE-REF-230!
    assert_eq!(
        fused.require_point().unwrap_err().refusal().unwrap().code,
        codes::REF_POINT_OF_SET
    );

    log_step(StepLog {
        step: "ref-213-statistical-intersection-refused",
        command: "quantity_set::compile_quantity_set_intersect (95% CIs refused REF-213, UnionHull succeeds)",
        exit_code: 3,
        envelope_bytes: &raw213,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-213"],
        next_actions: vec![serde_json::to_value(ref213.next()).unwrap()],
    });

    // 2. ADR-TWIN-02: DecisionGrade for RemainingCapacity requires a THIRD distinct lineage (DEM/Permit/StateCum)!
    let m1 = mk_member(
        "site:dg",
        "1.00",
        "3.00",
        "epa.ghgrp",
        "gh-1",
        QtyMethod::GhgrpCapacityMinusCumulative,
        LineageClass::GhgrpCapacityMinusCumulative,
        SetInterpretation::CertifiedEnclosure,
        "dg-shared",
    );
    let m2 = mk_member(
        "site:dg",
        "1.20",
        "2.50",
        "tx.tceq",
        "tx-1",
        QtyMethod::StateReported,
        LineageClass::StateRemaining,
        SetInterpretation::PartialIdentification,
        "dg-shared",
    );
    let m3_dem = mk_member(
        "site:dg",
        "1.40",
        "2.20",
        "usgs.3dep",
        "dem-2025",
        QtyMethod::DemDifference,
        LineageClass::DemDifference,
        SetInterpretation::CertifiedEnclosure,
        "dg-shared",
    );
    let q2 = compile_quantity_set_intersect(
        "site:dg",
        TwinMeasurand::RemainingCapacity,
        vec![m1.clone(), m2.clone()],
        2,
    )
    .unwrap();
    assert_eq!(q2.coverage_tier, CoverageTier::QuantifiedOneMethod);
    let q3 = compile_quantity_set_intersect(
        "site:dg",
        TwinMeasurand::RemainingCapacity,
        vec![m1.clone(), m2, m3_dem],
        2,
    )
    .unwrap();
    assert_eq!(q3.coverage_tier, CoverageTier::DecisionGrade);
    assert!(q3.has_third_capacity_lineage);
    assert_eq!(q3.distinct_lineages, 3);
    assert_eq!(
        q3.require_non_empty_interval().unwrap().lo.to_string(),
        "1.40"
    );
    assert_eq!(
        q3.require_non_empty_interval().unwrap().hi.to_string(),
        "2.20"
    );

    // Correlated duplicate (same reporter & submission) is refused by FWASTE-REF-251!
    assert_eq!(
        compile_quantity_set_intersect(
            "site:dg",
            TwinMeasurand::RemainingCapacity,
            vec![m1.clone(), m1],
            2,
        )
        .unwrap_err()
        .refusal()
        .unwrap()
        .code,
        codes::REF_CIRCULAR_VALIDATION
    );

    // 3. Wording guard FWASTE-REF-492 (§37.7) + INV-P4 prospective check (REF-206) + boundary REF-408!
    let ref492 = check_capacity_wording("Site X remaining capacity is 1.2 Mt")
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref492,
        codes::REF_CAPACITY_DISCLOSURE_TONE,
        3,
        "site.show",
        as_of,
    );
    check_capacity_wording("admissible set [1.0..1.8] Mt; not a capacity disclosure").unwrap();

    // INV-P4: registration strictly before state release succeeds; on/after release refuses REF-206!
    check_prospective_twin_registration(
        "site:dg",
        Date::new(2027, 2, 1).unwrap(),
        Date::new(2027, 3, 1).unwrap(),
    )
    .unwrap();
    assert_eq!(
        check_prospective_twin_registration(
            "site:dg",
            Date::new(2027, 3, 1).unwrap(),
            Date::new(2027, 3, 1).unwrap(),
        )
        .unwrap_err()
        .refusal()
        .unwrap()
        .code,
        206
    );

    // Boundary context refusal FWASTE-REF-408 on ProcurementTask heuristic value!
    let task = ProcurementTask {
        id: "task:dg-01".into(),
        kind: ContradictionKind::EmptyIntersection,
        sites: vec!["site:dg".into()],
        resolver: "dem_epoch".into(),
        value: TaskValue::ProcurementPriority { score: dec("88.5") },
        cost_lo_usd: dec("1000"),
        cost_hi_usd: dec("3000"),
        delay_days: 14,
        deadline: None,
    };
    task.validate().unwrap();
    let ref408 = task
        .value
        .as_dollar_voi()
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    let raw408 = assert_refusal_envelope(
        &ref408,
        codes::REF_PROCUREMENT_HEURISTIC_VOI,
        3,
        "evidence.price",
        as_of,
    );
    assert_eq!(
        ref408.next().argv,
        vec!["fwaste", "evidence", "price", "--netevsi"]
    );
    log_step(StepLog {
        step: "ref-408-boundary-and-third-lineage-decision-grade",
        command: "quantity_set::compile_quantity_set_intersect + ProcurementTask::value::as_dollar_voi",
        exit_code: 3,
        envelope_bytes: &raw408,
        elapsed_ms: 0,
        refusal_codes: &["FWASTE-REF-408"],
        next_actions: vec![serde_json::to_value(ref408.next()).unwrap()],
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Property test with shrinking for INV-P4, INV-P13 on CapacityEnvelope, and staleness monotonicity.
    #[test]
    fn inv_p4_and_envelope_staleness_properties(
        base_mcy in 5i128..50,
        delta_mcy in 1i128..20,
        elapsed_days in 1i64..1_000,
        later_delta_secs in 60i64..86_400 * 180,
        reg_offset_days in -30i64..30,
    ) {
        let d_base = Date::new(2026, 1, 1).unwrap();
        let d_query = Date::from_days_since_epoch(d_base.days_since_epoch() + elapsed_days).unwrap();
        let t_cut = TxTime::parse("2026-06-01T00:00:00Z").unwrap();
        let t_later = TxTime::from_unix_seconds(t_cut.unix_seconds() + later_delta_secs);

        let base_dec = Decimal::new(base_mcy, 0).unwrap();
        let env_before = CapacityEnvelope {
            site_id: "site:prop".into(),
            base_capacity: QuantityInterval::new(base_dec, base_dec, "Mcy", "airspace").unwrap(),
            base_as_of: d_base,
            base_known_from: TxTime::parse("2026-01-02T00:00:00Z").unwrap(),
            staleness_bps_per_year: 500,
            events: Vec::new(),
        };
        let mut env_after = env_before.clone();
        env_after.events.push(EnvelopeEvent {
            event_id: "evt:later".into(),
            site_id: "site:prop".into(),
            kind: EnvelopeEventKind::SwisSnapshotDiff,
            delta_capacity: Decimal::new(delta_mcy, 0).unwrap(),
            effective: d_base,
            known_from: t_later,
            source_snapshot: "snap:later".into(),
        });

        // INV-P13: planting a post-cut EnvelopeEvent changes NO byte of evaluate_as_of(_, t_cut)!
        let s_before = env_before.evaluate_as_of(d_query, t_cut, 4).unwrap();
        let s_after = env_after.evaluate_as_of(d_query, t_cut, 4).unwrap();
        prop_assert_eq!(to_canonical_bytes(&s_before).unwrap(), to_canonical_bytes(&s_after).unwrap());

        // Staleness widening ALWAYS soundly encloses the un-widened capacity!
        let adj = s_before.event_adjusted_capacity.as_rational().unwrap();
        let wid = s_before.staleness_widened_capacity.as_rational().unwrap();
        prop_assert!(wid.lo <= adj.lo && adj.hi <= wid.hi);

        // INV-P4: registration on/after state release is ALWAYS refused with REF-206!
        let release = Date::new(2027, 3, 1).unwrap();
        let reg = Date::from_days_since_epoch(release.days_since_epoch() + reg_offset_days).unwrap();
        let check = check_prospective_twin_registration("site:prop", reg, release);
        if reg_offset_days >= 0 {
            prop_assert_eq!(check.unwrap_err().refusal().unwrap().code, 206);
        } else {
            prop_assert!(check.is_ok());
        }
    }
}
