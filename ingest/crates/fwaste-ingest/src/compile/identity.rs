//! Identity spine: `Site`, `Unit`, `RegRecord`, `LegalEntity`, `Event`, `Node`; join grades `A`/`B`/`C`/`U`
//! (`BD-040`, `GATE-TWIN-02`, `ADR-TWIN-07`, `ADR-TWIN-08`, `INV-TWIN-4`, `INV-TWIN-6`, review A16).
//!
//! Key guarantees:
//! - Geometry claims on a [`Site`] are stored separately by [`GeometryRole`] with independent vintage and
//!   uncertainty — NEVER unioned into one polygon (review A16).
//! - Grades belong on [`IdentityEdge`]s only (`A`, `B`, `C`, `U`), paired with a typed [`IdentityRelation`]
//!   and [`SupportLevel`].
//! - **`INV-TWIN-4` (`FWASTE-REF-900`, exit 3):** no identity merge below grade `B` without explicit review.
//! - **Review A16 (`FWASTE-REF-255`, exit 3):** candidate/parcel geometry never certifies a join, and a
//!   site-level crosswalk (`SamePhysicalComplex`) is refused for unit-level mass pooling (`CoversUnit`).
//! - Merges and splits are reversible bitemporal events; reading at `(valid_date, known_at)` never leaks
//!   later splits/merges (`INV-TWIN-6`, `INV-P13`).
//! - **`GATE-TWIN-02`:** LMOP ↔ GHGRP crosswalk links on normalized 7-digit GHGRP ID (Grade A) without
//!   relying on exact name equality.

use crate::compile::tx_time_rfc3339;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Country scope (`US` or `CA`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Country {
    Us,
    Ca,
}

/// Primary physical role of a site (`ADR-TWIN-07`, `ADJ-25`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeRole {
    Landfill,
    TransferStation,
    Mrf,
    CompostAd,
    Wte,
    RailBargeTerminal,
    SubtitleC,
}

/// Permitted unit / cell group waste class (`ADR-TWIN-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitClass {
    Msw,
    Cd,
    Industrial,
    Closed,
}

/// Regulatory program identifier (`ADR-TWIN-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgramId {
    Ghgrp,
    Lmop,
    Frs,
    IcisAir,
    Npdes,
    RcraInfo,
    StatePermit,
    CanadianId,
}

/// Identity join grade (`ADR-TWIN-08`). Grades live on edges only — never on entities.
///
/// Ordered so `U < C < B < A`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IdentityGrade {
    U,
    C,
    B,
    A,
}

impl IdentityGrade {
    /// Whether this grade meets the minimum auto-merge threshold (`INV-TWIN-4`: grade `B` or `A`).
    pub const fn meets_auto_merge_bar(self) -> bool {
        matches!(self, IdentityGrade::A | IdentityGrade::B)
    }
}

/// Typed assertion carried by an [`IdentityEdge`] (review A16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityRelation {
    SamePhysicalComplex,
    CoversUnit,
    CoLocated,
    SameLegalEntity,
    CandidateMatch,
}

/// Granularity of an [`IdentityEdge`] assertion (review A16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportLevel {
    SiteLevel,
    UnitLevel,
    EntityLevel,
}

/// Geometry claim provenance role (`ADR-TWIN-07`, amended after review A16).
///
/// Separately sourced geometry claims are NEVER unioned into one polygon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryRole {
    FacilityFootprint,
    PermitBoundary,
    OwnershipParcel,
    UnitGeometry,
    Candidate,
}

impl GeometryRole {
    /// Only actual facility footprints, permit boundaries, and unit geometries may certify a Grade-B join.
    /// Ownership parcels and candidate footprints are explicitly refused (`FWASTE-REF-255`, review A16).
    pub const fn certifies_identity_join(self) -> bool {
        matches!(
            self,
            GeometryRole::FacilityFootprint
                | GeometryRole::PermitBoundary
                | GeometryRole::UnitGeometry
        )
    }
}

/// Exact integer-microdegree WGS84 coordinate (`lat_e6 = lat * 1_000_000`, `lon_e6 = lon * 1_000_000`).
///
/// Stored as integers so serialization is canonical and free of IEEE-754 formatting drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeoPoint {
    pub lat_e6: i32,
    pub lon_e6: i32,
}

impl GeoPoint {
    /// Construct and validate a WGS84 point in microdegrees, checking North American sign / placeholder defects.
    pub fn new(lat_e6: i32, lon_e6: i32, country: Country) -> IngestResult<Self> {
        if !(-90_000_000..=90_000_000).contains(&lat_e6)
            || !(-180_000_000..=180_000_000).contains(&lon_e6)
        {
            return Err(IngestRefusal::new(
                codes::REF_COORD_DEFECT,
                format!("coordinate out of WGS84 bounds: lat_e6={lat_e6}, lon_e6={lon_e6}"),
            )
            .with_arg("<edge>", "geo:point")
            .into());
        }
        // GA placeholder (90, 0) or Null Island (0, 0)
        if (lat_e6 == 90_000_000 && lon_e6 == 0) || (lat_e6 == 0 && lon_e6 == 0) {
            return Err(IngestRefusal::new(
                codes::REF_COORD_DEFECT,
                format!("placeholder coordinate rejected: lat_e6={lat_e6}, lon_e6={lon_e6}"),
            )
            .with_arg("<edge>", "geo:point")
            .into());
        }
        // US and Canada lie in the Northern & Western hemispheres (except tiny Aleutian islands > +172E;
        // landfills in continental US/CA must have negative longitude — catches BC AMS positive longitude defect!).
        if matches!(country, Country::Us | Country::Ca) && (lat_e6 < 18_000_000 || lon_e6 >= 0) {
            return Err(IngestRefusal::new(
                codes::REF_COORD_DEFECT,
                format!(
                    "North American coordinate sign/bounds defect for {country:?}: lat_e6={lat_e6}, lon_e6={lon_e6}"
                ),
            )
            .with_arg("<edge>", "geo:point")
            .into());
        }
        Ok(Self { lat_e6, lon_e6 })
    }

    /// Great-circle Haversine distance in whole meters (rounded to nearest meter).
    pub fn distance_meters(self, other: Self) -> u32 {
        const EARTH_RADIUS_M: f64 = 6_371_008.8;
        let lat1 = (f64::from(self.lat_e6) / 1_000_000.0).to_radians();
        let lon1 = (f64::from(self.lon_e6) / 1_000_000.0).to_radians();
        let lat2 = (f64::from(other.lat_e6) / 1_000_000.0).to_radians();
        let lon2 = (f64::from(other.lon_e6) / 1_000_000.0).to_radians();
        let dlat = lat2 - lat1;
        let dlon = lon2 - lon1;
        let a = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
        let c = 2.0 * a.clamp(0.0, 1.0).sqrt().asin();
        (EARTH_RADIUS_M * c).round() as u32
    }
}

/// Simple closed polygon in integer microdegrees for point-in-polygon checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeoPolygon {
    pub vertices: Vec<GeoPoint>,
}

impl GeoPolygon {
    pub fn new(vertices: Vec<GeoPoint>) -> IngestResult<Self> {
        if vertices.len() < 3 {
            return Err(IngestError::Usage(
                "polygon requires at least 3 vertices".into(),
            ));
        }
        Ok(Self { vertices })
    }

    /// Deterministic even-odd ray-casting containment test (inclusive of boundary vertices).
    pub fn contains(&self, p: GeoPoint) -> bool {
        if self.vertices.len() < 3 {
            return false;
        }
        let px = i64::from(p.lon_e6);
        let py = i64::from(p.lat_e6);
        let mut inside = false;
        let n = self.vertices.len();
        for i in 0..n {
            let a = self.vertices[i];
            let b = self.vertices[(i + 1) % n];
            let ax = i64::from(a.lon_e6);
            let ay = i64::from(a.lat_e6);
            let bx = i64::from(b.lon_e6);
            let by = i64::from(b.lat_e6);
            // Exact boundary check (collinear & within bounding box)
            let cross = (px - ax) * (by - ay) - (py - ay) * (bx - ax);
            if cross == 0
                && px >= ax.min(bx)
                && px <= ax.max(bx)
                && py >= ay.min(by)
                && py <= ay.max(by)
            {
                return true;
            }
            let intersects = (ay > py) != (by > py);
            if intersects {
                let lhs = i128::from(px - ax) * i128::from(by - ay);
                let rhs = i128::from(bx - ax) * i128::from(py - ay);
                let crosses_right = if by > ay { lhs < rhs } else { lhs > rhs };
                if crosses_right {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

/// Separately sourced geometry claim attached to a [`Site`] (`ADR-TWIN-07`, review A16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryClaim {
    pub site_id: String,
    pub role: GeometryRole,
    pub centroid: GeoPoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polygon: Option<GeoPolygon>,
    pub vintage: Date,
    pub uncertainty_m: u32,
    pub source_snapshot: String,
}

impl GeometryClaim {
    pub fn validate(&self, country: Country) -> IngestResult<()> {
        require_non_empty("site_id", &self.site_id)?;
        require_non_empty("source_snapshot", &self.source_snapshot)?;
        GeoPoint::new(self.centroid.lat_e6, self.centroid.lon_e6, country)?;
        if let Some(poly) = &self.polygon {
            if poly.vertices.len() < 3 {
                return Err(IngestError::Usage(
                    "geometry claim polygon requires >= 3 vertices".into(),
                ));
            }
            for v in &poly.vertices {
                GeoPoint::new(v.lat_e6, v.lon_e6, country)?;
            }
        }
        Ok(())
    }
}

/// Closed-open valid-time date interval `[start, end)`. `end = None` means open-ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DateRange {
    pub start: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Date>,
}

impl DateRange {
    pub fn new(start: Date, end: Option<Date>) -> IngestResult<Self> {
        if let Some(e) = end
            && e <= start
        {
            return Err(IngestError::Usage(format!(
                "DateRange end ({e}) must strictly exceed start ({start})"
            )));
        }
        Ok(Self { start, end })
    }

    pub fn open_from(start: Date) -> Self {
        Self { start, end: None }
    }

    pub fn contains(self, d: Date) -> bool {
        d >= self.start && self.end.is_none_or(|e| d < e)
    }
}

/// Physical landfill complex (`ADR-TWIN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub state: String,
    pub county: String,
    pub country: Country,
    pub role: ScopeRole,
    /// Separately sourced geometry claims — NEVER unioned into one polygon!
    pub geometry_claims: Vec<GeometryClaim>,
    pub units: Vec<String>,
    pub aliases: Vec<String>,
}

impl Site {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("site.id", &self.id)?;
        require_non_empty("site.name", &self.name)?;
        require_non_empty("site.state", &self.state)?;
        for claim in &self.geometry_claims {
            if claim.site_id != self.id {
                return Err(IngestError::Usage(format!(
                    "geometry claim site_id {:?} does not match site {:?}",
                    claim.site_id, self.id
                )));
            }
            claim.validate(self.country)?;
        }
        Ok(())
    }

    /// Check whether `point` lies inside a certifying geometry (`FacilityFootprint`, `PermitBoundary`,
    /// or `UnitGeometry`), explicitly returning `Err(FWASTE-REF-255)` if it falls ONLY inside an
    /// `OwnershipParcel` or `Candidate` polygon (review A16).
    pub fn check_point_geometry_certification(
        &self,
        edge_id: &str,
        point: GeoPoint,
    ) -> IngestResult<Option<GeometryRole>> {
        let mut saw_non_certifying: Option<GeometryRole> = None;
        for claim in &self.geometry_claims {
            if let Some(poly) = &claim.polygon
                && poly.contains(point)
            {
                if claim.role.certifies_identity_join() {
                    return Ok(Some(claim.role));
                }
                saw_non_certifying = Some(claim.role);
            }
        }
        if let Some(bad_role) = saw_non_certifying {
            return Err(IngestRefusal::new(
                codes::REF_BAD_GEOM_OR_UNIT_POOL,
                format!(
                    "point lies only inside non-certifying geometry role {bad_role:?} on site {} \
                     (review A16: parcels and candidate polygons never certify identity joins)",
                    self.id
                ),
            )
            .with_arg("<edge>", edge_id)
            .into());
        }
        Ok(None)
    }
}

/// Permitted unit or cell group within a [`Site`] (`ADR-TWIN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub id: String,
    pub site_id: String,
    pub class: UnitClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permit_number: Option<String>,
    pub active: bool,
}

impl Unit {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("unit.id", &self.id)?;
        require_non_empty("unit.site_id", &self.site_id)?;
        Ok(())
    }
}

/// One regulatory program record (`ADR-TWIN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegRecord {
    pub program: ProgramId,
    pub ident: String,
    pub valid: DateRange,
    pub source_snapshot: String,
}

impl RegRecord {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("reg_record.ident", &self.ident)?;
        require_non_empty("reg_record.source_snapshot", &self.source_snapshot)?;
        DateRange::new(self.valid.start, self.valid.end)?;
        Ok(())
    }
}

/// Legal entity (permittee, owner, operator, or parent company; `ADR-TWIN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegalEntity {
    pub id: String,
    pub canonical_name: String,
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

impl LegalEntity {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("legal_entity.id", &self.id)?;
        require_non_empty("legal_entity.canonical_name", &self.canonical_name)?;
        if self.parent_id.as_deref() == Some(self.id.as_str()) {
            return Err(IngestError::Usage(format!(
                "legal entity {:?} cannot be its own parent",
                self.id
            )));
        }
        Ok(())
    }
}

/// Corporate, regulatory, or permit lifecycle event (`ADR-TWIN-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Acquisition,
    DivestitureDecree,
    PermitRenewal,
    ExpansionApproval,
    TitleVRevision,
    Closure,
}

/// Dated domain event (`ADR-TWIN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: String,
    pub kind: EventKind,
    pub sites: Vec<String>,
    pub entities: Vec<String>,
    pub effective: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
    pub note: String,
}

impl Event {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("event.id", &self.id)?;
        require_non_empty("event.source_snapshot", &self.source_snapshot)?;
        Ok(())
    }
}

/// Non-landfill network node (`ADR-TWIN-07`, `ADJ-25`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    TransferStation,
    Mrf,
    CompostAd,
    Wte,
    RailBargeTerminal,
    SubtitleC,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub kind: NodeKind,
    pub state: String,
    pub country: Country,
    pub location: GeoPoint,
    pub source_snapshot: String,
}

impl Node {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("node.id", &self.id)?;
        require_non_empty("node.name", &self.name)?;
        require_non_empty("node.state", &self.state)?;
        require_non_empty("node.source_snapshot", &self.source_snapshot)?;
        GeoPoint::new(self.location.lat_e6, self.location.lon_e6, self.country)?;
        Ok(())
    }
}

/// Polymorphic endpoint of an [`IdentityEdge`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntityRef {
    Site { id: String },
    Unit { id: String },
    RegRecord { program: ProgramId, ident: String },
    LegalEntity { id: String },
    Node { id: String },
}

/// Typed justification attached to an [`IdentityEdge`] (`ADR-TWIN-08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum JoinEvidence {
    SameFrsId {
        frs_id: String,
    },
    ProgramCrosswalk {
        left: ProgramId,
        right: ProgramId,
        key: String,
    },
    InsideGeometry {
        role: GeometryRole,
    },
    PointWithin {
        meters: u32,
    },
    NameToken {
        token: String,
    },
    CountyMatch {
        state: String,
        county: String,
    },
}

/// Human adjudication reference permitting a below-B merge (`INV-TWIN-4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRef {
    pub reviewer: String,
    pub ticket: String,
    #[serde(with = "tx_time_rfc3339")]
    pub reviewed_at: TxTime,
}

impl ReviewRef {
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("review.reviewer", &self.reviewer)?;
        require_non_empty("review.ticket", &self.ticket)?;
        Ok(())
    }
}

/// Graded, typed, bitemporal identity edge (`ADR-TWIN-08`, review A16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityEdge {
    pub id: String,
    pub from: EntityRef,
    pub to: EntityRef,
    pub grade: IdentityGrade,
    pub relation: IdentityRelation,
    pub support: SupportLevel,
    pub evidence: Vec<JoinEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed: Option<ReviewRef>,
    pub valid: DateRange,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Generic landfill/geographic tokens that are NOT distinctive enough to support a Grade-B join.
const GENERIC_TOKENS: &[&str] = &[
    "LANDFILL",
    "SANITARY",
    "SOLID",
    "WASTE",
    "DISPOSAL",
    "FACILITY",
    "SITE",
    "REGIONAL",
    "COUNTY",
    "CITY",
    "MUNICIPAL",
    "ENVIRONMENTAL",
    "SERVICES",
    "MANAGEMENT",
    "INC",
    "LLC",
    "CORP",
    "CO",
    "LP",
    "LTD",
    "THE",
    "OF",
    "AND",
    "NO",
    "UNIT",
    "CELL",
    "LF",
    "SWLF",
    "MSW",
    "CD",
];

/// Extract uppercase alphanumeric distinctive name tokens (length ≥ 3, excluding generic waste nouns).
pub fn distinctive_name_tokens(name: &str) -> BTreeSet<String> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|raw| {
            let tok = raw.trim().to_ascii_uppercase();
            if tok.len() >= 3
                && !tok.chars().all(|c| c.is_ascii_digit())
                && !GENERIC_TOKENS.contains(&tok.as_str())
            {
                Some(tok)
            } else {
                None
            }
        })
        .collect()
}

impl IdentityEdge {
    /// Validate structural, geometric, and evidence invariants (`ADR-TWIN-08`, review A16).
    ///
    /// Refuses:
    /// - `FWASTE-REF-255` (exit 3): if a Grade-B edge relies on `OwnershipParcel` or `Candidate` geometry;
    /// - `FWASTE-REF-903` (exit 4): if a `PointWithin` coordinate distance exceeds 10 km on a physical match.
    pub fn validate(&self) -> IngestResult<()> {
        require_non_empty("edge.id", &self.id)?;
        require_non_empty("edge.source_snapshot", &self.source_snapshot)?;
        if self.from == self.to {
            return Err(IngestError::Usage(format!(
                "self-referencing identity edge {} is invalid",
                self.id
            )));
        }
        DateRange::new(self.valid.start, self.valid.end)?;
        if let Some(rev) = &self.reviewed {
            rev.validate()?;
        }

        // Check coordinate defect (> 10 km apart) on asserted physical identity edges.
        if matches!(
            self.relation,
            IdentityRelation::SamePhysicalComplex | IdentityRelation::CoversUnit
        ) {
            for ev in &self.evidence {
                if let JoinEvidence::PointWithin { meters } = ev
                    && *meters > 10_000
                {
                    return Err(IngestRefusal::new(
                        codes::REF_COORD_DEFECT,
                        format!(
                            "edge {} asserts {:?} across {meters}m (> 10,000m coordinate defect threshold)",
                            self.id, self.relation
                        ),
                    )
                    .with_arg("<edge>", &self.id)
                    .into());
                }
            }
        }

        // Review A16: candidate or parcel geometry can NEVER certify an identity edge!
        let has_bad_geom = self.evidence.iter().any(|ev| {
            matches!(
                ev,
                JoinEvidence::InsideGeometry { role } if !role.certifies_identity_join()
            )
        });
        let has_good_geom = self.evidence.iter().any(|ev| {
            matches!(
                ev,
                JoinEvidence::InsideGeometry { role } if role.certifies_identity_join()
            )
        });
        let has_point_1km = self
            .evidence
            .iter()
            .any(|ev| matches!(ev, JoinEvidence::PointWithin { meters } if *meters <= 1_000));
        let has_distinctive_token = self.evidence.iter().any(|ev| {
            matches!(
                ev,
                JoinEvidence::NameToken { token } if !distinctive_name_tokens(token).is_empty()
            )
        });
        let has_grade_a_key = self.evidence.iter().any(|ev| match ev {
            JoinEvidence::SameFrsId { frs_id } => !frs_id.trim().is_empty(),
            JoinEvidence::ProgramCrosswalk { key, .. } => !key.trim().is_empty(),
            _ => false,
        });

        match self.grade {
            IdentityGrade::A => {
                if !has_grade_a_key {
                    return Err(IngestError::Usage(format!(
                        "grade-A edge {} requires SameFrsId or ProgramCrosswalk evidence",
                        self.id
                    )));
                }
            }
            IdentityGrade::B => {
                if has_bad_geom && !has_good_geom && !(has_point_1km && has_distinctive_token) {
                    return Err(IngestRefusal::new(
                        codes::REF_BAD_GEOM_OR_UNIT_POOL,
                        format!(
                            "grade-B edge {} certified only by OwnershipParcel or Candidate geometry (review A16)",
                            self.id
                        ),
                    )
                    .with_arg("<edge>", &self.id)
                    .into());
                }
                if !has_good_geom && !(has_point_1km && has_distinctive_token) {
                    return Err(IngestError::Usage(format!(
                        "grade-B edge {} requires certifying geometry or (PointWithin <= 1000m + distinctive NameToken)",
                        self.id
                    )));
                }
            }
            IdentityGrade::C => {
                if self.evidence.is_empty() {
                    return Err(IngestError::Usage(format!(
                        "grade-C edge {} requires screening evidence",
                        self.id
                    )));
                }
            }
            IdentityGrade::U => {}
        }
        Ok(())
    }

    /// Enforce `INV-TWIN-4`: refuse merging below grade `B` without an explicit [`ReviewRef`] (`FWASTE-REF-900`, exit 3).
    pub fn check_merge_admissible(&self) -> IngestResult<()> {
        self.validate()?;
        if (!self.grade.meets_auto_merge_bar() || self.relation == IdentityRelation::CandidateMatch)
            && self.reviewed.is_none()
        {
            return Err(IngestRefusal::new(
                codes::REF_MERGE_BELOW_B,
                format!(
                    "identity merge on edge {} refused: grade {:?}, relation {:?} below Grade B without review (INV-TWIN-4)",
                    self.id, self.grade, self.relation
                ),
            )
            .with_arg("<edge>", &self.id)
            .with_evidence(format!("grade={:?}, relation={:?}", self.grade, self.relation))
            .into());
        }
        Ok(())
    }

    /// Enforce review A16: a site-level crosswalk (`SamePhysicalComplex` / `SiteLevel`) NEVER authorizes
    /// unit-level mass pooling (`FWASTE-REF-255`, exit 3).
    pub fn check_unit_pooling_allowed(&self) -> IngestResult<()> {
        self.check_merge_admissible()?;
        if self.support != SupportLevel::UnitLevel || self.relation != IdentityRelation::CoversUnit
        {
            return Err(IngestRefusal::new(
                codes::REF_BAD_GEOM_OR_UNIT_POOL,
                format!(
                    "edge {} has support {:?} and relation {:?}; site-level crosswalk cannot authorize \
                     unit-level mass pooling (review A16)",
                    self.id, self.support, self.relation
                ),
            )
            .with_arg("<edge>", &self.id)
            .with_evidence(format!(
                "support={:?}, relation={:?}",
                self.support, self.relation
            ))
            .into());
        }
        Ok(())
    }
}

/// Reversible split event that terminates an [`IdentityEdge`] from `effective` onward without deleting history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitEvent {
    pub edge_id: String,
    pub effective: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub reason: String,
}

/// In-memory bitemporal identity spine (`BD-040`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentitySpine {
    pub sites: BTreeMap<String, Site>,
    pub units: BTreeMap<String, Unit>,
    pub reg_records: Vec<RegRecord>,
    pub entities: BTreeMap<String, LegalEntity>,
    pub events: BTreeMap<String, Event>,
    pub nodes: BTreeMap<String, Node>,
    pub edges: BTreeMap<String, IdentityEdge>,
    pub splits: Vec<SplitEvent>,
}

impl IdentitySpine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_site(&mut self, site: Site) -> IngestResult<()> {
        site.validate()?;
        self.sites.insert(site.id.clone(), site);
        Ok(())
    }

    pub fn add_unit(&mut self, unit: Unit) -> IngestResult<()> {
        unit.validate()?;
        if !self.sites.contains_key(&unit.site_id) {
            return Err(IngestError::Usage(format!(
                "unit {} references unknown site {}",
                unit.id, unit.site_id
            )));
        }
        if let Some(site) = self.sites.get_mut(&unit.site_id)
            && !site.units.contains(&unit.id)
        {
            site.units.push(unit.id.clone());
        }
        self.units.insert(unit.id.clone(), unit);
        Ok(())
    }

    pub fn add_reg_record(&mut self, rec: RegRecord) -> IngestResult<()> {
        rec.validate()?;
        self.reg_records.push(rec);
        Ok(())
    }

    pub fn add_entity(&mut self, entity: LegalEntity) -> IngestResult<()> {
        entity.validate()?;
        self.entities.insert(entity.id.clone(), entity);
        Ok(())
    }

    pub fn add_event(&mut self, event: Event) -> IngestResult<()> {
        event.validate()?;
        self.events.insert(event.id.clone(), event);
        Ok(())
    }

    pub fn add_node(&mut self, node: Node) -> IngestResult<()> {
        node.validate()?;
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    /// Record a candidate (screening-only) edge WITHOUT merging it.
    pub fn record_candidate_edge(&mut self, edge: IdentityEdge) -> IngestResult<()> {
        edge.validate()?;
        if edge.relation != IdentityRelation::CandidateMatch {
            return Err(IngestError::Usage(
                "record_candidate_edge only accepts IdentityRelation::CandidateMatch".into(),
            ));
        }
        self.edges.insert(edge.id.clone(), edge);
        Ok(())
    }

    /// Admit a merge edge into the spine, enforcing `INV-TWIN-4` (`FWASTE-REF-900`) and review A16 (`FWASTE-REF-255`).
    pub fn admit_merge(&mut self, edge: IdentityEdge) -> IngestResult<()> {
        edge.check_merge_admissible()?;
        self.edges.insert(edge.id.clone(), edge);
        Ok(())
    }

    /// Record a reversible split event terminating `edge_id` starting at `effective`, known from `known_from`.
    /// Refuses backdating `known_from` prior to the edge's own `known_from` with `FWASTE-REF-208` (`INV-P13`).
    pub fn split_edge(
        &mut self,
        edge_id: &str,
        effective: Date,
        known_from: TxTime,
        reason: impl Into<String>,
    ) -> IngestResult<()> {
        let edge = self
            .edges
            .get(edge_id)
            .ok_or_else(|| IngestError::Missing(format!("identity edge {edge_id:?} not found")))?;
        if known_from < edge.known_from {
            return Err(IngestRefusal::new(
                codes::REF_BACKDATED_KNOWLEDGE,
                format!(
                    "split on edge {edge_id} has known_from {} preceding edge known_from {} (INV-P13)",
                    known_from.unix_seconds(),
                    edge.known_from.unix_seconds()
                ),
            )
            .into());
        }
        self.splits.push(SplitEvent {
            edge_id: edge_id.to_string(),
            effective,
            known_from,
            reason: reason.into(),
        });
        Ok(())
    }

    /// Query all active merged edges as known at `known_at` and valid on `valid_date` (`INV-TWIN-6`, `INV-P13`).
    pub fn active_merges_as_of(&self, valid_date: Date, known_at: TxTime) -> Vec<&IdentityEdge> {
        self.edges
            .values()
            .filter(|e| {
                e.relation != IdentityRelation::CandidateMatch
                    && e.known_from <= known_at
                    && e.valid.contains(valid_date)
                    && !self.splits.iter().any(|s| {
                        s.edge_id == e.id && s.known_from <= known_at && valid_date >= s.effective
                    })
            })
            .collect()
    }
}

// ============================================================================
// GATE-TWIN-02: LMOP <-> GHGRP Grade-A Crosswalk Compiler
// ============================================================================

/// Normalize an EPA GHGRP 7-digit facility ID (strips whitespace, Excel `.0`, optional `GHGRP-` prefix).
pub fn normalize_ghgrp_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .strip_prefix("GHGRP-")
        .or_else(|| trimmed.strip_prefix("ghgrp-"))
        .unwrap_or(trimmed);
    let no_dot_zero = stripped.strip_suffix(".0").unwrap_or(stripped);
    if no_dot_zero.len() == 7 && no_dot_zero.bytes().all(|b| b.is_ascii_digit()) {
        Some(no_dot_zero.to_string())
    } else {
        None
    }
}

/// Normalize an EPA FRS Registry ID (digits only, length 10..=12).
pub fn normalize_frs_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let no_dot_zero = trimmed.strip_suffix(".0").unwrap_or(trimmed);
    if (10..=12).contains(&no_dot_zero.len()) && no_dot_zero.bytes().all(|b| b.is_ascii_digit()) {
        Some(no_dot_zero.to_string())
    } else {
        None
    }
}

/// Minimal GHGRP Subpart HH facility row entering the LMOP ↔ GHGRP crosswalk (`GATE-TWIN-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GhgrpFacilityRecord {
    pub ghgrp_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frs_id: Option<String>,
    pub name: String,
    pub state: String,
    pub county: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    pub source_snapshot: String,
}

/// Minimal LMOP landfill database row entering the LMOP ↔ GHGRP crosswalk (`GATE-TWIN-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LmopLandfillRecord {
    pub lmop_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghgrp_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frs_id: Option<String>,
    pub name: String,
    pub state: String,
    pub county: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    pub source_snapshot: String,
}

/// Output summary of the LMOP ↔ GHGRP crosswalk compiler (`GATE-TWIN-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrosswalkReport {
    pub ghgrp_total: u64,
    pub lmop_total: u64,
    pub grade_a_count: u64,
    pub grade_b_count: u64,
    pub grade_c_candidate_count: u64,
    pub unmatched_ghgrp_count: u64,
    pub exact_name_matches_in_grade_a: u64,
    /// Exact Grade-A recall percentage (`grade_a_count / ghgrp_total * 100`, 2 decimal places).
    pub grade_a_recall_pct: Decimal,
    /// Produced edges (Grades A and B are `SamePhysicalComplex` / `SiteLevel`; Grade C is `CandidateMatch`).
    pub edges: Vec<IdentityEdge>,
}

/// Compile the LMOP ↔ GHGRP identity crosswalk (`GATE-TWIN-02`, `ADR-TWIN-08`).
///
/// Matches GHGRP Subpart HH facilities against LMOP rows in strict evidence priority:
/// 1. **Grade A:** exact normalized 7-digit GHGRP ID (`ProgramCrosswalk`) — independent of name equality!
/// 2. **Grade A:** exact normalized FRS ID (`SameFrsId`).
/// 3. **Grade B:** coordinate distance ≤ 1,000 m PLUS ≥ 1 distinctive name token.
/// 4. **Grade C (`CandidateMatch`, NEVER auto-merged):** ≥ 1 distinctive name token + same state & county.
/// 5. **Grade U:** unmatched.
pub fn crosswalk_lmop_ghgrp(
    ghgrp: &[GhgrpFacilityRecord],
    lmop: &[LmopLandfillRecord],
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<CrosswalkReport> {
    let mut lmop_by_ghgrp: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut lmop_by_frs: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut lmop_by_state: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut lmop_tokens: Vec<BTreeSet<String>> = Vec::with_capacity(lmop.len());

    for (idx, row) in lmop.iter().enumerate() {
        require_non_empty("lmop.lmop_id", &row.lmop_id)?;
        require_non_empty("lmop.source_snapshot", &row.source_snapshot)?;
        if let Some(gid) = row.ghgrp_id.as_deref().and_then(normalize_ghgrp_id) {
            lmop_by_ghgrp.entry(gid).or_default().push(idx);
        }
        if let Some(fid) = row.frs_id.as_deref().and_then(normalize_frs_id) {
            lmop_by_frs.entry(fid).or_default().push(idx);
        }
        lmop_by_state
            .entry(row.state.trim().to_ascii_uppercase())
            .or_default()
            .push(idx);
        lmop_tokens.push(distinctive_name_tokens(&row.name));
    }

    let mut edges = Vec::new();
    let mut grade_a = 0u64;
    let mut grade_b = 0u64;
    let mut grade_c = 0u64;
    let mut unmatched = 0u64;
    let mut exact_name_a = 0u64;
    let mut seen_ghgrp: BTreeSet<String> = BTreeSet::new();

    for g in ghgrp {
        let gid = normalize_ghgrp_id(&g.ghgrp_id).ok_or_else(|| {
            IngestError::Usage(format!(
                "invalid 7-digit GHGRP facility ID {:?}",
                g.ghgrp_id
            ))
        })?;
        if !seen_ghgrp.insert(gid.clone()) {
            return Err(IngestError::Usage(format!(
                "duplicate GHGRP facility ID {gid:?} in crosswalk input"
            )));
        }
        require_non_empty("ghgrp.source_snapshot", &g.source_snapshot)?;
        let g_state = g.state.trim().to_ascii_uppercase();
        let g_county = g.county.trim().to_ascii_uppercase();
        let g_tokens = distinctive_name_tokens(&g.name);

        // Priority 1: Grade A via exact unambiguous 7-digit GHGRP ID crosswalk.
        // If multiple LMOP records share the same GHGRP ID (duplicated regulatory ID, review A16 / GATE-TWIN-09),
        // downgrade all candidates to Grade C CandidateMatch for explicit human review (never auto-merge!).
        if let Some(matches) = lmop_by_ghgrp.get(&gid) {
            if matches.len() == 1 {
                let l = &lmop[matches[0]];
                if g.name.trim().eq_ignore_ascii_case(l.name.trim()) {
                    exact_name_a += 1;
                }
                let mut ev = vec![JoinEvidence::ProgramCrosswalk {
                    left: ProgramId::Ghgrp,
                    right: ProgramId::Lmop,
                    key: gid.clone(),
                }];
                if let (Some(gf), Some(lf)) = (
                    g.frs_id.as_deref().and_then(normalize_frs_id),
                    l.frs_id.as_deref().and_then(normalize_frs_id),
                ) && gf == lf
                {
                    ev.push(JoinEvidence::SameFrsId { frs_id: gf });
                }
                let edge = IdentityEdge {
                    id: format!("edge:ghgrp:{gid}:lmop:{}", l.lmop_id),
                    from: EntityRef::RegRecord {
                        program: ProgramId::Ghgrp,
                        ident: gid,
                    },
                    to: EntityRef::RegRecord {
                        program: ProgramId::Lmop,
                        ident: l.lmop_id.clone(),
                    },
                    grade: IdentityGrade::A,
                    relation: IdentityRelation::SamePhysicalComplex,
                    support: SupportLevel::SiteLevel,
                    evidence: ev,
                    reviewed: None,
                    valid: DateRange::open_from(valid_from),
                    known_from,
                    source_snapshot: g.source_snapshot.clone(),
                };
                edge.check_merge_admissible()?;
                edges.push(edge);
                grade_a += 1;
                continue;
            } else if matches.len() > 1 {
                for &l_idx in matches {
                    let l = &lmop[l_idx];
                    let edge = IdentityEdge {
                        id: format!("edge:ghgrp:{gid}:lmop:{}:dup", l.lmop_id),
                        from: EntityRef::RegRecord {
                            program: ProgramId::Ghgrp,
                            ident: gid.clone(),
                        },
                        to: EntityRef::RegRecord {
                            program: ProgramId::Lmop,
                            ident: l.lmop_id.clone(),
                        },
                        grade: IdentityGrade::C,
                        relation: IdentityRelation::CandidateMatch,
                        support: SupportLevel::SiteLevel,
                        evidence: vec![JoinEvidence::ProgramCrosswalk {
                            left: ProgramId::Ghgrp,
                            right: ProgramId::Lmop,
                            key: gid.clone(),
                        }],
                        reviewed: None,
                        valid: DateRange::open_from(valid_from),
                        known_from,
                        source_snapshot: g.source_snapshot.clone(),
                    };
                    edge.validate()?;
                    edges.push(edge);
                }
                grade_c += 1;
                continue;
            }
        }

        // Priority 2: Grade A via identical unambiguous FRS ID
        if let Some(gf) = g.frs_id.as_deref().and_then(normalize_frs_id)
            && let Some(matches) = lmop_by_frs.get(&gf)
            && matches.len() == 1
        {
            let l = &lmop[matches[0]];
            if g.name.trim().eq_ignore_ascii_case(l.name.trim()) {
                exact_name_a += 1;
            }
            let edge = IdentityEdge {
                id: format!("edge:ghgrp:{gid}:lmop:{}", l.lmop_id),
                from: EntityRef::RegRecord {
                    program: ProgramId::Ghgrp,
                    ident: gid,
                },
                to: EntityRef::RegRecord {
                    program: ProgramId::Lmop,
                    ident: l.lmop_id.clone(),
                },
                grade: IdentityGrade::A,
                relation: IdentityRelation::SamePhysicalComplex,
                support: SupportLevel::SiteLevel,
                evidence: vec![JoinEvidence::SameFrsId { frs_id: gf }],
                reviewed: None,
                valid: DateRange::open_from(valid_from),
                known_from,
                source_snapshot: g.source_snapshot.clone(),
            };
            edge.check_merge_admissible()?;
            edges.push(edge);
            grade_a += 1;
            continue;
        }

        // Priority 3: Grade B via point distance <= 1,000m + distinctive shared name token
        let mut matched_b: Option<(usize, u32, String)> = None;
        let mut matched_c: Option<(usize, String)> = None;
        if let Some(state_rows) = lmop_by_state.get(&g_state) {
            for &l_idx in state_rows {
                let l = &lmop[l_idx];
                let shared_tok = g_tokens.intersection(&lmop_tokens[l_idx]).next().cloned();
                if let (Some(g_pt), Some(l_pt), Some(tok)) = (g.location, l.location, &shared_tok) {
                    let dist = g_pt.distance_meters(l_pt);
                    if dist <= 1_000 {
                        match &matched_b {
                            Some((_, best_d, _)) if dist >= *best_d => {}
                            _ => matched_b = Some((l_idx, dist, tok.clone())),
                        }
                    }
                }
                if matched_c.is_none()
                    && !g_county.is_empty()
                    && l.county.trim().eq_ignore_ascii_case(&g_county)
                    && let Some(tok) = shared_tok
                {
                    matched_c = Some((l_idx, tok));
                }
            }
        }

        if let Some((l_idx, dist, tok)) = matched_b {
            let l = &lmop[l_idx];
            let edge = IdentityEdge {
                id: format!("edge:ghgrp:{gid}:lmop:{}", l.lmop_id),
                from: EntityRef::RegRecord {
                    program: ProgramId::Ghgrp,
                    ident: gid,
                },
                to: EntityRef::RegRecord {
                    program: ProgramId::Lmop,
                    ident: l.lmop_id.clone(),
                },
                grade: IdentityGrade::B,
                relation: IdentityRelation::SamePhysicalComplex,
                support: SupportLevel::SiteLevel,
                evidence: vec![
                    JoinEvidence::PointWithin { meters: dist },
                    JoinEvidence::NameToken { token: tok },
                ],
                reviewed: None,
                valid: DateRange::open_from(valid_from),
                known_from,
                source_snapshot: g.source_snapshot.clone(),
            };
            edge.check_merge_admissible()?;
            edges.push(edge);
            grade_b += 1;
        } else if let Some((l_idx, tok)) = matched_c {
            let l = &lmop[l_idx];
            let edge = IdentityEdge {
                id: format!("edge:ghgrp:{gid}:lmop:{}", l.lmop_id),
                from: EntityRef::RegRecord {
                    program: ProgramId::Ghgrp,
                    ident: gid,
                },
                to: EntityRef::RegRecord {
                    program: ProgramId::Lmop,
                    ident: l.lmop_id.clone(),
                },
                grade: IdentityGrade::C,
                relation: IdentityRelation::CandidateMatch,
                support: SupportLevel::SiteLevel,
                evidence: vec![
                    JoinEvidence::NameToken { token: tok },
                    JoinEvidence::CountyMatch {
                        state: g_state,
                        county: g_county,
                    },
                ],
                reviewed: None,
                valid: DateRange::open_from(valid_from),
                known_from,
                source_snapshot: g.source_snapshot.clone(),
            };
            edge.validate()?;
            edges.push(edge);
            grade_c += 1;
        } else {
            unmatched += 1;
        }
    }

    let recall_pct = if ghgrp.is_empty() {
        Decimal::new(0, 2).map_err(|e| IngestError::Usage(e.to_string()))?
    } else {
        let r = Ratio::new(i128::from(grade_a) * 100, i128::from(ghgrp.len() as u64))
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        crate::compile::ratio_to_decimal(r, 2, Rounding::HalfEven)?
    };

    Ok(CrosswalkReport {
        ghgrp_total: ghgrp.len() as u64,
        lmop_total: lmop.len() as u64,
        grade_a_count: grade_a,
        grade_b_count: grade_b,
        grade_c_candidate_count: grade_c,
        unmatched_ghgrp_count: unmatched,
        exact_name_matches_in_grade_a: exact_name_a,
        grade_a_recall_pct: recall_pct,
        edges,
    })
}

fn require_non_empty(field: &str, value: &str) -> IngestResult<()> {
    if value.trim().is_empty() {
        Err(IngestError::Usage(format!("{field} must not be empty")))
    } else {
        Ok(())
    }
}
