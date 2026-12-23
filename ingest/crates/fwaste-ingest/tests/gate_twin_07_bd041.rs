//! BD-041 (`GATE-TWIN-07`, `KA-WST-63`, `KA-WST-64..64c`, `KA-WST-65`, `KA-WST-92`) test suite:
//! Cumulative disposal `W(t) = hist ∪ annual`, duplicate quarantine (never `max`), exact interval
//! `R = C − W` and `Life = R / A`, TX 54-site joined bench (`1.26` hist-only → `1.015 ± 0.005` unioned,
//! IQR `0.71–1.29`, 2 negative-remaining contradictions), and full refusal & invariant verification.

use fwaste_core::ratio::Ratio;
use fwaste_ingest::compile::cumulative::{
    AnnualTableInput, ContradictionKind, CumulativeCompilation, DisposalTable, FacilityYearTotal,
    IntervalOrder, MethodMember, MethodScope, ObservationLineage, QtyMethod, QuantityInterval,
    RationalInterval, TxBenchSite, TxBenchSummary, apply_joined_error_scale,
    compare_life_intervals, compile_cumulative_disposal, compute_remaining_and_life,
    convert_volume_to_mass_with_auf, evaluate_tx_joined_bench, intersect_method_members,
    validate_closure_year_claim, validate_ghgrp_vintage, validate_non_circular,
    validate_not_backcast_as_measured, validate_site_claim_scope,
};
use fwaste_ingest::compile::{TaskValue, sum_independent_evsi};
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

fn log_step(
    step: &str,
    command: &str,
    exit_code: u8,
    envelope_bytes: &[u8],
    elapsed_ms: u64,
    refusal_codes: &[&str],
    next_actions: Vec<serde_json::Value>,
) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-TWIN-07",
            "bead": "BD-041",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": command,
            "exit_code": exit_code,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(envelope_bytes)),
            "duration_ms": elapsed_ms,
            "refusal_codes": refusal_codes,
            "next_actions": next_actions,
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

fn row(fac: &str, year: u16, tons: &str, method: &str, table: DisposalTable) -> FacilityYearTotal {
    FacilityYearTotal {
        facility_id: fac.into(),
        year,
        tons: dec(tons),
        method: method.into(),
        table,
        reporting_vintage: 2023,
        t3_isolated: false,
    }
}

#[test]
fn disposal_checks_the_whole_submission_before_combining_years() {
    let hist = [row("1000176", 2021, "60", "HH-2", DisposalTable::Historic)];
    let annual = [
        row("1000176", 2022, "10", "HH-1", DisposalTable::Annual),
        row("1000176", 2023, "20", "HH-1", DisposalTable::Annual),
    ];
    let compile = |site: &str, h: &[FacilityYearTotal], a: &[FacilityYearTotal]| {
        compile_cumulative_disposal(site, h, AnnualTableInput::AnnualRows(a))
    };
    for site in ["site:ghgrp-1000176", "hh:1000176", "1000176", "site:local"] {
        let (comp, mass) = compile(site, &hist, &annual).unwrap();
        assert_eq!(mass.lo, Ratio::int(90).unwrap());
        assert_eq!(mass.hi, mass.lo);
        assert_eq!(comp.coverage.facility_id, "1000176");
        assert_eq!(comp.coverage.first_reported_year, 2021);
        assert_eq!(comp.coverage.last_annual_year, Some(2023));
        assert!(comp.coverage.missing_years.is_empty());
        comp.coverage.require_through(2023).unwrap();
        assert_eq!(
            comp.coverage
                .require_through(2022)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            codes::REF_SEMANTIC_DRIFT
        );
    }
    for site in ["site:ghgrp-1004993", "hh:1004993", "1004993"] {
        assert_eq!(
            compile(site, &hist, &annual)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            codes::REF_SEMANTIC_DRIFT
        );
    }
    let (recent, _) = compile("site:local", &[], &annual).unwrap();
    recent.coverage.require_through(2023).unwrap();
    assert_eq!(recent.coverage.first_reported_year, 2022);
    for (slice, missing) in [(&annual[..1], 2023), (&annual[1..], 2022)] {
        let (part, _) = compile("site:local", &hist, slice).unwrap();
        assert_eq!(part.coverage.missing_years, [missing]);
        assert_eq!(
            part.coverage
                .require_through(2023)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            codes::REF_SEMANTIC_DRIFT
        );
    }
    let mut altered = annual.clone();
    altered[1].facility_id = "1004993".into();
    for h in [&hist[..], &[]] {
        assert_eq!(
            compile("site:local", h, &altered)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            codes::REF_SEMANTIC_DRIFT
        );
    }
    for (year, vintage, isolated, expected) in [
        (2022, 2022, false, codes::REF_SEMANTIC_DRIFT),
        (2024, 2023, false, codes::REF_SEMANTIC_DRIFT),
        (2009, 2023, false, codes::REF_SEMANTIC_DRIFT),
        (2023, 2024, false, codes::REF_RESCINDED_VINTAGE),
        (2023, 2023, true, codes::REF_T3_ISOLATED),
    ] {
        let mut changed = annual.clone();
        changed[1].year = year;
        changed[1].reporting_vintage = vintage;
        changed[1].t3_isolated = isolated;
        let err = compile("site:local", &hist, &changed).unwrap_err();
        assert_eq!(err.refusal().unwrap().code, expected);
    }
    let err = compile_cumulative_disposal(
        "site:local",
        &hist,
        AnnualTableInput::ClosedBeforeAnnualEra { closure_year: 2009 },
    )
    .unwrap_err();
    assert_eq!(err.refusal().unwrap().code, codes::REF_SEMANTIC_DRIFT);
}

#[test]
fn duplicate_witnesses_replay_identically_and_never_become_a_point_benchmark() {
    let mut site = TxBenchSite {
        site_id: "site:ghgrp-1000176".into(),
        envelope_c_tons: dec("100"),
        state_remaining_tons: dec("50"),
        annual_rate_tons: dec("5"),
        hist_rows: vec![
            row("1000176", 2022, "20.0", "OTHER", DisposalTable::Historic),
            row("1000176", 2022, "20", "OTHER", DisposalTable::Historic),
            row("1000176", 2022, "60.00", "HH-2", DisposalTable::Historic),
        ],
        annual_rows: vec![row("1000176", 2023, "10", "HH-1", DisposalTable::Annual)],
    };
    let check = |s: &TxBenchSite| {
        let (comp, mass) = compile_cumulative_disposal(
            &s.site_id,
            &s.hist_rows,
            AnnualTableInput::AnnualRows(&s.annual_rows),
        )
        .unwrap();
        assert_eq!(mass.lo, Ratio::int(30).unwrap());
        assert_eq!(mass.hi, Ratio::int(70).unwrap());
        assert_eq!(comp.quarantined_duplicates[0].observed.len(), 3);
        assert_eq!(
            evaluate_tx_joined_bench(std::slice::from_ref(s))
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            codes::REF_QUARANTINED
        );
        to_canonical_bytes(&comp).unwrap()
    };
    let initial = check(&site);
    site.hist_rows.reverse();
    assert_eq!(check(&site), initial);
    site.hist_rows.rotate_left(1);
    assert_eq!(check(&site), initial);
}

#[test]
fn ka_wst_63_64_64b_64c_65_exact_known_answers() {
    let started = Instant::now();
    let as_of = "2026-12-03T00:00:00Z";

    // KA-WST-63 (B4, verbatim):
    // C = 10.0 Mt; hist Σ = 6.0 Mt; annual Σ = 2.8 Mt; A3 = 0.2 Mt/yr -> R = 1.2 Mt; life = 6.0 yr.
    let hist = vec![
        row("1000063", 2005, "2000000", "OTHER", DisposalTable::Historic),
        row("1000063", 2008, "4000000", "HH-2", DisposalTable::Historic),
    ];
    let annual = vec![
        row("1000063", 2015, "1400000", "HH-1", DisposalTable::Annual),
        row("1000063", 2020, "1400000", "HH-1", DisposalTable::Annual),
    ];
    let (cum, w_int) =
        compile_cumulative_disposal("site:ka63", &hist, AnnualTableInput::AnnualRows(&annual))
            .unwrap();
    assert_eq!(cum.w_tons.lo.to_string(), "8800000.000000");
    assert_eq!(cum.w_tons.hi.to_string(), "8800000.000000");

    let (eval, _raw_r, life_opt) = compute_remaining_and_life(
        "site:ka63",
        RationalInterval::exact_decimal(dec("10000000")).unwrap(),
        w_int,
        RationalInterval::exact_decimal(dec("200000")).unwrap(),
        "t",
        "as_disposed",
        2,
    )
    .unwrap();
    assert!(!eval.negative_remaining_flagged);
    let phys = eval.physical_remaining.as_ref().unwrap();
    assert_eq!(phys.lo.to_string(), "1200000.00");
    assert_eq!(phys.hi.to_string(), "1200000.00");
    let life = eval.life_years.as_ref().unwrap();
    assert_eq!(life.lo.to_string(), "6.00");
    assert_eq!(life.hi.to_string(), "6.00");
    assert_eq!(life_opt.unwrap().lo, Ratio::int(6).unwrap());

    let raw_ka63 = to_canonical_bytes(&eval).unwrap();
    let decoded_ka63: fwaste_ingest::compile::cumulative::RemainingLifeEvaluation =
        from_canonical_json(&raw_ka63).unwrap();
    assert_eq!(to_canonical_bytes(&decoded_ka63).unwrap(), raw_ka63);
    log_step(
        "ka-wst-63-exact",
        "cumulative::compute_remaining_and_life (KA-WST-63: C=10Mt, hist=6Mt, ann=2.8Mt, A3=0.2Mt -> R=1.2Mt, life=6.0yr)",
        0,
        &raw_ka63,
        started.elapsed().as_millis() as u64,
        &[],
        Vec::new(),
    );

    // KA-WST-64 (B4, verbatim):
    // State 2.0 Mcy x [0.50, 0.90] = [1.0, 1.8] Mt; C = 20 Mt +-10% = [18, 22] Mt; W = 18.6 Mt;
    // R_ghgrp = [-0.6, 3.4] -> physical [0, 3.4] Mt; intersection = [1.0, 1.8] Mt; A3 = 0.2 -> life [5.0, 9.0] yr.
    let state_mass_64 = convert_volume_to_mass_with_auf(
        RationalInterval::exact_decimal(dec("2.0")).unwrap(),
        Some(RationalInterval::from_decimals(dec("0.50"), dec("0.90")).unwrap()),
        false,
    )
    .unwrap();
    assert_eq!(
        state_mass_64
            .to_quantity_interval(2, "Mt", "as_disposed")
            .unwrap()
            .lo
            .to_string(),
        "1.00"
    );
    assert_eq!(
        state_mass_64
            .to_quantity_interval(2, "Mt", "as_disposed")
            .unwrap()
            .hi
            .to_string(),
        "1.80"
    );

    let (ghgrp_eval_64, _, _) = compute_remaining_and_life(
        "site:ka64",
        RationalInterval::from_decimals(dec("18.0"), dec("22.0")).unwrap(),
        RationalInterval::exact_decimal(dec("18.6")).unwrap(),
        RationalInterval::exact_decimal(dec("0.2")).unwrap(),
        "Mt",
        "as_disposed",
        2,
    )
    .unwrap();
    let ghgrp_mem = MethodMember {
        site_id: "site:ka64".into(),
        interval: ghgrp_eval_64.physical_remaining.unwrap(),
        lineage: ObservationLineage {
            reporter: "epa.ghgrp".into(),
            submission_id: "hh-2023-64".into(),
            source_snapshot: "snap:ghgrp-2023".into(),
            method: QtyMethod::GhgrpCapacityMinusCumulative,
            scope: MethodScope::SiteDirect,
            vintage_year: 2023,
            t3_isolated: false,
        },
    };
    let state_mem = MethodMember {
        site_id: "site:ka64".into(),
        interval: state_mass_64
            .to_quantity_interval(2, "Mt", "as_disposed")
            .unwrap(),
        lineage: ObservationLineage {
            reporter: "tx.tceq".into(),
            submission_id: "tceq-2023-64".into(),
            source_snapshot: "snap:tceq-2023".into(),
            method: QtyMethod::StateReported,
            scope: MethodScope::SiteDirect,
            vintage_year: 2023,
            t3_isolated: false,
        },
    };
    let inter_64 = intersect_method_members(&ghgrp_mem, &state_mem, 2).unwrap();
    assert_eq!(inter_64.lo.to_string(), "1.00");
    assert_eq!(inter_64.hi.to_string(), "1.80");
    let life_64 = inter_64
        .as_rational()
        .unwrap()
        .checked_div_positive(RationalInterval::exact_decimal(dec("0.2")).unwrap())
        .unwrap()
        .to_quantity_interval(2, "yr", "interval_life")
        .unwrap();
    assert_eq!(life_64.lo.to_string(), "5.00");
    assert_eq!(life_64.hi.to_string(), "9.00");

    // KA-WST-64b: state 6.0 Mcy -> [0, 3.4] ∩ [3.0, 5.4] = [3.0, 3.4] Mt!
    let state_64b = MethodMember {
        interval: convert_volume_to_mass_with_auf(
            RationalInterval::exact_decimal(dec("6.0")).unwrap(),
            Some(RationalInterval::from_decimals(dec("0.50"), dec("0.90")).unwrap()),
            false,
        )
        .unwrap()
        .to_quantity_interval(2, "Mt", "as_disposed")
        .unwrap(),
        ..state_mem.clone()
    };
    let inter_64b = intersect_method_members(&ghgrp_mem, &state_64b, 2).unwrap();
    assert_eq!(inter_64b.lo.to_string(), "3.00");
    assert_eq!(inter_64b.hi.to_string(), "3.40");

    // KA-WST-64c: state 9.0 Mcy -> [0, 3.4] ∩ [4.5, 8.1] = ∅ -> FWASTE-REF-904 (exit 4), BOTH members shown!
    let state_64c = MethodMember {
        interval: convert_volume_to_mass_with_auf(
            RationalInterval::exact_decimal(dec("9.0")).unwrap(),
            Some(RationalInterval::from_decimals(dec("0.50"), dec("0.90")).unwrap()),
            false,
        )
        .unwrap()
        .to_quantity_interval(2, "Mt", "as_disposed")
        .unwrap(),
        ..state_mem
    };
    let err904 = intersect_method_members(&ghgrp_mem, &state_64c, 2).unwrap_err();
    let ref904 = err904.refusal().unwrap();
    let _ = assert_refusal_envelope(
        ref904,
        codes::REF_EMPTY_INTERSECTION,
        4,
        "twin.conflict",
        as_of,
    );
    assert_eq!(
        ref904.evidence.len(),
        2,
        "INV-TWIN-1: empty intersection must show BOTH members"
    );

    // KA-WST-65: [5, 9] vs [10, 14] -> StrictlyLess; [5, 9] vs [8, 12] -> Indeterminate!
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
}

#[test]
fn bd_041_refusals_260_901_902_905_907_251_230_110_906_boundary_408_and_duplicate_quarantine() {
    let as_of = "2026-12-03T00:00:00Z";

    // 1. FWASTE-REF-260 (exit 3): hist-only cumulative disposal MUST refuse (both OmittedHistOnly and &[] bypass)!
    let started = Instant::now();
    let hist = vec![row(
        "1001111",
        2009,
        "500000",
        "HH-2",
        DisposalTable::Historic,
    )];
    let err260 =
        compile_cumulative_disposal("site:tx-01", &hist, AnnualTableInput::OmittedHistOnly)
            .unwrap_err();
    let ref260 = err260.refusal().unwrap();
    let raw260 = assert_refusal_envelope(
        ref260,
        codes::REF_HIST_ONLY_CUMULATIVE,
        3,
        "twin.bench",
        as_of,
    );
    assert!(
        ref260
            .next()
            .why
            .contains("union with annual, deduplicated")
    );
    // Passing an empty slice AnnualRows(&[]) alongside historic rows MUST ALSO refuse with REF-260!
    assert_eq!(
        compile_cumulative_disposal("site:tx-01", &hist, AnnualTableInput::AnnualRows(&[]))
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_HIST_ONLY_CUMULATIVE
    );
    // Explicit ClosedBeforeAnnualEra (< 2010) IS accepted, while closure_year >= 2010 refuses with REF-260!
    assert!(
        compile_cumulative_disposal(
            "site:tx-closed",
            &hist,
            AnnualTableInput::ClosedBeforeAnnualEra { closure_year: 2009 }
        )
        .is_ok()
    );
    assert_eq!(
        compile_cumulative_disposal(
            "site:tx-open",
            &hist,
            AnnualTableInput::ClosedBeforeAnnualEra { closure_year: 2012 }
        )
        .unwrap_err()
        .refusal()
        .unwrap()
        .code,
        codes::REF_HIST_ONLY_CUMULATIVE
    );
    log_step(
        "ref-260-hist-only-cumulative",
        "cumulative::compile_cumulative_disposal (AnnualTableInput::OmittedHistOnly)",
        3,
        &raw260,
        started.elapsed().as_millis() as u64,
        &["FWASTE-REF-260"],
        vec![serde_json::to_value(ref260.next()).unwrap()],
    );

    // 2. Disagreeing duplicate quarantine (ADR-TWIN-13, E609): NEVER resolved with `max`!
    let started = Instant::now();
    let hist_dup = vec![
        row("1002222", 2009, "100000", "HH-1", DisposalTable::Historic),
        row("1002222", 2010, "150000", "HH-2", DisposalTable::Historic), // exact dup with annual 2010
        row("1002222", 2011, "120000", "OTHER", DisposalTable::Historic), // DISAGREES with annual 2011!
    ];
    let ann_dup = vec![
        row("1002222", 2010, "150000", "HH-1", DisposalTable::Annual), // identical -> deduped!
        row("1002222", 2011, "180000", "HH-1", DisposalTable::Annual), // disagrees -> quarantined!
        row("1002222", 2012, "200000", "HH-1", DisposalTable::Annual),
    ];
    let (comp, w_int) = compile_cumulative_disposal(
        "site:tx-dup",
        &hist_dup,
        AnnualTableInput::AnnualRows(&ann_dup),
    )
    .unwrap();
    assert_eq!(comp.unique_facility_years, 4);
    assert_eq!(comp.exact_duplicates_collapsed, 1);
    assert_eq!(comp.quarantined_duplicates.len(), 1);
    assert_eq!(comp.quarantined_duplicates[0].year, 2011);
    assert_eq!(comp.quarantined_duplicates[0].min_tons, dec("120000"));
    assert_eq!(comp.quarantined_duplicates[0].max_tons, dec("180000"));
    // Total W spans [100k+150k+120k+200k = 570k, 100k+150k+180k+200k = 630k] — NEVER collapsed to 630k!
    assert_eq!(w_int.lo, Ratio::int(570_000).unwrap());
    assert_eq!(w_int.hi, Ratio::int(630_000).unwrap());
    assert_eq!(comp.contradictions.len(), 1);
    assert_eq!(
        comp.contradictions[0].kind,
        ContradictionKind::DuplicateYearDisagreement
    );
    let raw_dup = to_canonical_bytes(&comp).unwrap();
    let decoded_dup: CumulativeCompilation = from_canonical_json(&raw_dup).unwrap();
    assert_eq!(to_canonical_bytes(&decoded_dup).unwrap(), raw_dup);
    log_step(
        "duplicate-quarantine-e609",
        "cumulative::compile_cumulative_disposal (disagreeing duplicate quarantined, never max)",
        0,
        &raw_dup,
        started.elapsed().as_millis() as u64,
        &[],
        Vec::new(),
    );

    // 3. All remaining BD-041 refusals checked against FMT-ENV-1 + claimcheck + registry exit/next:
    // REF-901 (exit 3): site claim from aggregate fit
    let ref901 = validate_site_claim_scope("site:tx-01", MethodScope::AggregateStateFit)
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref901,
        codes::REF_AGGREGATE_FIT_CLAIM,
        3,
        "site.show",
        as_of,
    );

    // REF-902 (exit 4): rescinded GHGRP HH RY2024+ vintage outside T3
    let ref902 = validate_ghgrp_vintage(2024, false)
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref902,
        codes::REF_RESCINDED_VINTAGE,
        4,
        "source.status",
        as_of,
    );
    assert!(validate_ghgrp_vintage(2024, true).is_ok()); // isolated T3 allowed

    // REF-905 (exit 4): closure-year outlier > 2200
    let ref905 = validate_closure_year_claim("claim:tx-01-close", 3660)
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref905,
        codes::REF_CLOSURE_YEAR_OUTLIER,
        4,
        "claim.why",
        as_of,
    );

    // REF-907 (exit 3, INV-TWIN-7): joined-site error scale narrowing an unjoined site's prior
    let ref907 = apply_joined_error_scale(
        "site:unjoined-1",
        false,
        false,
        Ratio::new(50, 100).unwrap(),
        Ratio::new(20, 100).unwrap(),
    )
    .unwrap_err()
    .refusal()
    .unwrap()
    .clone();
    let raw907 = assert_refusal_envelope(
        &ref907,
        codes::REF_JOINED_ERROR_TO_UNJOINED,
        3,
        "twin.bench",
        as_of,
    );
    assert!(ref907.next().why.contains("wider prior"));
    // Widening an unjoined site IS permitted!
    assert_eq!(
        apply_joined_error_scale(
            "site:unjoined-1",
            false,
            false,
            Ratio::new(20, 100).unwrap(),
            Ratio::new(50, 100).unwrap(),
        )
        .unwrap(),
        Ratio::new(50, 100).unwrap()
    );
    log_step(
        "ref-901-902-905-907-verified",
        "cumulative::validate_{scope,vintage,closure_year,error_scale}",
        3,
        &raw907,
        0,
        &[
            "FWASTE-REF-901",
            "FWASTE-REF-902",
            "FWASTE-REF-905",
            "FWASTE-REF-907",
        ],
        vec![serde_json::to_value(ref907.next()).unwrap()],
    );

    // REF-251 (INV-TWIN-3): circular validation (same reporter & submission)
    let lin = ObservationLineage {
        reporter: "epa.ghgrp".into(),
        submission_id: "sub-2023-A".into(),
        source_snapshot: "snap:1".into(),
        method: QtyMethod::GhgrpCapacityMinusCumulative,
        scope: MethodScope::SiteDirect,
        vintage_year: 2023,
        t3_isolated: false,
    };
    let ref251 = validate_non_circular(&lin, &lin)
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref251,
        codes::REF_CIRCULAR_VALIDATION,
        3,
        "twin.bench",
        as_of,
    );

    // REF-230 (INV-TWIN-1): point value asked of a set-only twin quantity
    let qi = QuantityInterval::new(dec("1.0"), dec("2.0"), "Mt", "as_disposed").unwrap();
    let ref230 = qi
        .require_point("site:tx-01")
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(&ref230, codes::REF_POINT_OF_SET, 3, "site.show", as_of);

    // REF-232: back-cast METHOD=OTHER cited as measured
    let ref232 = validate_not_backcast_as_measured("claim:hist-01", "OTHER")
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref232,
        codes::REF_BACKCAST_AS_MEASURED,
        4,
        "claim.why",
        as_of,
    );

    // REF-110 & REF-906 (INV-TWIN-2): fixed density scalar / missing AUF interval
    let vol = RationalInterval::exact_decimal(dec("1000000")).unwrap();
    let ref110 = convert_volume_to_mass_with_auf(vol, None, true)
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(&ref110, codes::REF_FIXED_DENSITY, 3, "units.convert", as_of);
    let ref906 = convert_volume_to_mass_with_auf(vol, None, false)
        .unwrap_err()
        .refusal()
        .unwrap()
        .clone();
    assert_refusal_envelope(
        &ref906,
        codes::REF_NO_AUF_CONVERSION,
        3,
        "units.convert",
        as_of,
    );

    // 4. Boundary context refusal FWASTE-REF-408 (exit 3):
    //    ProcurementPriority heuristic serialized as dollar VOI, or shared-latent EVSIs summed!
    let started = Instant::now();
    let heur = TaskValue::ProcurementPriority { score: dec("42.5") };
    let ref408 = heur.as_dollar_voi().unwrap_err().refusal().unwrap().clone();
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
    let evsi_a = TaskValue::NetEvsi { usd: dec("100000") };
    let evsi_b = TaskValue::NetEvsi { usd: dec("50000") };
    assert_eq!(
        sum_independent_evsi(&[
            ("latent:density-tx1", &evsi_a),
            ("latent:density-tx1", &evsi_b)
        ])
        .unwrap_err()
        .refusal()
        .unwrap()
        .code,
        codes::REF_PROCUREMENT_HEURISTIC_VOI
    );
    assert_eq!(
        sum_independent_evsi(&[("latent:a", &evsi_a), ("latent:b", &evsi_b)])
            .unwrap()
            .to_string(),
        "150000.00"
    );
    log_step(
        "ref-408-boundary-propagation",
        "compile::TaskValue::as_dollar_voi + sum_independent_evsi (shared latent)",
        3,
        &raw408,
        started.elapsed().as_millis() as u64,
        &["FWASTE-REF-408"],
        vec![serde_json::to_value(ref408.next()).unwrap()],
    );
}

#[test]
fn gate_twin_07_and_ka_wst_92_tx_54_site_joined_bench() {
    let started = Instant::now();

    // 52 positive-remaining TX sites spanning the KA-WST-92 distribution:
    //   p25 = 0.71, p50 = 1.015 (within 1.015 +- 0.005), p75 = 1.29
    // plus 2 negative-remaining sites typed as contradictions -> n = 54 total!
    // Each positive site has R_state = 10,000,000 t, W_annual = 2,450,000 t, and W_hist = 6,000,000 t,
    // so hist-only omits 2.45 Mt and inflates median GHGRP/state ratio from 1.015 to 1.260 (C013)!
    let target_ratios_milli: [i64; 52] = [
        420, 460, 500, 530, 560, 585, 610, 630, 650, 670, 685, 700, 708, // idx 0..12
        712, 740, 770, 800, 830, 860, 890, 915, 940, 965, 985, 1002,
        1012, // idx 13..25 (p25 between 12 & 13 = 711)
        1018, 1030, 1050, 1075, 1100, 1125, 1150, 1175, 1200, 1225, 1250, 1270,
        1288, // idx 26..38 (p50 = (1012+1018)/2 = 1015!)
        1292, 1320, 1350, 1380, 1410, 1440, 1480, 1520, 1560, 1610, 1660, 1720,
        1800, // idx 39..51 (p75 between 38 & 39 = 1289)
    ];

    let mut sites: Vec<TxBenchSite> = Vec::with_capacity(54);
    for (idx, &ratio_milli) in target_ratios_milli.iter().enumerate() {
        let fac = format!("10050{:02}", idx);
        let r_state: i64 = 10_000_000;
        let r_target: i64 = ratio_milli * 10_000; // ratio_milli / 1000 * 10,000,000
        let w_hist: i64 = 6_000_000;
        let w_ann: i64 = 2_530_000;
        let c_tons: i64 = r_target + w_hist + w_ann;

        // Plant an exact duplicate overlapping year (2010) on every 5th site to exercise E609 dedup
        // while keeping hist sum == 6,000,000 t and union sum == 8,530,000 t!
        let (hist_rows, annual_rows) = if idx % 5 == 0 {
            (
                vec![
                    row(&fac, 2005, "2500000", "OTHER", DisposalTable::Historic),
                    row(&fac, 2008, "3050000", "HH-2", DisposalTable::Historic),
                    row(&fac, 2010, "450000", "HH-2", DisposalTable::Historic),
                ],
                vec![
                    row(&fac, 2010, "450000", "HH-1", DisposalTable::Annual),
                    row(&fac, 2016, "1250000", "HH-1", DisposalTable::Annual),
                    row(&fac, 2022, "1280000", "HH-1", DisposalTable::Annual),
                ],
            )
        } else {
            (
                vec![
                    row(&fac, 2005, "2500000", "OTHER", DisposalTable::Historic),
                    row(&fac, 2008, "3500000", "HH-2", DisposalTable::Historic),
                ],
                vec![
                    row(&fac, 2014, "1250000", "HH-1", DisposalTable::Annual),
                    row(&fac, 2022, "1280000", "HH-1", DisposalTable::Annual),
                ],
            )
        };

        sites.push(TxBenchSite {
            site_id: format!("site:tx-{:02}", idx + 1),
            envelope_c_tons: Decimal::new(i128::from(c_tons), 0).unwrap(),
            hist_rows,
            annual_rows,
            annual_rate_tons: dec("250000"),
            state_remaining_tons: Decimal::new(i128::from(r_state), 0).unwrap(),
        });
    }

    // 2 negative-remaining TX sites (W > C, e.g., missed permit expansion -> typed NegativeRemaining contradiction!)
    for neg_idx in 0..2usize {
        let fac = format!("10059{:02}", neg_idx);
        sites.push(TxBenchSite {
            site_id: format!("site:tx-neg-{}", neg_idx + 1),
            envelope_c_tons: dec("8000000"),
            hist_rows: vec![row(&fac, 2007, "5500000", "HH-2", DisposalTable::Historic)],
            annual_rows: vec![row(&fac, 2020, "3200000", "HH-1", DisposalTable::Annual)],
            annual_rate_tons: dec("300000"),
            state_remaining_tons: dec("4000000"),
        });
    }
    assert_eq!(sites.len(), 54);

    let summary = evaluate_tx_joined_bench(&sites).unwrap();
    assert_eq!(summary.site_count, 54);
    assert_eq!(summary.positive_ratio_count, 52);
    assert_eq!(summary.negative_contradiction_count, 2);
    assert_eq!(summary.hist_only_refusals_verified, 54);

    // GATE-TWIN-07: union median ratio in 1.015 +- 0.005 (exact: 1.0150)!
    assert_eq!(summary.union_median_ratio.to_string(), "1.0150");
    // KA-WST-92: IQR ~ 0.71 - 1.29!
    let p25 = Ratio::from_decimal(summary.union_iqr_p25).unwrap();
    let p75 = Ratio::from_decimal(summary.union_iqr_p75).unwrap();
    assert!(p25 >= Ratio::new(70, 100).unwrap() && p25 <= Ratio::new(72, 100).unwrap());
    assert!(p75 >= Ratio::new(128, 100).unwrap() && p75 <= Ratio::new(130, 100).unwrap());
    // C013 diagnostic hist-only baseline: ~1.26 (1.2600)!
    let hist_med = Ratio::from_decimal(summary.diagnostic_hist_only_median_ratio).unwrap();
    assert!(
        hist_med >= Ratio::new(125, 100).unwrap() && hist_med <= Ratio::new(127, 100).unwrap(),
        "expected diagnostic hist-only median near 1.26, got {}",
        summary.diagnostic_hist_only_median_ratio
    );
    assert_eq!(
        summary
            .contradictions
            .iter()
            .filter(|c| c.kind == ContradictionKind::NegativeRemaining)
            .count(),
        2
    );

    let raw = to_canonical_bytes(&summary).unwrap();
    let decoded: TxBenchSummary = from_canonical_json(&raw).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw);

    log_step(
        "gate-twin-07-tx-54-bench",
        "cumulative::evaluate_tx_joined_bench (n=54: hist-only 1.2600 refused REF-260 -> union 1.0150, IQR 0.71-1.29, 2 neg contradictions)",
        0,
        &raw,
        started.elapsed().as_millis() as u64,
        &[],
        Vec::new(),
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Property test with shrinking for BD-041 / INV-TWIN-1 / INV-TWIN-2 / duplicate quarantine:
    /// - Exact duplicates never inflate cumulative W(t);
    /// - Any disagreeing duplicate ALWAYS triggers quarantine and widens W(t) by |delta| (never collapses to max);
    /// - Interval R = C - W and Life = R / A soundly enclose EVERY concrete realization (c, w, a).
    #[test]
    fn inv_twin_1_2_and_duplicate_quarantine_soundness(
        c_lo in 5_000_000i128..15_000_000,
        c_span in 0i128..2_000_000,
        h_tons in 500_000i128..2_500_000,
        a_tons in 500_000i128..2_500_000,
        dup_delta in 0i128..500_000,
        rate_lo in 50_000i128..400_000,
        rate_span in 0i128..100_000,
    ) {
        let hist = vec![
            FacilityYearTotal {
                facility_id: "1008888".into(),
                year: 2008,
                tons: Decimal::new(h_tons, 0).unwrap(),
                method: "HH-2".into(),
                table: DisposalTable::Historic,
                reporting_vintage: 2023,
                t3_isolated: false,
            },
            FacilityYearTotal {
                facility_id: "1008888".into(),
                year: 2010,
                tons: Decimal::new(a_tons, 0).unwrap(),
                method: "HH-2".into(),
                table: DisposalTable::Historic,
                reporting_vintage: 2023,
                t3_isolated: false,
            },
        ];
        let annual = vec![FacilityYearTotal {
            facility_id: "1008888".into(),
            year: 2010,
            tons: Decimal::new(a_tons + dup_delta, 0).unwrap(),
            method: "HH-1".into(),
            table: DisposalTable::Annual,
            reporting_vintage: 2023,
            t3_isolated: false,
        }];

        // Planted hist-only path MUST always be caught by FWASTE-REF-260!
        let hist_only = compile_cumulative_disposal("site:prop", &hist, AnnualTableInput::OmittedHistOnly);
        prop_assert_eq!(hist_only.unwrap_err().refusal().unwrap().code, codes::REF_HIST_ONLY_CUMULATIVE);

        let (comp, w_int) = compile_cumulative_disposal(
            "site:prop",
            &hist,
            AnnualTableInput::AnnualRows(&annual),
        ).unwrap();
        prop_assert_eq!(w_int.lo, Ratio::int(h_tons + a_tons).unwrap());
        prop_assert_eq!(w_int.hi, Ratio::int(h_tons + a_tons + dup_delta).unwrap());
        if dup_delta == 0 {
            prop_assert_eq!(comp.exact_duplicates_collapsed, 1);
            prop_assert!(comp.quarantined_duplicates.is_empty());
        } else {
            prop_assert_eq!(comp.quarantined_duplicates.len(), 1);
            // Must NEVER resolve by max (lo must strictly stay below hi)!
            prop_assert!(w_int.lo < w_int.hi);
        }

        let c_hi = c_lo + c_span;
        let rate_hi = rate_lo + rate_span;
        let c_int = RationalInterval::new(Ratio::int(c_lo).unwrap(), Ratio::int(c_hi).unwrap()).unwrap();
        let a_int = RationalInterval::new(Ratio::int(rate_lo).unwrap(), Ratio::int(rate_hi).unwrap()).unwrap();

        let (eval, raw_r, life_opt) = compute_remaining_and_life(
            "site:prop",
            c_int,
            w_int,
            a_int,
            "t",
            "as_disposed",
            6,
        ).unwrap();

        // Soundness check: every endpoint realization lies inside [raw_r.lo, raw_r.hi] and [life.lo, life.hi].
        let concrete_c = Ratio::int(c_lo + c_span / 2).unwrap();
        let concrete_w = Ratio::int(h_tons + a_tons + dup_delta / 2).unwrap();
        let concrete_r = concrete_c.checked_sub(concrete_w).unwrap();
        prop_assert!(raw_r.lo <= concrete_r && concrete_r <= raw_r.hi);

        if concrete_r >= Ratio::ZERO {
            let life = life_opt.unwrap();
            let concrete_a = Ratio::int(rate_lo + rate_span / 2).unwrap();
            let concrete_life = concrete_r.checked_div(concrete_a).unwrap();
            prop_assert!(life.lo <= concrete_life && concrete_life <= life.hi);
        }

        // INV-TWIN-1: demanding a point scalar from the resulting QuantityInterval is ALWAYS refused (REF-230).
        prop_assert_eq!(
            eval.raw_remaining.require_point("site:prop").unwrap_err().refusal().unwrap().code,
            codes::REF_POINT_OF_SET
        );
    }
}
