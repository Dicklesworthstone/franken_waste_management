//! Release-level, theme-level and use-level dataset rights enforcement (ADR-TWIN-11; BD-003; GATE-TWIN-09 M0 arm).
//!
//! Review A17 replaces a single licensing tier ladder with explicit `DatasetRights` fields applied to the exact
//! dataset release, theme and intended use. Display tiers (`T1`..`T4`) are kept only as a human summary; admission is
//! always decided by the rights fields (`INV-TWIN-5`).
//!
//! Key plan rules enforced here:
//! - ODbL is a share-alike database licence that PERMITS commercial use (never treated as noncommercial).
//! - Overture `Places` (CDLA-2.0 / Apache-2.0 / CC0) and Overture `Transportation` (ODbL) take different routes.
//! - A mirrored release keeps its own licence: Microsoft GlobalMLBuildingFootprints (current) is CDLA Permissive 2.0,
//!   while the older archived Microsoft footprints release is ODbL.
//! - Uncertain rights go to a conservative `RightsUnresolved` holding state (refused with `FWASTE-REF-250`; no
//!   factual restriction is invented).
//! - A T3 isolated copy (e.g. EIP RY2024 FOIA) requested in a T1 lane is refused with `FWASTE-REF-252`.
//! - A private tenant rate series (`tenant_confidential = true`) stays private even when aggregated (`FWASTE-REF-250`).
//! - Derived outputs MUST preserve all required obligations (attribution, ODbL share-alike, open-road isolation);
//!   dropping any obligation is refused with `FWASTE-REF-250` (`INV-TWIN-5`).
//! - `OPEN-TWIN-4`: `lndfil_surface_containing_wste` has unknown units and is refused if requested for use.

use crate::mirror::MirrorStore;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use crate::sources::{KnownAtCut, LicenceTier};
use fwaste_wire::source::rights_source;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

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
    /// Stable reference key stored on `SourceSnapshot::rights_ref`.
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
    pub fn validate(&self) -> IngestResult<()> {
        if rights_source(&self.rights_ref).is_none() {
            return Err(IngestError::Usage(
                "expected rights:<source>@<release>".into(),
            ));
        }
        if self
            .access_contract
            .as_deref()
            .is_some_and(|id| id.trim().is_empty())
        {
            return Err(IngestError::Usage(
                "an access contract needs an identifier".into(),
            ));
        }
        if self.release.trim().is_empty() {
            return Err(IngestError::Usage("release must not be empty".into()));
        }
        if let AttributionReq::Required { notice } = &self.attribution
            && notice.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "attribution notice must not be empty when AttributionReq::Required".into(),
            ));
        }
        // ADR-TWIN-11: ODbL MUST carry ShareAlikeOdbl derivative obligation (never silently dropped).
        if self.licence == LicenceId::Odbl
            && self.derivative_db != DerivativeObligation::ShareAlikeOdbl
        {
            return Err(IngestError::Usage(format!(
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

    pub fn parse(s: &str) -> IngestResult<Self> {
        match s {
            "internal_t1_lane" => Ok(IntendedUse::InternalT1Lane),
            "internal_t3_isolated_lane" => Ok(IntendedUse::InternalT3IsolatedLane),
            "commercial_internal" => Ok(IntendedUse::CommercialInternal),
            "redistribute_derived_database" => Ok(IntendedUse::RedistributeDerivedDatabase),
            "redistribute_produced_work" => Ok(IntendedUse::RedistributeProducedWork),
            "external_export" => Ok(IntendedUse::ExternalExport),
            "aggregate_external_export" => Ok(IntendedUse::AggregateExternalExport),
            other => Err(IngestError::Usage(format!(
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

/// Obligations that MUST travel with every derived output (`INV-TWIN-5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObligationSet {
    pub route: ServiceRoute,
    pub attributions: BTreeSet<String>,
    pub share_alike_odbl: bool,
    pub open_geo_1_review_required: bool,
    pub tenant_confidential: bool,
    /// Preserved independently of `route` so joining a T3 isolated dataset with an ODbL dataset never loses T3
    /// isolation (`INV-TWIN-5`, `FWASTE-REF-252`).
    pub t3_isolated_lane: bool,
}

impl ObligationSet {
    /// Merge obligations from two input datasets (monotone lattice join: obligations never vanish).
    pub fn union(&self, other: &Self) -> Self {
        let mut attributions = self.attributions.clone();
        attributions.extend(other.attributions.iter().cloned());
        let route = match (self.route, other.route) {
            (ServiceRoute::IsolatedOpenRoadOdbl, _) | (_, ServiceRoute::IsolatedOpenRoadOdbl) => {
                ServiceRoute::IsolatedOpenRoadOdbl
            }
            (ServiceRoute::IsolatedT3Lane, _) | (_, ServiceRoute::IsolatedT3Lane) => {
                ServiceRoute::IsolatedT3Lane
            }
            _ => ServiceRoute::StandardPermissive,
        };
        Self {
            route,
            attributions,
            share_alike_odbl: self.share_alike_odbl || other.share_alike_odbl,
            open_geo_1_review_required: self.open_geo_1_review_required
                || other.open_geo_1_review_required,
            tenant_confidential: self.tenant_confidential || other.tenant_confidential,
            t3_isolated_lane: self.t3_isolated_lane || other.t3_isolated_lane,
        }
    }

    /// Enforce `INV-TWIN-5`: verify `derived` preserves EVERY obligation required by `self`.
    /// Dropping attribution, ODbL share-alike, open-road isolation, T3 isolation, or tenant confidentiality raises
    /// `FWASTE-REF-250` (or `FWASTE-REF-252` when a T3 isolated obligation is dropped).
    pub fn verify_propagated(
        &self,
        derived: &ObligationSet,
        source: &str,
        intended: IntendedUse,
    ) -> IngestResult<()> {
        for req in &self.attributions {
            if !derived.attributions.contains(req) {
                return Err(ref_250(
                    source,
                    intended,
                    format!(
                        "derived output dropped required attribution notice {req:?} (INV-TWIN-5)"
                    ),
                )
                .into());
            }
        }
        if self.share_alike_odbl && !derived.share_alike_odbl {
            return Err(ref_250(
                source,
                intended,
                "derived output dropped ODbL share-alike obligation (INV-TWIN-5)",
            )
            .into());
        }
        if self.route == ServiceRoute::IsolatedOpenRoadOdbl
            && derived.route != ServiceRoute::IsolatedOpenRoadOdbl
        {
            return Err(ref_250(
                source,
                intended,
                "ODbL-derived output must stay in isolated_open_road_odbl service route (ADR-TWIN-11)",
            )
            .into());
        }
        if self.t3_isolated_lane && !derived.t3_isolated_lane {
            return Err(IngestRefusal::new(
                codes::REF_T3_ISOLATED,
                "derived output dropped T3 isolated-lane obligation (INV-TWIN-5)",
            )
            .with_arg("<src>", source)
            .into());
        }
        if self.open_geo_1_review_required && !derived.open_geo_1_review_required {
            return Err(ref_250(
                source,
                intended,
                "ODbL output dropped OPEN-GEO-1 Produced-Work vs Derivative-Database determination flag",
            )
            .into());
        }
        if self.tenant_confidential && !derived.tenant_confidential {
            return Err(ref_250(
                source,
                intended,
                "derived output dropped tenant_confidential flag (private series stays private even when aggregated)",
            )
            .into());
        }
        Ok(())
    }
}

/// Evaluate whether `intended` use of `rights` is admitted, and return the mandatory [`ObligationSet`].
///
/// Enforces:
/// - `FWASTE-REF-252` (exit 7): T3 isolated copy requested in a T1 lane.
/// - `FWASTE-REF-250` (exit 7): use prohibited, `RightsUnresolved` holding state, or private data export.
pub fn evaluate_use(
    rights: &DatasetRights,
    source: &str,
    intended: IntendedUse,
) -> IngestResult<ObligationSet> {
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
        return Err(IngestRefusal::new(
            codes::REF_T3_ISOLATED,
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

    // 5. Compute mandatory obligations that MUST travel with derived outputs.
    let mut attributions = BTreeSet::new();
    if let AttributionReq::Required { notice } = &rights.attribution {
        attributions.insert(notice.clone());
    }
    let share_alike_odbl = rights.derivative_db == DerivativeObligation::ShareAlikeOdbl;
    let route = if share_alike_odbl {
        ServiceRoute::IsolatedOpenRoadOdbl
    } else if rights.t3_isolated_lane {
        ServiceRoute::IsolatedT3Lane
    } else {
        ServiceRoute::StandardPermissive
    };
    Ok(ObligationSet {
        route,
        attributions,
        share_alike_odbl,
        open_geo_1_review_required: share_alike_odbl,
        tenant_confidential: rights.tenant_confidential,
        t3_isolated_lane: rights.t3_isolated_lane,
    })
}

/// Guard for `OPEN-TWIN-4`: `lndfil_surface_containing_wste` has unknown units and must not be used.
pub fn guard_open_twin_4_column(column_name: &str, source: &str) -> IngestResult<()> {
    if column_name
        .trim()
        .eq_ignore_ascii_case("lndfil_surface_containing_wste")
    {
        return Err(IngestRefusal::new(
            codes::REF_SEMANTIC_DRIFT,
            format!(
                "column lndfil_surface_containing_wste in {source:?} is blocked by OPEN-TWIN-4 \
                 (unit unknown; not used)"
            ),
        )
        .with_arg("<src>", source)
        .into());
    }
    Ok(())
}

fn ref_250(source: &str, intended: IntendedUse, cause: impl Into<String>) -> IngestRefusal {
    IngestRefusal::new(codes::REF_RIGHTS_DENIED, cause)
        .with_arg("<src>", source)
        .with_arg("<u>", intended.as_str())
}

/// In-memory registry of release-level `DatasetRights` records.
#[derive(Debug, Clone, Default)]
pub struct RightsRegistry {
    entries: BTreeMap<String, DatasetRights>,
}

impl RightsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Exact replays are idempotent. Changing the terms under an existing
    /// reference would silently change the rights of historical snapshots.
    pub fn register(&mut self, rights: DatasetRights) -> IngestResult<()> {
        rights.validate()?;
        if let Some(previous) = self.get(&rights.rights_ref) {
            if previous == &rights {
                return Ok(());
            }
            return Err(IngestError::Usage(format!(
                "conflicting rights for {:?}, register a distinct release instead",
                rights.rights_ref
            )));
        }
        self.entries.insert(rights.rights_ref.clone(), rights);
        Ok(())
    }

    pub fn get(&self, rights_ref: &str) -> Option<&DatasetRights> {
        self.entries.get(rights_ref)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Built-in release-level rights catalog covering M0 federal/state sources and all `GATE-TWIN-09` fixtures.
    pub fn builtin_m0() -> Self {
        let mut reg = Self::new();
        let records = [
            // US Federal public domain (T1) — GHGRP, LMOP, ECHO, FRS, BLS, EIA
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
                    notice: "Environmental Integrity Project FOIA release of EPA GHGRP RY2024"
                        .into(),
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
                    notice: "Overture Maps Foundation Transportation / OpenStreetMap contributors (ODbL)"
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
        ];
        for r in records {
            reg.register(r)
                .expect("built-in M0 rights records must validate");
        }
        reg
    }
}

/// One finding emitted by [`lint_store`] when a snapshot's rights are missing, unresolved or inconsistent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RightsLintFinding {
    pub snapshot_id: String,
    pub source: String,
    pub rights_ref: String,
    pub code: String,
    pub detail: String,
}

/// Summary report from linting every snapshot in a `MirrorStore` (BD-003).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RightsLintReport {
    pub as_known_at: String,
    pub snapshots_checked: u64,
    pub findings: Vec<RightsLintFinding>,
}

impl RightsLintReport {
    pub fn ok(&self) -> bool {
        self.findings.is_empty()
    }
}

/// Lint every snapshot present in `store` at `cut` against `registry` (BD-003: rights lint over every store).
///
/// Checks that every snapshot:
/// 1. References a registered `DatasetRights` entry;
/// 2. Is not sitting in `RightsUnresolved`;
/// 3. Has a matching display tier summary and (when `intended` is given) passes `evaluate_use`.
pub fn lint_store(
    store: &MirrorStore,
    registry: &RightsRegistry,
    cut: KnownAtCut,
    intended: Option<IntendedUse>,
) -> IngestResult<RightsLintReport> {
    let snapshots = store.all_snapshots_at(cut)?;
    let mut findings = Vec::new();
    for snap in &snapshots {
        let Some(rights) = registry.get(&snap.rights_ref) else {
            findings.push(RightsLintFinding {
                snapshot_id: snap.id.clone(),
                source: snap.source.clone(),
                rights_ref: snap.rights_ref.clone(),
                code: "FWASTE-REF-250".into(),
                detail: format!(
                    "snapshot references unregistered rights_ref {:?}",
                    snap.rights_ref
                ),
            });
            continue;
        };
        if rights_source(&rights.rights_ref) != Some(snap.source.as_str()) {
            findings.push(RightsLintFinding {
                snapshot_id: snap.id.clone(),
                source: snap.source.clone(),
                rights_ref: snap.rights_ref.clone(),
                code: "FWASTE-REF-250".into(),
                detail: format!(
                    "rights reference {:?} does not name source {:?}",
                    snap.rights_ref, snap.source
                ),
            });
            continue;
        }
        if rights.is_unresolved() {
            findings.push(RightsLintFinding {
                snapshot_id: snap.id.clone(),
                source: snap.source.clone(),
                rights_ref: snap.rights_ref.clone(),
                code: "FWASTE-REF-250".into(),
                detail: "release is in RightsUnresolved holding state".into(),
            });
            continue;
        }
        if rights.tier_summary != snap.tier {
            findings.push(RightsLintFinding {
                snapshot_id: snap.id.clone(),
                source: snap.source.clone(),
                rights_ref: snap.rights_ref.clone(),
                code: "FWASTE-REF-250".into(),
                detail: format!(
                    "snapshot tier {} disagrees with DatasetRights tier_summary {}",
                    snap.tier, rights.tier_summary
                ),
            });
        }
        if let Some(use_case) = intended
            && let Err(e) = evaluate_use(rights, &snap.source, use_case)
        {
            let code = e
                .refusal()
                .map(|r| r.code_str())
                .unwrap_or_else(|| "FWASTE-REF-250".into());
            findings.push(RightsLintFinding {
                snapshot_id: snap.id.clone(),
                source: snap.source.clone(),
                rights_ref: snap.rights_ref.clone(),
                code,
                detail: e.to_string(),
            });
        }
    }
    Ok(RightsLintReport {
        as_known_at: cut.to_rfc3339(),
        snapshots_checked: snapshots.len() as u64,
        findings,
    })
}

#[cfg(test)]
mod release_tests {
    use super::*;

    #[test]
    fn every_registered_source_rejects_every_other_sources_grants() {
        let reg = RightsRegistry::builtin_m0();
        let mut crossed = 0;
        for policy in reg.entries.values() {
            let own = rights_source(&policy.rights_ref).unwrap();
            for reference in reg.entries.keys() {
                let source = rights_source(reference).unwrap();
                if source == own {
                    continue;
                }
                for name in fwaste_wire::source::USES {
                    let usage = IntendedUse::parse(name).unwrap();
                    let err = evaluate_use(policy, source, usage).unwrap_err();
                    let refusal = err.refusal().unwrap();
                    assert_eq!(refusal.code, codes::REF_RIGHTS_DENIED);
                    assert!(refusal.cause.contains(source));
                    assert!(refusal.cause.contains(&policy.rights_ref));
                    assert_eq!(refusal.next().argv[3], source);
                    assert_eq!(refusal.next().argv[5], name);
                    crossed += 1;
                }
            }
        }
        assert!(crossed >= 13 * 12 * 7);
    }

    #[test]
    fn identical_registration_is_a_retry_but_a_revision_needs_its_own_key() {
        let mut reg = RightsRegistry::builtin_m0();
        let key = "rights:overture.transportation@2026-10";
        let original = reg.get(key).unwrap().clone();
        let n = reg.len();
        reg.register(original.clone()).unwrap();
        let mut changed = original.clone();
        changed.theme = Some("places".into());
        assert!(reg.register(changed).is_err());
        let mut changed = original.clone();
        changed.export = RightState::Prohibited;
        assert_ne!(changed.export, original.export);
        assert!(reg.register(changed).is_err());
        for invalid in [
            "opaque",
            "rights:epa.echo@",
            "rights:@weekly",
            "rights:epa.echo@weekly@later",
            "rights:-x@y",
            "rights:epa.echo@weekly ",
            "rights:epa.echo@a\nb",
        ] {
            let mut record = original.clone();
            record.rights_ref = invalid.into();
            assert!(reg.register(record).is_err(), "{invalid:?}");
        }
        let mut invalid = original.clone();
        invalid.access_contract = Some(" ".into());
        assert!(reg.register(invalid).is_err());
        assert_eq!(reg.get(key), Some(&original));
        assert_eq!(reg.len(), n);
        let mut later = original.clone();
        later.rights_ref = "rights:overture.transportation@2026-11".into();
        later.release = "overture-2026-11".into();
        reg.register(later).unwrap();
        assert_eq!(reg.get(key), Some(&original));
        assert_eq!(reg.len(), n + 1);
    }
}
