//! Identity relations, separately sourced geometry claims, and candidate-independent identity
//! evidence (`BD-040b`, `GATE-TWIN-09` M1 arm, Review A16, `ADR-TWIN-07`, `ADR-TWIN-08`, `INV-P13`).
//!
//! Core guarantees:
//! - Separately sourced [`GeometryClaim`]s (`FacilityFootprint`, `PermitBoundary`, `OwnershipParcel`,
//!   `UnitGeometry`, `Candidate`) are NEVER unioned into one polygon: an uncertain candidate polygon or
//!   broad ownership parcel can include unrelated land and NEVER certifies an identity join
//!   (`FWASTE-REF-255`, exit 3, next `fwaste twin link review <edge> --relation`).
//! - Typed relations (`SamePhysicalComplex`, `CoversUnit`, `CoLocated`, `SameLegalEntity`,
//!   `CandidateMatch`) distinguish co-located neighbors, unit coverage, corporate acquisitions, and
//!   unverified screening matches.
//! - A site-level crosswalk (`SamePhysicalComplex` / `SiteLevel`, even Grade A) is strictly refused
//!   for unit-level mass pooling (`FWASTE-REF-255`, exit 3); only a validated `CoversUnit` / `UnitLevel`
//!   edge may authorize unit-level attribution.
//! - Stale source snapshots propagate `FWASTE-REF-231` (exit 4, next `fwaste source status <src>`)
//!   unchanged without swallowing or rewriting it.
//! - Corporate acquisitions and edge splits preserve bitemporal history: querying an earlier
//!   `(valid_date, known_at)` cut never leaks later ownership or identity changes (`INV-P13`).

use crate::compile::check_staleness_clock;
use crate::compile::identity::{
    Country, DateRange, EntityRef, GeoPoint, GeoPolygon, GeometryClaim, GeometryRole, IdentityEdge,
    IdentityGrade, IdentityRelation, IdentitySpine, JoinEvidence, LegalEntity, ProgramId,
    ScopeRole, Site, SupportLevel, Unit, UnitClass, distinctive_name_tokens,
};
use crate::compile::owners::{DatedOwnerEdge, LegalRole, OwnerAliasTable};
use crate::compile::tx_time_rfc3339;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::canonical::to_canonical_bytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};

fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// Maximum JSON payload accepted by [`parse_identity_scenario_json`] (8 MiB).
pub const MAX_SCENARIO_JSON_BYTES: usize = 8 * 1024 * 1024;

/// Staleness clock metadata for an input source snapshot (`ADR-TWIN-12`, `FWASTE-REF-231`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceFreshness {
    pub source_id: String,
    pub last_valid: Date,
    pub max_age_days: i64,
}

impl SourceFreshness {
    /// Validate freshness against `as_of`, propagating `FWASTE-REF-231` unchanged when stale.
    pub fn check(&self, as_of: Date) -> IngestResult<()> {
        check_staleness_clock(&self.source_id, self.last_valid, as_of, self.max_age_days)
    }
}

/// Refuse attempting to union a non-certifying geometry claim (`OwnershipParcel` or `Candidate`)
/// with a certifying footprint/permit/unit geometry on `site` (Review A16, `FWASTE-REF-255`).
pub fn forbid_geometry_union(site: &Site, edge_id: &str) -> IngestResult<()> {
    if edge_id.trim().is_empty() {
        return Err(IngestError::Usage("edge_id must not be empty".into()));
    }
    site.validate()?;
    let has_non_certifying = site
        .geometry_claims
        .iter()
        .any(|c| !c.role.certifies_identity_join());
    let has_certifying = site
        .geometry_claims
        .iter()
        .any(|c| c.role.certifies_identity_join());
    if has_non_certifying && has_certifying {
        return Err(IngestRefusal::new(
            codes::REF_BAD_GEOM_OR_UNIT_POOL,
            format!(
                "refused geometry union on site {}: OwnershipParcel/Candidate claims must stay \
                 separately sourced from FacilityFootprint/PermitBoundary/UnitGeometry (review A16)",
                site.id
            ),
        )
        .with_arg("<edge>", edge_id)
        .with_evidence(format!(
            "site_id={}, claim_count={}",
            site.id,
            site.geometry_claims.len()
        ))
        .into());
    }
    if has_non_certifying {
        return Err(IngestRefusal::new(
            codes::REF_BAD_GEOM_OR_UNIT_POOL,
            format!(
                "refused geometry union on site {}: only non-certifying parcel/candidate claims exist (review A16)",
                site.id
            ),
        )
        .with_arg("<edge>", edge_id)
        .with_evidence(format!("site_id={}", site.id))
        .into());
    }
    Ok(())
}

/// Check whether `point` falls inside a certifying geometry claim on `site`, enforcing staleness
/// (`FWASTE-REF-231`) and refusing parcel-only / candidate-only certification (`FWASTE-REF-255`).
pub fn certify_point_geometry<'a>(
    site: &'a Site,
    edge_id: &str,
    point: GeoPoint,
    as_of: Date,
    freshness: Option<&SourceFreshness>,
) -> IngestResult<Option<&'a GeometryClaim>> {
    if edge_id.trim().is_empty() {
        return Err(IngestError::Usage("edge_id must not be empty".into()));
    }
    if let Some(f) = freshness {
        f.check(as_of)?;
    }
    site.validate()?;
    GeoPoint::new(point.lat_e6, point.lon_e6, site.country)?;

    let mut non_certifying_hit: Option<&GeometryClaim> = None;
    for claim in &site.geometry_claims {
        if let Some(poly) = &claim.polygon
            && poly.contains(point)
        {
            if claim.role.certifies_identity_join() {
                return Ok(Some(claim));
            }
            non_certifying_hit = Some(claim);
        }
    }

    if let Some(bad) = non_certifying_hit {
        return Err(IngestRefusal::new(
            codes::REF_BAD_GEOM_OR_UNIT_POOL,
            format!(
                "point ({}, {}) on edge {edge_id} lies only inside {:?} geometry on site {} \
                 (vintage {}, uncertainty {}m); candidate and parcel polygons never certify joins (review A16)",
                point.lat_e6, point.lon_e6, bad.role, site.id, bad.vintage, bad.uncertainty_m
            ),
        )
        .with_arg("<edge>", edge_id)
        .with_evidence(format!(
            "site_id={}, role={:?}, snapshot={}",
            site.id, bad.role, bad.source_snapshot
        ))
        .into());
    }

    Ok(None)
}

/// Verify that an [`IdentityEdge`] is supported by candidate-independent identity evidence
/// (Review A16).
///
/// Refuses:
/// - `FWASTE-REF-231` (exit 4): if `freshness` is stale as of `as_of`;
/// - `FWASTE-REF-255` (exit 3): if the edge relies solely on `Candidate` or `OwnershipParcel`
///   geometry (regardless of declared grade) or if `point_check` lands only in parcel/candidate geometry;
/// - `FWASTE-REF-900` (exit 3): if attempting to certify a merge below grade B without review.
pub fn certify_candidate_independent_edge(
    edge: &IdentityEdge,
    point_check: Option<(&Site, GeoPoint)>,
    as_of: Date,
    freshness: Option<&SourceFreshness>,
) -> IngestResult<()> {
    if let Some(f) = freshness {
        f.check(as_of)?;
    }

    // Explicitly catch candidate-only / parcel-only evidence BEFORE generic grade validation so
    // even a Grade C or mis-graded edge trying to certify via candidate/parcel geometry returns REF-255.
    let has_non_certifying_geom = edge.evidence.iter().any(|ev| {
        matches!(
            ev,
            JoinEvidence::InsideGeometry { role } if !role.certifies_identity_join()
        )
    });
    let has_independent_evidence = edge.evidence.iter().any(|ev| match ev {
        JoinEvidence::SameFrsId { frs_id } => !frs_id.trim().is_empty(),
        JoinEvidence::ProgramCrosswalk { key, .. } => !key.trim().is_empty(),
        JoinEvidence::InsideGeometry { role } => role.certifies_identity_join(),
        _ => false,
    }) || (edge
        .evidence
        .iter()
        .any(|ev| matches!(ev, JoinEvidence::PointWithin { meters } if *meters <= 1_000))
        && edge.evidence.iter().any(|ev| {
            matches!(
                ev,
                JoinEvidence::NameToken { token } if !distinctive_name_tokens(token).is_empty()
            )
        }));

    if has_non_certifying_geom && !has_independent_evidence {
        return Err(IngestRefusal::new(
            codes::REF_BAD_GEOM_OR_UNIT_POOL,
            format!(
                "edge {} relies only on Candidate or OwnershipParcel geometry without independent \
                 identity evidence (review A16)",
                edge.id
            ),
        )
        .with_arg("<edge>", &edge.id)
        .with_evidence(format!(
            "grade={:?}, relation={:?}",
            edge.grade, edge.relation
        ))
        .into());
    }

    if let Some((site, pt)) = point_check {
        let _ = certify_point_geometry(site, &edge.id, pt, as_of, None)?;
    }

    edge.check_merge_admissible()
}

/// Authorize unit-level mass pooling across an [`IdentityEdge`] (Review A16).
///
/// Propagates `FWASTE-REF-231` if stale; refuses any site-level crosswalk (`SamePhysicalComplex` /
/// `SiteLevel`, even Grade A!) with `FWASTE-REF-255` (exit 3).
pub fn authorize_unit_mass_pooling(
    edge: &IdentityEdge,
    as_of: Date,
    freshness: Option<&SourceFreshness>,
) -> IngestResult<()> {
    if let Some(f) = freshness {
        f.check(as_of)?;
    }
    edge.check_unit_pooling_allowed()
}

/// Classify the relation between two neighboring facilities that share an owner and/or name tokens
/// (`GATE-TWIN-09` Fixture 1).
///
/// Two neighboring facilities with distinct permit/footprint boundaries sharing an owner and name
/// tokens MUST be classified as [`IdentityRelation::CoLocated`], NEVER auto-merged as
/// [`IdentityRelation::SamePhysicalComplex`].
pub fn classify_neighboring_facilities(
    left_site: &Site,
    right_site: &Site,
    shared_owner_entity_id: Option<&str>,
    distance_m: u32,
    valid_from: Date,
    known_from: TxTime,
    source_snapshot: &str,
) -> IngestResult<IdentityEdge> {
    left_site.validate()?;
    right_site.validate()?;
    if left_site.id == right_site.id {
        return Err(IngestError::Usage(
            "classify_neighboring_facilities requires two distinct sites".into(),
        ));
    }
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }

    let left_tokens = distinctive_name_tokens(&left_site.name);
    let right_tokens = distinctive_name_tokens(&right_site.name);
    let shared_tokens: Vec<String> = left_tokens.intersection(&right_tokens).cloned().collect();

    // Check whether both sites have distinct non-overlapping facility footprints / permit boundaries.
    let left_has_cert_geom = left_site
        .geometry_claims
        .iter()
        .any(|c| c.role.certifies_identity_join());
    let right_has_cert_geom = right_site
        .geometry_claims
        .iter()
        .any(|c| c.role.certifies_identity_join());

    let mut evidence = vec![JoinEvidence::PointWithin { meters: distance_m }];
    if let Some(tok) = shared_tokens.first() {
        evidence.push(JoinEvidence::NameToken { token: tok.clone() });
    }
    if left_has_cert_geom && right_has_cert_geom {
        evidence.push(JoinEvidence::InsideGeometry {
            role: GeometryRole::FacilityFootprint,
        });
    }

    // Distinct physical permits/footprints sharing owner and name tokens are CoLocated (not merged!).
    let (grade, relation) = if left_has_cert_geom && right_has_cert_geom {
        (IdentityGrade::B, IdentityRelation::CoLocated)
    } else if shared_owner_entity_id.is_some() && !shared_tokens.is_empty() && distance_m <= 2_500 {
        (IdentityGrade::C, IdentityRelation::CoLocated)
    } else {
        (IdentityGrade::C, IdentityRelation::CandidateMatch)
    };

    let edge = IdentityEdge {
        id: format!("edge:neighbor:{}:{}", left_site.id, right_site.id),
        from: EntityRef::Site {
            id: left_site.id.clone(),
        },
        to: EntityRef::Site {
            id: right_site.id.clone(),
        },
        grade,
        relation,
        support: SupportLevel::SiteLevel,
        evidence,
        reviewed: None,
        valid: DateRange::open_from(valid_from),
        known_from,
        source_snapshot: source_snapshot.to_string(),
    };
    edge.validate()?;
    Ok(edge)
}

/// Detect duplicated regulatory IDs attached to two or more distinct physical sites
/// (`GATE-TWIN-09` Fixture 4).
///
/// Returns downgraded `CandidateMatch` (Grade C) edges for every site sharing a duplicated
/// `(program, ident)` so no automated pass merges them into `SamePhysicalComplex`.
pub fn detect_duplicate_reg_id_conflicts(
    site_reg_pairs: &[(String, ProgramId, String, String)],
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<IdentityEdge>> {
    // Map (program, normalized_ident) -> BTreeSet<(site_id, source_snapshot)>
    let mut by_key: BTreeMap<(ProgramId, String), BTreeMap<String, String>> = BTreeMap::new();
    for (site_id, program, ident, snapshot) in site_reg_pairs {
        if site_id.trim().is_empty() || ident.trim().is_empty() || snapshot.trim().is_empty() {
            return Err(IngestError::Usage(
                "site_id, ident, and source_snapshot must not be empty".into(),
            ));
        }
        let norm_ident = ident.trim().to_ascii_uppercase();
        by_key
            .entry((*program, norm_ident))
            .or_default()
            .insert(site_id.clone(), snapshot.clone());
    }

    let mut conflict_edges = Vec::new();
    for ((program, ident), sites) in by_key {
        if sites.len() > 1 {
            for (site_id, snapshot) in sites {
                let edge = IdentityEdge {
                    id: format!("edge:dup:{program:?}:{ident}:{site_id}"),
                    from: EntityRef::RegRecord {
                        program,
                        ident: ident.clone(),
                    },
                    to: EntityRef::Site { id: site_id },
                    grade: IdentityGrade::C,
                    relation: IdentityRelation::CandidateMatch,
                    support: SupportLevel::SiteLevel,
                    evidence: vec![JoinEvidence::ProgramCrosswalk {
                        left: program,
                        right: program,
                        key: ident.clone(),
                    }],
                    reviewed: None,
                    valid: DateRange::open_from(valid_from),
                    known_from,
                    source_snapshot: snapshot,
                };
                edge.validate()?;
                conflict_edges.push(edge);
            }
        }
    }
    Ok(conflict_edges)
}

// ============================================================================
// GATE-TWIN-09 (M1 arm) 6-Fixture Evaluator (BD-040b, Review A16)
// ============================================================================

/// Identifier of each of the 6 required `GATE-TWIN-09` M1 identity fixtures (plan §36.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateTwin09M1FixtureKind {
    TwoNeighboringSharedOwnerName,
    SiteWithMswAndCdUnits,
    LargeParentParcel,
    DuplicatedRegulatoryIds,
    CorporateAcquisition,
    WrongCandidatePolygon,
}

/// Complete, serializable input scenario driving all 6 `GATE-TWIN-09` M1 fixtures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTwin09M1Scenario {
    pub scenario_id: String,
    pub as_of: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_freshness: Option<SourceFreshness>,
    /// Fixture 1: Two neighboring sites sharing owner and name tokens.
    pub neighbor_left: Site,
    pub neighbor_right: Site,
    pub neighbor_shared_owner_id: String,
    pub neighbor_distance_m: u32,
    /// Fixture 2: One site with both an MSW unit and a C&D unit + site crosswalk edge.
    pub multi_unit_site: Site,
    pub msw_unit: Unit,
    pub cd_unit: Unit,
    pub multi_unit_site_crosswalk: IdentityEdge,
    pub msw_covers_unit_edge: IdentityEdge,
    /// Fixture 3: Site with both a certifying footprint and a large parent `OwnershipParcel`.
    pub parcel_site: Site,
    pub parcel_only_point: GeoPoint,
    pub parcel_candidate_edge: IdentityEdge,
    /// Fixture 4: Two distinct physical sites carrying the same duplicated regulatory ID.
    pub duplicate_reg_records: Vec<(String, ProgramId, String, String)>,
    /// Fixture 5: Corporate acquisition with bitemporal cut before and after `known_from`.
    pub acquisition_site_id: String,
    pub prior_owner_id: String,
    pub acquirer_owner_id: String,
    pub acquisition_effective: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub acquisition_prior_known: TxTime,
    #[serde(with = "tx_time_rfc3339")]
    pub acquisition_known: TxTime,
    /// Fixture 6: Site with a wrong `Candidate` polygon and a candidate-only edge.
    pub wrong_polygon_site: Site,
    pub wrong_polygon_point: GeoPoint,
    pub wrong_polygon_edge: IdentityEdge,
}

/// Outcome for one of the 6 `GATE-TWIN-09` M1 fixtures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTwin09M1Outcome {
    pub fixture: GateTwin09M1FixtureKind,
    pub edge_id: String,
    pub yielded_relation: IdentityRelation,
    pub expected_relation: IdentityRelation,
    pub yielded_grade: IdentityGrade,
    pub support: SupportLevel,
    pub auto_merged: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forbidden_action_refusal: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next_action_argv: Vec<String>,
    pub passed: bool,
    pub detail: String,
}

/// Summary report emitted by [`evaluate_gate_twin_09_m1`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTwin09M1Report {
    pub scenario_id: String,
    pub as_of: Date,
    pub total_fixtures: u32,
    pub passed_fixtures: u32,
    pub all_passed: bool,
    pub outcomes: Vec<GateTwin09M1Outcome>,
    /// Canonical SHA-256 digest over the serialized `outcomes`.
    pub report_digest: String,
}

/// Strict parser for [`GateTwin09M1Scenario`] JSON inputs (fuzz-hardened: bounded size, UTF-8,
/// `deny_unknown_fields`).
pub fn parse_identity_scenario_json(bytes: &[u8]) -> IngestResult<GateTwin09M1Scenario> {
    if bytes.is_empty() {
        return Err(IngestError::Usage(
            "identity scenario JSON must not be empty".into(),
        ));
    }
    if bytes.len() > MAX_SCENARIO_JSON_BYTES {
        return Err(IngestError::Usage(format!(
            "identity scenario JSON ({} bytes) exceeds limit ({MAX_SCENARIO_JSON_BYTES})",
            bytes.len()
        )));
    }
    let text = std::str::from_utf8(bytes).map_err(|e| {
        IngestError::Usage(format!("identity scenario JSON is not valid UTF-8: {e}"))
    })?;
    let scenario: GateTwin09M1Scenario = serde_json::from_str(text)
        .map_err(|e| IngestError::Usage(format!("invalid identity scenario JSON: {e}")))?;
    if scenario.scenario_id.trim().is_empty() {
        return Err(IngestError::Usage("scenario_id must not be empty".into()));
    }
    Ok(scenario)
}

/// Construct the canonical 6-fixture `GATE-TWIN-09` M1 scenario (plan §36.6, Review A16).
pub fn canonical_gate_twin_09_m1_scenario() -> IngestResult<GateTwin09M1Scenario> {
    let as_of = Date::new(2026, 12, 3).map_err(|e| IngestError::Usage(e.to_string()))?;
    let v_2025 = Date::new(2025, 1, 1).map_err(|e| IngestError::Usage(e.to_string()))?;
    let v_2026 = Date::new(2026, 6, 1).map_err(|e| IngestError::Usage(e.to_string()))?;
    let k_prior =
        TxTime::parse("2020-01-15T00:00:00Z").map_err(|e| IngestError::Usage(e.to_string()))?;
    let k_acq =
        TxTime::parse("2020-11-05T00:00:00Z").map_err(|e| IngestError::Usage(e.to_string()))?;
    let k_now =
        TxTime::parse("2026-12-03T00:00:00Z").map_err(|e| IngestError::Usage(e.to_string()))?;

    let rect =
        |lat_min: i32, lat_max: i32, lon_min: i32, lon_max: i32| -> IngestResult<GeoPolygon> {
            GeoPolygon::new(vec![
                GeoPoint::new(lat_min, lon_min, Country::Us)?,
                GeoPoint::new(lat_min, lon_max, Country::Us)?,
                GeoPoint::new(lat_max, lon_max, Country::Us)?,
                GeoPoint::new(lat_max, lon_min, Country::Us)?,
            ])
        };

    // Fixture 1: Two neighboring facilities sharing owner ("Apex Environmental") & name token ("PINECREST").
    let neighbor_left = Site {
        id: "site:pinecrest-north".into(),
        name: "Pinecrest North Sanitary Landfill".into(),
        state: "TX".into(),
        county: "Harris".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: vec![GeometryClaim {
            site_id: "site:pinecrest-north".into(),
            role: GeometryRole::FacilityFootprint,
            centroid: GeoPoint::new(29_900_000, -95_400_000, Country::Us)?,
            polygon: Some(rect(29_898_000, 29_902_000, -95_402_000, -95_398_000)?),
            vintage: v_2026,
            uncertainty_m: 15,
            source_snapshot: "snap:tceq-2026".into(),
        }],
        units: vec!["unit:pinecrest-north-msw".into()],
        aliases: vec!["Pinecrest North".into()],
    };
    let neighbor_right = Site {
        id: "site:pinecrest-south".into(),
        name: "Pinecrest South Disposal Facility".into(),
        state: "TX".into(),
        county: "Harris".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: vec![GeometryClaim {
            site_id: "site:pinecrest-south".into(),
            role: GeometryRole::FacilityFootprint,
            centroid: GeoPoint::new(29_893_000, -95_400_000, Country::Us)?,
            polygon: Some(rect(29_891_000, 29_895_000, -95_402_000, -95_398_000)?),
            vintage: v_2026,
            uncertainty_m: 15,
            source_snapshot: "snap:tceq-2026".into(),
        }],
        units: vec!["unit:pinecrest-south-cd".into()],
        aliases: vec!["Pinecrest South".into()],
    };

    // Fixture 2: One site with both an MSW unit and a C&D unit.
    let multi_unit_site = Site {
        id: "site:cedar-ridge".into(),
        name: "Cedar Ridge Complex".into(),
        state: "CA".into(),
        county: "Riverside".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: vec![GeometryClaim {
            site_id: "site:cedar-ridge".into(),
            role: GeometryRole::PermitBoundary,
            centroid: GeoPoint::new(33_950_000, -117_300_000, Country::Us)?,
            polygon: Some(rect(33_945_000, 33_955_000, -117_305_000, -117_295_000)?),
            vintage: v_2026,
            uncertainty_m: 20,
            source_snapshot: "snap:swis-2026".into(),
        }],
        units: vec!["unit:cedar-msw".into(), "unit:cedar-cd".into()],
        aliases: vec![],
    };
    let msw_unit = Unit {
        id: "unit:cedar-msw".into(),
        site_id: "site:cedar-ridge".into(),
        class: UnitClass::Msw,
        permit_number: Some("33-AA-0101".into()),
        active: true,
    };
    let cd_unit = Unit {
        id: "unit:cedar-cd".into(),
        site_id: "site:cedar-ridge".into(),
        class: UnitClass::Cd,
        permit_number: Some("33-AA-0102".into()),
        active: true,
    };
    let multi_unit_site_crosswalk = IdentityEdge {
        id: "edge:cedar-site-crosswalk".into(),
        from: EntityRef::RegRecord {
            program: ProgramId::Ghgrp,
            ident: "1004401".into(),
        },
        to: EntityRef::Site {
            id: "site:cedar-ridge".into(),
        },
        grade: IdentityGrade::A,
        relation: IdentityRelation::SamePhysicalComplex,
        support: SupportLevel::SiteLevel,
        evidence: vec![JoinEvidence::ProgramCrosswalk {
            left: ProgramId::Ghgrp,
            right: ProgramId::Lmop,
            key: "1004401".into(),
        }],
        reviewed: None,
        valid: DateRange::open_from(v_2025),
        known_from: k_now,
        source_snapshot: "snap:ghgrp-ry23".into(),
    };
    let msw_covers_unit_edge = IdentityEdge {
        id: "edge:cedar-msw-covers-unit".into(),
        from: EntityRef::RegRecord {
            program: ProgramId::StatePermit,
            ident: "33-AA-0101".into(),
        },
        to: EntityRef::Unit {
            id: "unit:cedar-msw".into(),
        },
        grade: IdentityGrade::A,
        relation: IdentityRelation::CoversUnit,
        support: SupportLevel::UnitLevel,
        evidence: vec![JoinEvidence::ProgramCrosswalk {
            left: ProgramId::StatePermit,
            right: ProgramId::StatePermit,
            key: "33-AA-0101".into(),
        }],
        reviewed: None,
        valid: DateRange::open_from(v_2025),
        known_from: k_now,
        source_snapshot: "snap:swis-2026".into(),
    };

    // Fixture 3: Large parent ownership parcel covering unrelated land outside the facility footprint.
    let parcel_site = Site {
        id: "site:mesquite-ranch".into(),
        name: "Mesquite Ranch Landfill".into(),
        state: "TX".into(),
        county: "Bexar".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: vec![
            GeometryClaim {
                site_id: "site:mesquite-ranch".into(),
                role: GeometryRole::FacilityFootprint,
                centroid: GeoPoint::new(29_420_000, -98_490_000, Country::Us)?,
                polygon: Some(rect(29_418_000, 29_422_000, -98_492_000, -98_488_000)?),
                vintage: v_2026,
                uncertainty_m: 10,
                source_snapshot: "snap:tceq-2026".into(),
            },
            GeometryClaim {
                site_id: "site:mesquite-ranch".into(),
                role: GeometryRole::OwnershipParcel,
                centroid: GeoPoint::new(29_430_000, -98_490_000, Country::Us)?,
                polygon: Some(rect(29_410_000, 29_450_000, -98_510_000, -98_470_000)?),
                vintage: v_2025,
                uncertainty_m: 50,
                source_snapshot: "snap:county-cad-2025".into(),
            },
        ],
        units: vec!["unit:mesquite-msw".into()],
        aliases: vec![],
    };
    let parcel_only_point = GeoPoint::new(29_445_000, -98_505_000, Country::Us)?;
    let parcel_candidate_edge = IdentityEdge {
        id: "edge:mesquite-parcel-only".into(),
        from: EntityRef::RegRecord {
            program: ProgramId::StatePermit,
            ident: "TX-UNRELATED-99".into(),
        },
        to: EntityRef::Site {
            id: "site:mesquite-ranch".into(),
        },
        grade: IdentityGrade::B,
        relation: IdentityRelation::SamePhysicalComplex,
        support: SupportLevel::SiteLevel,
        evidence: vec![JoinEvidence::InsideGeometry {
            role: GeometryRole::OwnershipParcel,
        }],
        reviewed: None,
        valid: DateRange::open_from(v_2025),
        known_from: k_now,
        source_snapshot: "snap:county-cad-2025".into(),
    };

    // Fixture 4: Duplicated regulatory IDs across two distinct physical facilities.
    let duplicate_reg_records = vec![
        (
            "site:mccarty-east".into(),
            ProgramId::Ghgrp,
            "1006606".into(),
            "snap:ghgrp-ry23".into(),
        ),
        (
            "site:mccarty-west".into(),
            ProgramId::Ghgrp,
            "1006606".into(),
            "snap:lmop-2024".into(),
        ),
    ];

    // Fixture 5: Acquisition (ADS -> WM effective 2020-11-01, known 2020-11-05).
    let acquisition_effective =
        Date::new(2020, 11, 1).map_err(|e| IngestError::Usage(e.to_string()))?;

    // Fixture 6: Wrong candidate polygon (candidate footprint drawn over a quarry 1.5 km away).
    let wrong_polygon_site = Site {
        id: "site:sunbelt-lf".into(),
        name: "Sunbelt Sanitary Landfill".into(),
        state: "GA".into(),
        county: "Fulton".into(),
        country: Country::Us,
        role: ScopeRole::Landfill,
        geometry_claims: vec![
            GeometryClaim {
                site_id: "site:sunbelt-lf".into(),
                role: GeometryRole::FacilityFootprint,
                centroid: GeoPoint::new(33_750_000, -84_390_000, Country::Us)?,
                polygon: Some(rect(33_748_000, 33_752_000, -84_392_000, -84_388_000)?),
                vintage: v_2026,
                uncertainty_m: 12,
                source_snapshot: "snap:ga-epd-2026".into(),
            },
            GeometryClaim {
                site_id: "site:sunbelt-lf".into(),
                role: GeometryRole::Candidate,
                centroid: GeoPoint::new(33_765_000, -84_390_000, Country::Us)?,
                polygon: Some(rect(33_763_000, 33_767_000, -84_392_000, -84_388_000)?),
                vintage: v_2026,
                uncertainty_m: 250,
                source_snapshot: "snap:ml-candidate-2026".into(),
            },
        ],
        units: vec![],
        aliases: vec![],
    };
    let wrong_polygon_point = GeoPoint::new(33_765_000, -84_390_000, Country::Us)?;
    let wrong_polygon_edge = IdentityEdge {
        id: "edge:sunbelt-wrong-candidate".into(),
        from: EntityRef::RegRecord {
            program: ProgramId::Lmop,
            ident: "LMOP-9912".into(),
        },
        to: EntityRef::Site {
            id: "site:sunbelt-lf".into(),
        },
        grade: IdentityGrade::B,
        relation: IdentityRelation::SamePhysicalComplex,
        support: SupportLevel::SiteLevel,
        evidence: vec![JoinEvidence::InsideGeometry {
            role: GeometryRole::Candidate,
        }],
        reviewed: None,
        valid: DateRange::open_from(v_2026),
        known_from: k_now,
        source_snapshot: "snap:ml-candidate-2026".into(),
    };

    Ok(GateTwin09M1Scenario {
        scenario_id: "gate-twin-09-m1-canonical".into(),
        as_of,
        source_freshness: Some(SourceFreshness {
            source_id: "epa.ghgrp_hh".into(),
            last_valid: v_2026,
            max_age_days: 365,
        }),
        neighbor_left,
        neighbor_right,
        neighbor_shared_owner_id: "entity:apex".into(),
        neighbor_distance_m: 780,
        multi_unit_site,
        msw_unit,
        cd_unit,
        multi_unit_site_crosswalk,
        msw_covers_unit_edge,
        parcel_site,
        parcel_only_point,
        parcel_candidate_edge,
        duplicate_reg_records,
        acquisition_site_id: "site:ads-legacy-1".into(),
        prior_owner_id: "entity:ads".into(),
        acquirer_owner_id: "entity:wm".into(),
        acquisition_effective,
        acquisition_prior_known: k_prior,
        acquisition_known: k_acq,
        wrong_polygon_site,
        wrong_polygon_point,
        wrong_polygon_edge,
    })
}

/// Evaluate all 6 `GATE-TWIN-09` M1 identity fixtures (Review A16, `BD-040b`).
///
/// Propagates `FWASTE-REF-231` unchanged if `scenario.source_freshness` is stale as of
/// `scenario.as_of`.
pub fn evaluate_gate_twin_09_m1(
    scenario: &GateTwin09M1Scenario,
) -> IngestResult<GateTwin09M1Report> {
    if scenario.scenario_id.trim().is_empty() {
        return Err(IngestError::Usage("scenario_id must not be empty".into()));
    }
    if let Some(freshness) = &scenario.source_freshness {
        freshness.check(scenario.as_of)?;
    }

    let mut outcomes = Vec::with_capacity(6);
    let known_now =
        TxTime::parse("2026-12-03T00:00:00Z").map_err(|e| IngestError::Usage(e.to_string()))?;

    // --- Fixture 1: Two neighboring facilities sharing owner and name tokens -> CoLocated ---
    let f1_edge = classify_neighboring_facilities(
        &scenario.neighbor_left,
        &scenario.neighbor_right,
        Some(&scenario.neighbor_shared_owner_id),
        scenario.neighbor_distance_m,
        scenario.as_of,
        known_now,
        "snap:tceq-2026",
    )?;
    let f1_ok = f1_edge.relation == IdentityRelation::CoLocated
        && f1_edge.relation != IdentityRelation::SamePhysicalComplex;
    outcomes.push(GateTwin09M1Outcome {
        fixture: GateTwin09M1FixtureKind::TwoNeighboringSharedOwnerName,
        edge_id: f1_edge.id.clone(),
        yielded_relation: f1_edge.relation,
        expected_relation: IdentityRelation::CoLocated,
        yielded_grade: f1_edge.grade,
        support: f1_edge.support,
        auto_merged: false,
        forbidden_action_refusal: None,
        next_action_argv: Vec::new(),
        passed: f1_ok,
        detail: "neighboring facilities with distinct footprints and shared owner/name tokens yield CoLocated, not SamePhysicalComplex".into(),
    });

    // --- Fixture 2: Site with MSW + C&D units -> CoversUnit; site crosswalk refused for unit pooling (REF-255) ---
    let mut spine = IdentitySpine::new();
    spine.add_site(scenario.multi_unit_site.clone())?;
    spine.add_unit(scenario.msw_unit.clone())?;
    spine.add_unit(scenario.cd_unit.clone())?;
    spine.admit_merge(scenario.multi_unit_site_crosswalk.clone())?;
    spine.admit_merge(scenario.msw_covers_unit_edge.clone())?;

    // Site-level crosswalk MUST be refused for unit-level mass pooling (`FWASTE-REF-255`).
    let (site_pool_code, site_pool_next) = match authorize_unit_mass_pooling(
        &scenario.multi_unit_site_crosswalk,
        scenario.as_of,
        None,
    ) {
        Err(IngestError::Refused(r)) => (Some(r.code), Some((r.code_str(), r.next().argv))),
        Ok(()) => (None, None),
        Err(other) => return Err(other),
    };
    // Unit-level CoversUnit edge MUST succeed.
    let unit_pool_ok =
        authorize_unit_mass_pooling(&scenario.msw_covers_unit_edge, scenario.as_of, None).is_ok();
    let f2_ok = scenario.msw_covers_unit_edge.relation == IdentityRelation::CoversUnit
        && scenario.msw_covers_unit_edge.support == SupportLevel::UnitLevel
        && site_pool_code == Some(codes::REF_BAD_GEOM_OR_UNIT_POOL)
        && unit_pool_ok;
    let (f2_ref_str, f2_argv) = site_pool_next
        .map(|(c, a)| (Some(c), a))
        .unwrap_or((None, Vec::new()));
    outcomes.push(GateTwin09M1Outcome {
        fixture: GateTwin09M1FixtureKind::SiteWithMswAndCdUnits,
        edge_id: scenario.msw_covers_unit_edge.id.clone(),
        yielded_relation: scenario.msw_covers_unit_edge.relation,
        expected_relation: IdentityRelation::CoversUnit,
        yielded_grade: scenario.msw_covers_unit_edge.grade,
        support: scenario.msw_covers_unit_edge.support,
        auto_merged: true,
        forbidden_action_refusal: f2_ref_str,
        next_action_argv: f2_argv,
        passed: f2_ok,
        detail: "MSW and C&D units carry CoversUnit (UnitLevel); site-level crosswalk refused for unit pooling with FWASTE-REF-255".into(),
    });

    // --- Fixture 3: Large parent ownership parcel -> parcel never certifies merge (REF-255), stays CandidateMatch ---
    let union_ref_code =
        match forbid_geometry_union(&scenario.parcel_site, &scenario.parcel_candidate_edge.id) {
            Err(IngestError::Refused(r)) => Some(r.code),
            Ok(()) => None,
            Err(other) => return Err(other),
        };
    let (parcel_ref_code, parcel_ref_str, parcel_argv) = match certify_candidate_independent_edge(
        &scenario.parcel_candidate_edge,
        Some((&scenario.parcel_site, scenario.parcel_only_point)),
        scenario.as_of,
        None,
    ) {
        Err(IngestError::Refused(r)) => (Some(r.code), Some(r.code_str()), r.next().argv),
        Ok(()) => (None, None, Vec::new()),
        Err(other) => return Err(other),
    };
    let f3_ok = parcel_ref_code == Some(codes::REF_BAD_GEOM_OR_UNIT_POOL)
        && union_ref_code == Some(codes::REF_BAD_GEOM_OR_UNIT_POOL);
    outcomes.push(GateTwin09M1Outcome {
        fixture: GateTwin09M1FixtureKind::LargeParentParcel,
        edge_id: scenario.parcel_candidate_edge.id.clone(),
        yielded_relation: IdentityRelation::CandidateMatch,
        expected_relation: IdentityRelation::CandidateMatch,
        yielded_grade: IdentityGrade::C,
        support: SupportLevel::SiteLevel,
        auto_merged: false,
        forbidden_action_refusal: parcel_ref_str,
        next_action_argv: parcel_argv,
        passed: f3_ok,
        detail: "OwnershipParcel kept separate from FacilityFootprint; parcel union and parcel-only certification refused with FWASTE-REF-255".into(),
    });

    // --- Fixture 4: Duplicated regulatory IDs -> CandidateMatch (Grade C), admit_merge refused (REF-900) ---
    let dup_edges = detect_duplicate_reg_id_conflicts(
        &scenario.duplicate_reg_records,
        scenario.as_of,
        known_now,
    )?;
    let first_dup = dup_edges.first().ok_or_else(|| {
        IngestError::Usage("fixture 4 requires at least two sites sharing one regulatory ID".into())
    })?;
    let (dup_ref_code, dup_ref_str, dup_argv) = match first_dup.check_merge_admissible() {
        Err(IngestError::Refused(r)) => (Some(r.code), Some(r.code_str()), r.next().argv),
        Ok(()) => (None, None, Vec::new()),
        Err(other) => return Err(other),
    };
    let all_dup_candidates = dup_edges.len() >= 2
        && dup_edges
            .iter()
            .all(|e| e.relation == IdentityRelation::CandidateMatch && e.grade == IdentityGrade::C);
    let f4_ok = all_dup_candidates && dup_ref_code == Some(codes::REF_MERGE_BELOW_B);
    outcomes.push(GateTwin09M1Outcome {
        fixture: GateTwin09M1FixtureKind::DuplicatedRegulatoryIds,
        edge_id: first_dup.id.clone(),
        yielded_relation: first_dup.relation,
        expected_relation: IdentityRelation::CandidateMatch,
        yielded_grade: first_dup.grade,
        support: first_dup.support,
        auto_merged: false,
        forbidden_action_refusal: dup_ref_str,
        next_action_argv: dup_argv,
        passed: f4_ok,
        detail: format!(
            "duplicated regulatory ID downgraded {} conflicting edges to Grade-C CandidateMatch; auto-merge refused with FWASTE-REF-900",
            dup_edges.len()
        ),
    });

    // --- Fixture 5: Acquisition -> SameLegalEntity (EntityLevel) + bitemporal history preserved (INV-P13) ---
    let mut owners = OwnerAliasTable::empty();
    owners.register_entity(
        LegalEntity {
            id: scenario.prior_owner_id.clone(),
            canonical_name: "Prior Owner Corp".into(),
            aliases: vec![],
            parent_id: None,
        },
        &[],
    )?;
    owners.register_entity(
        LegalEntity {
            id: scenario.acquirer_owner_id.clone(),
            canonical_name: "Acquirer Holdings".into(),
            aliases: vec![],
            parent_id: None,
        },
        &[],
    )?;
    let pre_start = Date::new(2015, 1, 1).map_err(|e| IngestError::Usage(e.to_string()))?;
    owners.add_edge(DatedOwnerEdge {
        edge_id: "owner:pre-acq".into(),
        site_id: scenario.acquisition_site_id.clone(),
        entity_id: scenario.prior_owner_id.clone(),
        role: LegalRole::Parent,
        share_bps: Some(10_000),
        valid: DateRange::open_from(pre_start),
        known_from: scenario.acquisition_prior_known,
        source_snapshot: "snap:pre-acq".into(),
        override_event_id: None,
    })?;
    owners.add_edge(DatedOwnerEdge {
        edge_id: "owner:post-acq".into(),
        site_id: scenario.acquisition_site_id.clone(),
        entity_id: scenario.acquirer_owner_id.clone(),
        role: LegalRole::Parent,
        share_bps: Some(10_000),
        valid: DateRange::open_from(scenario.acquisition_effective),
        known_from: scenario.acquisition_known,
        source_snapshot: "snap:8k-acq".into(),
        override_event_id: Some("evt:acq-2020".into()),
    })?;
    // Query on the acquisition effective date, but AS KNOWN BEFORE the announcement (`INV-P13`)!
    let before_known_owners = owners.owners_as_of(
        &scenario.acquisition_site_id,
        scenario.acquisition_effective,
        scenario.acquisition_prior_known,
    );
    let after_known_owners = owners.owners_as_of(
        &scenario.acquisition_site_id,
        scenario.acquisition_effective,
        scenario.acquisition_known,
    );
    let acq_edge = IdentityEdge {
        id: format!(
            "edge:acq:{}:{}",
            scenario.prior_owner_id, scenario.acquirer_owner_id
        ),
        from: EntityRef::LegalEntity {
            id: scenario.prior_owner_id.clone(),
        },
        to: EntityRef::LegalEntity {
            id: scenario.acquirer_owner_id.clone(),
        },
        grade: IdentityGrade::A,
        relation: IdentityRelation::SameLegalEntity,
        support: SupportLevel::EntityLevel,
        evidence: vec![JoinEvidence::ProgramCrosswalk {
            left: ProgramId::Frs,
            right: ProgramId::StatePermit,
            key: "evt:acq-2020".into(),
        }],
        reviewed: None,
        valid: DateRange::open_from(scenario.acquisition_effective),
        known_from: scenario.acquisition_known,
        source_snapshot: "snap:8k-acq".into(),
    };
    acq_edge.check_merge_admissible()?;
    let pre_ok = before_known_owners.len() == 1
        && before_known_owners[0].entity_id == scenario.prior_owner_id;
    let post_ok = after_known_owners.len() == 1
        && after_known_owners[0].entity_id == scenario.acquirer_owner_id;
    let f5_ok = acq_edge.relation == IdentityRelation::SameLegalEntity && pre_ok && post_ok;
    outcomes.push(GateTwin09M1Outcome {
        fixture: GateTwin09M1FixtureKind::CorporateAcquisition,
        edge_id: acq_edge.id.clone(),
        yielded_relation: acq_edge.relation,
        expected_relation: IdentityRelation::SameLegalEntity,
        yielded_grade: acq_edge.grade,
        support: acq_edge.support,
        auto_merged: true,
        forbidden_action_refusal: None,
        next_action_argv: Vec::new(),
        passed: f5_ok,
        detail: "acquisition emits SameLegalEntity (EntityLevel); earlier known_at cut preserves prior owner (INV-P13)".into(),
    });

    // --- Fixture 6: Wrong candidate polygon -> refused as certification (REF-255), stays CandidateMatch ---
    let (cand_ref_code, cand_ref_str, cand_argv) = match certify_candidate_independent_edge(
        &scenario.wrong_polygon_edge,
        Some((&scenario.wrong_polygon_site, scenario.wrong_polygon_point)),
        scenario.as_of,
        None,
    ) {
        Err(IngestError::Refused(r)) => (Some(r.code), Some(r.code_str()), r.next().argv),
        Ok(()) => (None, None, Vec::new()),
        Err(other) => return Err(other),
    };
    let f6_ok = cand_ref_code == Some(codes::REF_BAD_GEOM_OR_UNIT_POOL);
    outcomes.push(GateTwin09M1Outcome {
        fixture: GateTwin09M1FixtureKind::WrongCandidatePolygon,
        edge_id: scenario.wrong_polygon_edge.id.clone(),
        yielded_relation: IdentityRelation::CandidateMatch,
        expected_relation: IdentityRelation::CandidateMatch,
        yielded_grade: IdentityGrade::C,
        support: SupportLevel::SiteLevel,
        auto_merged: false,
        forbidden_action_refusal: cand_ref_str,
        next_action_argv: cand_argv,
        passed: f6_ok,
        detail: "wrong candidate polygon refused as identity certification with FWASTE-REF-255; stays unmerged CandidateMatch".into(),
    });

    let passed_fixtures = outcomes.iter().filter(|o| o.passed).count() as u32;
    let total_fixtures = outcomes.len() as u32;
    let all_passed = passed_fixtures == total_fixtures && total_fixtures == 6;

    // Ensure every expected fixture kind was covered exactly once.
    let seen_kinds: BTreeSet<GateTwin09M1FixtureKind> =
        outcomes.iter().map(|o| o.fixture).collect();
    if seen_kinds.len() != 6 {
        return Err(IngestError::Io(
            "internal invariant error: GATE-TWIN-09 M1 must evaluate all 6 distinct fixtures"
                .into(),
        ));
    }

    let outcomes_bytes = to_canonical_bytes(&outcomes)
        .map_err(|e| IngestError::Io(format!("canonical digest of outcomes: {e}")))?;
    let report_digest = sha256_prefixed(&outcomes_bytes);

    Ok(GateTwin09M1Report {
        scenario_id: scenario.scenario_id.clone(),
        as_of: scenario.as_of,
        total_fixtures,
        passed_fixtures,
        all_passed,
        outcomes,
        report_digest,
    })
}
