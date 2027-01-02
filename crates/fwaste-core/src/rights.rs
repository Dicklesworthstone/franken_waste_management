//! Release-level permissions shared by the mirror and offline source reader
//! (BD-003, BD-037, ADR-TWIN-11). Only a public projection crosses the boundary.
//! The store, its lint and the propagation of obligations stay in ingest.

use crate::{CoreError, CoreResult, RefCode, Refusal};
use fwaste_wire::source::{Release, USES, rights_source};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Display summary of a dataset's licensing class (ADR-TWIN-11).
///
/// Admission is decided by `DatasetRights` fields, never by tier alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LicenceTier {
    /// US federal works.
    T1,
    /// Open government and CC-BY.
    T2,
    /// Facts-only or isolated (most state sources, SEC filings, FOIA copies such as EIP RY2024).
    T3,
    /// Restricted or paid commercial data (never freely exported).
    T4,
}

impl LicenceTier {
    pub fn as_str(self) -> &'static str {
        match self {
            LicenceTier::T1 => "T1",
            LicenceTier::T2 => "T2",
            LicenceTier::T3 => "T3",
            LicenceTier::T4 => "T4",
        }
    }

    pub fn parse(s: &str) -> CoreResult<Self> {
        match s.trim() {
            "T1" | "t1" => Ok(LicenceTier::T1),
            "T2" | "t2" => Ok(LicenceTier::T2),
            "T3" | "t3" => Ok(LicenceTier::T3),
            "T4" | "t4" => Ok(LicenceTier::T4),
            other => Err(CoreError::Invalid(format!(
                "unknown licence tier {other:?}; expected T1, T2, T3 or T4"
            ))),
        }
    }
}

impl fmt::Display for LicenceTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Dataset copyright / database licence identifier for a specific mirrored release (ADR-TWIN-11).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenceId {
    PublicDomainUsFederal,
    OpenGovernment,
    CcBy,
    Cc0,
    Apache2,
    CdlaPermissive2,
    Odbl,
    FactsOnlyState,
    FoiaCopy,
    CommercialRestricted,
    Unresolved,
}

impl LicenceId {
    pub fn as_str(&self) -> &'static str {
        match self {
            LicenceId::PublicDomainUsFederal => "public_domain_us_federal",
            LicenceId::OpenGovernment => "open_government",
            LicenceId::CcBy => "cc_by",
            LicenceId::Cc0 => "cc0",
            LicenceId::Apache2 => "apache_2",
            LicenceId::CdlaPermissive2 => "cdla_permissive_2",
            LicenceId::Odbl => "odbl",
            LicenceId::FactsOnlyState => "facts_only_state",
            LicenceId::FoiaCopy => "foia_copy",
            LicenceId::CommercialRestricted => "commercial_restricted",
            LicenceId::Unresolved => "unresolved",
        }
    }
}

impl fmt::Display for LicenceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Attribution requirement carried on a dataset release.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttributionReq {
    None,
    Required { notice: String },
}

/// Permission state for one right dimension (commercial use, redistribution, export).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RightState {
    Permitted,
    PermittedWithObligations,
    Prohibited,
    /// Conservative holding state when licence terms for a release are not yet verified (ADR-TWIN-11).
    RightsUnresolved,
}

impl RightState {
    pub fn is_admitted(self) -> bool {
        matches!(
            self,
            RightState::Permitted | RightState::PermittedWithObligations
        )
    }
}

/// Derivative-database obligation class (ADR-TWIN-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DerivativeObligation {
    None,
    /// ODbL share-alike: outputs run in an isolated open-road service and carry share-alike + attribution.
    /// Whether a specific output is a Produced Work or a Derivative Database is a use-specific determination
    /// (`OPEN-GEO-1`).
    ShareAlikeOdbl,
    Prohibited,
    RightsUnresolved,
}

/// Release-, theme- and use-specific dataset rights record (plan §36.4, ADR-TWIN-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetRights {
    /// Stable reference key stored on a source snapshot.
    pub rights_ref: String,
    /// Exact mirrored release identifier (e.g. `2026-10-overture-v1`, `2026-current`, `2018-archive`).
    pub release: String,
    /// Optional theme inside a multi-theme release (e.g. `places` vs `transportation`).
    pub theme: Option<String>,
    /// Copyright or database licence for this exact release/theme.
    pub licence: LicenceId,
    /// Display summary tier (`T1`..`T4`); never used alone to admit a use.
    pub tier_summary: LicenceTier,
    /// True when the mirrored artefact is an isolated T3 copy (e.g. EIP RY2024 FOIA) forbidden in a T1 lane.
    pub t3_isolated_lane: bool,
    pub attribution: AttributionReq,
    pub redistribution: RightState,
    pub derivative_db: DerivativeObligation,
    pub commercial: RightState,
    pub access_contract: Option<String>,
    pub tenant_confidential: bool,
    pub export: RightState,
}

impl DatasetRights {
    /// Validate internal invariants of a `DatasetRights` record.
    pub fn validate(&self) -> CoreResult<()> {
        if rights_source(&self.rights_ref).is_none() {
            return Err(CoreError::Invalid(
                "expected rights:<source>@<release>".into(),
            ));
        }
        if self
            .access_contract
            .as_deref()
            .is_some_and(|id| id.trim().is_empty())
        {
            return Err(CoreError::Invalid(
                "an access contract needs an identifier".into(),
            ));
        }
        if self.release.trim().is_empty() {
            return Err(CoreError::Invalid("release must not be empty".into()));
        }
        if let AttributionReq::Required { notice } = &self.attribution
            && notice.trim().is_empty()
        {
            return Err(CoreError::Invalid(
                "attribution notice must not be empty when AttributionReq::Required".into(),
            ));
        }
        // ADR-TWIN-11: ODbL MUST carry ShareAlikeOdbl derivative obligation (never silently dropped).
        if self.licence == LicenceId::Odbl
            && self.derivative_db != DerivativeObligation::ShareAlikeOdbl
        {
            return Err(CoreError::Invalid(format!(
                "ODbL release {:?} must declare derivative_db = share_alike_odbl (ADR-TWIN-11)",
                self.rights_ref
            )));
        }
        Ok(())
    }

    /// True if any rights dimension sits in the conservative `RightsUnresolved` holding state.
    pub fn is_unresolved(&self) -> bool {
        self.licence == LicenceId::Unresolved
            || self.redistribution == RightState::RightsUnresolved
            || self.commercial == RightState::RightsUnresolved
            || self.export == RightState::RightsUnresolved
            || self.derivative_db == DerivativeObligation::RightsUnresolved
    }
}

/// Intended transformation / consumption route checked against `DatasetRights` (ADR-TWIN-11; INV-TWIN-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntendedUse {
    /// T1 public federal analysis lane (refuses T3 isolated copies with `FWASTE-REF-252`).
    InternalT1Lane,
    /// Isolated T3 analysis lane (admits T3 FOIA / facts-only copies when rights permit).
    InternalT3IsolatedLane,
    /// Internal commercial valuation / underwriting / routing calculation.
    CommercialInternal,
    /// Publishing a derived database to external recipients.
    RedistributeDerivedDatabase,
    /// Publishing a Produced Work (e.g. rendered map / summary card) derived from the dataset.
    RedistributeProducedWork,
    /// Exporting raw or row-level data out of the tenant boundary.
    ExternalExport,
    /// Exporting an aggregate statistic (private rate series STILL refused; ADR-TWIN-11).
    AggregateExternalExport,
}

impl IntendedUse {
    pub fn as_str(self) -> &'static str {
        match self {
            IntendedUse::InternalT1Lane => "internal_t1_lane",
            IntendedUse::InternalT3IsolatedLane => "internal_t3_isolated_lane",
            IntendedUse::CommercialInternal => "commercial_internal",
            IntendedUse::RedistributeDerivedDatabase => "redistribute_derived_database",
            IntendedUse::RedistributeProducedWork => "redistribute_produced_work",
            IntendedUse::ExternalExport => "external_export",
            IntendedUse::AggregateExternalExport => "aggregate_external_export",
        }
    }

    pub fn parse(s: &str) -> CoreResult<Self> {
        match s {
            "internal_t1_lane" => Ok(IntendedUse::InternalT1Lane),
            "internal_t3_isolated_lane" => Ok(IntendedUse::InternalT3IsolatedLane),
            "commercial_internal" => Ok(IntendedUse::CommercialInternal),
            "redistribute_derived_database" => Ok(IntendedUse::RedistributeDerivedDatabase),
            "redistribute_produced_work" => Ok(IntendedUse::RedistributeProducedWork),
            "external_export" => Ok(IntendedUse::ExternalExport),
            "aggregate_external_export" => Ok(IntendedUse::AggregateExternalExport),
            other => Err(CoreError::Invalid(format!(
                "unknown intended use {other:?}; expected one of internal_t1_lane, \
                 internal_t3_isolated_lane, commercial_internal, redistribute_derived_database, \
                 redistribute_produced_work, external_export, aggregate_external_export"
            ))),
        }
    }
}

/// Routing service isolation required by rights (e.g. ODbL open-road service vs standard permissive pipeline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceRoute {
    StandardPermissive,
    IsolatedT3Lane,
    IsolatedOpenRoadOdbl,
}

fn ref_250(source: &str, intended: IntendedUse, cause: impl Into<String>) -> Refusal {
    Refusal::new(RefCode::Ref250, cause)
        .with_arg("<src>", source)
        .with_arg("<u>", intended.as_str())
}

/// Evaluate whether `intended` use of `rights` is admitted, and return the permitted service route.
///
/// Enforces:
/// - `FWASTE-REF-252` (exit 7): T3 isolated copy requested in a T1 lane.
/// - `FWASTE-REF-250` (exit 7): use prohibited, `RightsUnresolved` holding state, or private data export.
pub fn authorize(
    rights: &DatasetRights,
    source: &str,
    intended: IntendedUse,
) -> CoreResult<ServiceRoute> {
    if rights_source(&rights.rights_ref) != Some(source) {
        return Err(ref_250(
            source,
            intended,
            format!(
                "rights reference {:?} does not name source {source:?}",
                rights.rights_ref
            ),
        )
        .into());
    }
    rights.validate()?;

    // 1. T3 isolated lane separation (FWASTE-REF-252).
    if rights.t3_isolated_lane && intended == IntendedUse::InternalT1Lane {
        return Err(Refusal::new(
            RefCode::Ref252,
            format!(
                "source {source:?} release {:?} is a T3 isolated copy (e.g. FOIA) and cannot enter a T1 lane",
                rights.release
            ),
        )
        .with_arg("<src>", source)
        .with_evidence(format!("rights_ref={}", rights.rights_ref))
        .into());
    }

    // 2. Conservative holding state: RightsUnresolved never admits any use (ADR-TWIN-11).
    if rights.is_unresolved() {
        return Err(ref_250(
            source,
            intended,
            format!(
                "release {:?} is in RightsUnresolved holding state; verify licence terms before admission",
                rights.rights_ref
            ),
        )
        .into());
    }

    // 3. Tenant confidentiality: private rate series stay private even when aggregated (ADR-TWIN-11).
    if rights.tenant_confidential
        && matches!(
            intended,
            IntendedUse::RedistributeDerivedDatabase
                | IntendedUse::RedistributeProducedWork
                | IntendedUse::ExternalExport
                | IntendedUse::AggregateExternalExport
        )
    {
        return Err(ref_250(
            source,
            intended,
            format!(
                "release {:?} is tenant_confidential; private series stays private even when aggregated",
                rights.rights_ref
            ),
        )
        .into());
    }

    // 4. Use-specific field checks (admission decided strictly by rights fields, NEVER by tier summary alone).
    match intended {
        IntendedUse::InternalT1Lane => {
            if rights.licence == LicenceId::CommercialRestricted && rights.access_contract.is_none()
            {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "commercial restricted release {:?} lacks an active access_contract for T1 internal analysis",
                        rights.rights_ref
                    ),
                )
                .into());
            }
            if !rights.commercial.is_admitted() && rights.access_contract.is_none() {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "release {:?} does not permit T1 internal analysis (commercial={:?}, no access_contract)",
                        rights.rights_ref, rights.commercial
                    ),
                )
                .into());
            }
        }
        IntendedUse::InternalT3IsolatedLane => {
            if rights.licence == LicenceId::CommercialRestricted && rights.access_contract.is_none()
            {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "commercial restricted release {:?} lacks an active access_contract",
                        rights.rights_ref
                    ),
                )
                .into());
            }
        }
        IntendedUse::CommercialInternal => {
            if !rights.commercial.is_admitted() {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "release {:?} does not permit commercial_internal use (commercial={:?})",
                        rights.rights_ref, rights.commercial
                    ),
                )
                .into());
            }
        }
        IntendedUse::RedistributeDerivedDatabase => {
            if !rights.redistribution.is_admitted()
                || rights.derivative_db == DerivativeObligation::Prohibited
            {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "release {:?} does not permit derived-database redistribution (redistribution={:?}, derivative_db={:?})",
                        rights.rights_ref, rights.redistribution, rights.derivative_db
                    ),
                )
                .into());
            }
        }
        IntendedUse::RedistributeProducedWork => {
            if !rights.redistribution.is_admitted() {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "release {:?} does not permit produced-work redistribution (redistribution={:?})",
                        rights.rights_ref, rights.redistribution
                    ),
                )
                .into());
            }
        }
        IntendedUse::ExternalExport | IntendedUse::AggregateExternalExport => {
            if !rights.export.is_admitted() {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "release {:?} does not permit external export (export={:?})",
                        rights.rights_ref, rights.export
                    ),
                )
                .into());
            }
        }
    }

    Ok(
        if rights.derivative_db == DerivativeObligation::ShareAlikeOdbl {
            ServiceRoute::IsolatedOpenRoadOdbl
        } else if rights.t3_isolated_lane {
            ServiceRoute::IsolatedT3Lane
        } else {
            ServiceRoute::StandardPermissive
        },
    )
}

impl DatasetRights {
    /// Only share the public, locally readable subset. Re-evaluate each use.
    /// A commercial right never implies permission to distribute a database.
    pub fn catalog_release(&self, source: &str) -> CoreResult<Release> {
        if self.tenant_confidential || self.tier_summary == LicenceTier::T4 {
            return Err(ref_250(
                source,
                IntendedUse::InternalT1Lane,
                "private and restricted records cannot enter a source catalog",
            )
            .into());
        }
        let local = if self.t3_isolated_lane {
            IntendedUse::InternalT3IsolatedLane
        } else {
            IntendedUse::InternalT1Lane
        };
        let route = authorize(self, source, local)?;
        let mut permitted_uses = Vec::new();
        for name in USES {
            let usage = IntendedUse::parse(name)?;
            match authorize(self, source, usage) {
                Ok(_) => permitted_uses.push(name.to_owned()),
                Err(CoreError::Refused(r))
                    if matches!(r.code, RefCode::Ref250 | RefCode::Ref252) => {}
                Err(e) => return Err(e),
            }
        }
        let share_alike_odbl = route == ServiceRoute::IsolatedOpenRoadOdbl;
        Ok(Release {
            source: source.to_owned(),
            release: self.release.clone(),
            theme: self.theme.clone(),
            licence: self.licence.as_str().to_owned(),
            tier: self.tier_summary.as_str().to_owned(),
            permitted_uses,
            route: match route {
                ServiceRoute::StandardPermissive => "standard_permissive",
                ServiceRoute::IsolatedT3Lane => "isolated_t3_lane",
                ServiceRoute::IsolatedOpenRoadOdbl => "isolated_open_road_odbl",
            }
            .to_owned(),
            attributions: match &self.attribution {
                AttributionReq::None => Vec::new(),
                AttributionReq::Required { notice } => vec![notice.clone()],
            },
            share_alike_odbl,
            open_geo_1_review_required: share_alike_odbl,
            t3_isolated_lane: self.t3_isolated_lane,
        })
    }
}

/// M0 definitions. Keep the paid, private and unresolved fixtures here too,
/// so the reader can reject those references even under a different label.
pub fn builtin_m0() -> impl Iterator<Item = DatasetRights> {
    [
        // US Federal public domain (T1) — GHGRP, LMOP, ECHO
        DatasetRights {
            rights_ref: "rights:epa.ghgrp_hh_tt@ry2023".into(),
            release: "epa-ghgrp-ry2023".into(),
            theme: None,
            licence: LicenceId::PublicDomainUsFederal,
            tier_summary: LicenceTier::T1,
            t3_isolated_lane: false,
            attribution: AttributionReq::None,
            redistribution: RightState::Permitted,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::Permitted,
        },
        DatasetRights {
            rights_ref: "rights:epa.lmop@2024-09".into(),
            release: "epa-lmop-2024-09".into(),
            theme: None,
            licence: LicenceId::PublicDomainUsFederal,
            tier_summary: LicenceTier::T1,
            t3_isolated_lane: false,
            attribution: AttributionReq::None,
            redistribution: RightState::Permitted,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::Permitted,
        },
        DatasetRights {
            rights_ref: "rights:epa.echo@weekly".into(),
            release: "epa-echo-weekly".into(),
            theme: None,
            licence: LicenceId::PublicDomainUsFederal,
            tier_summary: LicenceTier::T1,
            t3_isolated_lane: false,
            attribution: AttributionReq::None,
            redistribution: RightState::Permitted,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::Permitted,
        },
        // State facts-only public portals (CA SWIS, TX TCEQ)
        DatasetRights {
            rights_ref: "rights:ca.swis@weekly".into(),
            release: "calrecycle-swis-weekly".into(),
            theme: None,
            licence: LicenceId::FactsOnlyState,
            tier_summary: LicenceTier::T3,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice: "CalRecycle SWIS public facility registry".into(),
            },
            redistribution: RightState::PermittedWithObligations,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::PermittedWithObligations,
        },
        DatasetRights {
            rights_ref: "rights:tx.tceq@weekly".into(),
            release: "tceq-msw-weekly".into(),
            theme: None,
            licence: LicenceId::FactsOnlyState,
            tier_summary: LicenceTier::T3,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice: "Texas Commission on Environmental Quality MSW registry".into(),
            },
            redistribution: RightState::PermittedWithObligations,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::PermittedWithObligations,
        },
        // EIP RY2024 FOIA copy — T3 isolated lane ONLY (FWASTE-REF-252 in T1 lane)
        DatasetRights {
            rights_ref: "rights:eip.ghgrp_ry2024@foia-2026".into(),
            release: "eip-ghgrp-ry2024-foia-2026".into(),
            theme: None,
            licence: LicenceId::FoiaCopy,
            tier_summary: LicenceTier::T3,
            t3_isolated_lane: true,
            attribution: AttributionReq::Required {
                notice: "Environmental Integrity Project FOIA release of EPA GHGRP RY2024".into(),
            },
            redistribution: RightState::Prohibited,
            derivative_db: DerivativeObligation::Prohibited,
            commercial: RightState::PermittedWithObligations,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::Prohibited,
        },
        // GATE-TWIN-09 fixture: Overture Places (permissive CDLA-2.0 / Apache-2.0 / CC0 — NO ODbL share-alike)
        DatasetRights {
            rights_ref: "rights:overture.places@2026-10".into(),
            release: "overture-2026-10".into(),
            theme: Some("places".into()),
            licence: LicenceId::CdlaPermissive2,
            tier_summary: LicenceTier::T2,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice: "Overture Maps Foundation Places (CDLA Permissive 2.0 / Apache 2.0 / CC0)"
                    .into(),
            },
            redistribution: RightState::PermittedWithObligations,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::PermittedWithObligations,
        },
        // GATE-TWIN-09 fixture: Overture Transportation (ODbL — commercial PERMITTED, share-alike + isolated open-road)
        DatasetRights {
            rights_ref: "rights:overture.transportation@2026-10".into(),
            release: "overture-2026-10".into(),
            theme: Some("transportation".into()),
            licence: LicenceId::Odbl,
            tier_summary: LicenceTier::T2,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice:
                    "Overture Maps Foundation Transportation / OpenStreetMap contributors (ODbL)"
                        .into(),
            },
            redistribution: RightState::PermittedWithObligations,
            derivative_db: DerivativeObligation::ShareAlikeOdbl,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::PermittedWithObligations,
        },
        // GATE-TWIN-09 fixture: Current Microsoft GlobalMLBuildingFootprints (CDLA Permissive 2.0)
        DatasetRights {
            rights_ref: "rights:ms.global_ml_building_footprints@current-cdla2".into(),
            release: "ms-global-ml-building-footprints-current".into(),
            theme: Some("buildings".into()),
            licence: LicenceId::CdlaPermissive2,
            tier_summary: LicenceTier::T2,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice: "Microsoft GlobalMLBuildingFootprints (CDLA Permissive 2.0)".into(),
            },
            redistribution: RightState::PermittedWithObligations,
            derivative_db: DerivativeObligation::None,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::PermittedWithObligations,
        },
        // GATE-TWIN-09 fixture: Older archived Microsoft Building Footprints (ODbL — release keeps its own licence!)
        DatasetRights {
            rights_ref: "rights:ms.building_footprints@archive-odbl".into(),
            release: "ms-us-building-footprints-archive-odbl".into(),
            theme: Some("buildings".into()),
            licence: LicenceId::Odbl,
            tier_summary: LicenceTier::T2,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice: "Microsoft US Building Footprints Archive (ODbL)".into(),
            },
            redistribution: RightState::PermittedWithObligations,
            derivative_db: DerivativeObligation::ShareAlikeOdbl,
            commercial: RightState::Permitted,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::PermittedWithObligations,
        },
        // Paid commercial restricted dataset (T4)
        DatasetRights {
            rights_ref: "rights:paid.eref@2025".into(),
            release: "eref-tip-fee-2025".into(),
            theme: None,
            licence: LicenceId::CommercialRestricted,
            tier_summary: LicenceTier::T4,
            t3_isolated_lane: false,
            attribution: AttributionReq::Required {
                notice: "EREF Municipal Solid Waste Landfill Tipping Fee Survey".into(),
            },
            redistribution: RightState::Prohibited,
            derivative_db: DerivativeObligation::Prohibited,
            commercial: RightState::Prohibited,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::Prohibited,
        },
        // Tenant-confidential private rate series (private even when aggregated)
        DatasetRights {
            rights_ref: "rights:tenant.private_rates@v1".into(),
            release: "tenant-private-rates-v1".into(),
            theme: None,
            licence: LicenceId::CommercialRestricted,
            tier_summary: LicenceTier::T4,
            t3_isolated_lane: false,
            attribution: AttributionReq::None,
            redistribution: RightState::Prohibited,
            derivative_db: DerivativeObligation::Prohibited,
            commercial: RightState::Permitted,
            access_contract: Some("tenant-msa".into()),
            tenant_confidential: true,
            export: RightState::Prohibited,
        },
        // Conservative holding state fixture
        DatasetRights {
            rights_ref: "rights:unresolved.pending_review@draft".into(),
            release: "pending-review-draft".into(),
            theme: None,
            licence: LicenceId::Unresolved,
            tier_summary: LicenceTier::T3,
            t3_isolated_lane: false,
            attribution: AttributionReq::None,
            redistribution: RightState::RightsUnresolved,
            derivative_db: DerivativeObligation::RightsUnresolved,
            commercial: RightState::RightsUnresolved,
            access_contract: None,
            tenant_confidential: false,
            export: RightState::RightsUnresolved,
        },
    ]
    .into_iter()
}
