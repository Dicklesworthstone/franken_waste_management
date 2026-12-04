//! BD-040 (`GATE-TWIN-02`) & BD-046 (`C024`) integration test suite:
//! Identity spine (`Site`/`Unit`/`RegRecord`/`LegalEntity`/`Event`/`Node`, join grades `A`/`B`/`C`/`U`,
//! `INV-TWIN-4` `FWASTE-REF-900`, review A16 `FWASTE-REF-255`, boundary `FWASTE-REF-231`, 1,125-site
//! LMOP ↔ GHGRP Grade-A recall 1,120/1,125 = 99.6%) + Owner alias table with dated edges (`ADR-TWIN-09`,
//! bitemporal `INV-P13`, `C024` 46/57 = 80.70% ~81% CA A/B owner identification).

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::check_staleness_clock;
use fwaste_ingest::compile::identity::{
    Country, CrosswalkReport, DateRange, EntityRef, Event, EventKind, GeoPoint, GeoPolygon,
    GeometryClaim, GeometryRole, GhgrpFacilityRecord, IdentityEdge, IdentityGrade,
    IdentityRelation, IdentitySpine, JoinEvidence, LegalEntity, LmopLandfillRecord, Node, NodeKind,
    ProgramId, RegRecord, ReviewRef, ScopeRole, Site, SupportLevel, Unit, UnitClass,
    crosswalk_lmop_ghgrp, normalize_ghgrp_id,
};
use fwaste_ingest::compile::owners::{DatedOwnerEdge, LegalRole, OwnerAliasTable};
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::claimcheck;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::time::Instant;

struct StepLog<'a> {
    gate: &'a str,
    bead: &'a str,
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
            "gate": s.gate,
            "bead": s.bead,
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
fn bd_040_refusals_900_255_903_and_boundary_231_match_registry_and_schema() {
    let as_of = "2026-12-03T00:00:00Z";
    let d0 = Date::new(2026, 1, 1).unwrap();
    let t0 = TxTime::parse(as_of).unwrap();

    // Build a full spine exercising all 6 ADR-TWIN-07 entity types + separate geometry claims (review A16).
    let mut spine = IdentitySpine::new();
    let p = |lat: i32, lon: i32| GeoPoint::new(lat, lon, Country::Us).unwrap();
    let footprint_poly = GeoPolygon::new(vec![
        p(34_000_000, -118_000_000),
        p(34_000_000, -117_990_000),
        p(34_010_000, -117_990_000),
        p(34_010_000, -118_000_000),
    ])
    .unwrap();
    let large_parcel_poly = GeoPolygon::new(vec![
        p(33_980_000, -118_020_000),
        p(33_980_000, -117_970_000),
        p(34_030_000, -117_970_000),
        p(34_030_000, -118_020_000),
    ])
    .unwrap();

    let site = Site {
        id: "site:ca-sunshine".into(),
        name: "Sunshine Canyon Landfill".into(),
        state: "CA".into(),
        county: "Los Angeles".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: vec![
            GeometryClaim {
                site_id: "site:ca-sunshine".into(),
                role: GeometryRole::FacilityFootprint,
                centroid: p(34_005_000, -117_995_000),
                polygon: Some(footprint_poly),
                vintage: Date::new(2025, 6, 1).unwrap(),
                uncertainty_m: 15,
                source_snapshot: "snap:calrecycle-2025".into(),
            },
            GeometryClaim {
                site_id: "site:ca-sunshine".into(),
                role: GeometryRole::OwnershipParcel,
                centroid: p(34_005_000, -117_995_000),
                polygon: Some(large_parcel_poly),
                vintage: Date::new(2025, 1, 1).unwrap(),
                uncertainty_m: 100,
                source_snapshot: "snap:la-assessor-2025".into(),
            },
        ],
        units: Vec::new(),
        aliases: vec!["Sunshine Canyon City/County LF".into()],
    };
    spine.add_site(site.clone()).unwrap();
    spine
        .add_unit(Unit {
            id: "unit:ca-sunshine:msw-1".into(),
            site_id: "site:ca-sunshine".into(),
            class: UnitClass::Msw,
            permit_number: Some("19-AA-2000".into()),
            active: true,
        })
        .unwrap();
    spine
        .add_unit(Unit {
            id: "unit:ca-sunshine:cd-2".into(),
            site_id: "site:ca-sunshine".into(),
            class: UnitClass::Cd,
            permit_number: Some("19-AA-2001".into()),
            active: true,
        })
        .unwrap();
    spine
        .add_reg_record(RegRecord {
            program: ProgramId::Ghgrp,
            ident: "1004512".into(),
            valid: DateRange::open_from(Date::new(2010, 1, 1).unwrap()),
            source_snapshot: "snap:ghgrp-2023".into(),
        })
        .unwrap();
    spine
        .add_entity(LegalEntity {
            id: "entity:rsg".into(),
            canonical_name: "Republic Services, Inc.".into(),
            aliases: vec!["BFI".into(), "Allied Waste".into()],
            parent_id: None,
        })
        .unwrap();
    spine
        .add_event(Event {
            id: "evt:permit-2024".into(),
            kind: EventKind::PermitRenewal,
            sites: vec!["site:ca-sunshine".into()],
            entities: vec!["entity:rsg".into()],
            effective: Date::new(2024, 3, 15).unwrap(),
            known_from: t0,
            source_snapshot: "snap:swis-2024".into(),
            note: "SWIS 5-year permit review".into(),
        })
        .unwrap();
    spine
        .add_node(Node {
            id: "node:ca-ts-1".into(),
            name: "Sun Valley Transfer Station".into(),
            kind: NodeKind::TransferStation,
            state: "CA".into(),
            country: Country::Us,
            location: p(34_220_000, -118_370_000),
            source_snapshot: "snap:swis-2025".into(),
        })
        .unwrap();

    // 1. INV-TWIN-4: Grade-C merge without review MUST fail with FWASTE-REF-900 (exit 3)!
    let started = Instant::now();
    let grade_c_edge = IdentityEdge {
        id: "edge:c-fuzzy-01".into(),
        from: EntityRef::Site {
            id: "site:ca-sunshine".into(),
        },
        to: EntityRef::RegRecord {
            program: ProgramId::StatePermit,
            ident: "19-AA-9999".into(),
        },
        grade: IdentityGrade::C,
        relation: IdentityRelation::SamePhysicalComplex,
        support: SupportLevel::SiteLevel,
        evidence: vec![
            JoinEvidence::NameToken {
                token: "SUNSHINE".into(),
            },
            JoinEvidence::CountyMatch {
                state: "CA".into(),
                county: "Los Angeles".into(),
            },
        ],
        reviewed: None,
        valid: DateRange::open_from(d0),
        known_from: t0,
        source_snapshot: "snap:swis-2025".into(),
    };
    let err900 = spine.admit_merge(grade_c_edge.clone()).unwrap_err();
    let ref900 = err900.refusal().unwrap();
    let raw900 = assert_refusal_envelope(ref900, codes::REF_MERGE_BELOW_B, 3, "twin.link", as_of);
    assert_eq!(
        ref900.next().argv,
        vec!["fwaste", "twin", "link", "review", "edge:c-fuzzy-01"]
    );
    log_step(StepLog {
        gate: "GATE-TWIN-02",
        bead: "BD-040",
        step: "ref-900-below-grade-b-merge",
        command: "identity::IdentitySpine::admit_merge (grade C unreviewed)",
        exit_code: 3,
        envelope_bytes: &raw900,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-900"],
        next_actions: vec![serde_json::to_value(ref900.next()).unwrap()],
    });

    // Grade U unreviewed also refuses with FWASTE-REF-900, while attaching a ReviewRef admits Grade C.
    let mut grade_u_edge = grade_c_edge.clone();
    grade_u_edge.id = "edge:u-01".into();
    grade_u_edge.grade = IdentityGrade::U;
    assert_eq!(
        spine
            .admit_merge(grade_u_edge)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_MERGE_BELOW_B
    );
    let mut reviewed_c = grade_c_edge;
    reviewed_c.reviewed = Some(ReviewRef {
        reviewer: "analyst:data-lane".into(),
        ticket: "REV-2026-041".into(),
        reviewed_at: t0,
    });
    spine.admit_merge(reviewed_c).unwrap();

    // 2. Review A16 (FWASTE-REF-255, exit 3):
    //    (a) Point inside OwnershipParcel ONLY (outside FacilityFootprint) -> REF-255!
    let started = Instant::now();
    let in_footprint = p(34_005_000, -117_995_000);
    let only_in_parcel = p(34_025_000, -118_015_000);
    assert_eq!(
        site.check_point_geometry_certification("edge:geom-ok", in_footprint)
            .unwrap(),
        Some(GeometryRole::FacilityFootprint)
    );
    let err255_parcel = site
        .check_point_geometry_certification("edge:geom-parcel", only_in_parcel)
        .unwrap_err();
    let ref255 = err255_parcel.refusal().unwrap();
    let raw255 = assert_refusal_envelope(
        ref255,
        codes::REF_BAD_GEOM_OR_UNIT_POOL,
        3,
        "twin.link",
        as_of,
    );
    assert_eq!(
        ref255.next().argv,
        vec![
            "fwaste",
            "twin",
            "link",
            "review",
            "edge:geom-parcel",
            "--relation"
        ]
    );
    //    (b) Grade-B edge certified ONLY by Candidate geometry -> REF-255!
    let candidate_geom_edge = IdentityEdge {
        id: "edge:bad-cand-geom".into(),
        from: EntityRef::Site {
            id: "site:ca-sunshine".into(),
        },
        to: EntityRef::RegRecord {
            program: ProgramId::Lmop,
            ident: "LMOP-123".into(),
        },
        grade: IdentityGrade::B,
        relation: IdentityRelation::SamePhysicalComplex,
        support: SupportLevel::SiteLevel,
        evidence: vec![JoinEvidence::InsideGeometry {
            role: GeometryRole::Candidate,
        }],
        reviewed: None,
        valid: DateRange::open_from(d0),
        known_from: t0,
        source_snapshot: "snap:cand-2025".into(),
    };
    assert_eq!(
        spine
            .admit_merge(candidate_geom_edge)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_BAD_GEOM_OR_UNIT_POOL
    );
    //    (c) Site-level SamePhysicalComplex Grade-A crosswalk refused for unit-level mass pooling -> REF-255!
    let site_xwalk = IdentityEdge {
        id: "edge:site-xwalk-a".into(),
        from: EntityRef::RegRecord {
            program: ProgramId::Ghgrp,
            ident: "1004512".into(),
        },
        to: EntityRef::RegRecord {
            program: ProgramId::Lmop,
            ident: "LMOP-4512".into(),
        },
        grade: IdentityGrade::A,
        relation: IdentityRelation::SamePhysicalComplex,
        support: SupportLevel::SiteLevel,
        evidence: vec![JoinEvidence::ProgramCrosswalk {
            left: ProgramId::Ghgrp,
            right: ProgramId::Lmop,
            key: "1004512".into(),
        }],
        reviewed: None,
        valid: DateRange::open_from(d0),
        known_from: t0,
        source_snapshot: "snap:ghgrp-2023".into(),
    };
    spine.admit_merge(site_xwalk.clone()).unwrap();
    assert_eq!(
        site_xwalk
            .check_unit_pooling_allowed()
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_BAD_GEOM_OR_UNIT_POOL
    );
    log_step(StepLog {
        gate: "GATE-TWIN-02",
        bead: "BD-040",
        step: "ref-255-review-a16-parcel-and-unit-pooling",
        command: "identity::check_point_geometry_certification + check_unit_pooling_allowed",
        exit_code: 3,
        envelope_bytes: &raw255,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-255"],
        next_actions: vec![serde_json::to_value(ref255.next()).unwrap()],
    });

    // 3. Coordinate defects (FWASTE-REF-903, exit 4): GA (90,0) placeholder & BC positive longitude!
    assert_eq!(
        GeoPoint::new(90_000_000, 0, Country::Us)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_COORD_DEFECT
    );
    assert_eq!(
        GeoPoint::new(49_282_700, 123_120_700, Country::Ca)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_COORD_DEFECT
    );

    // 4. Boundary context refusal FWASTE-REF-231 (exit 4): stale source propagates unchanged with exact next action!
    let started = Instant::now();
    let err231 = check_staleness_clock(
        "epa.lmop_wip",
        Date::new(2022, 12, 31).unwrap(),
        Date::new(2026, 12, 3).unwrap(),
        365,
    )
    .unwrap_err();
    let ref231 = err231.refusal().unwrap();
    let raw231 =
        assert_refusal_envelope(ref231, codes::REF_STALE_SOURCE, 4, "source.status", as_of);
    assert_eq!(
        ref231.next().argv,
        vec!["fwaste", "source", "status", "epa.lmop_wip"]
    );
    log_step(StepLog {
        gate: "GATE-TWIN-02",
        bead: "BD-040",
        step: "ref-231-boundary-staleness-propagation",
        command: "compile::check_staleness_clock (epa.lmop_wip > 365 days)",
        exit_code: 4,
        envelope_bytes: &raw231,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-231"],
        next_actions: vec![serde_json::to_value(ref231.next()).unwrap()],
    });

    // Backdated split_edge (known_from < edge.known_from) MUST refuse with FWASTE-REF-208 (INV-P13)!
    let earlier_t = TxTime::from_unix_seconds(t0.unix_seconds() - 60);
    assert_eq!(
        spine
            .split_edge("edge:site-xwalk-a", d0, earlier_t, "backdated")
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_BACKDATED_KNOWLEDGE
    );

    // Duplicated regulatory IDs in LMOP MUST downgrade to Grade C CandidateMatch (never auto-merged at Grade A)!
    let dup_g = vec![GhgrpFacilityRecord {
        ghgrp_id: "1007777".into(),
        frs_id: None,
        name: "McCarty Road Landfill".into(),
        state: "TX".into(),
        county: "Harris".into(),
        location: None,
        source_snapshot: "snap:ghgrp-2023".into(),
    }];
    let dup_l = vec![
        LmopLandfillRecord {
            lmop_id: "LMOP-DUP-1".into(),
            ghgrp_id: Some("1007777".into()),
            frs_id: None,
            name: "McCarty Road North".into(),
            state: "TX".into(),
            county: "Harris".into(),
            location: None,
            source_snapshot: "snap:lmop-2025".into(),
        },
        LmopLandfillRecord {
            lmop_id: "LMOP-DUP-2".into(),
            ghgrp_id: Some("1007777".into()),
            frs_id: None,
            name: "McCarty Road South".into(),
            state: "TX".into(),
            county: "Harris".into(),
            location: None,
            source_snapshot: "snap:lmop-2025".into(),
        },
    ];
    let dup_rep = crosswalk_lmop_ghgrp(&dup_g, &dup_l, d0, t0).unwrap();
    assert_eq!(dup_rep.grade_a_count, 0);
    assert_eq!(dup_rep.grade_c_candidate_count, 1);
    assert_eq!(dup_rep.edges.len(), 2);
    assert!(dup_rep.edges.iter().all(|e| e.grade == IdentityGrade::C));

    // Canonical JSON round-trip of full IdentitySpine must be byte-identical.
    let spine_bytes = to_canonical_bytes(&spine).unwrap();
    let decoded: IdentitySpine = from_canonical_json(&spine_bytes).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), spine_bytes);
}

#[test]
fn gate_twin_02_lmop_ghgrp_1125_crosswalk_achieves_99_6_pct_grade_a_recall() {
    let started = Instant::now();
    let valid_from = Date::new(2026, 1, 1).unwrap();
    let known_from = TxTime::parse("2026-12-03T00:00:00Z").unwrap();

    // Verify GHGRP ID normalizer handles Excel ".0" float corruption and "GHGRP-" prefix.
    assert_eq!(normalize_ghgrp_id("1001234.0"), Some("1001234".into()));
    assert_eq!(normalize_ghgrp_id("GHGRP-1001234"), Some("1001234".into()));
    assert_eq!(normalize_ghgrp_id("12345"), None);

    // Construct realistic 1,125-site GHGRP × 2,641-site LMOP fixture matching E201/E205/E206:
    // - 1,120 linked on exact 7-digit GHGRP ID (only 437 / 39.0% share exact facility name!)
    // - 2 linked at Grade B (<= 1,000m + distinctive name token, with distinct FRS IDs per C020)
    // - 2 linked at Grade C (CandidateMatch: same state+county + distinctive name token, no coords)
    // - 1 unmatched (Grade U)
    // - + 1,517 extra LMOP sites not in GHGRP (2,641 LMOP rows total)
    let mut ghgrp = Vec::with_capacity(1_125);
    let mut lmop = Vec::with_capacity(2_641);
    let states = ["TX", "CA", "OH", "PA", "MI", "IL", "FL", "NY", "GA", "NC"];

    for i in 0..1_120usize {
        let gid_num = 1_000_000 + i;
        let state = states[i % states.len()];
        let county = format!("County{}", i % 80);
        let base_token = format!("Ridgeway{i}");
        let g_name = format!("{base_token} Regional MSW Landfill");
        // Only 437 of 1,120 (~39%) have exact identical facility names in LMOP (matching E205!).
        let l_name = if i < 437 {
            g_name.clone()
        } else {
            format!("WM {base_token} Sanitary Disposal Facility #{i}")
        };
        // Mix raw 7-digit, Excel ".0", and "GHGRP-" formats in LMOP to prove dialect normalization.
        let lmop_gid = match i % 3 {
            0 => format!("{gid_num}"),
            1 => format!("{gid_num}.0"),
            _ => format!("GHGRP-{gid_num}"),
        };
        let lat = 30_000_000 + ((i as i32) % 100) * 100_000;
        let lon = -98_000_000 - ((i as i32) % 100) * 100_000;
        let pt = GeoPoint::new(lat, lon, Country::Us).unwrap();

        ghgrp.push(GhgrpFacilityRecord {
            ghgrp_id: format!("{gid_num}"),
            frs_id: Some(format!("1100{:08}", i)),
            name: g_name,
            state: state.into(),
            county: county.clone(),
            location: Some(pt),
            source_snapshot: "snap:ghgrp-2023".into(),
        });
        lmop.push(LmopLandfillRecord {
            lmop_id: format!("LMOP-{:05}", i + 1),
            ghgrp_id: Some(lmop_gid),
            // Intentionally vary FRS IDs on 60% of sites (C020) so GHGRP crosswalk proves independence.
            frs_id: if i % 5 < 2 {
                Some(format!("1100{:08}", i))
            } else {
                Some(format!("1109{:08}", i))
            },
            name: l_name,
            state: state.into(),
            county,
            location: Some(pt),
            source_snapshot: "snap:lmop-2025".into(),
        });
    }

    // 2 Grade-B matches (no GHGRP ID in LMOP, different FRS IDs, <= 500m + distinctive name token)
    for j in 0..2usize {
        let gid_num = 1_009_000 + j;
        let pt_g =
            GeoPoint::new(32_500_000 + (j as i32) * 500_000, -96_800_000, Country::Us).unwrap();
        let pt_l =
            GeoPoint::new(32_502_000 + (j as i32) * 500_000, -96_801_000, Country::Us).unwrap();
        assert!(pt_g.distance_meters(pt_l) <= 1_000);
        ghgrp.push(GhgrpFacilityRecord {
            ghgrp_id: format!("{gid_num}"),
            frs_id: Some(format!("11007770000{j}")),
            name: format!("MesquiteCreek{j} Landfill"),
            state: "TX".into(),
            county: "Dallas".into(),
            location: Some(pt_g),
            source_snapshot: "snap:ghgrp-2023".into(),
        });
        lmop.push(LmopLandfillRecord {
            lmop_id: format!("LMOP-B-{j}"),
            ghgrp_id: None,
            frs_id: Some(format!("11008880000{j}")),
            name: format!("MesquiteCreek{j} Disposal Site"),
            state: "TX".into(),
            county: "Dallas".into(),
            location: Some(pt_l),
            source_snapshot: "snap:lmop-2025".into(),
        });
    }

    // 2 Grade-C candidate matches (no GHGRP ID, no coords, distinctive name token + same state/county)
    for k in 0..2usize {
        let gid_num = 1_009_100 + k;
        ghgrp.push(GhgrpFacilityRecord {
            ghgrp_id: format!("{gid_num}"),
            frs_id: None,
            name: format!("OakridgeHollow{k} Solid Waste"),
            state: "CA".into(),
            county: "Kern".into(),
            location: None,
            source_snapshot: "snap:ghgrp-2023".into(),
        });
        lmop.push(LmopLandfillRecord {
            lmop_id: format!("LMOP-C-{k}"),
            ghgrp_id: None,
            frs_id: None,
            name: format!("OakridgeHollow{k} Sanitary LF"),
            state: "CA".into(),
            county: "Kern".into(),
            location: None,
            source_snapshot: "snap:lmop-2025".into(),
        });
    }

    // 1 unmatched GHGRP site (Grade U)
    ghgrp.push(GhgrpFacilityRecord {
        ghgrp_id: "1009999".into(),
        frs_id: None,
        name: "SolitaryBasin Landfill".into(),
        state: "NV".into(),
        county: "Nye".into(),
        location: None,
        source_snapshot: "snap:ghgrp-2023".into(),
    });

    // 1,517 extra LMOP landfills not in GHGRP (total = 1,120 + 2 + 2 + 1,517 = 2,641)
    for m in 0..1_517usize {
        lmop.push(LmopLandfillRecord {
            lmop_id: format!("LMOP-EXTRA-{m:04}"),
            ghgrp_id: None,
            frs_id: None,
            name: format!("HistoricClosed{m} Dump"),
            state: states[m % states.len()].into(),
            county: format!("OldCounty{}", m % 60),
            location: None,
            source_snapshot: "snap:lmop-2025".into(),
        });
    }

    assert_eq!(ghgrp.len(), 1_125);
    assert_eq!(lmop.len(), 2_641);

    let report = crosswalk_lmop_ghgrp(&ghgrp, &lmop, valid_from, known_from).unwrap();
    assert_eq!(report.ghgrp_total, 1_125);
    assert_eq!(report.lmop_total, 2_641);
    assert_eq!(report.grade_a_count, 1_120);
    assert_eq!(report.grade_b_count, 2);
    assert_eq!(report.grade_c_candidate_count, 2);
    assert_eq!(report.unmatched_ghgrp_count, 1);
    assert_eq!(report.exact_name_matches_in_grade_a, 437);
    // 1120 / 1125 = 99.555...% -> 99.56% (99.6% to 1 decimal place — GATE-TWIN-02!)
    assert_eq!(report.grade_a_recall_pct.to_string(), "99.56");

    // Grade-C edges produced by crosswalk MUST be CandidateMatch and MUST refuse auto-merge with REF-900!
    let mut spine = IdentitySpine::new();
    let mut admitted_ab = 0usize;
    let mut refused_c = 0usize;
    for edge in &report.edges {
        if edge.grade.meets_auto_merge_bar() {
            spine.admit_merge(edge.clone()).unwrap();
            admitted_ab += 1;
        } else {
            assert_eq!(edge.relation, IdentityRelation::CandidateMatch);
            let err = spine.admit_merge(edge.clone()).unwrap_err();
            assert_eq!(err.refusal().unwrap().code, codes::REF_MERGE_BELOW_B);
            spine.record_candidate_edge(edge.clone()).unwrap();
            refused_c += 1;
        }
    }
    assert_eq!(admitted_ab, 1_122);
    assert_eq!(refused_c, 2);

    // Byte-identical canonical JSON round-trip of the entire CrosswalkReport.
    let raw = to_canonical_bytes(&report).unwrap();
    let decoded: CrosswalkReport = from_canonical_json(&raw).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw);

    log_step(StepLog {
        gate: "GATE-TWIN-02",
        bead: "BD-040",
        step: "gate-twin-02-lmop-ghgrp-1120-of-1125",
        command: "identity::crosswalk_lmop_ghgrp (1125 GHGRP x 2641 LMOP)",
        exit_code: 0,
        envelope_bytes: &raw,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

#[test]
fn bd_046_owner_alias_dated_decrees_and_c024_ca_ab_coverage() {
    let started = Instant::now();
    let mut table = OwnerAliasTable::standard_north_america().unwrap();

    // 1. Dated corporate decrees override lagging regulatory strings without altering history (ADR-TWIN-09, INV-P13).
    let d_2018 = Date::new(2018, 1, 1).unwrap();
    let t_2018 = TxTime::parse("2018-01-15T00:00:00Z").unwrap();
    let d_ads_wm = Date::new(2020, 11, 1).unwrap();
    let t_ads_wm = TxTime::parse("2020-11-02T00:00:00Z").unwrap();
    let d_wca_gfl = Date::new(2020, 10, 1).unwrap();
    let t_wca_gfl = TxTime::parse("2020-10-05T00:00:00Z").unwrap();
    let d_use_rsg = Date::new(2022, 5, 2).unwrap();
    let t_use_rsg = TxTime::parse("2022-05-03T00:00:00Z").unwrap();

    // Lagging regulatory edges (open-ended raw strings still saying ADS, WCA, US Ecology!)
    table
        .add_edge(DatedOwnerEdge {
            edge_id: "raw:ads-site-a".into(),
            site_id: "site:ads-retained".into(),
            entity_id: "entity:ads".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(d_2018),
            known_from: t_2018,
            source_snapshot: "snap:state-2018".into(),
            override_event_id: None,
        })
        .unwrap();
    table
        .add_edge(DatedOwnerEdge {
            edge_id: "raw:ads-site-b".into(),
            site_id: "site:ads-divested".into(),
            entity_id: "entity:ads".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(d_2018),
            known_from: t_2018,
            source_snapshot: "snap:state-2018".into(),
            override_event_id: None,
        })
        .unwrap();
    table
        .add_edge(DatedOwnerEdge {
            edge_id: "raw:wca-site".into(),
            site_id: "site:wca-tx".into(),
            entity_id: "entity:wca".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(d_2018),
            known_from: t_2018,
            source_snapshot: "snap:tceq-2018".into(),
            override_event_id: None,
        })
        .unwrap();
    table
        .add_edge(DatedOwnerEdge {
            edge_id: "raw:use-site".into(),
            site_id: "site:use-haz".into(),
            entity_id: "entity:usecology".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(d_2018),
            known_from: t_2018,
            source_snapshot: "snap:rcra-2018".into(),
            override_event_id: None,
        })
        .unwrap();

    // Apply DOJ decree & 8-K corporate events (ADS -> WM + GFL divestiture; WCA -> GFL; US Ecology -> RSG).
    table
        .apply_corporate_event(
            "evt:doj-wm-ads-2020",
            &["site:ads-retained"],
            "entity:wm",
            LegalRole::Parent,
            Some(10_000),
            d_ads_wm,
            t_ads_wm,
            "snap:doj-decree-2020-11",
        )
        .unwrap();
    table
        .apply_corporate_event(
            "evt:doj-gfl-divest-2020",
            &["site:ads-divested"],
            "entity:gfl",
            LegalRole::Parent,
            Some(10_000),
            d_ads_wm,
            t_ads_wm,
            "snap:doj-decree-2020-11",
        )
        .unwrap();
    table
        .apply_corporate_event(
            "evt:gfl-wca-2020",
            &["site:wca-tx"],
            "entity:gfl",
            LegalRole::Parent,
            Some(10_000),
            d_wca_gfl,
            t_wca_gfl,
            "snap:8k-gfl-wca-2020",
        )
        .unwrap();
    table
        .apply_corporate_event(
            "evt:rsg-usecology-2022",
            &["site:use-haz"],
            "entity:rsg",
            LegalRole::Parent,
            Some(10_000),
            d_use_rsg,
            t_use_rsg,
            "snap:8k-rsg-use-2022",
        )
        .unwrap();

    // Pre-decree cut (valid = 2020-06-01, known = 2020-06-15): still ADS / WCA / US Ecology!
    let pre_valid = Date::new(2020, 6, 1).unwrap();
    let pre_known = TxTime::parse("2020-06-15T00:00:00Z").unwrap();
    assert_eq!(
        table.owners_as_of("site:ads-retained", pre_valid, pre_known)[0].entity_id,
        "entity:ads"
    );
    assert_eq!(
        table.owners_as_of("site:ads-divested", pre_valid, pre_known)[0].entity_id,
        "entity:ads"
    );
    // Even if valid_date is 2020-11-15, as known on 2020-10-15 the Nov 2 decree wasn't known yet (INV-P13)!
    let pre_decree_known = TxTime::parse("2020-10-15T00:00:00Z").unwrap();
    assert_eq!(
        table.owners_as_of(
            "site:ads-retained",
            Date::new(2020, 11, 15).unwrap(),
            pre_decree_known
        )[0]
        .entity_id,
        "entity:ads"
    );

    // Post-decree cut (2023-01-01): decrees override lagging raw strings!
    let post_valid = Date::new(2023, 1, 1).unwrap();
    let post_known = TxTime::parse("2023-01-15T00:00:00Z").unwrap();
    assert_eq!(
        table.owners_as_of("site:ads-retained", post_valid, post_known)[0].entity_id,
        "entity:wm"
    );
    assert_eq!(
        table.owners_as_of("site:ads-divested", post_valid, post_known)[0].entity_id,
        "entity:gfl"
    );
    assert_eq!(
        table.owners_as_of("site:wca-tx", post_valid, post_known)[0].entity_id,
        "entity:gfl"
    );
    assert_eq!(
        table.owners_as_of("site:use-haz", post_valid, post_known)[0].entity_id,
        "entity:rsg"
    );

    // Invalid ownership > 10_000 bps is rejected by constructor validation.
    assert!(
        table
            .add_edge(DatedOwnerEdge {
                edge_id: "bad-bps".into(),
                site_id: "site:x".into(),
                entity_id: "entity:wm".into(),
                role: LegalRole::Owner,
                share_bps: Some(10_001),
                valid: DateRange::open_from(d_2018),
                known_from: t_2018,
                source_snapshot: "snap:x".into(),
                override_event_id: None,
            })
            .is_err()
    );

    // Guard: public county/city waste departments must NEVER be hijacked by WM's "WASTE MANAGEMENT" pattern,
    // while WM's own corporate DBAs ("Waste Management of Alameda County") still resolve cleanly to entity:wm!
    assert_eq!(
        table
            .resolve_alias("Kern County Waste Management Department")
            .unwrap()
            .entity_id,
        "entity:public_ca_county"
    );
    assert_eq!(
        table
            .resolve_alias("City of Austin Solid Waste Management")
            .unwrap()
            .entity_id,
        "entity:public_tx_muni"
    );
    assert_eq!(
        table
            .resolve_alias("Waste Management of Alameda County")
            .unwrap()
            .entity_id,
        "entity:wm"
    );

    // 2. C024 benchmark: 57 CA A/B sites -> 46/57 (80.70%, ~81%) brand/entity-level owner identification!
    let ca_57_sites: Vec<(&str, &str)> = vec![
        // 10 WM subsidiaries / DBA strings
        ("ca-01", "USA Waste of California, Inc."),
        ("ca-02", "Waste Management of Alameda County"),
        ("ca-03", "Redwood Landfill, Inc."),
        ("ca-04", "Altamont Landfill & Resource Recovery"),
        ("ca-05", "Kirby Canyon Recycling & Disposal Facility"),
        ("ca-06", "Simi Valley Landfill & Recycling Center"),
        ("ca-07", "El Sobrante Landfill (WM)"),
        ("ca-08", "Lancaster Landfill & Recycling Center"),
        (
            "ca-09",
            "Kettleman Hills Facility - Chemical Waste Management",
        ),
        ("ca-10", "Guadalupe Rubbish Disposal Co., Inc."),
        // 9 Republic Services / Allied / BFI subsidiaries
        ("ca-11", "Browning-Ferris Industries of California, Inc."),
        ("ca-12", "Allied Waste Services of North America LLC"),
        ("ca-13", "Sunshine Canyon Landfill (Republic Services)"),
        ("ca-14", "Otay Landfill, Inc."),
        ("ca-15", "Forward Landfill, Inc."),
        ("ca-16", "Keller Canyon Landfill Company"),
        ("ca-17", "Ox Mountain Sanitary Landfill"),
        ("ca-18", "Vasco Road Landfill"),
        ("ca-19", "Sycamore Landfill, Inc."),
        // 5 Waste Connections subsidiaries
        ("ca-20", "Chiquita Canyon, LLC"),
        ("ca-21", "Potrero Hills Landfill, Inc."),
        ("ca-22", "Cold Canyon Landfill, Inc."),
        ("ca-23", "Madera Disposal Systems, Inc."),
        ("ca-24", "Waste Connections of California, Inc."),
        // 6 Regional private brands (Recology, Burrtec, Athens, Clean Harbors)
        ("ca-25", "Recology Hay Road"),
        ("ca-26", "Recology Ostrom Road Landfill"),
        ("ca-27", "Burrtec Waste Industries, Inc."),
        ("ca-28", "Athens Services / Arakelian Enterprises"),
        ("ca-29", "Clean Harbors Buttonwillow, LLC"),
        ("ca-30", "Azusa Land Reclamation Co., Inc."),
        // 16 Public county/city/sanitation district operators
        (
            "ca-31",
            "Sanitation Districts of Los Angeles County - Calabasas",
        ),
        (
            "ca-32",
            "Sanitation Districts of Los Angeles County - Scholl Canyon",
        ),
        (
            "ca-33",
            "Orange County Waste & Recycling - Frank R. Bowerman",
        ),
        ("ca-34", "Orange County Waste & Recycling - Olinda Alpha"),
        ("ca-35", "Orange County Waste & Recycling - Prima Deshecha"),
        ("ca-36", "Sacramento County Dept of Waste Management"),
        ("ca-37", "Riverside County Dept of Waste Resources"),
        ("ca-38", "San Bernardino County Solid Waste Management"),
        ("ca-39", "Kern County Public Works"),
        ("ca-40", "Fresno County Resources Division"),
        ("ca-41", "County of Santa Barbara Resource Recovery"),
        ("ca-42", "Monterey Regional Waste Management District"),
        ("ca-43", "Yolo County Central Landfill"),
        ("ca-44", "County of Sonoma Dept of Transportation"),
        ("ca-45", "City of San Diego Miramar Landfill"),
        ("ca-46", "City of Sunnyvale SMaRT"),
        // 11 Unidentified local private / ambiguous trust / LLC holdings (matching C024's 11/57 unresolved!)
        ("ca-47", "Foothill Holdings Partners LP"),
        ("ca-48", "Sierra Valley Properties Trust"),
        ("ca-49", "High Desert Reclamation Associates"),
        ("ca-50", "Delta Basin Enterprises LLC"),
        ("ca-51", "Central Coast Land Development Co."),
        ("ca-52", "Mojave Aggregates & Fill Inc."),
        ("ca-53", "Pacific Ridge Joint Venture"),
        ("ca-54", "Valley Oak Environmental Trust"),
        ("ca-55", "Klamath Basin Materials LLC"),
        ("ca-56", "Salinas River Holdings Inc."),
        ("ca-57", "Canyon Crest Reclamation Partners"),
    ];
    assert_eq!(ca_57_sites.len(), 57);

    let cov = table
        .evaluate_coverage(&ca_57_sites, post_valid, post_known)
        .unwrap();
    assert_eq!(cov.total_sites, 57);
    assert_eq!(cov.identified_sites, 46);
    assert_eq!(cov.unidentified_sites, 11);
    assert_eq!(cov.identified_pct.to_string(), "80.70");

    let raw = to_canonical_bytes(&cov).unwrap();
    let decoded: fwaste_ingest::compile::owners::OwnerCoverageReport =
        from_canonical_json(&raw).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw);

    log_step(StepLog {
        gate: "GATE-TWIN-02",
        bead: "BD-046",
        step: "c024-ca-57-sites-owner-identification-81-pct",
        command: "owners::OwnerAliasTable::evaluate_coverage (57 CA A/B sites)",
        exit_code: 0,
        envelope_bytes: &raw,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Property test with shrinking for INV-TWIN-4 (no merge below Grade B without review)
    /// and INV-P13 (later splits or acquisitions never alter earlier bitemporal cuts).
    #[test]
    fn inv_twin_4_and_inv_p13_spine_and_owner_cuts(
        grade_idx in 0u8..4,
        has_review in any::<bool>(),
        later_delta_secs in 60i64..86_400 * 365,
    ) {
        let d_start = Date::new(2024, 1, 1).unwrap();
        let d_query = Date::new(2024, 6, 1).unwrap();
        let cut_ts = TxTime::parse("2025-01-01T00:00:00Z").unwrap();
        let later_ts = TxTime::from_unix_seconds(cut_ts.unix_seconds() + later_delta_secs);

        let grade = match grade_idx {
            0 => IdentityGrade::U,
            1 => IdentityGrade::C,
            2 => IdentityGrade::B,
            _ => IdentityGrade::A,
        };
        let evidence = match grade {
            IdentityGrade::A => vec![JoinEvidence::SameFrsId { frs_id: "110000123456".into() }],
            IdentityGrade::B => vec![
                JoinEvidence::PointWithin { meters: 250 },
                JoinEvidence::NameToken { token: "SUNSHINE".into() },
            ],
            IdentityGrade::C => vec![JoinEvidence::CountyMatch { state: "CA".into(), county: "Kern".into() }],
            IdentityGrade::U => Vec::new(),
        };
        let edge = IdentityEdge {
            id: "edge:prop-1".into(),
            from: EntityRef::Site { id: "site:a".into() },
            to: EntityRef::RegRecord { program: ProgramId::Ghgrp, ident: "1001234".into() },
            grade,
            relation: IdentityRelation::SamePhysicalComplex,
            support: SupportLevel::SiteLevel,
            evidence,
            reviewed: if has_review {
                Some(ReviewRef {
                    reviewer: "rev".into(),
                    ticket: "T-1".into(),
                    reviewed_at: cut_ts,
                })
            } else {
                None
            },
            valid: DateRange::open_from(d_start),
            known_from: TxTime::from_unix_seconds(cut_ts.unix_seconds() - 3_600),
            source_snapshot: "snap:1".into(),
        };

        let mut spine = IdentitySpine::new();
        let res = spine.admit_merge(edge);
        if !grade.meets_auto_merge_bar() && !has_review {
            prop_assert_eq!(res.unwrap_err().refusal().unwrap().code, codes::REF_MERGE_BELOW_B);
        } else {
            prop_assert!(res.is_ok());
            // Bitemporal INV-P13: snapshot of active merges at `cut_ts` BEFORE planting a later split.
            let before = to_canonical_bytes(&spine.active_merges_as_of(d_query, cut_ts)).unwrap();
            spine.split_edge("edge:prop-1", d_start, later_ts, "post-cut re-adjudication").unwrap();
            let after = to_canonical_bytes(&spine.active_merges_as_of(d_query, cut_ts)).unwrap();
            prop_assert_eq!(before, after);
            // At `later_ts`, the split IS visible!
            prop_assert!(spine.active_merges_as_of(d_query, later_ts).is_empty());
        }

        // Bitemporal INV-P13 on OwnerAliasTable: planting a later acquisition never alters `cut_ts`.
        let mut owners = OwnerAliasTable::standard_north_america().unwrap();
        owners.add_edge(DatedOwnerEdge {
            edge_id: "e0".into(),
            site_id: "site:prop".into(),
            entity_id: "entity:ads".into(),
            role: LegalRole::Parent,
            share_bps: Some(10_000),
            valid: DateRange::open_from(d_start),
            known_from: TxTime::from_unix_seconds(cut_ts.unix_seconds() - 7_200),
            source_snapshot: "snap:0".into(),
            override_event_id: None,
        }).unwrap();
        let before_owners = to_canonical_bytes(&owners.owners_as_of("site:prop", d_query, cut_ts)).unwrap();
        owners.apply_corporate_event(
            "evt:later-acq",
            &["site:prop"],
            "entity:wm",
            LegalRole::Parent,
            Some(10_000),
            d_start,
            later_ts,
            "snap:later",
        ).unwrap();
        let after_owners = to_canonical_bytes(&owners.owners_as_of("site:prop", d_query, cut_ts)).unwrap();
        prop_assert_eq!(before_owners, after_owners);
        prop_assert_eq!(owners.owners_as_of("site:prop", d_query, later_ts)[0].entity_id.as_str(), "entity:wm");
    }
}
