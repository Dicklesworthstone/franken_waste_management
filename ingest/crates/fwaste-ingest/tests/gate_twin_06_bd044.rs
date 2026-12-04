//! BD-044 (`GATE-TWIN-06`, `IW-05`, review R07) integration test suite:
//! Contradiction work queue ranking (all 9 P02 TX/CA negative-remaining sites + 70 lb/cy rate anomaly in
//! Top 20; low-volume high-liability acceptance decision outranks high-volume no-decision ranking reversal),
//! `ImpactOfEvidence` graph (§60.1), boundary `FWASTE-REF-408`, and `INV-P4` & `INV-TWIN-7` shrinking properties.

use fwaste_core::ratio::Ratio;
use fwaste_core::time::Date;
use fwaste_ingest::compile::TaskValue;
use fwaste_ingest::compile::cumulative::ContradictionKind;
use fwaste_ingest::compile::quantity_set::ProcurementTask;
use fwaste_ingest::compile::work_queue::{
    DecisionImpact, GateTwin06Report, ImpactOfEvidenceGraph, WorkQueueItem,
    check_queue_prospective_registration, detect_unit_as_rate_anomaly, evaluate_gate_twin_06,
    filter_queue_by_market, guard_unjoined_task_prior, rank_work_queue, total_selected_net_evsi,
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
            "gate": "GATE-TWIN-06",
            "bead": "BD-044",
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

#[test]
fn gate_twin_06_p02_tx_ca_9_negatives_70_lb_cy_and_review_r07_ordering() {
    let started = Instant::now();
    let mut items: Vec<WorkQueueItem> = Vec::new();

    // 1. All 9 negative-remaining P02 TX/CA sites (2 TX + 7 CA)
    for i in 1..=9usize {
        let state = if i <= 2 { "TX" } else { "CA" };
        let market = if i <= 2 { "mkt:tx-dfw" } else { "mkt:ca-socal" };
        items.push(WorkQueueItem {
            task: ProcurementTask {
                id: format!("task:p02-neg-{i:02}"),
                kind: ContradictionKind::NegativeRemaining,
                sites: vec![format!("site:{state}-neg-{i:02}")],
                resolver: "pull_state_permit_expansion_and_swis_diff".into(),
                value: TaskValue::NetEvsi {
                    usd: Decimal::new(450_000 + (i as i128) * 25_000, 0).unwrap(),
                },
                cost_lo_usd: dec("1000"),
                cost_hi_usd: dec("2500"),
                delay_days: 10,
                deadline: Some(Date::new(2027, 4, 1).unwrap()),
            },
            market_id: market.into(),
            decision_impact: DecisionImpact::CapitalOrSiting,
            affected_decisions: vec![format!("dec:expansion-{state}-{i:02}")],
            latent_id: format!("latent:cap-{state}-{i:02}"),
            market_annual_tons_st: dec("3500000"),
            next_state_release: Some(Date::new(2027, 5, 1).unwrap()),
        });
    }

    // 2. The famous P02 70 lb/cy compaction rate anomaly!
    let anom = detect_unit_as_rate_anomaly("site:tx-70lbcy", dec("70"))
        .unwrap()
        .expect("70 lb/cy must trigger UnitAsRateField contradiction");
    assert_eq!(anom.kind, ContradictionKind::UnitAsRateField);
    // Normal TX compaction (1122 lb/cy, C019 median) does NOT trigger anomaly:
    assert!(
        detect_unit_as_rate_anomaly("site:tx-normal", dec("1122"))
            .unwrap()
            .is_none()
    );
    items.push(WorkQueueItem {
        task: ProcurementTask {
            id: "task:p02-rate-70lbcy".into(),
            kind: ContradictionKind::UnitAsRateField,
            sites: vec!["site:tx-70lbcy".into()],
            resolver: "audit_reported_compaction_unit_vs_rate".into(),
            value: TaskValue::NetEvsi { usd: dec("380000") },
            cost_lo_usd: dec("500"),
            cost_hi_usd: dec("1500"),
            delay_days: 5,
            deadline: None,
        },
        market_id: "mkt:tx-houston".into(),
        decision_impact: DecisionImpact::CapitalOrSiting,
        affected_decisions: vec!["dec:density-tx-70lbcy".into()],
        latent_id: "latent:auf-tx-70lbcy".into(),
        market_annual_tons_st: dec("1200000"),
        next_state_release: Some(Date::new(2027, 5, 1).unwrap()),
    });

    // 3. Review R07 pair:
    //    (a) Low-volume acceptance decision with large liability ($250k NetEVSI on 50k st/yr site)
    items.push(WorkQueueItem {
        task: ProcurementTask {
            id: "task:r07-low-vol-high-liability".into(),
            kind: ContradictionKind::EmptyIntersection,
            sites: vec!["site:tx-special-waste".into()],
            resolver: "dem_epoch_and_permit_audit".into(),
            value: TaskValue::NetEvsi { usd: dec("250000") },
            cost_lo_usd: dec("1000"),
            cost_hi_usd: dec("2000"),
            delay_days: 7,
            deadline: Some(Date::new(2027, 3, 15).unwrap()),
        },
        market_id: "mkt:tx-austin".into(),
        decision_impact: DecisionImpact::LiabilityOrAcceptance,
        affected_decisions: vec!["dec:e124-acceptance-liability".into()],
        latent_id: "latent:special-waste-cell".into(),
        market_annual_tons_st: dec("50000"),
        next_state_release: None,
    });
    //    (b) High-volume ranking reversal that changes NO decision (15M st/yr market, DecisionImpact::None)!
    items.push(WorkQueueItem {
        task: ProcurementTask {
            id: "task:r07-high-vol-no-decision".into(),
            kind: ContradictionKind::EmptyIntersection,
            sites: vec!["site:ca-mega-no-decision".into()],
            resolver: "optional_survey".into(),
            value: TaskValue::ProcurementPriority {
                score: dec("999999.0"),
            },
            cost_lo_usd: dec("500"),
            cost_hi_usd: dec("1000"),
            delay_days: 30,
            deadline: None,
        },
        market_id: "mkt:ca-socal".into(),
        decision_impact: DecisionImpact::None,
        affected_decisions: Vec::new(),
        latent_id: "latent:cosmetic-rank".into(),
        market_annual_tons_st: dec("15000000"),
        next_state_release: None,
    });

    // 4. Add 25 lower-priority background screening tasks across TX/CA so the Top-20 filter is nontrivial!
    for j in 1..=25usize {
        items.push(WorkQueueItem {
            task: ProcurementTask {
                id: format!("task:bg-screen-{j:02}"),
                kind: ContradictionKind::OwnerMismatch,
                sites: vec![format!("site:bg-{j:02}")],
                resolver: "check_sec_8k".into(),
                value: TaskValue::RegretReduction {
                    lo_usd: Decimal::new(10_000 + (j as i128) * 1_000, 0).unwrap(),
                    hi_usd: Decimal::new(30_000 + (j as i128) * 1_000, 0).unwrap(),
                },
                cost_lo_usd: dec("1000"),
                cost_hi_usd: dec("3000"),
                delay_days: 21,
                deadline: None,
            },
            market_id: "mkt:tx-dfw".into(),
            decision_impact: DecisionImpact::MarketScarcityRanking,
            affected_decisions: vec![format!("dec:screen-{j:02}")],
            latent_id: format!("latent:owner-{j:02}"),
            market_annual_tons_st: dec("800000"),
            next_state_release: None,
        });
    }

    let ranked = rank_work_queue(&items).unwrap();
    let report = evaluate_gate_twin_06(
        &ranked,
        "task:r07-low-vol-high-liability",
        "task:r07-high-vol-no-decision",
    );
    assert!(report.gate_passed);
    assert_eq!(report.negative_remaining_in_top_20, 9);
    assert!(report.unit_as_rate_70_lb_cy_in_top_20);
    assert!(report.review_r07_ordering_holds);
    // The no-decision high-volume reversal MUST sink to the very bottom (rank 37 of 37)!
    assert_eq!(report.high_vol_no_decision_rank, Some(37));
    assert!(report.low_vol_liability_rank.unwrap() <= 20);

    // Market filter + ImpactOfEvidence graph (§60.1): resolving one task recomputes ONLY its affected decision!
    let houston = filter_queue_by_market(&ranked, "mkt:tx-houston");
    assert_eq!(houston.len(), 1);
    assert_eq!(houston[0].item.task.id, "task:p02-rate-70lbcy");

    let ioe = ImpactOfEvidenceGraph::from_queue(
        &items,
        &["dec:e124-acceptance-liability", "dec:unrelated-pricing"],
    );
    assert_eq!(
        ioe.decisions_to_recompute("task:r07-low-vol-high-liability"),
        vec!["dec:e124-acceptance-liability"]
    );
    assert!(
        ioe.decisions_to_recompute("task:r07-high-vol-no-decision")
            .is_empty()
    );

    // Byte-identical canonical JSON round-trip
    let raw = to_canonical_bytes(&report).unwrap();
    let decoded: GateTwin06Report = from_canonical_json(&raw).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw);

    log_step(StepLog {
        step: "gate-twin-06-top20-and-r07",
        command: "work_queue::rank_work_queue + evaluate_gate_twin_06 (9 neg + 70 lb/cy in top 20 + R07)",
        exit_code: 0,
        envelope_bytes: &raw,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn bd_044_boundary_ref_408_inv_p4_and_inv_twin_7() {
    let as_of = "2026-12-03T00:00:00Z";
    let started = Instant::now();

    let heur_item = WorkQueueItem {
        task: ProcurementTask {
            id: "task:heur".into(),
            kind: ContradictionKind::OwnerMismatch,
            sites: vec!["site:1".into()],
            resolver: "8k".into(),
            value: TaskValue::ProcurementPriority { score: dec("500") },
            cost_lo_usd: dec("500"),
            cost_hi_usd: dec("1000"),
            delay_days: 7,
            deadline: None,
        },
        market_id: "mkt:1".into(),
        decision_impact: DecisionImpact::MarketScarcityRanking,
        affected_decisions: vec!["dec:1".into()],
        latent_id: "latent:1".into(),
        market_annual_tons_st: dec("100000"),
        next_state_release: Some(Date::new(2027, 5, 1).unwrap()),
    };

    // Boundary FWASTE-REF-408 #1: ProcurementPriority serialized as dollar VOI -> REF-408 unchanged!
    let err408 = total_selected_net_evsi(&[&heur_item]).unwrap_err();
    let ref408 = err408.refusal().unwrap();
    let raw408 = assert_refusal_envelope(
        ref408,
        codes::REF_PROCUREMENT_HEURISTIC_VOI,
        3,
        "evidence.price",
        as_of,
    );
    assert_eq!(
        ref408.next().argv,
        vec!["fwaste", "evidence", "price", "--netevsi"]
    );

    // Boundary FWASTE-REF-408 #2: adding NetEVSI across two tasks sharing the same latent_id -> REF-408!
    let mut evsi_a = heur_item.clone();
    evsi_a.task.id = "task:evsi-a".into();
    evsi_a.task.value = TaskValue::NetEvsi { usd: dec("100000") };
    let mut evsi_b = evsi_a.clone();
    evsi_b.task.id = "task:evsi-b".into();
    assert_eq!(
        total_selected_net_evsi(&[&evsi_a, &evsi_b])
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_PROCUREMENT_HEURISTIC_VOI
    );

    // INV-P4: registering contradiction predictions after state release -> FWASTE-REF-206!
    check_queue_prospective_registration(
        std::slice::from_ref(&heur_item),
        Date::new(2027, 4, 30).unwrap(),
    )
    .unwrap();
    assert_eq!(
        check_queue_prospective_registration(
            std::slice::from_ref(&heur_item),
            Date::new(2027, 5, 1).unwrap(),
        )
        .unwrap_err()
        .refusal()
        .unwrap()
        .code,
        codes::REF_PROSPECTIVE_TOO_LATE
    );

    log_step(StepLog {
        step: "ref-408-boundary-and-inv-p4",
        command: "work_queue::total_selected_net_evsi + check_queue_prospective_registration",
        exit_code: 3,
        envelope_bytes: &raw408,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-408"],
        next_actions: vec![serde_json::to_value(ref408.next()).unwrap()],
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Shrinking property test for INV-TWIN-7 (joined error scale never narrows unjoined prior)
    /// and Review R07 (an active NetEVSI task ALWAYS outranks a no-decision task regardless of volume/heuristic).
    #[test]
    fn inv_twin_7_and_r07_queue_ordering_properties(
        prior_bps in 100i128..5_000,
        joined_bps in 100i128..5_000,
        evsi_usd in 1_000i128..5_000_000,
        no_dec_heuristic in 1i128..10_000_000,
        reg_delta_days in -30i64..30,
    ) {
        let prior = Ratio::new(prior_bps, 10_000).unwrap();
        let joined = Ratio::new(joined_bps, 10_000).unwrap();
        let res = guard_unjoined_task_prior("site:unjoined", false, false, prior, joined);
        if joined < prior {
            prop_assert_eq!(res.unwrap_err().refusal().unwrap().code, codes::REF_JOINED_ERROR_TO_UNJOINED);
        } else {
            prop_assert_eq!(res.unwrap(), joined);
        }

        let active = WorkQueueItem {
            task: ProcurementTask {
                id: "task:active".into(),
                kind: ContradictionKind::NegativeRemaining,
                sites: vec!["site:a".into()],
                resolver: "permit".into(),
                value: TaskValue::NetEvsi { usd: Decimal::new(evsi_usd, 0).unwrap() },
                cost_lo_usd: dec("1000"),
                cost_hi_usd: dec("2000"),
                delay_days: 7,
                deadline: None,
            },
            market_id: "mkt:small".into(),
            decision_impact: DecisionImpact::LiabilityOrAcceptance,
            affected_decisions: vec!["dec:a".into()],
            latent_id: "lat:a".into(),
            market_annual_tons_st: dec("10000"),
            next_state_release: Some(Date::new(2027, 5, 1).unwrap()),
        };
        let passive = WorkQueueItem {
            task: ProcurementTask {
                id: "task:passive".into(),
                kind: ContradictionKind::EmptyIntersection,
                sites: vec!["site:b".into()],
                resolver: "survey".into(),
                value: TaskValue::ProcurementPriority { score: Decimal::new(no_dec_heuristic, 0).unwrap() },
                cost_lo_usd: dec("100"),
                cost_hi_usd: dec("200"),
                delay_days: 1,
                deadline: None,
            },
            market_id: "mkt:huge".into(),
            decision_impact: DecisionImpact::None,
            affected_decisions: Vec::new(),
            latent_id: "lat:b".into(),
            market_annual_tons_st: dec("50000000"),
            next_state_release: None,
        };
        let ranked = rank_work_queue(&[passive, active.clone()]).unwrap();
        prop_assert_eq!(ranked[0].item.task.id.as_str(), "task:active");
        prop_assert_eq!(ranked[1].item.task.id.as_str(), "task:passive");

        let release = Date::new(2027, 5, 1).unwrap();
        let reg = Date::from_days_since_epoch(release.days_since_epoch() + reg_delta_days).unwrap();
        let p4 = check_queue_prospective_registration(&[active], reg);
        if reg_delta_days >= 0 {
            prop_assert_eq!(p4.unwrap_err().refusal().unwrap().code, codes::REF_PROSPECTIVE_TOO_LATE);
        } else {
            prop_assert!(p4.is_ok());
        }
    }
}
