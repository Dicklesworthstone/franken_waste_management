//! Synthetic Table 4 fixtures. The dated state comparison uses isolated source files.
use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::holdout::{
    parse_mi_capacity_table, parse_mi_egle_with_dialect, parse_nc_deq_csv,
};
use fwaste_ingest::refusals::codes;
use proptest::prelude::*;

const HEADER: &str =
    "facility_name,remaining_capacity_cy,capacity_used_cy,facility_years,egle_years";
const NORTH: &str = "\"A, North\",\"1,250\",100,8,13";
const SMALL: &str = "B,10,101,0,0";
const OTHER: &str = "C,48,4,12,12";
const TOTAL: &str = "TOTAL,\"1,308\",205,,";

fn table() -> String {
    format!("{HEADER}\n{OTHER}\n{NORTH}\n{SMALL}\n{TOTAL}\n")
}

#[test]
fn annual_capacity_keeps_both_years_and_independent_input_identity() {
    let result = parse_mi_capacity_table(&table()).unwrap();
    assert_eq!(result.records.len(), 3);
    assert_eq!(result.total_remaining_cy, 1308);
    assert_eq!(result.total_used_cy, 205);
    assert_eq!(result.differing_projections, 1);
    let north = &result.records[0];
    assert_eq!(north.facility_name, "A, North");
    assert_eq!((north.facility_years, north.egle_years), (8, 13));
    assert_eq!(result.records[1].egle_years, 0);
    // SHA-256 of the three sorted five-element JSON tuples, independently encoded.
    assert_eq!(
        result.rows_sha256,
        "f27ea12af626cfa26b7cd9ea625a734bdc9adff8a87a95e2cbd5032c0a5fdd4b"
    );
    let changed = format!("{HEADER}\r\n{NORTH}\r\n{SMALL}\r\n{OTHER}\r\n{TOTAL}\r\n")
        .replace("1,250", "1250");
    let again = parse_mi_capacity_table(&changed).unwrap();
    assert_eq!(result.rows_sha256, again.rows_sha256);
    assert_ne!(result.input_sha256, again.input_sha256);
    assert_eq!(result.records, again.records);
    // A second table can have the same totals and meet the rounding bounds
    // but differ in one facility's projection. Only an external pin can reject it.
    let changed = parse_mi_capacity_table(&table().replace(",8,13", ",13,13")).unwrap();
    assert_eq!(changed.differing_projections, 0);
    assert_ne!(changed.rows_sha256, result.rows_sha256);
}

#[test]
fn wrong_dimensions_or_unreconciled_controls_never_pass() {
    for bad in [
        table().replace("_cy", "_tons"),
        table().replace("1,250", "12,50"),
        table().replace("\"1,250\"", "\"125\"0"),
        table().replace("1,250", "1250.5"),
        table().replace("1,250", "$1250"),
        table().replace("C,48", "C,48,"),
        table().replace("TOTAL", "Grand"),
        table().replace(TOTAL, ""),
        table().replace("205,,", "205,12,12"),
    ] {
        let err = parse_mi_capacity_table(&bad).unwrap_err();
        assert_eq!(err.refusal().unwrap().code, codes::REF_QUARANTINED, "{bad}");
    }
    for bad in [
        table().replace("1,308", "1,309"),
        table().replace("205,,", "206,,"),
        table().replace("C,48", "B,48"),
        table().replace(",8,13", ",8,14"),
        table().replace("101,0,0", "0,0,0"),
        table().replace(OTHER, ""),
        table().replace("48,4,12,12", "48,4,12,18446744073709551615"),
        format!("{HEADER}\nA,18446744073709551615,1,1,18446744073709551615\n{OTHER}\n{TOTAL}\n"),
    ] {
        let err = parse_mi_capacity_table(&bad).unwrap_err();
        let r = err.refusal().unwrap();
        assert_eq!(r.code, codes::REF_SEMANTIC_DRIFT, "{bad}");
        assert!(r.next().check().is_ok());
    }
    assert_eq!(
        parse_mi_capacity_table(&table()).unwrap().total_used_cy,
        205
    );
}

#[test]
fn a_broken_quote_cannot_merge_digits_in_either_state() {
    let valid = Date::new(2026, 2, 1).unwrap();
    let known = TxTime::parse("2026-03-01T00:00:00Z").unwrap();
    let mi = "facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name\nA,North,West,FY2025,20,20,0,0,\"12\"34,,Owner\n";
    let nc = "permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_tons_st,posted_tip_usd_per_st,owner_name\nA,North,West,FY2025,\"12\"34,10000,$34,Owner\n";
    for err in [
        parse_mi_egle_with_dialect(mi, "snap:volume", valid, known).unwrap_err(),
        parse_nc_deq_csv(nc, "snap:survey", valid, known).unwrap_err(),
    ] {
        assert_eq!(err.refusal().unwrap().code, codes::REF_QUARANTINED);
    }
}

proptest! {
    #[test]
    fn recomputed_totals_do_not_hide_an_incorrect_egle_year(
        used in 1_u64..100_000, years in 0_u64..500, facility in 0_u64..1000,
    ) {
        let remaining = used * years + used / 3;
        let make = |claimed| format!("{HEADER}\nX,{remaining},{used},{facility},{claimed}\nTOTAL,{remaining},{used},,\n");
        let correct=parse_mi_capacity_table(&make(years)).unwrap();
        prop_assert_eq!(correct.records[0].facility_years,facility);
        let err=parse_mi_capacity_table(&make(years+1)).unwrap_err();
        prop_assert_eq!(err.refusal().unwrap().code,codes::REF_SEMANTIC_DRIFT);
    }
}
