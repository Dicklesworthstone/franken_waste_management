//! BD-047 (`GATE-TWIN-01` F3 regional scarcity ranking + `KILL-TWIN-CAP` + `KA-WST-87`) integration suite:
//! - Unit refusals `FWASTE-REF-402`, `FWASTE-REF-440`, `FWASTE-REF-910` (checked against `FMT-ENV-1` & `claimcheck`);
//! - Exact `KA-WST-87` correlated vs independent expansion verification;
//! - Passing `GATE-TWIN-01` F3 run on the frozen 20-market / 190-pair denominator with market-block bootstrap;
//! - Cap failure path (a): `KILL-TWIN-CAP` triggered -> fallback preserves Catalogue + publishing-state one-method
//!   sets (verified offline) and refuses withdrawn GHGRP `C − W` & non-publishing state scarcity queries;
//! - Cap failure path (b): failure between pass line and narrower kill trigger -> `FailedCapNoKill` (ADR-VER-08).

use fwaste_core::ratio::Ratio;
use fwaste_ingest::compile::cumulative::QuantityInterval;
use fwaste_ingest::compile::f3_eval::{
    F3_BOOTSTRAP_REPLICATES, F3_FROZEN_PAIR_DENOMINATOR, F3EvaluationReport, F3GateOutcome,
    F3Market, KillTriggerPolicy, RegionalExpansionOption, RegionalLifeInterval,
    check_market_hhi_claim, combine_regional_expansions, evaluate_f3_gate_twin_01, replay_f3_pairs,
    replay_f3_policies,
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
            "gate": "GATE-TWIN-01",
            "bead": "BD-047",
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
    command: &str,
    started: Instant,
    as_of: &str,
) {
    assert_eq!(refusal.code, expected_code);
    let env = refusal.envelope("market.catchment", as_of);
    assert_eq!(env.exit.code(), 3);
    assert_eq!(
        env.refusals[0].code,
        format!("FWASTE-REF-{expected_code:03}")
    );
    let raw = to_canonical_bytes(&env).unwrap();
    let val: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(validate(&envelope_schema(), &val), Vec::<String>::new());
    assert_eq!(claimcheck::check_envelope(&raw).unwrap(), Vec::new());
    assert_eq!(env.next_actions, [refusal.next()]);
    log_step(StepLog {
        step: &format!("ref-{expected_code}"),
        command,
        exit_code: env.exit.code(),
        envelope_bytes: &raw,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[&env.refusals[0].code],
        next_actions: vec![serde_json::to_value(&env.next_actions[0]).unwrap()],
    });
}

fn build_20_f3_markets(invert_count: usize, empty_count: usize) -> Vec<F3Market> {
    let mut out = Vec::with_capacity(20);
    for i in 0..20usize {
        let is_holdout = i >= 14;
        let is_publishing = !(10..14).contains(&i);
        let state = if is_holdout {
            "MI"
        } else if is_publishing {
            if i % 2 == 0 { "TX" } else { "CA" }
        } else {
            "PA"
        };

        // True scarcity rank increases cleanly 1..=20 (lower = scarcer).
        let rank = (i + 1) as u32;
        // Twin intervals progress cleanly with 3-yr spacing & 2-yr width so > 70% of 190 pairs are robustly ordered!
        // If `i < invert_count`, deliberately invert the interval to plant wrong-robust-order reversals.
        let eff_pos = if i < invert_count {
            (19 - i) as i128
        } else {
            i as i128
        };
        let lo = 4 + eff_pos * 3;
        let hi = lo + 2;
        let twin_life = if i >= 20 - empty_count {
            None
        } else {
            Some(
                QuantityInterval::new(
                    Decimal::new(lo, 0).unwrap(),
                    Decimal::new(hi, 0).unwrap(),
                    "yr",
                    "regional_life",
                )
                .unwrap(),
            )
        };

        // GHGRP-only baseline C - W has noisy reversals (every 3rd market shuffled!) so F3 beats GHGRP-only!
        let noisy_pos = if i % 3 == 0 {
            (19 - i) as i128
        } else {
            i as i128
        };
        let g_lo = 4 + noisy_pos * 3;
        let ghgrp_only_life = QuantityInterval::new(
            Decimal::new(g_lo, 0).unwrap(),
            Decimal::new(g_lo + 2, 0).unwrap(),
            "yr",
            "ghgrp_c_minus_w",
        )
        .unwrap();

        out.push(F3Market {
            market_id: format!("mkt:{state}-{:02}", i + 1),
            state: state.into(),
            is_publishing_state: is_publishing,
            is_holdout_state: is_holdout,
            twin_life,
            ghgrp_only_life,
            holdout_scarcity_rank: rank,
            unmatched_sites_retained: (i % 4) as u64,
        });
    }
    out
}

// Four errors among 190 pairs, with a finite bootstrap right on the cap boundary.
fn near_threshold_markets() -> Vec<F3Market> {
    let mut markets = build_20_f3_markets(0, 0);
    let original = markets.clone();
    for (i, market) in markets.iter_mut().enumerate() {
        market.market_id = format!("mkt:{:02}", i + 1);
        market.ghgrp_only_life = original[19 - i].twin_life.clone().unwrap();
        "ghgrp_c_minus_w".clone_into(&mut market.ghgrp_only_life.basis);
        if i < 8 {
            market.twin_life = original[i ^ 1].twin_life.clone();
        }
    }
    markets
}

fn evaluate(markets: &[F3Market]) -> F3EvaluationReport {
    evaluate_f3_gate_twin_01(markets, KillTriggerPolicy::AnyGateFailureTriggersKill).unwrap()
}

#[test]
fn policy_replay_retains_the_failure_and_resolves_access_by_market_id() {
    let mut markets = near_threshold_markets();
    let actual = replay_f3_policies(&markets).unwrap();
    let (original, draws) =
        replay_f3_pairs(&markets, KillTriggerPolicy::AnyGateFailureTriggersKill).unwrap();
    assert_eq!(actual.report, original);
    assert_eq!(actual.draws, draws);
    assert_eq!(
        actual.sensitivity_policy,
        KillTriggerPolicy::SevereTriggerOnly {
            min_agreement_lb95_bps: 4000,
            max_wrong_ub95_bps: 2000,
        }
    );
    let F3GateOutcome::KillTwinCapTriggered { reasons, fallback } = &actual.report.gate_outcome
    else {
        panic!("the retained 3/58 upper bound exceeds five percent");
    };
    assert_eq!(
        actual.sensitivity_outcome,
        F3GateOutcome::FailedCapNoKill {
            reasons: reasons.clone()
        }
    );
    assert_eq!(actual.supported_outputs.len(), 20);
    for market in &markets {
        let id = market.market_id.as_str();
        let allowed = &actual.supported_outputs[id];
        for kind in ["catalogue", "state_one_method_sets"] {
            assert!(allowed.contains(&kind));
            fallback.check_market_output(id, kind).unwrap();
        }
        let order = fallback.check_market_output(id, "scarcity_ranking");
        assert_eq!(
            allowed.contains(&"scarcity_ranking"),
            market.is_publishing_state
        );
        if market.is_publishing_state {
            order.unwrap();
        } else {
            assert_eq!(order.unwrap_err().refusal().unwrap().code, 907);
        }
        let ghgrp = "ghgrp_c_minus_w_scarcity_ranking";
        assert!(!allowed.contains(&ghgrp));
        assert_eq!(
            fallback
                .check_market_output(id, ghgrp)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            901
        );
    }
    for id in ["", "mkt:00", "mkt:01 ", "MKT:01"] {
        assert!(fallback.check_market_output(id, "catalogue").is_err());
    }
    assert!(fallback.check_market_output("mkt:01", "invented").is_err());
    let mut forged = fallback.clone();
    let id = forged.sandboxed_ghgrp_markets.pop().unwrap();
    forged.publishing_state_markets.push(id.clone());
    assert_eq!(
        forged
            .check_market_output(&id, "scarcity_ranking")
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        530
    );

    markets.reverse();
    assert_eq!(replay_f3_policies(&markets).unwrap(), actual);
    markets[0].market_id = markets[1].market_id.clone();
    assert!(replay_f3_policies(&markets).is_err());
}

#[test]
fn both_policies_preserve_a_pass_and_a_severe_failure() {
    let good = replay_f3_policies(&build_20_f3_markets(0, 0)).unwrap();
    assert_eq!(good.report.gate_outcome, F3GateOutcome::Passed);
    assert_eq!(good.sensitivity_outcome, F3GateOutcome::Passed);
    assert!(
        good.supported_outputs
            .values()
            .all(|kinds| kinds.len() == 4)
    );

    let bad = replay_f3_policies(&build_20_f3_markets(20, 0)).unwrap();
    assert!(matches!(
        &bad.report.gate_outcome,
        F3GateOutcome::KillTwinCapTriggered { .. }
    ));
    assert_eq!(bad.sensitivity_outcome, bad.report.gate_outcome);
    let mut tied = build_20_f3_markets(0, 0);
    for market in &mut tied {
        market.holdout_scarcity_rank = 1;
    }
    let same = replay_f3_policies(&tied).unwrap();
    assert_eq!(same.report.determinate_pairs, 0);
    assert_eq!(same.report.gate_outcome, same.sensitivity_outcome);
    assert!(same.draws.iter().all(|d| d[1] == 0 && d[2] == 0));
}

#[test]
fn serialization_cannot_choose_the_cap_or_fallback_digest() {
    let mut markets = near_threshold_markets();
    let expected = evaluate(&markets);
    assert_eq!(
        (expected.determinate_pairs, expected.wrong_robust_pairs),
        (190, 4)
    );
    assert_eq!(expected.wrong_robust_ub95, dec("0.0517"));
    assert_eq!(expected.agreement_lb95, dec("0.9483"));
    let F3GateOutcome::KillTwinCapTriggered { fallback, .. } = &expected.gate_outcome else {
        panic!("the original cap miss must remain a miss");
    };
    fallback.verify_offline().unwrap();
    let bytes = to_canonical_bytes(&expected).unwrap();
    for _ in 0..20 {
        markets.rotate_right(1);
        assert_eq!(to_canonical_bytes(&evaluate(&markets)).unwrap(), bytes);
    }
    for i in 0..20 {
        for j in i + 1..20 {
            markets.swap(i, j);
            assert_eq!(evaluate(&markets), expected, "swapped rows {i}, {j}");
            markets.swap(i, j);
        }
    }
    // The same evidence under the alternative, preselected trigger records a miss without a kill.
    let narrow = KillTriggerPolicy::SevereTriggerOnly {
        min_agreement_lb95_bps: 5000,
        max_wrong_ub95_bps: 1000,
    };
    let other = evaluate_f3_gate_twin_01(&markets, narrow).unwrap();
    assert!(matches!(
        other.gate_outcome,
        F3GateOutcome::FailedCapNoKill { .. }
    ));
    markets.reverse();
    assert_eq!(evaluate_f3_gate_twin_01(&markets, narrow).unwrap(), other);
}

#[test]
fn margin_thresholds_never_split_a_tie_using_the_answers() {
    let mut markets = build_20_f3_markets(0, 0);
    let intervals = [markets[0].twin_life.clone(), markets[1].twin_life.clone()];
    for (i, m) in markets.iter_mut().enumerate() {
        m.twin_life.clone_from(&intervals[i / 10]);
    }
    let clean = evaluate(&markets);
    for i in 5..10 {
        markets[i].holdout_scarcity_rank += 5;
        markets[i + 5].holdout_scarcity_rank -= 5;
    }
    let mixed = evaluate(&markets);
    assert_eq!(
        (mixed.determinate_pairs, mixed.wrong_robust_pairs),
        (100, 25)
    );
    for (report, risk) in [(clean, "0.00"), (mixed, "25.00")] {
        let [point] = report.risk_coverage_curve.as_slice() else {
            panic!("one margin must yield exactly one operating point");
        };
        assert_eq!(point.pairs_included, 100);
        assert_eq!(point.coverage_pct, dec("52.63"));
        assert_eq!(point.selective_risk_pct, dec(risk));
    }
    // Three margin classes of 50, 25 and 50 pairs span four quartile targets.
    let third = build_20_f3_markets(0, 0)[3].twin_life.clone();
    for m in &mut markets[15..] {
        m.twin_life.clone_from(&third);
    }
    let report = evaluate(&markets);
    assert_eq!(
        report
            .risk_coverage_curve
            .iter()
            .map(|p| p.pairs_included)
            .collect::<Vec<_>>(),
        [50, 75, 125]
    );
    for m in &mut markets {
        m.twin_life = None;
    }
    assert!(evaluate(&markets).risk_coverage_curve.is_empty());
}

#[test]
fn an_unrepresentable_margin_cannot_become_a_spurious_tie() {
    let mut markets = near_threshold_markets();
    let left = markets[0].twin_life.as_mut().unwrap();
    left.lo = dec("0.1");
    left.hi = dec("0.1");
    let right = markets[1].twin_life.as_mut().unwrap();
    right.lo = Decimal::new(i128::MAX, 0).unwrap();
    right.hi = right.lo;
    let error = evaluate_f3_gate_twin_01(&markets, KillTriggerPolicy::AnyGateFailureTriggersKill)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unrepresentable F3 separation margin")
    );
}

#[test]
fn invalid_rosters_reject_and_do_not_poison_a_valid_replay() {
    let markets = near_threshold_markets();
    let reference = evaluate(&markets);
    let policy = KillTriggerPolicy::AnyGateFailureTriggersKill;
    assert!(evaluate_f3_gate_twin_01(&markets[..19], policy).is_err());
    let mut bad = markets.clone();
    bad[2].market_id.clone_from(&markets[8].market_id);
    assert!(evaluate_f3_gate_twin_01(&bad, policy).is_err());
    bad[2].market_id = " ".into();
    assert!(evaluate_f3_gate_twin_01(&bad, policy).is_err());
    let mut bad = markets.clone();
    for m in &mut bad {
        m.is_holdout_state = false;
    }
    assert!(evaluate_f3_gate_twin_01(&bad, policy).is_err());
    // A plain JSON reader can supply a non-NFC ID. It must be rejected even
    // when a passing report would never serialize a fallback roster.
    for mut rows in [markets.clone(), build_20_f3_markets(0, 0)] {
        rows[0].market_id = "mkt:e\u{301}".into();
        let input = serde_json::to_vec(&rows).unwrap();
        let decoded: Vec<F3Market> = serde_json::from_slice(&input).unwrap();
        assert!(matches!(
            evaluate_f3_gate_twin_01(&decoded, policy),
            Err(fwaste_ingest::refusals::IngestError::Usage(_))
        ));
        rows[0].market_id = "mkt:é".into();
        evaluate_f3_gate_twin_01(&rows, policy).unwrap();
    }
    assert_eq!(evaluate(&markets), reference);
}

#[test]
fn malformed_inputs_cannot_pass_the_cap() {
    let markets = build_20_f3_markets(0, 0);
    let policy = KillTriggerPolicy::AnyGateFailureTriggersKill;
    let reference = evaluate(&markets);
    assert_eq!(reference.gate_outcome, F3GateOutcome::Passed);
    let mut nc = markets.clone();
    for market in &mut nc[14..] {
        "NC".clone_into(&mut market.state);
    }
    assert_eq!(evaluate(&nc), reference);
    // Zero remaining life is physical. A signed raw balance is not a life.
    let mut zero = markets.clone();
    zero[0].twin_life.as_mut().unwrap().lo = dec("0");
    zero[1].ghgrp_only_life.lo = dec("0");
    assert_eq!(evaluate(&zero).gate_outcome, F3GateOutcome::Passed);
    for change in 0..15 {
        let mut bad = markets.clone();
        match change {
            0 => bad[14].state = "TX".into(),
            1 => bad[14].state = "NC".into(),
            2 => bad[19].is_holdout_state = false,
            3 => bad[0].twin_life.as_mut().unwrap().unit = "st".into(),
            4 => bad[0].twin_life.as_mut().unwrap().basis.clear(),
            5 => bad[0].ghgrp_only_life.unit = "day".into(),
            6 => bad[0].ghgrp_only_life.basis = "regional_life".into(),
            7 => bad[14].is_publishing_state = false,
            8 => bad[0].twin_life.as_mut().unwrap().lo = dec("-0.01"),
            9 => bad[0].ghgrp_only_life.lo = dec("-1"),
            10 => {
                let iv = bad[0].twin_life.as_mut().unwrap();
                iv.lo = dec("-3");
                iv.hi = dec("-1");
            }
            11 => bad[0].state = "MI ".into(),
            12 => bad[0].state = "mi".into(),
            13 => bad[19].state = "mi".into(),
            _ => {
                bad[0].state = "tx".into();
                bad[0].is_publishing_state = false;
            }
        }
        let wire = to_canonical_bytes(&bad).unwrap();
        let rows: Vec<F3Market> = from_canonical_json(&wire).unwrap();
        assert!(
            matches!(
                evaluate_f3_gate_twin_01(&rows, policy),
                Err(fwaste_ingest::refusals::IngestError::Usage(_))
            ),
            "mutation {change}"
        );
    }
    for (floor, ceiling) in [(6001, 500), (6000, 499), (0, 10_001)] {
        let bad = KillTriggerPolicy::SevereTriggerOnly {
            min_agreement_lb95_bps: floor,
            max_wrong_ub95_bps: ceiling,
        };
        assert!(evaluate_f3_gate_twin_01(&markets, bad).is_err());
    }
    assert_eq!(evaluate(&markets), reference);
}

#[test]
fn fallback_requires_a_complete_partition_and_the_registered_outputs() {
    let F3GateOutcome::KillTwinCapTriggered { fallback, .. } =
        evaluate(&near_threshold_markets()).gate_outcome
    else {
        panic!("expected a cap miss");
    };
    // Recompute the v1 commitment independently. All of these records have
    // matching digests, including the historical (unsorted) positive control.
    for change in 0..8 {
        let mut record = fallback.clone();
        match change {
            0 => record.publishing_state_markets.reverse(),
            1 => record.trigger_reason.clear(),
            2 => record.withdrawn_outputs.clear(),
            3 => record.preserved_outputs.push("national_ranking".into()),
            4 => record.publishing_state_markets.truncate(1),
            5 => record.sandboxed_ghgrp_markets[0] = "  ".into(),
            6 => record.sandboxed_ghgrp_markets[0] = record.publishing_state_markets[0].clone(),
            _ => record.publishing_state_markets[0] = record.publishing_state_markets[1].clone(),
        }
        let payload = json!({
            "trigger_reason": record.trigger_reason,
            "preserved": record.preserved_outputs,
            "withdrawn": record.withdrawn_outputs,
            "pub_markets": record.publishing_state_markets,
            "sandbox_markets": record.sandboxed_ghgrp_markets,
        });
        let mut digest = Sha256::new();
        digest.update(b"fwaste\0kill-twin-cap\0v1\0");
        digest.update(to_canonical_bytes(&payload).unwrap());
        record.fallback_digest = format!("sha256:{:x}", digest.finalize());
        assert_eq!(record.verify_offline().is_ok(), change == 0, "{change}");
        assert_eq!(
            record.check_output_allowed("catalogue", true).is_ok(),
            change == 0,
            "{change}"
        );
    }
}

#[test]
fn zero_capacity_cannot_change_the_shortfall_decision() {
    let empty = RegionalExpansionOption {
        site_id: "empty".into(),
        regulator_group: "empty-group".into(),
        expansion_mcy: dec("0"),
        approval_prob_bps: 6000,
    };
    let live = RegionalExpansionOption {
        site_id: "live".into(),
        regulator_group: "live-group".into(),
        expansion_mcy: dec("5"),
        approval_prob_bps: 6000,
    };
    let only = combine_regional_expansions(std::slice::from_ref(&empty), false, 10000).unwrap();
    assert_eq!(only.prob_zero, dec("1.0000"));
    assert_eq!(only.prob_full, dec("1.0000"));
    assert!(only.shortfall_decision_triggered);
    let expected = combine_regional_expansions(std::slice::from_ref(&live), false, 3000).unwrap();
    assert!(expected.shortfall_decision_triggered);
    assert_eq!(
        combine_regional_expansions(&[empty, live], false, 3000).unwrap(),
        expected
    );
}

#[test]
fn an_abstaining_baseline_is_not_a_defeated_baseline() {
    let mut markets = build_20_f3_markets(0, 0);
    let baseline = markets[0].ghgrp_only_life.clone();
    for market in &mut markets {
        market.ghgrp_only_life.clone_from(&baseline);
    }
    let report = evaluate(&markets);
    assert_eq!(report.correct_ordered_pairs, 190);
    assert!(!report.beats_ghgrp_only);
    let F3GateOutcome::KillTwinCapTriggered { reasons, .. } = report.gate_outcome else {
        panic!("there was no measured GHGRP agreement to beat");
    };
    assert_eq!(
        reasons,
        ["GHGRP-only C-W baseline has no determinate pairs"]
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn permutation_preserves_empty_and_tied_markets(keys in any::<[u16;20]>(), empty in 0usize..10) {
        let mut markets=build_20_f3_markets(0,empty);
        markets[1].holdout_scarcity_rank=1;
        markets[2].twin_life.as_mut().unwrap().hi = markets[3].twin_life.as_ref().unwrap().lo;
        let expected=evaluate(&markets);
        let mut keyed=keys.into_iter().zip(markets).collect::<Vec<_>>();
        keyed.sort_by_key(|(k,_)|*k);
        let reordered=keyed.into_iter().map(|(_,m)|m).collect::<Vec<_>>();
        prop_assert_eq!(evaluate(&reordered),expected);
    }
}

#[test]
fn bd_047_refusals_402_440_910_and_ka_wst_87_exact() {
    let as_of = "2026-12-03T00:00:00Z";
    let started = Instant::now();

    // 1. FWASTE-REF-402 (exit 3): catchment HHI stated as a legal market
    let err402 = check_market_hhi_claim("catch:tx-dfw", 2850, false).unwrap_err();
    let ref402 = err402.refusal().unwrap();
    assert_refusal_envelope(
        ref402,
        codes::REF_CATCHMENT_AS_LEGAL_MARKET,
        "f3_eval::check_market_hhi_claim",
        started,
        as_of,
    );
    assert!(ref402.next().why.contains("LegalMarketDefinition"));
    check_market_hhi_claim("catch:tx-dfw", 2850, true).unwrap();

    // 2. FWASTE-REF-440 (exit 3): regional life requested as a point
    let started = Instant::now();
    let rl = RegionalLifeInterval {
        market_id: "mkt:mi-detroit".into(),
        life_years: QuantityInterval::new(dec("12.0"), dec("18.0"), "yr", "regional_life").unwrap(),
        unmatched_site_count: 2,
    };
    let err440 = rl.require_point().unwrap_err();
    let ref440 = err440.refusal().unwrap();
    assert_refusal_envelope(
        ref440,
        codes::REF_REGIONAL_LIFE_POINT,
        "f3_eval::RegionalLifeInterval::require_point",
        started,
        as_of,
    );
    assert_eq!(
        ref440.next().argv,
        vec!["fwaste", "market", "catchment", "show"]
    );

    // 3. FWASTE-REF-910 (exit 3) & KA-WST-87 (verbatim):
    //    Two sites, each with 5 Mcy expansion at p = 0.6, sharing one regulator decision:
    //    - Assuming independence MUST refuse with FWASTE-REF-910!
    //    - Correlated sum gives exact P(0) = 0.4000, P(10) = 0.6000, E = 6.0000 Mcy,
    //      flipping a shortfall decision keyed at P(0) >= 0.30!
    //    - Separate regulators (independent) give P(0) = 0.1600, E = 6.0000 Mcy (does NOT trigger >= 0.30)!
    let shared_opts = vec![
        RegionalExpansionOption {
            site_id: "site:a".into(),
            regulator_group: "reg:state-board-1".into(),
            expansion_mcy: dec("5"),
            approval_prob_bps: 6000,
        },
        RegionalExpansionOption {
            site_id: "site:b".into(),
            regulator_group: "reg:state-board-1".into(),
            expansion_mcy: dec("5"),
            approval_prob_bps: 6000,
        },
    ];
    let started = Instant::now();
    let err910 = combine_regional_expansions(&shared_opts, true, 3000).unwrap_err();
    let ref910 = err910.refusal().unwrap();
    assert_refusal_envelope(
        ref910,
        codes::REF_CORRELATED_REGIONAL_SUM,
        "f3_eval::combine_regional_expansions (shared regulator, independence requested)",
        started,
        as_of,
    );
    assert!(ref910.next().why.contains("correlated scenario sum"));

    let started = Instant::now();
    let corr = combine_regional_expansions(&shared_opts, false, 3000).unwrap();
    assert_eq!(corr.prob_zero.to_string(), "0.4000");
    assert_eq!(corr.prob_full.to_string(), "0.6000");
    assert_eq!(corr.expected_mcy.to_string(), "6.0000");
    assert_eq!(corr.full_mcy.to_string(), "10.0000");
    assert!(
        corr.shortfall_decision_triggered,
        "KA-WST-87: correlated P(0)=0.40 >= 0.30 flips capacity-shortfall decision"
    );

    let indep_opts = vec![
        RegionalExpansionOption {
            site_id: "site:a".into(),
            regulator_group: "reg:board-A".into(),
            expansion_mcy: dec("5"),
            approval_prob_bps: 6000,
        },
        RegionalExpansionOption {
            site_id: "site:b".into(),
            regulator_group: "reg:board-B".into(),
            expansion_mcy: dec("5"),
            approval_prob_bps: 6000,
        },
    ];
    let indep = combine_regional_expansions(&indep_opts, true, 3000).unwrap();
    assert_eq!(indep.prob_zero.to_string(), "0.1600");
    assert_eq!(indep.expected_mcy.to_string(), "6.0000");
    assert!(!indep.shortfall_decision_triggered);

    log_step(StepLog {
        step: "ka-wst-87",
        command: "f3_eval::combine_regional_expansions (shared and separate regulators)",
        exit_code: 0,
        envelope_bytes: &to_canonical_bytes(&(corr, indep)).unwrap(),
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn gate_twin_01_f3_pass_and_both_cap_failure_paths() {
    // 1. Passing F3 run on the frozen 20-market / 190-pair denominator (2 empty sets = 10% <= 20%)!
    let started = Instant::now();
    let good_markets = build_20_f3_markets(0, 2);
    let rep_pass =
        evaluate_f3_gate_twin_01(&good_markets, KillTriggerPolicy::AnyGateFailureTriggersKill)
            .unwrap();
    assert_eq!(rep_pass.market_count, 20);
    assert_eq!(rep_pass.frozen_pair_denominator, F3_FROZEN_PAIR_DENOMINATOR);
    assert_eq!(
        rep_pass.bootstrap_replicates,
        F3_BOOTSTRAP_REPLICATES as u64
    );
    assert_eq!(rep_pass.empty_set_count, 2);
    assert_eq!(rep_pass.empty_set_rate.to_string(), "0.1000");
    assert!(rep_pass.beats_ghgrp_only);
    assert_eq!(rep_pass.gate_outcome, F3GateOutcome::Passed);
    assert!(!rep_pass.risk_coverage_curve.is_empty());

    // Canonical JSON round-trip & determinism (two runs produce byte-identical output!)
    let raw_pass = to_canonical_bytes(&rep_pass).unwrap();
    let rep_pass_2 =
        evaluate_f3_gate_twin_01(&good_markets, KillTriggerPolicy::AnyGateFailureTriggersKill)
            .unwrap();
    assert_eq!(raw_pass, to_canonical_bytes(&rep_pass_2).unwrap());
    let decoded: F3EvaluationReport = from_canonical_json(&raw_pass).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw_pass);

    log_step(StepLog {
        step: "gate-twin-01-f3-pass-190-pairs",
        command: "f3_eval::evaluate_f3_gate_twin_01 (20 markets, 190-pair denominator, bootstrap=200)",
        exit_code: 0,
        envelope_bytes: &raw_pass,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });

    // 2. Cap failure path (a): plant a severe F3 failure meeting KILL-TWIN-CAP's trigger!
    //    Verify fallback runs, preserved outputs verify offline, and withdrawn outputs are refused!
    let started_kill = Instant::now();
    let bad_markets = build_20_f3_markets(6, 2); // 6 inverted markets -> high wrong-robust rate!
    let rep_kill =
        evaluate_f3_gate_twin_01(&bad_markets, KillTriggerPolicy::AnyGateFailureTriggersKill)
            .unwrap();
    match &rep_kill.gate_outcome {
        F3GateOutcome::KillTwinCapTriggered { reasons, fallback } => {
            assert!(!reasons.is_empty());
            // Offline verification of fallback bundle passes!
            fallback.verify_offline().unwrap();
            // Preserved outputs are admitted:
            fallback.check_output_allowed("catalogue", true).unwrap();
            fallback
                .check_output_allowed("state_one_method_sets", true)
                .unwrap();
            fallback
                .check_output_allowed("scarcity_ranking", true)
                .unwrap();
            fallback
                .check_output_allowed("publishing_state_scarcity_rankings", true)
                .unwrap();
            assert_eq!(
                fallback
                    .check_output_allowed("publishing_state_scarcity_rankings", false)
                    .unwrap_err()
                    .refusal()
                    .unwrap()
                    .code,
                codes::REF_JOINED_ERROR_TO_UNJOINED
            );
            assert!(fallback.check_output_allowed("unknown", true).is_err());
            // Withdrawn outputs (GHGRP C-W & non-publishing state rankings) are REFUSED!
            assert_eq!(
                fallback
                    .check_output_allowed("ghgrp_c_minus_w_scarcity_ranking", true)
                    .unwrap_err()
                    .refusal()
                    .unwrap()
                    .code,
                codes::REF_AGGREGATE_FIT_CLAIM
            );
            assert_eq!(
                fallback
                    .check_output_allowed("scarcity_ranking", false)
                    .unwrap_err()
                    .refusal()
                    .unwrap()
                    .code,
                codes::REF_JOINED_ERROR_TO_UNJOINED
            );
            // Tampering with fallback digest fails offline verification with FWASTE-REF-530!
            let mut tampered = fallback.clone();
            tampered.withdrawn_outputs.clear();
            assert_eq!(
                tampered
                    .check_output_allowed("ghgrp_c_minus_w_scarcity_ranking", true)
                    .unwrap_err()
                    .refusal()
                    .unwrap()
                    .code,
                codes::REF_CAS_MISMATCH
            );
            assert_eq!(
                tampered
                    .verify_offline()
                    .unwrap_err()
                    .refusal()
                    .unwrap()
                    .code,
                codes::REF_CAS_MISMATCH
            );
        }
        other => panic!("expected KillTwinCapTriggered, got {other:?}"),
    }
    let raw_kill = to_canonical_bytes(&rep_kill).unwrap();
    log_step(StepLog {
        step: "gate-twin-01-kill-twin-cap-fallback",
        command: "f3_eval::evaluate_f3_gate_twin_01 (planted failure -> KILL-TWIN-CAP fallback verified offline)",
        exit_code: 0,
        envelope_bytes: &raw_kill,
        elapsed_ms: started_kill.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });

    // 3. Cap failure path (b) (ADR-VER-08): failure between pass line (empty <= 20%) and a narrower
    //    kill trigger (SevereTriggerOnly) records FailedCapNoKill WITHOUT invoking KILL-TWIN-CAP!
    let started_cap = Instant::now();
    let mild_empty_markets = build_20_f3_markets(0, 5); // 5/20 = 25% empty > 20% cap pass line, but 100% accurate on ordered pairs!
    let rep_no_kill = evaluate_f3_gate_twin_01(
        &mild_empty_markets,
        KillTriggerPolicy::SevereTriggerOnly {
            min_agreement_lb95_bps: 4000,
            max_wrong_ub95_bps: 2000,
        },
    )
    .unwrap();
    assert!(matches!(
        rep_no_kill.gate_outcome,
        F3GateOutcome::FailedCapNoKill { .. }
    ));
    let raw_no_kill = to_canonical_bytes(&rep_no_kill).unwrap();
    log_step(StepLog {
        step: "gate-twin-01-failed-cap-no-kill",
        command: "f3_eval::evaluate_f3_gate_twin_01 (miss between pass line & kill trigger -> FailedCapNoKill)",
        exit_code: 0,
        envelope_bytes: &raw_no_kill,
        elapsed_ms: started_cap.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Property test with shrinking: exact pair conservation (`correct + wrong == determinate_pairs <= 190`)
    /// and correlated expansion probability bounds (`P(0) >= P_indep(0)` for shared regulator!).
    #[test]
    fn f3_pair_conservation_and_correlated_shortfall_dominance(
        empty_count in 0usize..10,
        p_bps in 100u16..9_900,
    ) {
        let mkts = build_20_f3_markets(0, empty_count);
        let rep = evaluate_f3_gate_twin_01(&mkts, KillTriggerPolicy::AnyGateFailureTriggersKill).unwrap();
        prop_assert_eq!(rep.correct_ordered_pairs + rep.wrong_robust_pairs, rep.determinate_pairs);
        prop_assert!(rep.determinate_pairs <= F3_FROZEN_PAIR_DENOMINATOR);

        // Correlated shared-regulator P(0) = 1 - p ALWAYS exceeds independent P(0) = (1 - p)^2 for 0 < p < 1!
        let shared = vec![
            RegionalExpansionOption {
                site_id: "s1".into(),
                regulator_group: "g1".into(),
                expansion_mcy: dec("5"),
                approval_prob_bps: p_bps,
            },
            RegionalExpansionOption {
                site_id: "s2".into(),
                regulator_group: "g1".into(),
                expansion_mcy: dec("5"),
                approval_prob_bps: p_bps,
            },
        ];
        let indep = vec![
            RegionalExpansionOption {
                site_id: "s1".into(),
                regulator_group: "g1".into(),
                expansion_mcy: dec("5"),
                approval_prob_bps: p_bps,
            },
            RegionalExpansionOption {
                site_id: "s2".into(),
                regulator_group: "g2".into(),
                expansion_mcy: dec("5"),
                approval_prob_bps: p_bps,
            },
        ];
        prop_assert_eq!(
            combine_regional_expansions(&shared, true, 3000)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            codes::REF_CORRELATED_REGIONAL_SUM
        );
        let c = combine_regional_expansions(&shared, false, 3000).unwrap();
        let i = combine_regional_expansions(&indep, true, 3000).unwrap();
        prop_assert!(
            Ratio::from_decimal(c.prob_zero).unwrap() >= Ratio::from_decimal(i.prob_zero).unwrap()
        );
    }
}
