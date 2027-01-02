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
use crate::sources::KnownAtCut;
pub use fwaste_core::rights::{
    AttributionReq, DatasetRights, DerivativeObligation, IntendedUse, LicenceId, RightState,
    ServiceRoute,
};
use fwaste_wire::source::rights_source;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
    let route = fwaste_core::rights::authorize(rights, source, intended)?;
    let mut attributions = BTreeSet::new();
    if let AttributionReq::Required { notice } = &rights.attribution {
        attributions.insert(notice.clone());
    }
    let share_alike_odbl = route == ServiceRoute::IsolatedOpenRoadOdbl;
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
        for r in fwaste_core::rights::builtin_m0() {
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
