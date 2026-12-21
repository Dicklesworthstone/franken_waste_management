//! BD-136 (`GATE-FIELD-02` M1 checkpoint, Review R06, `ADR-FIELD-02`, `INV-FIELD-4`, `INV-P3`)
//! integration, refusal, boundary, metamorphic, property, and fuzz tests.
//!
//! Verifies realistic 1:1 / 1:N / M:N consented sample joins, `JoinReport` and `DecisionDataContract`
//! with first useful result, strict `INV-FIELD-4` interval-only multi-account bounds (`FWASTE-REF-230`),
//! `KILL-WEDGE-DATA` M1 fallback, `FWASTE-REF-444`/`445`/`705` boundaries, metamorphic row-order
//! permutation invariance, shrinking properties, and CSV/JSON parser fuzzing.

use fwaste_core::ratio::Ratio;
use fwaste_core::time::Date;
use fwaste_ingest::field::connector::{
    ShadowClaimKind, ShadowStudyDesign, enforce_field_read_only_lint,
};
use fwaste_ingest::field::join_report::{
    AccountMassClaim, BillingInvoiceRecord, ConsentedSampleBundle, DecisionClassId,
    GateField02Outcome, JoinEdgeKind, JoinMultiplicity, PlacementCellRecord, ScaleTicketRecord,
    TelematicsStopRecord, build_join_report, evaluate_gate_field_02_m1,
    evaluate_shadow_leakage_claim, parse_consented_sample_json, parse_scale_tickets_csv,
    request_per_account_point_mass,
};
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::claimcheck;
use fwaste_wire::exact::Decimal;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::path::Path;
use std::time::Instant;

fn dec(s: &str) -> Decimal {
    Decimal::parse(s).unwrap()
}

fn d(y: i32, m: u8, day: u8) -> Date {
    Date::new(y, m, day).unwrap()
}

struct StepLog<'a> {
    step: &'a str,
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
            "gate": "GATE-FIELD-02",
            "bead": "BD-136",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": s.step,
            "command": "cargo test --manifest-path ingest/Cargo.toml -j 1 --locked -p fwaste-ingest --test gate_field_02_bd136 -- --nocapture --test-threads 1",
            "exit_code": s.exit_code,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(s.envelope_bytes)),
            "evidence": serde_json::from_slice::<serde_json::Value>(s.envelope_bytes).expect("synthetic library evidence"),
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

/// Realistic consented sample exhibiting 1:1 weighed roll-off, M:N multi-account route loads,
/// 1:N split cell placement, N:1 multi-lift billing invoices, a ticket correction, and an unmatched ticket.
fn realistic_consented_sample() -> ConsentedSampleBundle {
    ConsentedSampleBundle {
        sample_id: "sample:op-north-2027-03".into(),
        tenant_id: "tenant:op-north".into(),
        consent_ref: "dpa:op-north-2027-01-15".into(),
        sample_received_date: d(2027, 4, 8),
        month_label: "2027-03".into(),
        tickets: vec![
            // T-001 superseded by correction T-001C (10.50 -> 10.00 st), route R-101 (M:N with T-002!)
            ScaleTicketRecord {
                ticket_id: "T-001".into(),
                tenant_id: "tenant:op-north".into(),
                site_id: "site:north-lf".into(),
                route_id: Some("R-101".into()),
                vehicle_id: Some("TRK-11".into()),
                ticket_date: d(2027, 3, 5),
                net_tons: dec("10.50"),
                weighed_account_id: None,
                is_correction: false,
                corrects_ticket_id: None,
            },
            ScaleTicketRecord {
                ticket_id: "T-001C".into(),
                tenant_id: "tenant:op-north".into(),
                site_id: "site:north-lf".into(),
                route_id: Some("R-101".into()),
                vehicle_id: Some("TRK-11".into()),
                ticket_date: d(2027, 3, 5),
                net_tons: dec("10.00"),
                weighed_account_id: None,
                is_correction: true,
                corrects_ticket_id: Some("T-001".into()),
            },
            // T-002 second dump on the SAME route & day R-101 -> genuine M:N join with 3 stops!
            ScaleTicketRecord {
                ticket_id: "T-002".into(),
                tenant_id: "tenant:op-north".into(),
                site_id: "site:north-lf".into(),
                route_id: Some("R-101".into()),
                vehicle_id: Some("TRK-11".into()),
                ticket_date: d(2027, 3, 5),
                net_tons: dec("8.00"),
                weighed_account_id: None,
                is_correction: false,
                corrects_ticket_id: None,
            },
            // T-003 dedicated individually weighed roll-off box for acct:rolloff-1 (1:1 weighed exact!)
            ScaleTicketRecord {
                ticket_id: "T-003".into(),
                tenant_id: "tenant:op-north".into(),
                site_id: "site:north-lf".into(),
                route_id: Some("R-202".into()),
                vehicle_id: Some("RO-04".into()),
                ticket_date: d(2027, 3, 6),
                net_tons: dec("6.25"),
                weighed_account_id: Some("acct:rolloff-1".into()),
                is_correction: false,
                corrects_ticket_id: None,
            },
            // T-004 gate ticket with missing route_id (unmatched TicketToRoute residual = 4.00 st!)
            ScaleTicketRecord {
                ticket_id: "T-004".into(),
                tenant_id: "tenant:op-north".into(),
                site_id: "site:north-lf".into(),
                route_id: None,
                vehicle_id: None,
                ticket_date: d(2027, 3, 7),
                net_tons: dec("4.00"),
                weighed_account_id: None,
                is_correction: false,
                corrects_ticket_id: None,
            },
        ],
        stops: vec![
            TelematicsStopRecord {
                stop_id: "S-1".into(),
                tenant_id: "tenant:op-north".into(),
                route_id: "R-101".into(),
                account_id: "acct:comm-A".into(),
                service_date: d(2027, 3, 5),
                lift_count: 2,
                estimated_cy: Some(dec("16.0")),
            },
            TelematicsStopRecord {
                stop_id: "S-2".into(),
                tenant_id: "tenant:op-north".into(),
                route_id: "R-101".into(),
                account_id: "acct:comm-B".into(),
                service_date: d(2027, 3, 5),
                lift_count: 3,
                estimated_cy: Some(dec("24.0")),
            },
            TelematicsStopRecord {
                stop_id: "S-3".into(),
                tenant_id: "tenant:op-north".into(),
                route_id: "R-101".into(),
                account_id: "acct:comm-A".into(),
                service_date: d(2027, 3, 5),
                lift_count: 1,
                estimated_cy: Some(dec("8.0")),
            },
            TelematicsStopRecord {
                stop_id: "S-4".into(),
                tenant_id: "tenant:op-north".into(),
                route_id: "R-202".into(),
                account_id: "acct:rolloff-1".into(),
                service_date: d(2027, 3, 6),
                lift_count: 1,
                estimated_cy: Some(dec("30.0")),
            },
        ],
        invoices: vec![
            // One monthly invoice covering multiple stops/lifts for acct:comm-A (N:1!)
            BillingInvoiceRecord {
                invoice_id: "INV-A".into(),
                tenant_id: "tenant:op-north".into(),
                account_id: "acct:comm-A".into(),
                period_start: d(2027, 3, 1),
                period_end: d(2027, 3, 31),
                billed_lifts: 2, // 3 observed stop lifts vs 2 billed -> contrast delta = +1!
                billed_tons: None,
                billed_usd: dec("640.00"),
            },
            BillingInvoiceRecord {
                invoice_id: "INV-B".into(),
                tenant_id: "tenant:op-north".into(),
                account_id: "acct:comm-B".into(),
                period_start: d(2027, 3, 1),
                period_end: d(2027, 3, 31),
                billed_lifts: 3,
                billed_tons: None,
                billed_usd: dec("900.00"),
            },
            BillingInvoiceRecord {
                invoice_id: "INV-RO".into(),
                tenant_id: "tenant:op-north".into(),
                account_id: "acct:rolloff-1".into(),
                period_start: d(2027, 3, 1),
                period_end: d(2027, 3, 31),
                billed_lifts: 1,
                billed_tons: Some(dec("6.25")),
                billed_usd: dec("510.00"),
            },
        ],
        placements: vec![
            // T-001C split across two landfill cells (1:N TicketToCell!)
            PlacementCellRecord {
                placement_id: "P-1A".into(),
                tenant_id: "tenant:op-north".into(),
                ticket_id: "T-001C".into(),
                site_id: "site:north-lf".into(),
                cell_id: "CELL-4A".into(),
                placed_tons: dec("6.00"),
                placement_date: d(2027, 3, 5),
            },
            PlacementCellRecord {
                placement_id: "P-1B".into(),
                tenant_id: "tenant:op-north".into(),
                ticket_id: "T-001C".into(),
                site_id: "site:north-lf".into(),
                cell_id: "CELL-4B".into(),
                placed_tons: dec("4.00"),
                placement_date: d(2027, 3, 5),
            },
            PlacementCellRecord {
                placement_id: "P-2".into(),
                tenant_id: "tenant:op-north".into(),
                ticket_id: "T-002".into(),
                site_id: "site:north-lf".into(),
                cell_id: "CELL-4A".into(),
                placed_tons: dec("8.00"),
                placement_date: d(2027, 3, 5),
            },
            PlacementCellRecord {
                placement_id: "P-3".into(),
                tenant_id: "tenant:op-north".into(),
                ticket_id: "T-003".into(),
                site_id: "site:north-lf".into(),
                cell_id: "CELL-4C".into(),
                placed_tons: dec("6.25"),
                placement_date: d(2027, 3, 6),
            },
            PlacementCellRecord {
                placement_id: "P-4".into(),
                tenant_id: "tenant:op-north".into(),
                ticket_id: "T-004".into(),
                site_id: "site:north-lf".into(),
                cell_id: "CELL-4C".into(),
                placed_tons: dec("3.75"), // 0.25 st unplaced reconciliation residual!
                placement_date: d(2027, 3, 7),
            },
        ],
    }
}

#[test]
fn gate_field_02_consented_sample_yields_join_report_contract_and_inv_field_4_intervals() {
    let t0 = Instant::now();
    let sample = realistic_consented_sample();
    let outcome = evaluate_gate_field_02_m1(Some(&sample), d(2027, 4, 11), d(2027, 5, 31))
        .expect("evaluate GATE-FIELD-02 M1 with consented sample");

    let GateField02Outcome::ContractEstablished {
        ref join_report,
        ref data_contract,
    } = outcome
    else {
        panic!("expected ContractEstablished");
    };

    // 1. Check real join multiplicities!
    let t2r = join_report
        .joins
        .iter()
        .find(|j| j.edge == JoinEdgeKind::TicketToRoute)
        .unwrap();
    assert_eq!(t2r.multiplicity, JoinMultiplicity::ManyToMany);
    assert_eq!(t2r.left_total, 4); // T-001 superseded by T-001C -> 4 effective tickets
    assert_eq!(t2r.left_matched, 3); // T-001C, T-002, T-003 matched; T-004 missing route_id
    assert_eq!(t2r.coverage_pct, dec("75.00"));
    assert_eq!(t2r.ambiguous_left_count, 2); // T-001C and T-002 each span comm-A & comm-B!

    let r2i = join_report
        .joins
        .iter()
        .find(|j| j.edge == JoinEdgeKind::RouteToInvoice)
        .unwrap();
    assert_eq!(r2i.multiplicity, JoinMultiplicity::ManyToOne);
    assert_eq!(r2i.coverage_pct, dec("100.00"));

    let t2c = join_report
        .joins
        .iter()
        .find(|j| j.edge == JoinEdgeKind::TicketToCell)
        .unwrap();
    assert_eq!(t2c.multiplicity, JoinMultiplicity::OneToMany);
    assert_eq!(t2c.coverage_pct, dec("100.00"));
    assert_eq!(t2c.max_fanout_left, 2); // T-001C split across CELL-4A and CELL-4B!

    // 2. Check exact reconciliation residuals & first useful result!
    let first = &data_contract.first_useful_result;
    assert_eq!(first.effective_ticket_count, 4);
    assert_eq!(first.corrections_applied, 1);
    assert_eq!(first.total_net_tons, dec("28.250000")); // 10 + 8 + 6.25 + 4
    assert_eq!(first.cell_placed_tons, dec("28.000000")); // 6 + 4 + 8 + 6.25 + 3.75
    assert_eq!(first.unplaced_residual_tons, dec("0.250000"));
    assert_eq!(first.total_stop_lifts, 7);
    assert_eq!(first.total_billed_lifts, 6);
    assert_eq!(first.contrast_only_lift_delta, 1);
    assert_eq!(first.weighed_accounts_count, 1);
    assert_eq!(first.interval_only_accounts_count, 2);
    assert!(
        !first.validates_financial_lift,
        "ADR-FIELD-02: feasibility validates mapping, never financial lift"
    );
    assert!(
        data_contract
            .supportable_decisions
            .contains(&DecisionClassId::TicketMonthMassBalance)
    );
    assert!(
        data_contract
            .supportable_decisions
            .contains(&DecisionClassId::CellAirspaceBurn)
    );
    assert!(
        data_contract
            .supportable_decisions
            .contains(&DecisionClassId::RouteLevelLeakageContrast)
    );

    // 3. Strict INV-FIELD-4: weighed roll-off returns exact point mass; shared multi-account load REFUSES!
    let rolloff_tons = request_per_account_point_mass(join_report, "acct:rolloff-1").unwrap();
    assert_eq!(rolloff_tons, dec("6.250000"));

    let comm_a_err = request_per_account_point_mass(join_report, "acct:comm-A").unwrap_err();
    let comm_a_ref = comm_a_err
        .refusal()
        .expect("INV-FIELD-4 must raise REF-230");
    assert_refusal_envelope(
        comm_a_ref,
        codes::REF_POINT_OF_SET,
        3,
        "field.join.report",
        "2027-04-11T00:00:00Z",
    );
    assert_eq!(
        comm_a_ref.next().argv,
        vec!["fwaste", "site", "show", "account:acct:comm-A", "--set"]
    );

    // Check interval bounds for acct:comm-A: [0.000000, 18.000000] (T-001C=10 + T-002=8).
    let comm_a_claim = join_report
        .account_mass_claims
        .iter()
        .find(|c| c.account_id() == "acct:comm-A")
        .unwrap();
    match comm_a_claim {
        AccountMassClaim::IntervalClaim {
            lo_tons, hi_tons, ..
        } => {
            assert_eq!(*lo_tons, dec("0.000000"));
            assert_eq!(*hi_tons, dec("18.000000"));
        }
        other => panic!("expected IntervalClaim for shared-load account, got {other:?}"),
    }

    // Byte-identical canonical JSON round-trip (exact decimal strings on wire).
    let raw1 = to_canonical_bytes(&outcome).unwrap();
    let rt: GateField02Outcome = serde_json::from_slice(&raw1).unwrap();
    assert_eq!(rt, outcome);
    assert_eq!(to_canonical_bytes(&rt).unwrap(), raw1);

    log_step(StepLog {
        step: "gate_field_02_contract_established",
        exit_code: 0,
        envelope_bytes: &raw1,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn gate_field_02_no_consented_sample_records_kill_wedge_data_disposition() {
    let t0 = Instant::now();
    let outcome = evaluate_gate_field_02_m1(None, d(2027, 5, 31), d(2027, 5, 31))
        .expect("no-sample M1 fallback must emit KILL-WEDGE-DATA");

    let GateField02Outcome::KillWedgeDataFired(ref rec) = outcome else {
        panic!("expected KillWedgeDataFired");
    };
    assert_eq!(rec.kill_id, "KILL-WEDGE-DATA");
    assert_eq!(rec.fl1_shadow_deferred_to, "M3");
    assert_eq!(rec.real_world_claims_scope, "synthetic_and_public_only");
    assert!(
        rec.preserved_journeys
            .iter()
            .any(|j| j.contains("synthetic_shadow_drills"))
    );
    assert!(rec.disposition_digest.starts_with("sha256:"));

    let raw = to_canonical_bytes(&outcome).unwrap();
    log_step(StepLog {
        step: "gate_field_02_kill_wedge_data_fallback",
        exit_code: 0,
        envelope_bytes: &raw,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn boundary_ref_444_445_705_propagate_unchanged() {
    let t0 = Instant::now();
    let sample = realistic_consented_sample();
    let GateField02Outcome::ContractEstablished { data_contract, .. } =
        evaluate_gate_field_02_m1(Some(&sample), d(2027, 4, 11), d(2027, 5, 31)).unwrap()
    else {
        unreachable!();
    };

    // 1. REF-444: Shadow effect claimed without EvaluationDesign.
    let err_444 =
        evaluate_shadow_leakage_claim(&data_contract, None, ShadowClaimKind::ContrastOnly)
            .unwrap_err();
    let ref_444 = err_444.refusal().unwrap();
    let bytes_444 = assert_refusal_envelope(
        ref_444,
        codes::REF_SHADOW_NO_DESIGN,
        3,
        "field.join.report",
        "2027-04-11T00:00:00Z",
    );
    assert_eq!(ref_444.next().argv, vec!["fwaste", "robot-docs", "study"]);

    // 2. REF-445: Causal lift claimed under ContrastOnly design.
    let contrast_only = ShadowStudyDesign::ContrastOnly {
        design_id: "design:m1-contrast".into(),
    };
    let ok_contrast = evaluate_shadow_leakage_claim(
        &data_contract,
        Some(&contrast_only),
        ShadowClaimKind::ContrastOnly,
    )
    .unwrap();
    assert_eq!(ok_contrast.contrast_only_lift_delta, 1);

    let err_445 = evaluate_shadow_leakage_claim(
        &data_contract,
        Some(&contrast_only),
        ShadowClaimKind::CausalLift,
    )
    .unwrap_err();
    let ref_445 = err_445.refusal().unwrap();
    let bytes_445 = assert_refusal_envelope(
        ref_445,
        codes::REF_SHADOW_UNRANDOMIZED_CAUSAL,
        3,
        "field.join.report",
        "2027-04-11T00:00:00Z",
    );
    assert_eq!(ref_445.next().why, "report a contrast");

    // 3. REF-705: Planted cross-tenant record inside sample bundle refuses immediately.
    let mut poisoned = sample;
    poisoned.stops[0].tenant_id = "tenant:other-operator".into();
    let err_705 = build_join_report(&poisoned).unwrap_err();
    let ref_705 = err_705.refusal().unwrap();
    let bytes_705 = assert_refusal_envelope(
        ref_705,
        codes::REF_SHADOW_TO_TWIN_OR_TENANT,
        7,
        "field.join.report",
        "2027-04-11T00:00:00Z",
    );
    assert_eq!(ref_705.next().why, "block and audit");

    for (step, refusal, bytes) in [
        ("boundary_ref_444", ref_444, bytes_444),
        ("boundary_ref_445", ref_445, bytes_445),
        ("boundary_ref_705", ref_705, bytes_705),
    ] {
        log_step(StepLog {
            step,
            exit_code: refusal.exit().code(),
            envelope_bytes: &bytes,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            refusal_codes: &[&refusal.code_str()],
            next_actions: vec![serde_json::to_value(refusal.next()).unwrap()],
        });
    }
}

#[test]
fn metamorphic_row_order_permutation_invariance_and_parser_fuzzing() {
    let base = realistic_consented_sample();
    let (rep_a, res_a) = build_join_report(&base).unwrap();

    // Reverse every table and rotate tickets/stops/invoices/placements.
    let mut perm = base.clone();
    perm.tickets.reverse();
    perm.stops.reverse();
    perm.invoices.reverse();
    perm.placements.reverse();
    let (rep_b, res_b) = build_join_report(&perm).unwrap();

    assert_eq!(rep_a, rep_b);
    assert_eq!(res_a, res_b);
    assert_eq!(rep_a.report_digest, rep_b.report_digest);
    assert_eq!(
        to_canonical_bytes(&rep_a).unwrap(),
        to_canonical_bytes(&rep_b).unwrap(),
        "JoinReport must be byte-identical under arbitrary row-order permutations"
    );

    // Defect-corpus fuzzing on JSON & CSV parsers (no panics!).
    let bad_json_seeds: &[&[u8]] = &[
        b"",
        b"{}",
        b"\xff\xfe\xfd",
        b"{\"sample_id\":\"s\",\"unknown\":1}",
    ];
    for seed in bad_json_seeds {
        assert!(parse_consented_sample_json(seed).is_err());
    }

    let bad_csv_seeds = [
        "",
        "wrong,header,cols\n1,2,3\n",
        "ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id\nT1,S1,R1\n",
        "ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id\nT1,S1,R1,V1,not-a-date,10.0,\n",
        "ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id\nT1,S1,R1,V1,2027-03-01,-5.0,\n",
    ];
    for seed in bad_csv_seeds {
        assert!(parse_scale_tickets_csv(seed, "tenant:fuzz").is_err());
    }

    let good_csv = "ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id\n\
                    T9,site:lf1,R1,V1,2027-03-09,14.75,acct:ro1\n";
    let parsed_rows = parse_scale_tickets_csv(good_csv, "tenant:ok").unwrap();
    assert_eq!(parsed_rows.len(), 1);
    assert_eq!(parsed_rows[0].net_tons, dec("14.75"));

    // Confirm INV-P3: join_report.rs itself passes static read-only lint!
    let field_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/field");
    assert!(enforce_field_read_only_lint(&field_dir).unwrap().passed);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// INV-FIELD-4 (review R06): Any shared multi-account load (2..=6 accounts on a route without
    /// weighed single-account disposition) NEVER yields a point per-account mass; every account
    /// carries an `IntervalClaim` `[0, total_route_tons]` and refuses point requests with REF-230.
    #[test]
    fn prop_inv_field_4_many_to_many_never_manufactures_per_account_mass(
        n_accounts in 2usize..=6,
        t1_hundredths in 100i128..5000,
        t2_hundredths in 100i128..5000,
    ) {
        let t1_tons = Decimal::new(t1_hundredths, 2).unwrap();
        let t2_tons = Decimal::new(t2_hundredths, 2).unwrap();
        let expected_hi_r = Ratio::from_decimal(t1_tons).unwrap()
            .checked_add(Ratio::from_decimal(t2_tons).unwrap())
            .unwrap();

        let stops: Vec<TelematicsStopRecord> = (0..n_accounts)
            .map(|i| TelematicsStopRecord {
                stop_id: format!("S-{i}"),
                tenant_id: "tenant:p".into(),
                route_id: "R-shared".into(),
                account_id: format!("acct:{i}"),
                service_date: d(2027, 3, 10),
                lift_count: 1,
                estimated_cy: None,
            })
            .collect();

        let bundle = ConsentedSampleBundle {
            sample_id: "sample:prop".into(),
            tenant_id: "tenant:p".into(),
            consent_ref: "dpa:prop".into(),
            sample_received_date: d(2027, 4, 1),
            month_label: "2027-03".into(),
            tickets: vec![
                ScaleTicketRecord {
                    ticket_id: "T-1".into(),
                    tenant_id: "tenant:p".into(),
                    site_id: "site:s1".into(),
                    route_id: Some("R-shared".into()),
                    vehicle_id: None,
                    ticket_date: d(2027, 3, 10),
                    net_tons: t1_tons,
                    weighed_account_id: None,
                    is_correction: false,
                    corrects_ticket_id: None,
                },
                ScaleTicketRecord {
                    ticket_id: "T-2".into(),
                    tenant_id: "tenant:p".into(),
                    site_id: "site:s1".into(),
                    route_id: Some("R-shared".into()),
                    vehicle_id: None,
                    ticket_date: d(2027, 3, 10),
                    net_tons: t2_tons,
                    weighed_account_id: None,
                    is_correction: false,
                    corrects_ticket_id: None,
                },
            ],
            stops,
            invoices: vec![],
            placements: vec![],
        };

        let (report, first) = build_join_report(&bundle).unwrap();
        prop_assert_eq!(first.weighed_accounts_count, 0);
        prop_assert_eq!(first.interval_only_accounts_count, n_accounts as u64);

        for i in 0..n_accounts {
            let acct = format!("acct:{i}");
            let err = request_per_account_point_mass(&report, &acct).unwrap_err();
            prop_assert_eq!(err.refusal().unwrap().code, codes::REF_POINT_OF_SET);

            let claim = report.account_mass_claims.iter().find(|c| c.account_id() == acct).unwrap();
            match claim {
                AccountMassClaim::IntervalClaim { lo_tons, hi_tons, .. } => {
                    prop_assert_eq!(Ratio::from_decimal(*lo_tons).unwrap(), Ratio::ZERO);
                    prop_assert_eq!(Ratio::from_decimal(*hi_tons).unwrap(), expected_hi_r);
                }
                AccountMassClaim::WeighedExact { .. } => {
                    prop_assert!(false, "shared multi-account load must never yield WeighedExact");
                }
            }
        }
    }
}
