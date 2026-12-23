//! BD-043 integration test suite: TX (`AS-187`) and CA (`SWIS` UTF-16LE + `RDRS`) state adapters,
//! `KA-WST-66`, `KA-WST-76` (Units Restatement rev 2 + stale rev-1 negative fixture), end-to-end
//! MVC-0 `TwinCard` compilation, boundary `FWASTE-REF-231` staleness propagation, and `INV-P13`.

use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::adapters::{
    CaBenchKa76Site, CaBenchKa76Summary, KaWst76Revision, SourceFreshness, TwinCard,
    TwinCardInputs, ca_rdrs_years, compile_mvc0_twin_card, diff_swis_snapshots,
    evaluate_ca_bench_ka76, metric_tonnes_to_short_tons, open_twin_1_default_auf_st_per_cy,
    parse_ca_rdrs_export, parse_ca_swis_export, parse_tx_as187_csv,
};
use fwaste_ingest::compile::cumulative::{
    AnnualTableInput, DisposalTable, FacilityYearTotal, MethodMember, MethodScope,
    ObservationLineage, QtyMethod, QuantityInterval, RationalInterval,
};
use fwaste_ingest::compile::identity::{Country, DateRange, ScopeRole, Site};
use fwaste_ingest::compile::owners::{DatedOwnerEdge, LegalRole, OwnerAliasTable};
use fwaste_ingest::compile::quantity_set::{
    CapacityEnvelope, CoverageTier, EnvelopeEvent, EnvelopeEventKind, LineageClass,
    SetInterpretation, SetMember, SetSemantics,
};
use fwaste_ingest::dialects::encode_utf16le_no_bom;
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::claimcheck;
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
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
            "gate": "BD-043",
            "bead": "BD-043",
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

fn ratio_dec(r: Ratio, scale: u8) -> Decimal {
    let p10 = fwaste_core::ratio::pow10(scale);
    let scaled = r.checked_mul(Ratio::int(p10).unwrap()).unwrap();
    Decimal::new(scaled.round(Rounding::HalfEven), scale).unwrap()
}

#[test]
fn ka_wst_66_and_ka_wst_76_rev2_short_ton_exact_and_stale_rev1_refused() {
    let started = Instant::now();

    // KA-WST-66 (verbatim): 1 t -> 1.10231131 st; 10.6 Mt -> 11.6845 M st.
    let one_st = metric_tonnes_to_short_tons(Ratio::int(1).unwrap()).unwrap();
    assert_eq!(ratio_dec(one_st, 8).to_string(), "1.10231131");
    let ten_six_mst = metric_tonnes_to_short_tons(Ratio::new(106, 10).unwrap()).unwrap();
    assert_eq!(ratio_dec(ten_six_mst, 4).to_string(), "11.6845");

    // KA-WST-76 (B4 §1.0, Units Restatement rev 2):
    // n = 21 CA sites with implied density in st/cy: p10 = 0.33, p50 = 0.78, p90 = 1.07 st/cy;
    // 20 eligible for two-method intersection -> 3 empty (FWASTE-REF-904), 17 surviving (136 pairs),
    // 95/136 robustly ordered, 41/136 indeterminate!
    let densities_21: [&str; 21] = [
        "0.25", "0.29", "0.33", "0.41", "0.48", "0.52", "0.58", "0.64", "0.69", "0.74", "0.78",
        "0.81", "0.85", "0.88", "0.92", "0.96", "1.00", "1.04", "1.07", "1.12", "1.18",
    ];
    let mut sites: Vec<CaBenchKa76Site> = Vec::with_capacity(21);

    // 17 non-empty surviving sites:
    // i = 0..4:  life = [i + 4.0, i + 6.5] (each overlaps 2 successors -> 8 indeterminate)
    // i = 4..14: life = [i + 4.0, i + 7.0] (each overlaps 3 successors -> 30 indeterminate)
    // i = 14:    [18.0, 21.0] (overlaps 15, 16 -> 2 indeterminate)
    // i = 15:    [19.0, 22.0] (overlaps 16 -> 1 indeterminate)
    // i = 16:    [20.0, 23.0] (0)
    // Total indeterminate = 41 -> 136 - 41 = 95/136 robust pairs!
    for (i, &dens_s) in densities_21.iter().take(17).enumerate() {
        let l_num = (i as i128 + 4) * 10; // tenths
        let u_num = if i < 4 {
            (i as i128 + 6) * 10 + 5
        } else {
            (i as i128 + 7) * 10
        };
        let state_mcy = Decimal::new(2 * l_num, 1).unwrap(); // 0.5 * 2*L = L; 0.9 * 2*L = 1.8*L >= U
        let g_lo = Decimal::new(l_num - 5, 1).unwrap(); // L - 0.5
        let g_hi = Decimal::new(u_num, 1).unwrap(); // U
        sites.push(CaBenchKa76Site {
            site_id: format!("site:ca-ka76-{:02}", i + 1),
            implied_density: dec(dens_s),
            density_unit: "st/cy".into(),
            state_remaining_mcy: Some(state_mcy),
            ghgrp_remaining_lo_mst: Some(g_lo),
            ghgrp_remaining_hi_mst: Some(g_hi),
            annual_rate_mst: Some(dec("1.0")),
        });
    }
    // 3 empty-intersection sites (eligible #18..#20): State [5.0, 9.0] ∩ GHGRP [0.5, 3.0] = ∅ -> REF-904!
    for (k, &dens_s) in densities_21.iter().skip(17).take(3).enumerate() {
        sites.push(CaBenchKa76Site {
            site_id: format!("site:ca-ka76-empty-{}", k + 1),
            implied_density: dec(dens_s),
            density_unit: "st/cy".into(),
            state_remaining_mcy: Some(dec("10.0")),
            ghgrp_remaining_lo_mst: Some(dec("0.5")),
            ghgrp_remaining_hi_mst: Some(dec("3.0")),
            annual_rate_mst: Some(dec("1.0")),
        });
    }
    // 21st CA site: has implied density st/cy, not in 20-site intersection cohort
    sites.push(CaBenchKa76Site {
        site_id: "site:ca-ka76-21".into(),
        implied_density: dec(densities_21[20]),
        density_unit: "st/cy".into(),
        state_remaining_mcy: None,
        ghgrp_remaining_lo_mst: None,
        ghgrp_remaining_hi_mst: None,
        annual_rate_mst: None,
    });
    assert_eq!(sites.len(), 21);

    // 1. Active rev-2 short-ton evaluation reproduces KA-WST-76 EXACTLY!
    let summary = evaluate_ca_bench_ka76(KaWst76Revision::Rev2ShortTonRestated, &sites).unwrap();
    assert_eq!(summary.density_unit, "st/cy");
    assert_eq!(summary.density_site_count, 21);
    assert_eq!(summary.implied_density_p10.to_string(), "0.33");
    assert_eq!(summary.implied_density_p50.to_string(), "0.78");
    assert_eq!(summary.implied_density_p90.to_string(), "1.07");
    assert_eq!(summary.intersection_eligible_count, 20);
    assert_eq!(summary.surviving_nonempty_count, 17);
    assert_eq!(summary.empty_intersection_count, 3);
    assert_eq!(summary.total_unordered_pairs, 136);
    assert_eq!(summary.robust_ordered_pairs, 95);
    assert_eq!(summary.indeterminate_pairs, 41);

    // 2. BD-043 negative fixture #1: stale rev-1 MUST be refused even though all numeric values match!
    assert_eq!(
        evaluate_ca_bench_ka76(KaWst76Revision::Rev1StaleMetric, &sites)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_QUARANTINED
    );

    // 3. BD-043 negative fixture #2: metric tonnes `"t/cy"` fails Units Restatement rev 2 (REF-906)!
    let mut bad_unit_sites = sites;
    bad_unit_sites[10].density_unit = "t/cy".into();
    assert_eq!(
        evaluate_ca_bench_ka76(KaWst76Revision::Rev2ShortTonRestated, &bad_unit_sites)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_NO_AUF_CONVERSION
    );

    let raw = to_canonical_bytes(&summary).unwrap();
    let decoded: CaBenchKa76Summary = from_canonical_json(&raw).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw);
    log_step(StepLog {
        step: "ka-wst-76-ca-bench-rev2",
        command: "adapters::evaluate_ca_bench_ka76 (rev 2 st/cy: n=21, p50=0.78, 95/136 robust, 3/20 empty; rev 1 & t/cy refused)",
        exit_code: 0,
        envelope_bytes: &raw,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

/// The columns of the table that the P02 step cuts from the state's report and its facility list. The rows under it in
/// these tests are made up.
const TX_HEADER: &str = "cog,permit,site_name,county,type,tons_fy2024_st,rem_cy,rate_lb_cy,rem_tons_st,rem_yrs,check_remtons,list_match,rn,list_lat,list_lon,list_status,list_name";

/// What the real table has in it: a longitude without its minus sign, a permit the facility list lacks, one it has under
/// another letter, and no figure for the years left. Each costs its row that one thing and the table nothing.
#[test]
fn a_texas_row_keeps_its_figures_when_the_facility_list_fails_it() {
    let read = |rows: &str| {
        parse_tx_as187_csv(
            &format!("{TX_HEADER}\n{rows}"),
            "snap:tx",
            Date::new(2024, 8, 31).unwrap(),
            TxTime::parse("2026-12-03T00:00:00Z").unwrap(),
        )
    };
    let good = "1,10,Plain,Able,1,1000.0,2000.0,1200.0,1200.0,1.2,0.0,exact,RN1,31.50,-97.25,ACTIVE,PLAIN\n";
    let rows = read(&format!(
        "{good}\
         1,11A,No Minus Sign,Able,1,1000.0,2000.0,1200.0,1200.0,,0.0,exact,RN2,31.50,97.25,ACTIVE,X\n\
         1,12,Not Listed,Baker,4AE,1000.0,0.0,1200.0,0.0,0.5,0.0,none,,,,,\n\
         1,13C,Other Letter,Baker,1,1000.0,2000.0,1200.0,1200.0,1.2,0.0,base_permit,RN4,31.501,-97.251,ACTIVE,Y\n"
    ))
    .unwrap();
    assert_eq!(rows.len(), 4);
    for row in &rows {
        assert_eq!((row.fiscal_year, row.annual_tons_st), (2024, dec("1000.0")));
        assert_eq!(row.reported_compaction_lb_cy, dec("1200.0"));
        assert_eq!(row.location.is_none(), row.location_missing.is_some());
        assert_eq!(
            row.location.is_none(),
            row.horizontal_uncertainty_m.is_none()
        );
    }
    let at = rows[0].location.unwrap();
    assert_eq!((at.lat_e6, at.lon_e6), (31_500_000, -97_250_000));
    assert_eq!(rows[0].horizontal_uncertainty_m, Some(750));
    // The sign is not put back: the row says what is wrong with it.
    let why = rows[1].location_missing.as_deref().unwrap();
    assert!(
        why.contains("97.25") && why.contains("outside Texas"),
        "{why}"
    );
    assert_eq!(rows[1].reported_years_remaining, None);
    let why = rows[2].location_missing.as_deref().unwrap();
    assert!(why.contains("gives no coordinate"), "{why}");
    assert_eq!(rows[2].regulated_entity, None);
    assert_eq!(rows[2].reported_years_remaining, Some(dec("0.5")));
    assert!(rows[3].listed_under_other_amendment && !rows[0].listed_under_other_amendment);
    assert_eq!(rows[3].horizontal_uncertainty_m, Some(75));

    let refused = |rows: &str, said: &str| {
        let e = read(rows).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    };
    refused(&format!("{good}{good}"), "repeats the permit 10");
    refused(&good.replace("exact", "nearby"), "unknown list match");
    refused(&good.replace(",ACTIVE", ""), "row 1 has 16 columns");
    refused(&good.replace(",1000.0,", ",-1000.0,"), "negative value");
    // The columns this reader once asked for were never the state's.
    for (header, said) in [
        (
            "permit_id,site_name,annual_tons_st",
            "tons_fyYYYY_st and has 0",
        ),
        (
            "permit,site_name,tons_fy2023_st,tons_fy2024_st",
            "one tonnage column",
        ),
        ("site_name,tons_fy2024_st", "no column \"permit\""),
    ] {
        let e = parse_tx_as187_csv(
            &format!("{header}\n1,2,3\n"),
            "snap:tx",
            Date::new(2024, 8, 31).unwrap(),
            TxTime::parse("2026-12-03T00:00:00Z").unwrap(),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains(said), "{e}");
    }
}

/// The columns this reads from CalRecycle's site-activity export, under its own names. The rows are made up.
const SWIS_HEADER: &str = "SWIS Number,Site Name,Activity,Activity Category,Activity Operational Status,County,ZIP Code,EPA Federal RegistryID,Remaining Capacity,Remaining Capacity Date,Max Permit Capacity,Capacity UoM,Cease Operation,Cease Operation Type,Latitude,Longitude";

/// What the real export has in it: every kind of activity, capacities with no unit or a rate's, a closing year past
/// 2200, two activities at one site. None of them stops the rest of the table from being read.
#[test]
fn a_california_capacity_counts_only_in_cubic_yards_and_each_activity_stands_alone() {
    let day = Date::new(2026, 6, 1).unwrap();
    let known = TxTime::parse("2026-12-03T00:00:00Z").unwrap();
    let read = |csv: &str| parse_ca_swis_export(csv.as_bytes(), "snap:swis", day, known);
    let line = |id: &str,
                activity: &str,
                category: &str,
                cap: &str,
                when: &str,
                unit: &str,
                end: &str| {
        format!(
            "{id},Site {id},{activity},{category},Active,Able,90001,,{cap},{when},9000,{unit},{end},Estimated,35.1,-119.2\n"
        )
    };
    let table = |rows: &[String]| format!("{SWIS_HEADER}\n{}", rows.concat());
    let fill = "Solid Waste Landfill";
    let full = line(
        "1",
        fill,
        "Disposal",
        "5000",
        "6/30/2019 12:00:00 AM",
        "Cubic Yards",
        "12/31/2050",
    );
    let rows = read(&table(&[
        line(
            "0",
            "Large Volume Transfer",
            "Transfer/Processing",
            "",
            "",
            "",
            "",
        ),
        full.clone(),
        line(
            "1",
            "Asbestos Containing Waste Disposal Site",
            "Disposal",
            "70",
            "",
            "Cubic Yards",
            "",
        ),
        line("2", fill, "Disposal", "0", "", "", ""),
        line("3", fill, "Disposal", "400", "", "Tons per year", ""),
        line("4", fill, "Disposal", "", "", "Cubic Yards", "1/1/2577"),
    ]))
    .unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r.swis_number.as_str()).collect();
    assert_eq!(ids, ["1", "1", "2", "3", "4"]);
    let cy: Vec<Option<Decimal>> = rows.iter().map(|r| r.remaining_capacity_cy).collect();
    assert_eq!(cy, [Some(dec("5000")), Some(dec("70")), None, None, None]);
    assert_eq!(rows[0].measured_on, Date::new(2019, 6, 30).ok());
    assert_eq!(rows[0].closure_year, Some(2050));
    assert_eq!(rows[0].permitted_capacity_cy, Some(dec("9000")));
    assert_eq!(rows[3].permitted_capacity_cy, None);
    for (row, said) in [
        (&rows[2], "0 without a unit"),
        (&rows[3], "400 in \"Tons per year\""),
        (&rows[4], "no remaining capacity"),
    ] {
        assert!(row.capacity_missing.as_ref().unwrap().contains(said));
        let e = row
            .to_remaining_capacity_member("site:x", None, "a", 2)
            .unwrap_err();
        assert_eq!(e.refusal().unwrap().code, codes::REF_QUARANTINED);
        assert!(e.to_string().contains(said), "{e}");
    }
    assert_eq!(rows[4].closure_year, None);
    assert!(rows[4].closure_missing.as_ref().unwrap().contains("2577"));

    // Next week the landfill has 1,000 more, the asbestos cell at the same site 20 less, and one site gains a unit.
    let later = read(&table(&[
        full.replace(",5000,", ",6000,"),
        line(
            "1",
            "Asbestos Containing Waste Disposal Site",
            "Disposal",
            "50",
            "",
            "Cubic Yards",
            "",
        ),
        line("2", fill, "Disposal", "800", "", "Cubic Yards", ""),
    ]))
    .unwrap();
    let events = diff_swis_snapshots(&rows, &later, known, "snap:diff").unwrap();
    let deltas: Vec<String> = events
        .iter()
        .map(|e| e.delta_capacity.to_string())
        .collect();
    assert_eq!(deltas, ["1000.00", "-20.00"]);
    assert_ne!(events[0].event_id, events[1].event_id);

    for (csv, said) in [
        (table(&[full.clone(), full.clone()]), "again"),
        (
            table(&[full.replace("6/30/2019", "2019-06-30")]),
            "2019-06-30",
        ),
        (table(&[full.replace("Site 1", "")]), "empty \"Site Name\""),
        (
            table(&[full]).replace("Capacity UoM", "Unit"),
            "no column \"Capacity UoM\"",
        ),
    ] {
        let e = read(&csv).unwrap_err().to_string();
        assert!(e.contains(said), "{e}");
    }
}

#[test]
fn bd_043_tx_as187_and_ca_swis_rdrs_mvc0_cards_and_boundary_ref_231() {
    let as_of_str = "2026-12-03T00:00:00Z";
    let d_valid = Date::new(2026, 6, 1).unwrap();
    let t_known = TxTime::parse(as_of_str).unwrap();

    // ========================================================================
    // 1. Texas TCEQ AS-187 adapter -> MVC-0 DecisionGrade TwinCard!
    // ========================================================================
    let started_tx = Instant::now();
    let as187_csv = format!(
        "{TX_HEADER}\n4,2278A,McCommas Bluff Landfill,Dallas,1,1850000.0,28000000.0,1320.0,18480000.0,15.1,0.0,exact,RN100000001,32.68,-96.74,ACTIVE,MCCOMMAS BLUFF\n"
    );
    let tx_rows = parse_tx_as187_csv(&as187_csv, "snap:tceq-as187-fy24", d_valid, t_known).unwrap();
    assert_eq!(tx_rows.len(), 1);
    assert_eq!(tx_rows[0].permit_id, "2278A");
    // ADR-DATA-03 Rule 5: 2-dp TX coordinates carry explicit horizontal uncertainty!
    assert_eq!(tx_rows[0].horizontal_uncertainty_m, Some(750));
    assert!(tx_rows[0].quantized_two_dp);

    let tx_state_mem = tx_rows[0]
        .to_remaining_capacity_member(
            "site:tx-2278a",
            RationalInterval::from_decimals(dec("0.55"), dec("0.80")).unwrap(),
            "mvc0-tx-2026",
            2,
        )
        .unwrap();
    // Third distinct observation lineage (PermitDocument) earns DecisionGrade!
    let tx_permit_mem = SetMember {
        member: MethodMember {
            site_id: "site:tx-2278a".into(),
            interval: QuantityInterval::new(
                dec("16000000.00"),
                dec("21000000.00"),
                "st",
                "as_disposed",
            )
            .unwrap(),
            lineage: ObservationLineage {
                reporter: "tx.tceq.permit".into(),
                submission_id: "permit-2278A-rev2024".into(),
                source_snapshot: "snap:tceq-permit-2278A".into(),
                method: QtyMethod::Filing,
                scope: MethodScope::SiteDirect,
                vintage_year: 2024,
                t3_isolated: false,
            },
        },
        semantics: SetSemantics {
            target: "remaining_capacity".into(),
            interpretation: SetInterpretation::CertifiedEnclosure,
            assumption_set: "mvc0-tx-2026".into(),
            dependence_model: "independent_permit_record".into(),
        },
        lineage_class: LineageClass::PermitDocument,
        is_tenant_overlay: false,
    };

    let owners = OwnerAliasTable::standard_north_america().unwrap();
    let tx_site = Site {
        id: "site:tx-2278a".into(),
        name: "McCommas Bluff Landfill".into(),
        state: "TX".into(),
        county: "Dallas".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: Vec::new(),
        units: Vec::new(),
        aliases: Vec::new(),
    };
    let tx_env = CapacityEnvelope {
        site_id: "site:tx-2278a".into(),
        base_capacity: QuantityInterval::new(
            dec("32000000.00"),
            dec("36000000.00"),
            "st",
            "as_disposed",
        )
        .unwrap(),
        base_as_of: d_valid,
        base_known_from: t_known,
        staleness_bps_per_year: 300,
        events: Vec::new(),
    };
    let tx_hist = vec![FacilityYearTotal {
        facility_id: "1002278".into(),
        year: 2008,
        tons: dec("10000000"),
        method: "HH-2".into(),
        table: DisposalTable::Historic,
        reporting_vintage: 2023,
        t3_isolated: false,
    }];
    let tx_ann = vec![FacilityYearTotal {
        facility_id: "1002278".into(),
        year: 2022,
        tons: dec("5000000"),
        method: "HH-1".into(),
        table: DisposalTable::Annual,
        reporting_vintage: 2023,
        t3_isolated: false,
    }];

    let tx_card = compile_mvc0_twin_card(TwinCardInputs {
        site: tx_site.clone(),
        owners: &owners,
        raw_owner_fallback: "City of Dallas",
        envelope: &tx_env,
        ghgrp_hist: &tx_hist,
        ghgrp_annual: AnnualTableInput::AnnualRows(&tx_ann),
        ghgrp_submission_id: "ghgrp-2023-1002278",
        ghgrp_snapshot: "snap:ghgrp-2023",
        ghgrp_vintage_year: 2023,
        extra_capacity_members: vec![tx_state_mem.clone(), tx_permit_mem.clone()],
        annual_tons_st: QuantityInterval::new(dec("1800000"), dec("1900000"), "st", "annual")
            .unwrap(),
        density_prior_st_per_cy: QuantityInterval::new(dec("0.55"), dec("0.80"), "st/cy", "latent")
            .unwrap(),
        assumption_set: "mvc0-tx-2026",
        source_freshness: &[SourceFreshness {
            source_id: "tx.tceq_as187",
            last_valid: d_valid,
            max_age_days: 365,
        }],
        as_of_valid: d_valid,
        as_known_at: t_known,
    })
    .unwrap();

    assert_eq!(tx_card.coverage_tier, CoverageTier::DecisionGrade);
    assert_eq!(tx_card.no_claim, NoClaimFlags::NONE);
    assert_eq!(
        tx_card.fallback_owner_entity.as_deref(),
        Some("entity:public_tx_muni")
    );
    assert!(tx_card.life_years.is_some());
    assert!(
        tx_card
            .summary_statement
            .contains("not a capacity disclosure")
    );
    let tx_raw = to_canonical_bytes(&tx_card).unwrap();
    let tx_dec: TwinCard = from_canonical_json(&tx_raw).unwrap();
    assert_eq!(to_canonical_bytes(&tx_dec).unwrap(), tx_raw);
    log_step(StepLog {
        step: "mvc0-tx-as187-twin-card",
        command: "adapters::parse_tx_as187_csv + compile_mvc0_twin_card (DecisionGrade TX card)",
        exit_code: 0,
        envelope_bytes: &tx_raw,
        elapsed_ms: started_tx.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });

    // The site has buried more than this envelope holds. The card names the conflict and the evidence that
    // would settle it, and it never prices that evidence.
    let mut full = tx_env.clone();
    full.base_capacity =
        QuantityInterval::new(dec("10000000"), dec("12000000"), "st", "as_disposed").unwrap();
    let overfull_card = |history: &[FacilityYearTotal], annual: &[FacilityYearTotal], vintage| {
        compile_mvc0_twin_card(TwinCardInputs {
            site: tx_site.clone(),
            owners: &owners,
            raw_owner_fallback: "City of Dallas",
            envelope: &full,
            ghgrp_hist: history,
            ghgrp_annual: AnnualTableInput::AnnualRows(annual),
            ghgrp_submission_id: "ghgrp-2023-1002278",
            ghgrp_snapshot: "snap:ghgrp-2023",
            ghgrp_vintage_year: vintage,
            extra_capacity_members: vec![tx_state_mem.clone(), tx_permit_mem.clone()],
            annual_tons_st: tx_card.annual_tons.clone(),
            density_prior_st_per_cy: tx_card.density_prior.clone(),
            assumption_set: "mvc0-tx-2026",
            source_freshness: &[],
            as_of_valid: d_valid,
            as_known_at: t_known,
        })
    };
    let wrong_release = overfull_card(&tx_hist, &tx_ann, 2022).unwrap_err();
    assert_eq!(
        wrong_release.refusal().unwrap().code,
        codes::REF_SEMANTIC_DRIFT
    );
    let mut isolated = (tx_hist.clone(), tx_ann.clone());
    for row in isolated.0.iter_mut().chain(&mut isolated.1) {
        row.t3_isolated = true;
    }
    let wrong_tier = overfull_card(&isolated.0, &isolated.1, 2023).unwrap_err();
    assert_eq!(wrong_tier.refusal().unwrap().code, codes::REF_T3_ISOLATED);
    let overfull = overfull_card(&tx_hist, &tx_ann, 2023).unwrap();
    assert!(!overfull.contradictions.is_empty());
    let named: Vec<_> = overfull.procurement_tasks.iter().map(|t| t.kind).collect();
    let found: Vec<_> = overfull.contradictions.iter().map(|c| c.kind).collect();
    assert_eq!(named, found);
    for task in serde_json::to_value(&overfull.procurement_tasks)
        .unwrap()
        .as_array()
        .unwrap()
    {
        let keys: Vec<_> = task.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["id", "kind", "resolver", "site"]);
    }

    // ========================================================================
    // 2. Boundary context refusal FWASTE-REF-231: stale TX snapshot propagates unchanged!
    // ========================================================================
    let started_231 = Instant::now();
    let err231 = compile_mvc0_twin_card(TwinCardInputs {
        site: tx_site,
        owners: &owners,
        raw_owner_fallback: "City of Dallas",
        envelope: &tx_env,
        ghgrp_hist: &tx_hist,
        ghgrp_annual: AnnualTableInput::AnnualRows(&tx_ann),
        ghgrp_submission_id: "ghgrp-2023-1002278",
        ghgrp_snapshot: "snap:ghgrp-2023",
        ghgrp_vintage_year: 2023,
        extra_capacity_members: vec![tx_state_mem, tx_permit_mem],
        annual_tons_st: QuantityInterval::new(dec("1800000"), dec("1900000"), "st", "annual")
            .unwrap(),
        density_prior_st_per_cy: QuantityInterval::new(dec("0.55"), dec("0.80"), "st/cy", "latent")
            .unwrap(),
        assumption_set: "mvc0-tx-2026",
        source_freshness: &[SourceFreshness {
            source_id: "tx.tceq_as187",
            last_valid: Date::new(2023, 1, 1).unwrap(),
            max_age_days: 365,
        }],
        as_of_valid: d_valid,
        as_known_at: t_known,
    })
    .unwrap_err();
    let ref231 = err231.refusal().unwrap();
    let raw231 = assert_refusal_envelope(
        ref231,
        codes::REF_STALE_SOURCE,
        4,
        "source.status",
        as_of_str,
    );
    assert_eq!(
        ref231.next().argv,
        vec!["fwaste", "source", "status", "tx.tceq_as187"]
    );
    log_step(StepLog {
        step: "ref-231-boundary-stale-tx-adapter",
        command: "adapters::compile_mvc0_twin_card (stale tx.tceq_as187 -> FWASTE-REF-231)",
        exit_code: 4,
        envelope_bytes: &raw231,
        elapsed_ms: started_231.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-231"],
        next_actions: vec![serde_json::to_value(ref231.next()).unwrap()],
    });

    // ========================================================================
    // 3. California SWIS UTF-16LE shifted-header + RDRS adapter + weekly diff -> MVC-0 CA TwinCard!
    // ========================================================================
    let started_ca = Instant::now();
    // Real ADR-DATA-03 Rule 1 defect: UTF-16LE (no BOM) AND an extra blank column immediately after "ZIP Code"
    // (one data column more than the header has, shifting Remaining Capacity and the rest right by 1)!
    let swis_w1_csv = format!(
        "{SWIS_HEADER}\n19-AA-2000,Sunshine Canyon Landfill,Solid Waste Landfill,Disposal,Active,Los Angeles,91344,,110000000001,10000000,6/30/2025 12:00:00 AM,90000000,Cubic Yards,10/22/2037,Estimated,34.3350,-118.5150\n"
    );
    let swis_w2_csv = format!(
        "{SWIS_HEADER}\n19-AA-2000,Sunshine Canyon Landfill,Solid Waste Landfill,Disposal,Active,Los Angeles,91344,,110000000001,15000000,6/30/2025 12:00:00 AM,95000000,Cubic Yards,10/22/2037,Estimated,34.3350,-118.5150\n"
    );
    let w1_bytes = encode_utf16le_no_bom(&swis_w1_csv);
    let w2_bytes = encode_utf16le_no_bom(&swis_w2_csv);

    let d_w1 = Date::new(2026, 5, 25).unwrap();
    let d_w2 = Date::new(2026, 6, 1).unwrap();
    let swis_w1 = parse_ca_swis_export(&w1_bytes, "snap:swis-2026-05-25", d_w1, t_known).unwrap();
    let swis_w2 = parse_ca_swis_export(&w2_bytes, "snap:swis-2026-06-01", d_w2, t_known).unwrap();
    assert!(swis_w1[0].header_shift_repaired);
    assert_eq!(swis_w1[0].swis_number, "19-AA-2000");
    assert_eq!(swis_w1[0].remaining_capacity_cy, Some(dec("10000000")));
    assert_eq!(swis_w2[0].remaining_capacity_cy, Some(dec("15000000")));

    // Weekly SWIS diff detects the +5,000,000 cy expansion (KA-WST-89 / IW-02)!
    let swis_events =
        diff_swis_snapshots(&swis_w1, &swis_w2, t_known, "snap:swis-diff-w2").unwrap();
    assert_eq!(swis_events.len(), 1);
    assert_eq!(swis_events[0].delta_capacity.to_string(), "5000000.00");

    // CA RDRS report 3: disposal adds up over the quarters, and cover does not count as disposal.
    let rdrs = "\u{feff}Reporting Entity ( RDRS #),Total Tons by Material Stream,RDRSID,Year,Q1,Q2,Q3,Q4,%Change 1 to 2 qtr\r
Sunshine Canyon Landfill (RD10000),Landfill Disposal,10000,2025,520000,540000.25,560000,529999.75,3.85\r
Sunshine Canyon Landfill (RD10000),Total Non-Green Material ADC,10000,2025,30000,,31000,,N/A\r
Pine (Upper) Landfill (RD10001),Landfill Disposal,10001,2025,,,1200.5,,N/A\r
Pine (Upper) Landfill (RD10001),Total Green Material ADC,10001,2025,75,,,,N/A\r
";
    let read = |text: &str| parse_ca_rdrs_export(text.as_bytes(), "snap:rdrs-2025", t_known);
    let rows = read(rdrs).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2].facility, "Pine (Upper) Landfill");
    assert_eq!(rows[2].quarters_st[1], None);
    let years = ca_rdrs_years(&rows).unwrap();
    let canyon = &years[&("RD10000".to_string(), 2025)];
    assert_eq!(canyon.disposal_st.to_string(), "2150000.00");
    assert_eq!(canyon.reused_st.to_string(), "61000.00");
    assert_eq!(canyon.disposal_quarters, 4);
    // Its one disposal quarter is the third. The cover it took in the first does not make two.
    let pine = &years[&("RD10001".to_string(), 2025)];
    assert_eq!(pine.disposal_st.to_string(), "1200.50");
    assert_eq!(pine.disposal_quarters, 1);

    let (head, last) = rdrs.trim_end().rsplit_once('\n').unwrap();
    for (broken, why) in [
        (format!("{rdrs}{last}\n"), "repeats RD10001"),
        (
            rdrs.replace("Landfill Disposal", "Lagoon Disposal"),
            "Lagoon Disposal",
        ),
        (
            rdrs.replace("RDRSID", "SWIS Number"),
            "no column \"RDRSID\"",
        ),
        // One cell too many pushes every number a column along.
        (
            rdrs.replace("Disposal,10000,", "Disposal,,10000,"),
            "columns against",
        ),
        (rdrs.replace("(RD10001)", "(RD10002)"), "but numbers it"),
        (
            rdrs.replace(",2025,520000", ",FY25,520000"),
            "the year \"FY25\"",
        ),
        (head.lines().next().unwrap().to_string(), "holds no rows"),
    ] {
        let refusal = read(&broken).unwrap_err();
        assert_eq!(refusal.refusal().unwrap().code, codes::REF_QUARANTINED);
        assert!(
            refusal.to_string().contains(why),
            "{refusal} should say {why}"
        );
    }
    let workbook = parse_ca_rdrs_export(b"PK\x03\x04", "snap:rdrs-2025", t_known).unwrap_err();
    assert!(
        workbook.to_string().contains("save its first sheet as CSV"),
        "{workbook}"
    );

    // Compile full CA MVC-0 TwinCard using OPEN-TWIN-1 [0.40, 0.90] st/cy default AUF!
    let ca_site = Site {
        id: "site:ca-swis:19-AA-2000".into(),
        name: swis_w2[0].site_name.clone(),
        state: "CA".into(),
        county: swis_w2[0].county.clone(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: Vec::new(),
        units: Vec::new(),
        aliases: Vec::new(),
    };
    let ca_state_mem = swis_w2[0]
        .to_remaining_capacity_member("site:ca-swis:19-AA-2000", None, "mvc0-ca-2026", 2)
        .unwrap();
    // The state measured it in 2025, a year before the export.
    assert_eq!(ca_state_mem.member.lineage.vintage_year, 2025);
    // OPEN-TWIN-1: 15,000,000 cy * [0.40, 0.90] = [6,000,000.00, 13,500,000.00] st!
    assert_eq!(ca_state_mem.member.interval.lo.to_string(), "6000000.00");
    assert_eq!(ca_state_mem.member.interval.hi.to_string(), "13500000.00");

    let ca_env = CapacityEnvelope {
        site_id: "site:ca-swis:19-AA-2000".into(),
        base_capacity: QuantityInterval::new(dec("22000000"), dec("24000000"), "st", "as_disposed")
            .unwrap(),
        base_as_of: d_w2,
        base_known_from: t_known,
        staleness_bps_per_year: 300,
        events: Vec::new(),
    };
    let ca_hist = vec![FacilityYearTotal {
        facility_id: "1004512".into(),
        year: 2009,
        tons: dec("8000000"),
        method: "HH-2".into(),
        table: DisposalTable::Historic,
        reporting_vintage: 2023,
        t3_isolated: false,
    }];
    let ca_ann = vec![FacilityYearTotal {
        facility_id: "1004512".into(),
        year: 2023,
        tons: dec("5000000"),
        method: "HH-1".into(),
        table: DisposalTable::Annual,
        reporting_vintage: 2023,
        t3_isolated: false,
    }];
    let ca_card = compile_mvc0_twin_card(TwinCardInputs {
        site: ca_site,
        owners: &owners,
        raw_owner_fallback: "Sunshine Canyon Landfill (Republic Services)",
        envelope: &ca_env,
        ghgrp_hist: &ca_hist,
        ghgrp_annual: AnnualTableInput::AnnualRows(&ca_ann),
        ghgrp_submission_id: "ghgrp-2023-1004512",
        ghgrp_snapshot: "snap:ghgrp-2023",
        ghgrp_vintage_year: 2023,
        extra_capacity_members: vec![ca_state_mem],
        annual_tons_st: QuantityInterval::new(dec("2100000"), dec("2200000"), "st", "annual")
            .unwrap(),
        density_prior_st_per_cy: open_twin_1_default_auf_st_per_cy()
            .to_quantity_interval(2, "st/cy", "open_twin_1")
            .unwrap(),
        assumption_set: "mvc0-ca-2026",
        source_freshness: &[SourceFreshness {
            source_id: "ca.calrecycle_swis",
            last_valid: d_w2,
            max_age_days: 30,
        }],
        as_of_valid: d_w2,
        as_known_at: t_known,
    })
    .unwrap();

    assert_eq!(ca_card.fallback_owner_entity.as_deref(), Some("entity:rsg"));
    assert_eq!(ca_card.no_claim, NoClaimFlags::NONE);
    assert!(ca_card.life_years.is_some());
    let ca_raw = to_canonical_bytes(&ca_card).unwrap();
    let ca_dec: TwinCard = from_canonical_json(&ca_raw).unwrap();
    assert_eq!(to_canonical_bytes(&ca_dec).unwrap(), ca_raw);
    log_step(StepLog {
        step: "mvc0-ca-swis-utf16le-rdrs-twin-card",
        command: "adapters::parse_ca_swis_export (UTF-16LE shifted) + diff_swis_snapshots + parse_ca_rdrs_csv + compile_mvc0_twin_card",
        exit_code: 0,
        envelope_bytes: &ca_raw,
        elapsed_ms: started_ca.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// INV-P13 property test with shrinking on full MVC-0 TwinCard compilation:
    /// Planting a later SWIS expansion event AND a later corporate acquisition (`known_from > cut`)
    /// changes NO byte of a TwinCard compiled as known at `cut`, while reading after `later_ts`
    /// DOES see both updates!
    #[test]
    fn inv_p13_mvc0_twin_card_bitemporal_invariance(
        expansion_st in 500_000i128..5_000_000,
        later_delta_secs in 60i64..86_400 * 90,
    ) {
        let d_valid = Date::new(2026, 6, 1).unwrap();
        let t_base = TxTime::parse("2026-01-10T00:00:00Z").unwrap();
        let t_cut = TxTime::parse("2026-06-15T00:00:00Z").unwrap();
        let t_later = TxTime::from_unix_seconds(t_cut.unix_seconds() + later_delta_secs);

        let site = Site {
            id: "site:prop-card".into(),
            name: "Prop Landfill".into(),
            state: "TX".into(),
            county: "Travis".into(),
            country: Country::Us,
            role: ScopeRole::Landfill,
            geometry_claims: Vec::new(),
            units: Vec::new(),
            aliases: Vec::new(),
        };
        let mut owners_before = OwnerAliasTable::standard_north_america().unwrap();
        owners_before.add_edge(DatedOwnerEdge {
            edge_id: "e-ads".into(),
            site_id: "site:prop-card".into(),
            entity_id: "entity:ads".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(Date::new(2020, 1, 1).unwrap()),
            known_from: t_base,
            source_snapshot: "snap:0".into(),
            override_event_id: None,
        }).unwrap();
        let mut owners_after = owners_before.clone();
        owners_after.apply_corporate_event(
            "evt:acq-post-cut",
            &["site:prop-card"],
            "entity:wm",
            LegalRole::Parent,
            Some(10_000),
            Date::new(2026, 1, 1).unwrap(),
            t_later,
            "snap:later-8k",
        ).unwrap();

        let env_before = CapacityEnvelope {
            site_id: "site:prop-card".into(),
            base_capacity: QuantityInterval::new(dec("20000000"), dec("22000000"), "st", "as_disposed").unwrap(),
            base_as_of: d_valid,
            base_known_from: t_base,
            staleness_bps_per_year: 0,
            events: Vec::new(),
        };
        let mut env_after = env_before.clone();
        env_after.events.push(EnvelopeEvent {
            event_id: "evt:exp-post-cut".into(),
            site_id: "site:prop-card".into(),
            kind: EnvelopeEventKind::StatePermitAction,
            delta_capacity: Decimal::new(expansion_st, 0).unwrap(),
            effective: d_valid,
            known_from: t_later,
            source_snapshot: "snap:later-permit".into(),
        });

        let hist = vec![FacilityYearTotal {
            facility_id: "1009001".into(),
            year: 2008,
            tons: dec("5000000"),
            method: "HH-2".into(),
            table: DisposalTable::Historic,
            reporting_vintage: 2023,
            t3_isolated: false,
        }];
        let ann = vec![FacilityYearTotal {
            facility_id: "1009001".into(),
            year: 2022,
            tons: dec("3000000"),
            method: "HH-1".into(),
            table: DisposalTable::Annual,
            reporting_vintage: 2023,
            t3_isolated: false,
        }];

        let run_card = |owners: &OwnerAliasTable, env: &CapacityEnvelope, cut: TxTime| {
            compile_mvc0_twin_card(TwinCardInputs {
                site: site.clone(),
                owners,
                raw_owner_fallback: "Advanced Disposal",
                envelope: env,
                ghgrp_hist: &hist,
                ghgrp_annual: AnnualTableInput::AnnualRows(&ann),
                ghgrp_submission_id: "sub-prop",
                ghgrp_snapshot: "snap:ghgrp",
                ghgrp_vintage_year: 2023,
                extra_capacity_members: Vec::new(),
                annual_tons_st: QuantityInterval::new(dec("500000"), dec("600000"), "st", "annual").unwrap(),
                density_prior_st_per_cy: QuantityInterval::new(dec("0.50"), dec("0.90"), "st/cy", "latent").unwrap(),
                assumption_set: "prop-set",
                source_freshness: &[],
                as_of_valid: d_valid,
                as_known_at: cut,
            }).unwrap()
        };

        let card_before = run_card(&owners_before, &env_before, t_cut);
        let card_after = run_card(&owners_after, &env_after, t_cut);
        prop_assert_eq!(to_canonical_bytes(&card_before).unwrap(), to_canonical_bytes(&card_after).unwrap());

        let card_later = run_card(&owners_after, &env_after, t_later);
        prop_assert_eq!(card_later.dated_owners[0].entity_id.as_str(), "entity:wm");
        prop_assert_ne!(to_canonical_bytes(&card_later).unwrap(), to_canonical_bytes(&card_before).unwrap());
    }
}
