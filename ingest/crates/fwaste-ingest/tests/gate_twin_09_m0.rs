//! BD-003 / GATE-TWIN-09 (M0 arm) tests: release-level and theme-level `DatasetRights`,
//! FWASTE-REF-250 / FWASTE-REF-252 refusals, ODbL commercial permission + share-alike obligation
//! propagation, Overture Places vs Transportation routing, Microsoft CDLA-2.0 vs archived ODbL,
//! store-wide `lint_store`, OPEN-TWIN-4 column guard, and INV-TWIN-5 proptest.

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::licence::{
    AttributionReq, DatasetRights, DerivativeObligation, IntendedUse, LicenceId, ObligationSet,
    RightState, RightsRegistry, ServiceRoute, evaluate_use, guard_open_twin_4_column, lint_store,
};
use fwaste_ingest::mirror::{MirrorStore, SnapshotInput};
use fwaste_ingest::sources::{FetchStatus, KnownAtCut, LicenceTier};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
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
        let dir = base.join(format!("fwaste-bd003-{tag}-{}-{n}", std::process::id()));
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
fn gate_twin_09_overture_places_vs_transportation_take_different_routes() {
    let reg = RightsRegistry::builtin_m0();
    let places = reg.get("rights:overture.places@2026-10").unwrap();
    let transport = reg.get("rights:overture.transportation@2026-10").unwrap();

    // Overture Places: CDLA-2.0 / permissive -> StandardPermissive, NO ODbL share-alike.
    let places_ob = evaluate_use(places, "overture.places", IntendedUse::CommercialInternal)
        .expect("Overture Places admitted for commercial internal");
    assert_eq!(places_ob.route, ServiceRoute::StandardPermissive);
    assert!(!places_ob.share_alike_odbl);
    assert!(!places_ob.attributions.is_empty());

    // Overture Transportation: ODbL -> commercial IS PERMITTED (never treated as noncommercial!),
    // routed to isolated open-road service with share-alike + OPEN-GEO-1 flag + attribution.
    let trans_ob = evaluate_use(
        transport,
        "overture.transportation",
        IntendedUse::CommercialInternal,
    )
    .expect("ODbL permits commercial use (ADR-TWIN-11)");
    assert_eq!(trans_ob.route, ServiceRoute::IsolatedOpenRoadOdbl);
    assert!(trans_ob.share_alike_odbl);
    assert!(trans_ob.open_geo_1_review_required);
    assert!(!trans_ob.attributions.is_empty());

    // Distinct service routes proved.
    assert_ne!(places_ob.route, trans_ob.route);
}

#[test]
fn gate_twin_09_microsoft_releases_keep_their_own_licence() {
    let reg = RightsRegistry::builtin_m0();
    let current = reg
        .get("rights:ms.global_ml_building_footprints@current-cdla2")
        .unwrap();
    let archive = reg
        .get("rights:ms.building_footprints@archive-odbl")
        .unwrap();

    assert_eq!(current.licence, LicenceId::CdlaPermissive2);
    assert_eq!(archive.licence, LicenceId::Odbl);

    let cur_ob = evaluate_use(
        current,
        "ms.global_ml_building_footprints",
        IntendedUse::RedistributeDerivedDatabase,
    )
    .expect("CDLA-2.0 current release admitted");
    assert!(!cur_ob.share_alike_odbl);
    assert_eq!(cur_ob.route, ServiceRoute::StandardPermissive);

    let alias = evaluate_use(
        archive,
        "ms.building_footprints_archive",
        IntendedUse::RedistributeDerivedDatabase,
    )
    .expect_err("an unregistered alias cannot borrow the archive grant");
    assert_eq!(alias.refusal().unwrap().code_str(), "FWASTE-REF-250");
    let arc_ob = evaluate_use(
        archive,
        "ms.building_footprints",
        IntendedUse::RedistributeDerivedDatabase,
    )
    .expect("archived ODbL release admitted with share-alike obligations");
    assert!(arc_ob.share_alike_odbl);
    assert_eq!(arc_ob.route, ServiceRoute::IsolatedOpenRoadOdbl);
}

#[test]
fn gate_twin_09_odbl_derived_output_dropping_obligations_refused_with_ref_250() {
    let reg = RightsRegistry::builtin_m0();
    let transport = reg.get("rights:overture.transportation@2026-10").unwrap();
    let required = evaluate_use(
        transport,
        "overture.transportation",
        IntendedUse::RedistributeDerivedDatabase,
    )
    .unwrap();

    // Preserving all obligations passes.
    required
        .verify_propagated(
            &required,
            "overture.transportation",
            IntendedUse::RedistributeDerivedDatabase,
        )
        .expect("complete obligations pass");

    // Dropping share-alike fails with FWASTE-REF-250 (exit 7, runnable next action).
    let mut dropped_sa = required.clone();
    dropped_sa.share_alike_odbl = false;
    let err = required
        .verify_propagated(
            &dropped_sa,
            "overture.transportation",
            IntendedUse::RedistributeDerivedDatabase,
        )
        .expect_err("dropping ODbL share-alike must raise REF-250");
    let r = err.refusal().expect("typed refusal");
    assert_eq!(r.code_str(), "FWASTE-REF-250");
    assert_eq!(r.exit().code(), 7);
    let env = r.envelope("source rights", "2026-12-02");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-250");
    assert!(
        env.next_actions[0]
            .argv
            .contains(&"overture.transportation".to_string())
    );
    assert!(
        env.next_actions[0]
            .argv
            .contains(&"redistribute_derived_database".to_string())
    );

    // Dropping attribution also fails with FWASTE-REF-250.
    let mut dropped_attr = required.clone();
    dropped_attr.attributions.clear();
    let err2 = required
        .verify_propagated(
            &dropped_attr,
            "overture.transportation",
            IntendedUse::RedistributeDerivedDatabase,
        )
        .expect_err("dropping attribution must raise REF-250");
    assert_eq!(err2.refusal().unwrap().code_str(), "FWASTE-REF-250");
}

#[test]
fn ref_252_eip_ry2024_t3_isolated_refused_in_t1_lane_admitted_in_t3_lane() {
    let reg = RightsRegistry::builtin_m0();
    let eip = reg.get("rights:eip.ghgrp_ry2024@foia-2026").unwrap();

    // T1 lane request -> FWASTE-REF-252 (exit 7, next `fwaste source rights eip.ghgrp_ry2024`).
    let err = evaluate_use(eip, "eip.ghgrp_ry2024", IntendedUse::InternalT1Lane)
        .expect_err("T3 isolated FOIA copy in T1 lane must raise REF-252");
    let r = err.refusal().expect("typed refusal");
    assert_eq!(r.code_str(), "FWASTE-REF-252");
    assert_eq!(r.exit().code(), 7);
    let env = r.envelope("source rights", "2026-12-02");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-252");
    assert!(
        env.next_actions[0]
            .argv
            .contains(&"eip.ghgrp_ry2024".to_string())
    );

    // Isolated T3 lane request -> admitted!
    let ob = evaluate_use(eip, "eip.ghgrp_ry2024", IntendedUse::InternalT3IsolatedLane)
        .expect("EIP RY2024 admitted in isolated T3 lane");
    assert_eq!(ob.route, ServiceRoute::IsolatedT3Lane);
}

#[test]
fn ref_250_private_rates_and_unresolved_holding_state_and_open_twin_4() {
    let reg = RightsRegistry::builtin_m0();

    // Private rate series stays private even when aggregated (ADR-TWIN-11).
    let priv_rates = reg.get("rights:tenant.private_rates@v1").unwrap();
    let agg_err = evaluate_use(
        priv_rates,
        "tenant.private_rates",
        IntendedUse::AggregateExternalExport,
    )
    .expect_err("tenant_confidential aggregate export must be refused");
    assert_eq!(agg_err.refusal().unwrap().code_str(), "FWASTE-REF-250");
    assert_eq!(agg_err.refusal().unwrap().exit().code(), 7);

    // Conservative RightsUnresolved holding state never admits.
    let unresolved = reg.get("rights:unresolved.pending_review@draft").unwrap();
    let unres_err = evaluate_use(
        unresolved,
        "unresolved.pending_review",
        IntendedUse::CommercialInternal,
    )
    .expect_err("RightsUnresolved must refuse with REF-250");
    assert_eq!(unres_err.refusal().unwrap().code_str(), "FWASTE-REF-250");
    assert!(
        unres_err
            .refusal()
            .unwrap()
            .cause
            .contains("RightsUnresolved")
    );

    // OPEN-TWIN-4: lndfil_surface_containing_wste is refused (unit unknown; not used).
    let open4_err = guard_open_twin_4_column("lndfil_surface_containing_wste", "epa.ghgrp_hh")
        .expect_err("OPEN-TWIN-4 column must be blocked");
    assert_eq!(open4_err.refusal().unwrap().code_str(), "FWASTE-REF-257");
}

#[test]
fn lint_store_scans_every_snapshot_and_catches_t3_in_t1_and_unresolved() {
    let tmp = TempDir::new("lint-store");
    let store = MirrorStore::open(tmp.path()).expect("open store");
    let reg = RightsRegistry::builtin_m0();

    let put = |source: &str, tier: LicenceTier, rights_ref: &str, known: &str| {
        store
            .put_snapshot(
                &SnapshotInput {
                    source: source.into(),
                    url: format!("https://example.org/{source}"),
                    retrieval_time: known.into(),
                    http_status: Some(200),
                    headers: BTreeMap::new(),
                    tier,
                    rights_ref: rights_ref.into(),
                    parser_version: "p1".into(),
                    valid_from: Date::parse("2026-12-01").unwrap(),
                    known_from: TxTime::parse(known).unwrap(),
                    status: FetchStatus::Admitted,
                    provenance: None,
                    baseline_immutable: false,
                    quarantine_detail: None,
                },
                source.as_bytes(),
            )
            .expect("put snapshot")
    };

    put(
        "epa.ghgrp_hh_tt",
        LicenceTier::T1,
        "rights:epa.ghgrp_hh_tt@ry2023",
        "2026-12-01T10:00:00Z",
    );
    let cut1 = KnownAtCut::parse("2026-12-01T10:00:00Z").unwrap();
    let clean = lint_store(&store, &reg, cut1, Some(IntendedUse::InternalT1Lane)).unwrap();
    assert!(clean.ok(), "clean T1 store must pass lint");
    assert_eq!(clean.snapshots_checked, 1);

    // Add EIP RY2024 T3 isolated copy and unresolved release -> T1 lint MUST flag both!
    put(
        "eip.ghgrp_ry2024",
        LicenceTier::T3,
        "rights:eip.ghgrp_ry2024@foia-2026",
        "2026-12-01T10:05:00Z",
    );
    put(
        "unresolved.pending_review",
        LicenceTier::T3,
        "rights:unresolved.pending_review@draft",
        "2026-12-01T10:06:00Z",
    );
    let cut2 = KnownAtCut::parse("2026-12-01T10:06:00Z").unwrap();
    let dirty = lint_store(&store, &reg, cut2, Some(IntendedUse::InternalT1Lane)).unwrap();
    assert!(!dirty.ok());
    assert_eq!(dirty.findings.len(), 2);
    assert!(dirty.findings.iter().any(|f| f.code == "FWASTE-REF-252"));
    assert!(
        dirty
            .findings
            .iter()
            .any(|f| f.code == "FWASTE-REF-250" && f.detail.contains("RightsUnresolved"))
    );

    // A later correct release neither excuses a foreign grant nor changes
    // what the reader saw before it. Same display tier, distinct sources.
    put(
        "epa.lmop",
        LicenceTier::T1,
        "rights:epa.ghgrp_hh_tt@ry2023",
        "2026-12-01T10:07:00Z",
    );
    put(
        "epa.lmop",
        LicenceTier::T1,
        "rights:epa.lmop@2024-09",
        "2026-12-01T10:08:00Z",
    );
    for intended in [None, Some(IntendedUse::InternalT1Lane)] {
        for (time, n, crossed) in [("10:06:59", 3, 0), ("10:07:00", 4, 1), ("10:08:00", 5, 1)] {
            let cut = KnownAtCut::parse(&format!("2026-12-01T{time}Z")).unwrap();
            let report = lint_store(&store, &reg, cut, intended).unwrap();
            assert_eq!(report.snapshots_checked, n);
            let findings: Vec<_> = report
                .findings
                .iter()
                .filter(|f| f.source == "epa.lmop")
                .collect();
            assert_eq!(findings.len(), crossed);
            for finding in findings {
                assert_eq!(finding.code, "FWASTE-REF-250");
                assert_eq!(finding.rights_ref, "rights:epa.ghgrp_hh_tt@ry2023");
                assert!(finding.detail.contains("epa.lmop"));
            }
        }
    }
    assert_eq!(
        lint_store(&store, &reg, cut1, Some(IntendedUse::InternalT1Lane)).unwrap(),
        clean
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// INV-TWIN-5: Obligations are monotone under `union`, and dropping ANY required obligation from a derived
    /// output is always caught with FWASTE-REF-250.
    #[test]
    fn prop_inv_twin_5_obligations_never_vanish(
        has_attr_a in any::<bool>(),
        has_attr_b in any::<bool>(),
        odbl_a in any::<bool>(),
        odbl_b in any::<bool>(),
        priv_a in any::<bool>(),
        priv_b in any::<bool>(),
    ) {
        let make = |has_attr: bool, odbl: bool, priv_flag: bool, tag: &str| {
            let mut attributions = BTreeSet::new();
            if has_attr {
                attributions.insert(format!("Attribution {tag}"));
            }
            ObligationSet {
                route: if odbl { ServiceRoute::IsolatedOpenRoadOdbl } else { ServiceRoute::StandardPermissive },
                attributions,
                share_alike_odbl: odbl,
                open_geo_1_review_required: odbl,
                tenant_confidential: priv_flag,
                t3_isolated_lane: false,
            }
        };
        let a = make(has_attr_a, odbl_a, priv_a, "A");
        let b = make(has_attr_b, odbl_b, priv_b, "B");
        let joined = a.union(&b);

        // Joined output satisfies BOTH input obligation sets.
        prop_assert!(a.verify_propagated(&joined, "src.a", IntendedUse::RedistributeDerivedDatabase).is_ok());
        prop_assert!(b.verify_propagated(&joined, "src.b", IntendedUse::RedistributeDerivedDatabase).is_ok());

        // Planted violation: stripping share_alike when required MUST fail with FWASTE-REF-250!
        if joined.share_alike_odbl {
            let mut stripped = joined.clone();
            stripped.share_alike_odbl = false;
            let err = joined.verify_propagated(&stripped, "src.joined", IntendedUse::RedistributeDerivedDatabase)
                .expect_err("planted share-alike drop must be caught");
            prop_assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-250");
        }

        // Planted violation: stripping tenant_confidential when required MUST fail with FWASTE-REF-250!
        if joined.tenant_confidential {
            let mut stripped = joined.clone();
            stripped.tenant_confidential = false;
            let err = joined.verify_propagated(&stripped, "src.joined", IntendedUse::ExternalExport)
                .expect_err("planted confidentiality drop must be caught");
            prop_assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-250");
        }
    }

    /// INV-TWIN-5: `RightsUnresolved` on any field ALWAYS refuses admission regardless of display tier.
    #[test]
    fn prop_inv_twin_5_unresolved_never_admits(tier_idx in 0usize..4) {
        let tiers = [LicenceTier::T1, LicenceTier::T2, LicenceTier::T3, LicenceTier::T4];
        let r = DatasetRights {
            rights_ref: "rights:prop.src@unresolved".into(),
            release: "prop-rel".into(),
            theme: None,
            licence: LicenceId::OpenGovernment,
            tier_summary: tiers[tier_idx],
            t3_isolated_lane: false,
            attribution: AttributionReq::None,
            redistribution: RightState::RightsUnresolved,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::Permitted,
        };
        let err = evaluate_use(&r, "prop.src", IntendedUse::CommercialInternal)
            .expect_err("RightsUnresolved must refuse");
        prop_assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-250");
    }
}

#[test]
fn fresh_eyes_licence_t3_never_lost_under_odbl_union_and_no_tier_summary_bypass() {
    let reg = RightsRegistry::builtin_m0();

    // 1. Joining a T3-isolated dataset (EIP FOIA) with an ODbL dataset (Overture Transportation) MUST preserve
    //    `t3_isolated_lane = true` alongside ODbL share-alike, and dropping it MUST trigger FWASTE-REF-252!
    let t3 = reg.get("rights:eip.ghgrp_ry2024@foia-2026").unwrap();
    let odbl = reg.get("rights:overture.transportation@2026-10").unwrap();
    let o_t3 = evaluate_use(t3, "eip.ghgrp_ry2024", IntendedUse::InternalT3IsolatedLane).unwrap();
    let o_odbl = evaluate_use(
        odbl,
        "overture.transportation",
        IntendedUse::CommercialInternal,
    )
    .unwrap();
    let joined = o_t3.union(&o_odbl);
    assert!(joined.t3_isolated_lane);
    assert!(joined.share_alike_odbl);
    let mut dropped_t3 = joined.clone();
    dropped_t3.t3_isolated_lane = false;
    let err = joined
        .verify_propagated(
            &dropped_t3,
            "joined.src",
            IntendedUse::InternalT3IsolatedLane,
        )
        .expect_err("dropping t3_isolated_lane must refuse");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-252");

    // 2. Policy-bypass guard: a CommercialRestricted dataset mislabeled as T3 (with no access_contract) MUST still
    //    be refused for InternalT1Lane by its rights fields (never gated by tier_summary alone).
    let disguised = DatasetRights {
        rights_ref: "rights:paid.disguised@v1".into(),
        release: "paid-disguised".into(),
        theme: None,
        licence: LicenceId::CommercialRestricted,
        tier_summary: LicenceTier::T3,
        t3_isolated_lane: false,
        attribution: AttributionReq::None,
        redistribution: RightState::Prohibited,
        derivative_db: DerivativeObligation::Prohibited,
        commercial: RightState::Prohibited,
        access_contract: None,
        tenant_confidential: false,
        export: RightState::Prohibited,
    };
    let bypass_err = evaluate_use(&disguised, "paid.disguised", IntendedUse::InternalT1Lane)
        .expect_err("CommercialRestricted without contract must not bypass via tier_summary=T3");
    assert_eq!(bypass_err.refusal().unwrap().code_str(), "FWASTE-REF-250");
}
