//! BD-004 & BD-006b tests: endpoint and semantic sentinels, all 6 GATE-DATA-04 planted drifts,
//! quarantine task creation, transport failure never read as absence (REF-256), schema drift (REF-254),
//! semantic drift (REF-257), and INV-TWIN-8 proptest.

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::mirror::{MirrorStore, SnapshotInput};
use fwaste_ingest::sentinel::{
    FetchObservation, SentinelSpec, TabularPage, evaluate_sentinel, gate_data_04_fixtures,
};
use fwaste_ingest::sources::{FetchStatus, KnownAtCut, LicenceTier};
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let base = std::env::var_os("CARGO_TARGET_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("fwaste-bd004-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn gate_data_04_all_six_planted_drifts_reach_exact_status_and_refusal() {
    let fixtures = gate_data_04_fixtures();
    assert_eq!(fixtures.len(), 6, "GATE-DATA-04 specifies 6 planted drifts");

    for fix in &fixtures {
        let verdict = evaluate_sentinel(&fix.spec, &fix.observation);
        assert_eq!(
            verdict.status, fix.expected_status,
            "fixture {:?} wrong status (findings={:?}, contradictions={:?})",
            fix.name, verdict.findings, verdict.contradiction_notes
        );
        assert_eq!(
            verdict.refusal_code.as_deref(),
            fix.expected_refusal_code,
            "fixture {:?} wrong refusal code",
            fix.name
        );

        // Legitimate expansion and authentic negative must NEVER be quarantined and MUST carry contradiction notes.
        if verdict.status == FetchStatus::ValidButContradictory {
            assert!(!verdict.should_quarantine);
            assert!(verdict.refusal().is_none());
            assert!(
                !verdict.contradiction_notes.is_empty(),
                "fixture {:?} must surface contradiction notes",
                fix.name
            );
        }
    }
}

#[test]
fn transport_failure_http_500_never_reads_as_absence_and_opens_quarantine_task() {
    let tmp = TempDir::new("http500");
    let store = MirrorStore::open(tmp.path()).expect("open store");

    let spec = SentinelSpec {
        source: "epa.envirofacts_hh".into(),
        sentinel_version: "v1".into(),
        expected_headers: vec!["facility_id".into(), "ch4".into()],
        min_rows: 1,
        baseline_max_rows: 2000,
        truncation_row_cap: None,
        expected_unit: None,
        expected_basis: None,
        primary_key_cols: vec![0],
        numeric_cols: vec![1],
        control_total_col: None,
        baseline_total_min: None,
        baseline_total_max: None,
        coord_cols: None,
        allow_legitimate_expansion: true,
        authentic_negative_col: None,
    };

    let verdict = evaluate_sentinel(
        &spec,
        &FetchObservation::TransportError {
            http_status: Some(500),
            reason: "Envirofacts HTTP 500 Internal Server Error (P02 incident)".into(),
        },
    );
    assert_eq!(verdict.status, FetchStatus::FetchFailed);
    assert!(!verdict.should_quarantine);
    let r = verdict.refusal().expect("FetchFailed produces REF-256");
    assert_eq!(r.code_str(), "FWASTE-REF-256");
    assert_eq!(r.exit().code(), 5);
    let env = r.envelope("source status", "2026-12-02");
    assert!(
        env.next_actions[0]
            .argv
            .contains(&"epa.envirofacts_hh".to_string())
    );

    // Record the failed snapshot in MirrorStore; verify it opens a task and reading refuses with REF-256.
    store
        .put_snapshot(
            &SnapshotInput {
                source: "epa.envirofacts_hh".into(),
                url: "https://data.epa.gov/efservice/hh_ann_waste_disposal_qty/CSV".into(),
                retrieval_time: "2026-12-01T15:00:00Z".into(),
                http_status: Some(500),
                headers: BTreeMap::new(),
                tier: LicenceTier::T1,
                rights_ref: "rights:epa.ghgrp_hh_tt@ry2023".into(),
                parser_version: "envirofacts-v1".into(),
                valid_from: Date::parse("2026-12-01").unwrap(),
                known_from: TxTime::parse("2026-12-01T15:00:00Z").unwrap(),
                status: verdict.status,
                provenance: None,
                baseline_immutable: false,
                quarantine_detail: Some(verdict.findings.join("; ")),
            },
            b"<html>500 Internal Server Error</html>",
        )
        .expect("record failed fetch snapshot");

    let cut = KnownAtCut::parse("2026-12-01T15:00:00Z").unwrap();
    let tasks = store.quarantine_tasks_at(cut).expect("list tasks");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].status, FetchStatus::FetchFailed);

    let read_err = store
        .read_latest_at("epa.envirofacts_hh", cut)
        .expect_err("reading FetchFailed snapshot must refuse with REF-256");
    assert_eq!(read_err.refusal().unwrap().code_str(), "FWASTE-REF-256");
    assert_eq!(read_err.refusal().unwrap().exit().code(), 5);
}

#[test]
fn planted_schema_drift_quarantined_with_ref_254_and_semantic_drift_with_ref_257() {
    let tmp = TempDir::new("quarantine");
    let store = MirrorStore::open(tmp.path()).expect("open store");

    let spec = SentinelSpec {
        source: "ca.swis".into(),
        sentinel_version: "swis-v1".into(),
        expected_headers: vec!["swis_id".into(), "remaining_cy".into()],
        min_rows: 1,
        baseline_max_rows: 500,
        truncation_row_cap: None,
        expected_unit: Some("cubic_yards".into()),
        expected_basis: Some("in_place_volume".into()),
        primary_key_cols: vec![0],
        numeric_cols: vec![1],
        control_total_col: None,
        baseline_total_min: None,
        baseline_total_max: None,
        coord_cols: None,
        allow_legitimate_expansion: true,
        authentic_negative_col: None,
    };

    // Planted header schema drift -> ParserIncompatible -> FWASTE-REF-254 (exit 4)
    let drift_verdict = evaluate_sentinel(
        &spec,
        &FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: vec!["swis_id".into(), "unexpected_renamed_col".into()],
                unit_declaration: Some("cubic_yards".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: vec![vec!["33-AA-0001".into(), "100000".into()]],
            }],
        },
    );
    assert_eq!(drift_verdict.status, FetchStatus::ParserIncompatible);
    assert!(drift_verdict.should_quarantine);
    let r254 = drift_verdict.refusal().unwrap();
    assert_eq!(r254.code_str(), "FWASTE-REF-254");
    assert_eq!(r254.exit().code(), 4);
    assert_eq!(
        r254.next().argv,
        vec!["fwaste", "field", "quarantine", "show"]
    );

    store
        .put_snapshot(
            &SnapshotInput {
                source: "ca.swis".into(),
                url: "https://www2.calrecycle.ca.gov/swis/export".into(),
                retrieval_time: "2026-12-01T16:00:00Z".into(),
                http_status: Some(200),
                headers: BTreeMap::new(),
                tier: LicenceTier::T3,
                rights_ref: "rights:ca.swis@weekly".into(),
                parser_version: "swis-v1".into(),
                valid_from: Date::parse("2026-12-01").unwrap(),
                known_from: TxTime::parse("2026-12-01T16:00:00Z").unwrap(),
                status: drift_verdict.status,
                provenance: None,
                baseline_immutable: false,
                quarantine_detail: Some(drift_verdict.findings.join("; ")),
            },
            b"swis_id,unexpected_renamed_col\n33-AA-0001,100000\n",
        )
        .expect("store quarantined snapshot");

    let cut = KnownAtCut::parse("2026-12-01T16:00:00Z").unwrap();
    let err254 = store
        .read_latest_at("ca.swis", cut)
        .expect_err("quarantined snapshot must refuse with REF-254");
    assert_eq!(err254.refusal().unwrap().code_str(), "FWASTE-REF-254");

    // Duplicate primary key -> SemanticChange -> FWASTE-REF-257 (exit 4, next `fwaste source drift ca.swis`)
    let dup_verdict = evaluate_sentinel(
        &spec,
        &FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: vec!["swis_id".into(), "remaining_cy".into()],
                unit_declaration: Some("cubic_yards".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: vec![
                    vec!["33-AA-0001".into(), "100000".into()],
                    vec!["33-AA-0001".into(), "120000".into()],
                ],
            }],
        },
    );
    assert_eq!(dup_verdict.status, FetchStatus::SemanticChange);
    assert!(dup_verdict.should_quarantine);
    let r257 = dup_verdict.refusal().unwrap();
    assert_eq!(r257.code_str(), "FWASTE-REF-257");
    assert_eq!(r257.exit().code(), 4);
    assert_eq!(
        r257.next().argv,
        vec!["fwaste", "source", "drift", "ca.swis"]
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// INV-TWIN-8: For EVERY non-readable FetchStatus, reading from MirrorStore ALWAYS returns a typed refusal
    /// (REF-256 / REF-254 / REF-257) and NEVER returns empty payload or absence.
    #[test]
    fn prop_inv_twin_8_non_admitted_status_never_reads_as_absence(
        status_idx in 0usize..6,
        payload in prop::collection::vec(any::<u8>(), 0..32),
    ) {
        let all = [
            FetchStatus::FetchFailed,
            FetchStatus::IncompleteExport,
            FetchStatus::ParserIncompatible,
            FetchStatus::SemanticChange,
            FetchStatus::ValidButContradictory,
            FetchStatus::Admitted,
        ];
        let status = all[status_idx];
        let tmp = TempDir::new("prop-twin8");
        let store = MirrorStore::open(tmp.path()).expect("open store");
        let known = "2026-12-01T10:00:00Z";
        store
            .put_snapshot(
                &SnapshotInput {
                    source: "prop.twin8".into(),
                    url: "https://example.org/prop".into(),
                    retrieval_time: known.into(),
                    http_status: Some(200),
                    headers: BTreeMap::new(),
                    tier: LicenceTier::T1,
                    rights_ref: "rights:epa.ghgrp_hh_tt@ry2023".into(),
                    parser_version: "p1".into(),
                    valid_from: Date::parse("2026-12-01").unwrap(),
                    known_from: TxTime::parse(known).unwrap(),
                    status,
                    provenance: None,
                    baseline_immutable: false,
                    quarantine_detail: None,
                },
                &payload,
            )
            .expect("put snapshot");

        let cut = KnownAtCut::parse(known).unwrap();
        let res = store.read_latest_at("prop.twin8", cut);
        if status.is_readable() {
            let (snap, got) = res.expect("readable status must return payload");
            prop_assert_eq!(snap.status, status);
            prop_assert_eq!(got, payload);
        } else {
            let err = res.expect_err("non-readable status MUST refuse (INV-TWIN-8)");
            let code = err.refusal().expect("must be typed refusal").code_str();
            let want = match status {
                FetchStatus::FetchFailed | FetchStatus::IncompleteExport => "FWASTE-REF-256",
                FetchStatus::ParserIncompatible => "FWASTE-REF-254",
                FetchStatus::SemanticChange => "FWASTE-REF-257",
                _ => unreachable!(),
            };
            prop_assert_eq!(code, want);
        }
    }
}

#[test]
fn fresh_eyes_sentinel_oob_index_and_floor_collapse_with_negative_row() {
    use fwaste_ingest::dialects::{
        GhgrpWasteMethodRow, deduplicate_ghgrp_method_rows_e609, strict_parse_tx_coord,
    };
    use fwaste_ingest::sentinel::{
        FetchObservation, SentinelSpec, SubmissionProvenance, TabularPage,
        check_independent_validation, evaluate_sentinel,
    };

    // 1. Out-of-bounds spec index must return ParserIncompatible, NEVER panic!
    let oob_spec = SentinelSpec {
        source: "bad.spec".into(),
        sentinel_version: "v1".into(),
        expected_headers: vec!["id".into(), "val".into()],
        min_rows: 1,
        baseline_max_rows: 10,
        truncation_row_cap: None,
        expected_unit: None,
        expected_basis: None,
        primary_key_cols: vec![0],
        numeric_cols: vec![99], // out of bounds!
        control_total_col: None,
        baseline_total_min: None,
        baseline_total_max: None,
        coord_cols: None,
        allow_legitimate_expansion: false,
        authentic_negative_col: None,
    };
    let verdict = evaluate_sentinel(
        &oob_spec,
        &FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: vec!["id".into(), "val".into()],
                unit_declaration: None,
                basis_declaration: None,
                rows: vec![vec!["1".into(), "42".into()]],
            }],
        },
    );
    assert_eq!(verdict.status, FetchStatus::ParserIncompatible);

    // 2. Massive floor collapse MUST STILL trigger SemanticChange even if one row is slightly negative!
    let floor_spec = SentinelSpec {
        source: "floor.check".into(),
        sentinel_version: "v1".into(),
        expected_headers: vec!["id".into(), "cap".into()],
        min_rows: 2,
        baseline_max_rows: 100,
        truncation_row_cap: None,
        expected_unit: None,
        expected_basis: None,
        primary_key_cols: vec![0],
        numeric_cols: vec![1],
        control_total_col: Some(1),
        baseline_total_min: Some(1_000_000),
        baseline_total_max: Some(10_000_000),
        coord_cols: None,
        allow_legitimate_expansion: true,
        authentic_negative_col: Some(1),
    };
    let collapse = evaluate_sentinel(
        &floor_spec,
        &FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: vec!["id".into(), "cap".into()],
                unit_declaration: None,
                basis_declaration: None,
                rows: vec![
                    vec!["S1".into(), "-10".into()],
                    vec!["S2".into(), "50".into()],
                ],
            }],
        },
    );
    assert_eq!(
        collapse.status,
        FetchStatus::SemanticChange,
        "one small negative row must not mask a 1M -> 40 floor collapse"
    );

    // 3. Empty provenance fields rejected cleanly.
    assert!(
        check_independent_validation(
            &SubmissionProvenance {
                source_id: "a".into(),
                reporter_id: "".into(),
                submission_id: "s".into(),
            },
            &SubmissionProvenance {
                source_id: "b".into(),
                reporter_id: "r".into(),
                submission_id: "s2".into(),
            }
        )
        .is_err()
    );

    // 4. strict_parse_tx_coord rejects NaN/out-of-state/scientific notation.
    assert!(strict_parse_tx_coord("NaN.1234", "-97.1234").is_err());
    assert!(strict_parse_tx_coord("99.1234", "-97.1234").is_err());
    assert!(strict_parse_tx_coord("30.25e0", "-97.7400").is_err());

    // 5. GHGRP E609 deduplication is permutation-invariant even when same method appears twice.
    let rows_a = vec![
        GhgrpWasteMethodRow {
            facility_id: "F1".into(),
            reporting_year: 2023,
            method: "HH-1".into(),
            waste_disposed_t: 200,
        },
        GhgrpWasteMethodRow {
            facility_id: "F1".into(),
            reporting_year: 2023,
            method: "HH-1".into(),
            waste_disposed_t: 100,
        },
    ];
    let rows_b = vec![rows_a[1].clone(), rows_a[0].clone()];
    assert_eq!(
        deduplicate_ghgrp_method_rows_e609(&rows_a),
        deduplicate_ghgrp_method_rows_e609(&rows_b)
    );
}
