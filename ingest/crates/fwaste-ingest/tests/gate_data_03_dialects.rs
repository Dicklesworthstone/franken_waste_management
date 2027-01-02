//! BD-005 / GATE-DATA-03 tests: ALL 9 ADR-DATA-03 dialect rules proven with a strict-parser
//! failure without the rule and clean handling with the rule, plus fuzz-style robustness checks
//! over mutated defect seeds (zero panics).

use fwaste_ingest::dialects::{
    ClosureYear, CoordStatus, DialectRuleId, GaRawRow, GhgrpWasteMethodRow, NySourceCrs,
    check_indiana_truncation_with_dialect, decode_npri_cp1252, decode_utf16le_no_bom,
    deduplicate_ghgrp_method_rows_e609, encode_utf16le_no_bom, excel_1900_serial_to_date,
    parse_bc_ams_with_dialect, parse_closure_year_with_dialect, parse_ga_with_dialect,
    parse_ny_coord_with_dialect, parse_swis_with_dialect, parse_tx_coord_with_dialect,
    strict_check_indiana_row_count, strict_decode_npri_utf8, strict_naive_ghgrp_sum,
    strict_parse_bc_ams, strict_parse_closure_year, strict_parse_ga_rows, strict_parse_ny_coord,
    strict_parse_swis, strict_parse_tx_coord,
};
use fwaste_ingest::gzip::decompress_gzip_bytes;
use fwaste_ingest::sources::FetchStatus;
use proptest::prelude::*;

#[test]
fn gate_data_03_catalog_has_all_nine_adr_data_03_rules() {
    assert_eq!(DialectRuleId::ALL.len(), 9);
}

#[test]
fn rule_1_swis_utf16le_no_bom_and_shifted_header_after_zip_code() {
    let csv = "SWIS Number,Site Name,ZIP Code,County,Remaining Capacity\r\n\
               33-AA-0001,Badlands Sanitary Landfill,92555,,Riverside,14500000\r\n\
               19-AA-0052,Sunshine Canyon Landfill,91342,,Los Angeles,68000000\r\n";
    let utf16le_no_bom = encode_utf16le_no_bom(csv);
    assert!(!utf16le_no_bom.starts_with(&[0xFF, 0xFE]));

    // Fails strictly without the rule (both UTF-16LE encoding and shifted column count).
    let err =
        strict_parse_swis(&utf16le_no_bom).expect_err("strict parser must reject SWIS fixture");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-254");
    // Even if UTF-8 decoded, shifted header fails strict parser!
    let err_shift = strict_parse_swis(csv.as_bytes())
        .expect_err("strict parser must reject shifted ZIP Code header");
    assert_eq!(err_shift.refusal().unwrap().code_str(), "FWASTE-REF-254");

    // Passes cleanly with ADR-DATA-03 Rule 1.
    let table = parse_swis_with_dialect(&utf16le_no_bom).expect("SWIS dialect must parse cleanly");
    assert!(table.header_shift_repaired);
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.rows[0].get("County").unwrap(), "Riverside");
    assert_eq!(table.rows[0].get("Remaining Capacity").unwrap(), "14500000");
    assert_eq!(table.rows[1].get("County").unwrap(), "Los Angeles");
}

#[test]
fn quoted_swis_splits_only_the_merged_zip_and_reporting_agency() {
    let csv = concat!(
        "Site Name,ZIP Code.Reporting Agency Legal Name,County,Remaining Capacity,\r\n",
        "\"A. \"\"West\"\", LLC\",\"00123\".\"D. C., North\",\"A.B.\",\"13.75\",\r\n",
        "\"Two\nlines\",\"\".\"\",\"South\",\"0\",",
    );
    assert!(strict_parse_swis(csv.as_bytes()).is_err());
    for raw in [
        csv.as_bytes().to_vec(),
        encode_utf16le_no_bom(csv),
        encode_utf16le_no_bom(&format!("\u{feff}{csv}")),
    ] {
        let table = parse_swis_with_dialect(&raw).unwrap();
        assert!(table.header_shift_repaired);
        assert_eq!(table.rows.len(), 2);
        let first = &table.rows[0];
        assert_eq!(first["Site Name"], "A. \"West\", LLC");
        assert_eq!(first["ZIP Code"], "00123");
        assert_eq!(first["Reporting Agency Legal Name"], "D. C., North");
        assert_eq!(first["County"], "A.B.");
        assert_eq!(first["Remaining Capacity"], "13.75");
        assert_eq!(table.rows[1]["Site Name"], "Two\nlines");
        assert_eq!(table.rows[1]["Reporting Agency Legal Name"], "");
        assert_eq!(table.rows[1]["ZIP Code"], "");
        let encoded = serde_json::to_vec(&table).unwrap();
        let decoded: fwaste_ingest::dialects::SwisTable = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, table);
        assert_eq!(serde_json::to_vec(&decoded).unwrap(), encoded);
        let standard = csv
            .replace("Code.Reporting", "Code,Reporting")
            .replace("\".\"", "\",\"");
        let ordinary = parse_swis_with_dialect(standard.as_bytes()).unwrap();
        assert!(!ordinary.header_shift_repaired);
        assert_eq!(ordinary.rows, table.rows);
        assert_eq!(ordinary.headers, table.headers);
    }
}

#[test]
fn swis_rejects_misplaced_separators_and_ambiguous_names_before_materializing_a_row() {
    let header = "Site Name,ZIP Code.Reporting Agency Legal Name,County,";
    let row = "\"Test\",\"00001\".\"Agency\",\"North\",";
    let good = format!("{header}\n{row}\n");
    for bad in [
        format!("{header}\n"),
        format!("{good}{}", row.replace("\".\"", "\",\"")),
        format!("{good}{}", row.replace("\".\"", "\":\"")),
        format!(
            "{good}{}",
            row.replace("\".\"", "\",\"").replacen("\",\"", "\".\"", 1)
        ),
        format!("{good}{}", row.replace("\"North\"", "\"North\".\"West\"")),
        format!("{good}{}", row.replace("\"00001\"", "00001")),
        format!("{good}{row}unexpected"),
        good.replace(".Reporting", ".Other"),
        good.replace("Site Name", "ZIP Code"),
        good.replace("County", "Reporting Agency Legal Name"),
        "ZIP Code,County,county\n00001,A,B".into(),
        "Code,,County\n1,2,3".into(),
        "Remaining Capacity,Remaining Capacity\n123,0".into(),
        "ZIP Code,County\n00001,,A\n00002,B".into(),
        "Site Name,County\nBad\"quote,A".into(),
    ] {
        let err = parse_swis_with_dialect(&encode_utf16le_no_bom(&bad)).unwrap_err();
        assert_eq!(
            err.refusal().unwrap().code_str(),
            "FWASTE-REF-254",
            "{bad:?}"
        );
    }
}

#[test]
fn rule_2_npri_cp1252() {
    // Raw Windows-1252 bytes: "Montréal", "Québec – Enfouissement", smart apostrophe "d’enfouissement", euro "€"
    let raw: &[u8] =
        b"NPRI_ID,City,Notes\n1001,Montr\xE9al,Qu\xE9bec \x96 Site d\x92enfouissement \x80\n";

    // Strict UTF-8 parser fails.
    let err = strict_decode_npri_utf8(raw).expect_err("strict UTF-8 must reject cp1252");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-254");

    // Dialect decodes cleanly.
    let decoded = decode_npri_cp1252(raw).expect("cp1252 dialect decodes");
    assert!(decoded.contains("Montréal"));
    assert!(decoded.contains("Québec \u{2013} Site d\u{2019}enfouissement \u{20AC}"));
}

#[test]
fn rule_3_bc_ams_positive_longitude_and_excel_serial_date() {
    // Vancouver Landfill (Delta, BC): real lon is -123.01, published with missing minus sign + Excel serial 45658 (2025-01-01).
    let err = strict_parse_bc_ams("BC-AMS-101", 49.1044, 123.01, "45658")
        .expect_err("strict parser must reject positive BC lon and Excel serial date");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-903");

    // Verify Lotus 1-2-3 1900 bug boundary as well: serial 1 = 1900-01-01, serial 61 = 1900-03-01, serial 45658 = 2025-01-01.
    assert_eq!(
        excel_1900_serial_to_date(1).unwrap().to_string(),
        "1900-01-01"
    );
    assert_eq!(
        excel_1900_serial_to_date(61).unwrap().to_string(),
        "1900-03-01"
    );
    assert_eq!(
        excel_1900_serial_to_date(45658).unwrap().to_string(),
        "2025-01-01"
    );

    let rec = parse_bc_ams_with_dialect("BC-AMS-101", 49.1044, 123.01, "45658")
        .expect("BC AMS dialect parses cleanly");
    assert!((rec.lon - (-123.01)).abs() < 1e-9);
    assert!(rec.lon_sign_flipped);
    assert_eq!(rec.effective_date, "2025-01-01");
    assert!(rec.date_from_excel_serial);
}

#[test]
fn rule_4_ga_90_0_placeholders_and_duplicate_capacity_rows() {
    let rows = vec![
        GaRawRow {
            permit_id: "044-010D".into(),
            report_year: 2024,
            lat: 90.0,
            lon: 0.0,
            remaining_cy: 5_200_000,
        },
        GaRawRow {
            permit_id: "044-010D".into(),
            report_year: 2024,
            lat: 90.0,
            lon: 0.0,
            remaining_cy: 5_200_000,
        },
        // Conflicting duplicate capacity row for another site -> preserved as contradiction, never summed!
        GaRawRow {
            permit_id: "060-022D".into(),
            report_year: 2024,
            lat: 33.75,
            lon: -84.39,
            remaining_cy: 8_000_000,
        },
        GaRawRow {
            permit_id: "060-022D".into(),
            report_year: 2024,
            lat: 33.75,
            lon: -84.39,
            remaining_cy: 8_450_000,
        },
    ];

    let err =
        strict_parse_ga_rows(&rows).expect_err("strict GA parser must reject (90, 0) & duplicates");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-903");

    let parsed = parse_ga_with_dialect(&rows).expect("GA dialect parses cleanly");
    assert_eq!(parsed.len(), 2);
    assert!(matches!(
        parsed[0].coord,
        CoordStatus::PlaceholderMissing { raw_lat, raw_lon } if (raw_lat - 90.0).abs() < 1e-6 && raw_lon.abs() < 1e-6
    ));
    assert_eq!(parsed[0].identical_duplicates_collapsed, 1);
    assert_eq!(parsed[0].remaining_cy, 5_200_000);
    assert_eq!(parsed[1].remaining_cy, 8_000_000);
    assert_eq!(parsed[1].conflicting_values, vec![8_450_000]);
}

#[test]
fn rule_5_tx_two_dp_coordinates() {
    let err = strict_parse_tx_coord("30.25", "-97.74")
        .expect_err("strict sub-100m matcher must reject 2-dp TX coords");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-903");

    let tx = parse_tx_coord_with_dialect("30.25", "-97.74")
        .expect("TX 2-dp dialect admits with uncertainty");
    assert!(tx.quantized_two_dp);
    assert_eq!(tx.lat_decimal_places, 2);
    assert_eq!(tx.lon_decimal_places, 2);
    assert!(tx.horizontal_uncertainty_m >= 750);
}

#[test]
fn rule_6_ny_mixed_crs_wgs84_and_utm18n() {
    // Mixed file: row 1 is WGS84 (Albany, NY), row 2 is UTM 18N EPSG:26918 (Empire State Bldg ~ 40.7484, -73.9857).
    let err = strict_parse_ny_coord(585_628.0, 4_511_322.0)
        .expect_err("strict WGS84 parser must reject UTM 18N NY coordinates");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-903");

    let wgs = parse_ny_coord_with_dialect(42.6526, -73.7562).expect("WGS84 NY row");
    assert_eq!(wgs.detected_crs, NySourceCrs::Wgs84DecimalDegrees);

    let utm = parse_ny_coord_with_dialect(585_628.0, 4_511_322.0).expect("UTM 18N NY row");
    assert_eq!(utm.detected_crs, NySourceCrs::Utm18nEpsg26918);
    assert!((utm.lat - 40.7484).abs() < 0.005, "got lat {}", utm.lat);
    assert!((utm.lon - (-73.9857)).abs() < 0.005, "got lon {}", utm.lon);
}

#[test]
fn rule_7_closure_years_3660_4158_4820() {
    for raw in ["3660", "4158", "4820"] {
        let err = strict_parse_closure_year(raw)
            .expect_err("strict calendar-year parser must reject extrapolated closure year");
        assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-257");

        let got =
            parse_closure_year_with_dialect(raw).expect("closure-year dialect classifies sentinel");
        let want: u16 = raw.parse().unwrap();
        assert_eq!(got, ClosureYear::ExtrapolatedSentinel { raw_year: want });
    }
    assert_eq!(
        parse_closure_year_with_dialect("2042").unwrap(),
        ClosureYear::PlausibleCalendarYear { year: 2042 }
    );
}

#[test]
fn rule_8_indiana_60000_row_truncation_check() {
    // Strict reader falsely marks 60,000 rows as Admitted!
    assert_eq!(
        strict_check_indiana_row_count(60_000),
        FetchStatus::Admitted
    );

    // Dialect refuses with FWASTE-REF-256 (IncompleteExport, never complete or absent).
    let err = check_indiana_truncation_with_dialect(60_000)
        .expect_err("60,000-row Indiana export must be refused as truncated");
    let r = err.refusal().unwrap();
    assert_eq!(r.code_str(), "FWASTE-REF-256");
    assert_eq!(r.exit().code(), 5);

    // Non-cap row count passes.
    assert_eq!(
        check_indiana_truncation_with_dialect(59_999).unwrap(),
        FetchStatus::Admitted
    );
}

#[test]
fn rule_9_ghgrp_duplicate_method_rows_e609() {
    let rows = vec![
        GhgrpWasteMethodRow {
            facility_id: "1001234".into(),
            reporting_year: 2023,
            method: "HH-4".into(),
            waste_disposed_t: 448_000,
        },
        GhgrpWasteMethodRow {
            facility_id: "1001234".into(),
            reporting_year: 2023,
            method: "HH-1".into(),
            waste_disposed_t: 450_000,
        },
        GhgrpWasteMethodRow {
            facility_id: "1009999".into(),
            reporting_year: 2023,
            method: "HH-2".into(),
            waste_disposed_t: 120_000,
        },
    ];

    // Naive aggregator double-counts facility 1001234 (448k + 450k = 898k)!
    let naive = strict_naive_ghgrp_sum(&rows);
    assert_eq!(naive[&("1001234".into(), 2023)], 898_000);

    // E609 dialect picks canonical HH-1 without double-counting and records HH-4 + disagreement!
    let deduped = deduplicate_ghgrp_method_rows_e609(&rows);
    assert_eq!(deduped.len(), 2);
    assert_eq!(deduped[0].facility_id, "1001234");
    assert_eq!(deduped[0].chosen_method, "HH-1");
    assert_eq!(deduped[0].waste_disposed_t, 450_000);
    assert_eq!(
        deduped[0].duplicate_method_rows,
        vec![("HH-4".into(), 448_000)]
    );
    assert!(deduped[0].methods_disagreed);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Fuzz-style panic freedom across dialect & gzip decoders on arbitrary/mutated byte streams.
    #[test]
    fn fuzz_decoders_never_panic_on_arbitrary_bytes(data in prop::collection::vec(any::<u8>(), 0..256)) {
        let _ = decode_utf16le_no_bom(&data);
        let _ = parse_swis_with_dialect(&data);
        let _ = decode_npri_cp1252(&data);
        let _ = decompress_gzip_bytes(&data);
    }

    #[test]
    fn fuzz_closure_year_and_coords_never_panic(raw in ".*") {
        let _ = parse_closure_year_with_dialect(&raw);
        let _ = parse_tx_coord_with_dialect(&raw, &raw);
    }
}
