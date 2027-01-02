//! BD-140a integration test suite: Holdout-state adapters (`Michigan EGLE` with `ADR-DATA-03` dialect
//! fixture + North Carolina DEQ posted tipping fees), synthetic capacity and origin checks,
//! boundary `FWASTE-REF-231` staleness propagation and `INV-P13`.

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::holdout::{
    MiCapacityTableSummary, parse_mi_egle_with_dialect, parse_nc_deq_csv,
    reproduce_mi_capacity_table, reproduce_nc_capacity_table, strict_parse_mi_egle_csv,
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
    // Relay the original canonical payload, including the full refusal, to
    // the host-side checker when the test runs on a remote worker.
    use std::fmt::Write as _;
    let mut encoded = String::with_capacity(s.envelope_bytes.len() * 2);
    for b in s.envelope_bytes {
        write!(encoded, "{b:02x}").unwrap();
    }
    println!("BD140a-OUTPUT {} {encoded}", s.step);
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-TWIN-01",
            "bead": "BD-140a",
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
fn bd_140a_mi_egle_dialect_capacity_table_nc_deq_and_boundary_ref_231() {
    let as_of = "2026-12-03T00:00:00Z";
    let d_valid = Date::new(2026, 2, 15).unwrap();
    let t_known = TxTime::parse(as_of).unwrap();

    // Synthetic volume extract for the Michigan dialect:
    // - "FY2025" fiscal-year strings
    // - Comma-formatted gate cubic yards + trailing " cy" / " gate cy" tags
    // - "Unreported" / "N/A" closure year sentinels
    // - The FY2025 disposal totals are in tons. This fixture tests volume arithmetic only.
    let mi_csv = "\
facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name
MI-82-001,Carleton Farms Landfill,Wayne,FY2025,\"6,400,000 gate cy\",\"4,160,000\",\"320,000\",\"1,920,000\",\"42,000,000 cy\",2044,Republic Services
MI-82-002,Woodland Meadows RDF,Wayne,FY2025,\"5,200,000 cy\",\"3,956,000\",\"0\",\"1,244,000\",\"31,500,000\",Unreported,Waste Management
MI-50-003,Pine Tree Acres Landfill,Macomb,FY2025,\"4,800,000\",\"4,216,000\",\"584,000\",\"0\",\"28,000,000\",N/A,Waste Management
MI-63-004,Oakland Heights Development,Oakland,FY2025,\"3,200,000\",\"3,200,000\",\"0\",\"0\",\"19,000,000\",2038,GFL Environmental
MI-41-005,Autumn Hills Recycling & Disposal,Ottawa,FY2025,\"3,000,000\",\"3,000,000\",\"0\",\"0\",\"24,500,000\",2041,Waste Management
";

    // 1. Strict parser WITHOUT MI dialect MUST fail on FY2025 / formatted cy / Unreported!
    let strict_err =
        strict_parse_mi_egle_csv(mi_csv, "snap:mi-fy25", d_valid, t_known).unwrap_err();
    assert_eq!(strict_err.refusal().unwrap().code, codes::REF_QUARANTINED);

    // 2. Explicit MI dialect parser succeeds on the synthetic input.
    let started = Instant::now();
    let mi_rows = parse_mi_egle_with_dialect(mi_csv, "snap:mi-fy25", d_valid, t_known).unwrap();
    assert_eq!(mi_rows.len(), 5);
    assert!(mi_rows.iter().all(|r| r.volume_basis_unconfirmed));
    assert!(mi_rows[0].dialect_repairs_applied > 0);

    let summary =
        reproduce_mi_capacity_table(&mi_rows, Date::new(2026, 6, 1).unwrap(), t_known, 365)
            .unwrap();
    assert_eq!(summary.fiscal_year, 2025);
    assert_eq!(summary.site_count, 5);
    assert_eq!(summary.total_disposal_cy.to_string(), "22600000");
    assert_eq!(summary.total_remaining_cy.to_string(), "145000000");
    // Fixture import shares: (320k+584k + 1920k+1244k) = 4,068,000 / 22,600,000 = 18.00%;
    // Canada share: 3,164,000 / 22,600,000 = 14.00%!
    assert_eq!(summary.import_share_pct.to_string(), "18.00");
    assert_eq!(summary.canada_share_pct.to_string(), "14.00");
    assert!(summary.dialect_repairs_total > 0);

    // Closure-year outlier > 2200 refuses with FWASTE-REF-905!
    let bad_close = "\
facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name
MI-01,Test LF,Wayne,FY2025,1000,1000,0,0,50000,3660,WM
";
    assert_eq!(
        parse_mi_egle_with_dialect(bad_close, "snap:bad", d_valid, t_known)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_CLOSURE_YEAR_OUTLIER
    );

    // Non-conserving origin breakdown refuses with FWASTE-REF-257!
    let bad_origin = "\
facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name
MI-02,Test LF,Wayne,FY2025,1000,500,0,0,50000,2040,WM
";
    assert_eq!(
        parse_mi_egle_with_dialect(bad_origin, "snap:bad", d_valid, t_known)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_SEMANTIC_DRIFT
    );

    let raw_mi = to_canonical_bytes(&summary).unwrap();
    let dec_mi: MiCapacityTableSummary = from_canonical_json(&raw_mi).unwrap();
    assert_eq!(to_canonical_bytes(&dec_mi).unwrap(), raw_mi);
    log_step(StepLog {
        step: "mi-egle-fy25-capacity-table-and-dialect",
        command: "holdout::parse_mi_egle_with_dialect + reproduce_mi_capacity_table (synthetic volume fixture)",
        exit_code: 0,
        envelope_bytes: &raw_mi,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });

    // 3. Boundary context refusal FWASTE-REF-231: stale MI EGLE snapshot propagates unchanged!
    let started_231 = Instant::now();
    let err231 =
        reproduce_mi_capacity_table(&mi_rows, Date::new(2028, 6, 1).unwrap(), t_known, 365)
            .unwrap_err();
    let ref231 = err231.refusal().unwrap();
    let raw231 =
        assert_refusal_envelope(ref231, codes::REF_STALE_SOURCE, 4, "source.status", as_of);
    assert_eq!(
        ref231.next().argv,
        vec!["fwaste", "source", "status", "mi.egle_solid_waste"]
    );
    log_step(StepLog {
        step: "ref-231-boundary-stale-mi-holdout",
        command: "holdout::reproduce_mi_capacity_table (stale > 365d -> FWASTE-REF-231)",
        exit_code: 4,
        envelope_bytes: &raw231,
        elapsed_ms: started_231.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-231"],
        next_actions: vec![serde_json::to_value(ref231.next()).unwrap()],
    });

    // 4. North Carolina DEQ holdout adapter (per-site remaining capacity + E208 posted tip fees!)
    let started_nc = Instant::now();
    let nc_csv = "\
permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_tons_st,posted_tip_usd_per_st,owner_name
NC-9222,South Wake MSW Landfill,Wake,FY2025,\"540,000\",\"14,200,000\",$42.50,Wake County
NC-6019,Speedway Landfill,Cabarrus,FY2025,\"680,000\",\"18,500,000\",$58.00,Republic Services
";
    let nc_rows = parse_nc_deq_csv(nc_csv, "snap:nc-deq-fy25", d_valid, t_known).unwrap();
    assert_eq!(nc_rows.len(), 2);
    assert_eq!(
        nc_rows[0].posted_tip_usd_per_st,
        Some(Decimal::parse("42.50").unwrap())
    );
    assert_eq!(
        nc_rows[1].posted_tip_usd_per_st,
        Some(Decimal::parse("58.00").unwrap())
    );
    let raw_nc = to_canonical_bytes(&nc_rows).unwrap();
    log_step(StepLog {
        step: "nc-deq-holdout-posted-tips",
        command: "holdout::parse_nc_deq_csv (per-site capacity + E208 posted tip fees)",
        exit_code: 0,
        envelope_bytes: &raw_nc,
        elapsed_ms: started_nc.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// INV-P13 property test with shrinking: planting a post-cut MI EGLE revision (`known_from > cut`)
    /// with arbitrary revised remaining capacity changes NO byte of `reproduce_mi_capacity_table` at `cut`!
    #[test]
    fn inv_p13_mi_holdout_capacity_table_bitemporal_invariance(
        rem_v1 in 1_000_000i64..50_000_000,
        rem_v2 in 1_000_000i64..80_000_000,
        later_delta_secs in 60i64..86_400 * 90,
    ) {
        let d_valid = Date::new(2026, 2, 15).unwrap();
        let d_query = Date::new(2026, 6, 1).unwrap();
        let t_v1 = TxTime::parse("2026-03-01T00:00:00Z").unwrap();
        let t_cut = TxTime::parse("2026-06-01T00:00:00Z").unwrap();
        let t_later = TxTime::from_unix_seconds(t_cut.unix_seconds() + later_delta_secs);

        let csv_v1 = format!(
            "facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name\n\
             MI-01,Prop LF,Wayne,FY2025,1000000,820000,40000,140000,{rem_v1},2040,WM\n"
        );
        let csv_v2 = format!(
            "facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name\n\
             MI-01,Prop LF,Wayne,FY2025,1000000,820000,40000,140000,{rem_v2},2040,WM\n"
        );
        let mut rows = parse_mi_egle_with_dialect(&csv_v1, "snap:v1", d_valid, t_v1).unwrap();
        let before = reproduce_mi_capacity_table(&rows, d_query, t_cut, 365).unwrap();

        let later_rows = parse_mi_egle_with_dialect(&csv_v2, "snap:v2", d_valid, t_later).unwrap();
        rows.extend(later_rows);
        let after = reproduce_mi_capacity_table(&rows, d_query, t_cut, 365).unwrap();
        prop_assert_eq!(to_canonical_bytes(&before).unwrap(), to_canonical_bytes(&after).unwrap());

        let seen_later = reproduce_mi_capacity_table(&rows, d_query, t_later, 365).unwrap();
        prop_assert_eq!(seen_later.total_remaining_cy.to_string(), rem_v2.to_string());
    }
}

const NC_HEADER: &str = "permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_tons_st,posted_tip_usd_per_st,owner_name";
const MI_HEADER: &str = "facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name";

#[test]
fn capacity_is_for_one_visible_year_and_retains_fractional_units() {
    let valid = Date::new(2026, 2, 15).unwrap();
    let known = TxTime::parse("2026-03-15T00:00:00Z").unwrap();
    let mi = format!(
        "{MI_HEADER}\n\
        old,Old,Fair,FY2024,900,900,0,0,10000,,A\n\
        m,New,Fair,FY2024,100,100,0,0,7000,,B\n\
        m,New,Fair,FY2025,10.50,7.00,2.25,1.25,\"3,014.5 cy\",,B\n"
    );
    let rows = parse_mi_egle_with_dialect(&mi, "snap:mi", valid, known).unwrap();
    let summary = reproduce_mi_capacity_table(&rows, valid, known, 0).unwrap();
    assert_eq!((summary.fiscal_year, summary.site_count), (2025, 1));
    assert_eq!(summary.total_remaining_cy.to_string(), "3014.5");
    assert_eq!(summary.total_disposal_cy.to_string(), "10.50");
    assert_eq!(summary.total_import_cy.to_string(), "3.50");
    assert_eq!(summary.canada_import_cy.to_string(), "1.25");
    assert_eq!(summary.import_share_pct.to_string(), "33.33");
    assert_eq!(summary.canada_share_pct.to_string(), "11.90");

    let nc = format!(
        "{NC_HEADER}\n\
        a,A,Fair,FY2024,9900,40000,$12.20,A\n\
        a,A,Fair,FY2025,\"1,234.56\",\"3,333.2\",$0.00,A\n\
        b,B,Fair,FY2025,0.125,0.01,N/A,B\n\
        c,C,Fair,FY2025,0,0,,C\n"
    );
    let rows = parse_nc_deq_csv(&nc, "snap:nc", valid, known).unwrap();
    assert_eq!(
        rows[1].posted_tip_usd_per_st,
        Some(Decimal::parse("0.00").unwrap())
    );
    assert!(rows[2].posted_tip_usd_per_st.is_none() && rows[3].posted_tip_usd_per_st.is_none());
    let summary = reproduce_nc_capacity_table(&rows, valid, known, 0).unwrap();
    assert_eq!((summary.fiscal_year, summary.permit_count), (2025, 3));
    assert_eq!(summary.total_annual_tons_st.to_string(), "1234.685");
    assert_eq!(summary.total_remaining_tons_st.to_string(), "3333.21");
    assert_eq!(summary.permits_with_posted_tip, 1);
}

#[test]
fn no_fresh_neighbor_hides_a_stale_permit_or_ambiguous_revision() {
    let valid = Date::new(2026, 2, 15).unwrap();
    let later = Date::new(2026, 2, 16).unwrap();
    let known = TxTime::parse("2026-03-15T00:00:00Z").unwrap();
    let revised = TxTime::parse("2026-03-16T00:00:00Z").unwrap();
    let nc = format!("{NC_HEADER}\na,A,Fair,FY2025,20,102,$40,X\nb,B,Fair,FY2025,30,80,N/A,Y\n");
    let mut rows = parse_nc_deq_csv(&nc, "snap:v1", valid, known).unwrap();
    rows[1].valid_from = later;
    let first = reproduce_nc_capacity_table(&rows, valid, known, 0).unwrap();
    assert_eq!(first.permit_count, 1);
    let stale = reproduce_nc_capacity_table(&rows, later, known, 0).unwrap_err();
    assert_eq!(stale.refusal().unwrap().code, codes::REF_STALE_SOURCE);
    let both = reproduce_nc_capacity_table(&rows, later, known, 1).unwrap();
    assert_eq!(both.total_remaining_tons_st.to_string(), "182");

    let mut correction = rows[0].clone();
    correction.remaining_tons_st = Decimal::parse("12").unwrap();
    rows.push(correction.clone());
    for _ in 0..2 {
        rows.reverse();
        let err = reproduce_nc_capacity_table(&rows, later, known, 1).unwrap_err();
        assert_eq!(err.refusal().unwrap().code, codes::REF_SEMANTIC_DRIFT);
    }
    correction.known_from = revised;
    rows.push(correction);
    let latest = reproduce_nc_capacity_table(&rows, later, revised, 1).unwrap();
    assert_eq!(latest.total_remaining_tons_st.to_string(), "92");
    rows.reverse();
    assert_eq!(
        reproduce_nc_capacity_table(&rows, later, revised, 1).unwrap(),
        latest
    );
    assert!(reproduce_nc_capacity_table(&rows, later, known, 1).is_err());
}

#[test]
fn malformed_numbers_units_and_columns_do_not_change_capacity_silently() {
    let valid = Date::new(2026, 2, 15).unwrap();
    let known = TxTime::parse("2026-03-15T00:00:00Z").unwrap();
    let nc = format!("{NC_HEADER}\na,A,Fair,FY2025,1200,8000,$43.50,X\n");
    for csv in [
        nc.replace("1200", "\"12,00\""),
        nc.replace("1200", "\"1.2,000\""),
        nc.replace("8000", "$8000"),
        nc.replace("8000", "\"8,00,0\""),
        nc.replace("FY2025", "FY+2025"),
        nc.replace("FY2025", "FY25"),
        nc.replace("$43.50", "4$3.50"),
        nc.replace("$43.50", "$$43.50"),
        nc.replace("county", " PERMIT_ID "),
    ] {
        let err = parse_nc_deq_csv(&csv, "snap:nc", valid, known).unwrap_err();
        assert_eq!(err.refusal().unwrap().code, codes::REF_QUARANTINED);
    }
    let mi = format!("{MI_HEADER}\na,A,Fair,FY2025,1200,1200,0,0,8000,,X\n");
    for csv in [
        mi.replace("8000", "\"80,00 cy\""),
        mi.replace("8000", "8.0 st"),
        mi.replace("owner_name", "facility_id"),
        mi.replace("FY2025", "FY0000"),
    ] {
        let err = parse_mi_egle_with_dialect(&csv, "snap:mi", valid, known).unwrap_err();
        assert_eq!(err.refusal().unwrap().code, codes::REF_QUARANTINED);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn a_later_survey_year_is_invisible_until_both_cuts_admit_it(remaining in 0..5_000_000u64) {
        let valid = Date::new(2026,2,15).unwrap();
        let later = Date::new(2026,3,15).unwrap();
        let known = TxTime::parse("2026-04-15T00:00:00Z").unwrap();
        let revised = TxTime::parse("2026-05-01T00:00:00Z").unwrap();
        let first = format!("{NC_HEADER}\na,A,Fair,FY2024,1200,8000,$43.5,X\n");
        let next = format!("{NC_HEADER}\nb,B,Fair,FY2025,1200,{remaining},,Y\n");
        let mut rows = parse_nc_deq_csv(&first,"snap:one",valid,known).unwrap();
        let old = reproduce_nc_capacity_table(&rows,later,known,60).unwrap();
        rows.extend(parse_nc_deq_csv(&next,"snap:two",later,revised).unwrap());
        for _ in 0..2 {
            rows.reverse();
            prop_assert_eq!(reproduce_nc_capacity_table(&rows,later,known,60).unwrap(),old.clone());
            let prev = reproduce_nc_capacity_table(&rows,valid,revised,60).unwrap();
            prop_assert_eq!(prev.fiscal_year,2024);
            let current = reproduce_nc_capacity_table(&rows,later,revised,60).unwrap();
            prop_assert_eq!(current.permit_count,1);
            prop_assert_eq!(current.total_remaining_tons_st.to_string(),remaining.to_string());
        }
    }
}
