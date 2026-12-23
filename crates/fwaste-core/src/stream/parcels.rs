//! Parcels, custody movements, scale tickets, 4-axis placements, service measures, and exact
//! `Load -> LiftDay -> CohortYear` conservation rollup (`BD-060`, `GATE-STREAM-01`, `ADR-STREAM-01`..`07`,
//! `INV-STREAM-1`, `INV-STREAM-5`, `INV-STREAM-6`, `INV-STREAM-7`, `G-TICKET-1`, `OPEN-STREAM-1/2`).

use crate::ids::{ClaimId, MethodId, SiteId};
use crate::refusal::{RefCode, Refusal};
use crate::stream::{
    custody_mass_str, i128_str, opt_custody_mass_str, sha256_prefixed, tx_time_str,
};
use crate::time::{Date, TimeInterval, TxTime};
use crate::units::{
    CustodyMass, MassBasis, MassUnit, ScaleClass, SourceQuantity, TareSource, VolumeState,
};
use crate::{CoreError, CoreResult};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod entries;
pub use entries::{CellEntries, CellEntry, reconcile_cell_entries_at};

/// Multi-support parcel grain (`ADR-STREAM-03`). Custody sums are exact across every support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParcelSupport {
    Load,
    Container,
    Bale,
    Trailer,
    LiftDay,
    CellLift,
    CohortYear,
}

/// Independent Axis 2 (`ADR-STREAM-04`, review P10): waste source classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceClass {
    Residential,
    Commercial,
    RollOff,
    Industrial,
    Special,
    CoverBorrow,
}

/// Independent Axis 3 (`ADR-STREAM-04`, review P10): commercial gate treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommercialTreatment {
    GateFeePaid,
    InternalTransfer,
    FreeApprovedAdc,
    ContractService,
}

/// Independent Axis 4 (`ADR-STREAM-04`, review P10): physical placement role in a landfill cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementRole {
    Waste,
    Adc,
    DailyCover,
}

/// Mandatory cell placement cohort (`ADR-STREAM-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub cell_id: String,
    pub zone_id: String,
    pub lift_id: String,
    pub placed_on: Date,
    #[serde(with = "tx_time_str")]
    pub known_from: TxTime,
    pub role: PlacementRole,
}

impl Placement {
    pub fn validate(&self) -> CoreResult<()> {
        if self.cell_id.trim().is_empty()
            || self.zone_id.trim().is_empty()
            || self.lift_id.trim().is_empty()
        {
            return Err(
                Refusal::new(RefCode::Ref118, "placement requires a cell, zone and lift").into(),
            );
        }
        Ok(())
    }
}

/// Append-only role reclassification event (`ADR-STREAM-04`, review P10).
///
/// Relabelling a biodegradable load from `Waste` to approved `Adc` is an event — NEVER a
/// delete-and-recreate — so mass, paid revenue, and retained carbon stay accounted for while
/// waste-only KPI filters update deterministically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleChangeEvent {
    pub parcel_id: String,
    pub from_role: PlacementRole,
    pub to_role: PlacementRole,
    pub effective_on: Date,
    #[serde(with = "tx_time_str")]
    pub known_from: TxTime,
    pub approval_ref: String,
}

/// Preserve the original interval when an estimated parcel is weighed later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelEstimate {
    pub claim_id: ClaimId,
    #[serde(with = "custody_mass_str")]
    pub lo: CustodyMass,
    #[serde(with = "custody_mass_str")]
    pub hi: CustodyMass,
}

/// Public parcel measurement state (`ADR-STREAM-07`, review P01: custody exists before measurement).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParcelMeasurement {
    /// Measured by an explicit scale observation, known only at `observed_at` (`INV-STREAM-6`).
    Recorded {
        #[serde(with = "custody_mass_str")]
        amount: CustodyMass,
        observation_ticket_id: String,
        #[serde(with = "tx_time_str")]
        observed_at: TxTime,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prior_estimate: Option<ParcelEstimate>,
    },
    /// Estimated claim interval (never sums into `CustodyMass`, `FWASTE-REF-109`).
    Estimated {
        claim_id: ClaimId,
        #[serde(with = "custody_mass_str")]
        lo: CustodyMass,
        #[serde(with = "custody_mass_str")]
        hi: CustodyMass,
    },
    /// Unweighed parcel carrying custody without mass (e.g., customer container prior to dump).
    #[serde(deserialize_with = "no_fields")]
    Unmeasured,
}

// Internally tagged unit variants normally discard the rest of the object. Do not silently
// accept, for instance, a mass attached to an unmeasured parcel or a tolerance on a static scale.
fn no_fields<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(decoder).map(|_| ())
}

/// Public custody parcel (`ADR-STREAM-02`, `-03`, `-04`, `-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustodyParcel {
    pub id: String,
    pub support: ParcelSupport,
    /// Independent Axis 1 (`ADR-STREAM-04`, review P10): material identity.
    pub material_id: String,
    /// Independent Axis 2: source classification.
    pub source_class: SourceClass,
    /// Independent Axis 3: commercial treatment.
    pub commercial_treatment: CommercialTreatment,
    pub measurement: ParcelMeasurement,
    pub claims: Vec<ClaimId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cohort: Option<Placement>,
    #[serde(with = "tx_time_str")]
    pub created_at: TxTime,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub role_events: Vec<RoleChangeEvent>,
}

impl CustodyParcel {
    /// Validate the entire materialized parcel. Historical reads below only consult visible evidence.
    pub fn validate(&self) -> CoreResult<()> {
        self.validate_measurement()?;
        if self.cohort.is_some() || !self.role_events.is_empty() {
            self.role_history(None)?;
        }
        Ok(())
    }

    fn validate_measurement(&self) -> CoreResult<()> {
        if self.id.trim().is_empty() || self.material_id.trim().is_empty() {
            return Err(
                Refusal::new(RefCode::Ref254, "missing parcel or material identity").into(),
            );
        }
        let interval = match &self.measurement {
            ParcelMeasurement::Recorded {
                amount,
                observation_ticket_id,
                observed_at,
                prior_estimate,
            } => {
                if observation_ticket_id.trim().is_empty() {
                    return Err(Refusal::new(RefCode::Ref254, "missing observation ticket").into());
                }
                if amount.ug() < 0 {
                    return Err(Refusal::new(RefCode::Ref146, "negative parcel mass").into());
                }
                if *observed_at < self.created_at {
                    return Err(Refusal::new(RefCode::Ref127, "observation predates parcel").into());
                }
                prior_estimate.as_ref().map(|e| (e.lo, e.hi))
            }
            ParcelMeasurement::Estimated { lo, hi, .. } => Some((*lo, *hi)),
            ParcelMeasurement::Unmeasured => None,
        };
        if interval.is_some_and(|(lo, hi)| lo.ug() < 0 || lo > hi) {
            return Err(Refusal::new(RefCode::Ref254, "invalid estimated mass interval").into());
        }
        Ok(())
    }

    /// Admit one observation for this parcel. A replay is inert. A corrected measurement must
    /// be journaled as a new revision, otherwise previously issued reads would change.
    pub fn link_later_observation(
        &mut self,
        ticket_id: impl Into<String>,
        amount: CustodyMass,
        observed_at: TxTime,
    ) -> CoreResult<()> {
        self.validate_measurement()?;
        let ticket_id = ticket_id.into();
        if observed_at < self.created_at {
            return Err(Refusal::new(RefCode::Ref127, "observation predates parcel").into());
        }
        let prior_estimate = match &self.measurement {
            ParcelMeasurement::Recorded {
                amount: previous,
                observation_ticket_id,
                observed_at: when,
                ..
            } => {
                if (previous, observation_ticket_id, when) == (&amount, &ticket_id, &observed_at) {
                    return Ok(());
                }
                return Err(Refusal::new(
                    RefCode::Ref532,
                    format!(
                        "parcel {} already has an observation, journal a correction",
                        self.id
                    ),
                )
                .into());
            }
            ParcelMeasurement::Estimated { claim_id, lo, hi } => Some(ParcelEstimate {
                claim_id: claim_id.clone(),
                lo: *lo,
                hi: *hi,
            }),
            ParcelMeasurement::Unmeasured => None,
        };
        if ticket_id.trim().is_empty() {
            return Err(Refusal::new(RefCode::Ref254, "missing observation ticket").into());
        }
        if amount.ug() < 0 {
            return Err(Refusal::new(RefCode::Ref146, "negative parcel mass").into());
        }
        self.measurement = ParcelMeasurement::Recorded {
            amount,
            observation_ticket_id: ticket_id,
            observed_at,
            prior_estimate,
        };
        Ok(())
    }

    /// The information available at the cut, without leaking a later ticket ID, weight or timestamp.
    /// The parcel itself is absent before its creation.
    pub fn measurement_as_known_at(
        &self,
        known_at: TxTime,
    ) -> CoreResult<Option<ParcelMeasurement>> {
        if known_at < self.created_at {
            return Ok(None);
        }
        if let ParcelMeasurement::Recorded {
            observed_at,
            prior_estimate,
            ..
        } = &self.measurement
            && known_at < *observed_at
        {
            return Ok(Some(match prior_estimate {
                Some(e) if e.lo.ug() >= 0 && e.lo <= e.hi => ParcelMeasurement::Estimated {
                    claim_id: e.claim_id.clone(),
                    lo: e.lo,
                    hi: e.hi,
                },
                Some(_) => {
                    return Err(
                        Refusal::new(RefCode::Ref254, "invalid estimated mass interval").into(),
                    );
                }
                None => ParcelMeasurement::Unmeasured,
            }));
        }
        self.validate_measurement()?;
        Ok(Some(self.measurement.clone()))
    }

    /// Exact custody mass is available only after a scale observation (INV-STREAM-1, INV-STREAM-6).
    pub fn custody_mass_as_known_at(&self, known_at: TxTime) -> CoreResult<CustodyMass> {
        match self.measurement_as_known_at(known_at)? {
            Some(ParcelMeasurement::Recorded { amount, .. }) => Ok(amount),
            Some(ParcelMeasurement::Estimated { claim_id, .. }) => Err(Refusal::new(
                RefCode::Ref109,
                format!("estimated claim {claim_id} cannot supply exact custody mass"),
            )
            .into()),
            None | Some(ParcelMeasurement::Unmeasured) => Err(Refusal::new(
                RefCode::Ref127,
                "no observed parcel mass at the requested cut",
            )
            .into()),
        }
    }

    /// Require a placement cohort before admitting a cell entry (`ADR-STREAM-04`, `FWASTE-REF-118`).
    pub fn require_cell_placement(&self) -> CoreResult<&Placement> {
        match &self.cohort {
            Some(p) => {
                p.validate()?;
                if p.known_from < self.created_at {
                    return Err(Refusal::new(
                        RefCode::Ref118,
                        "placement predates parcel knowledge",
                    )
                    .into());
                }
                Ok(p)
            }
            None => Err(Refusal::new(
                RefCode::Ref118,
                format!(
                    "cell entry for parcel {} lacks a mandatory Placement cohort (ADR-STREAM-04)",
                    self.id
                ),
            )
            .into()),
        }
    }

    /// Interpret each approval against the information available at its own recording time.
    /// An approval received late can fill an earlier interval without displacing later effective roles.
    fn role_history(&self, cut: Option<TxTime>) -> CoreResult<BTreeMap<Date, PlacementRole>> {
        let base = self.require_cell_placement()?;
        if cut.is_some_and(|at| at < base.known_from) {
            return Err(Refusal::new(RefCode::Ref118, "no placement known at this cut").into());
        }
        let mut roles = BTreeMap::from([(base.placed_on, base.role)]);
        let mut last = base.known_from;
        for ev in &self.role_events {
            if cut.is_some_and(|at| at < ev.known_from) {
                continue;
            }
            if ev.known_from < last
                || ev.parcel_id != self.id
                || ev.approval_ref.trim().is_empty()
                || roles
                    .range(..=ev.effective_on)
                    .next_back()
                    .map(|(_, role)| *role)
                    != Some(ev.from_role)
            {
                return Err(Refusal::new(
                    RefCode::Ref254,
                    format!("inconsistent placement approval on parcel {}", self.id),
                )
                .into());
            }
            roles.insert(ev.effective_on, ev.to_role);
            last = ev.known_from;
        }
        Ok(roles)
    }

    /// Record an approved change without changing the material, source, commercial treatment
    /// or original placement. At equal effective and knowledge dates, later journal position wins.
    pub fn reclassify_role(
        &mut self,
        to_role: PlacementRole,
        effective_on: Date,
        known_from: TxTime,
        approval_ref: impl Into<String>,
    ) -> CoreResult<()> {
        let approval_ref = approval_ref.into();
        let roles = self.role_history(None)?;
        if self.role_events.iter().any(|ev| {
            ev.approval_ref == approval_ref
                && ev.effective_on == effective_on
                && ev.known_from == known_from
                && ev.to_role == to_role
        }) {
            return Ok(());
        }
        if known_from < self.created_at {
            return Err(Refusal::new(RefCode::Ref127, "role change predates parcel").into());
        }
        if known_from < self.require_cell_placement()?.known_from {
            return Err(
                Refusal::new(RefCode::Ref118, "role change predates placement knowledge").into(),
            );
        }
        if approval_ref.trim().is_empty()
            || self
                .role_events
                .last()
                .is_some_and(|e| known_from < e.known_from)
        {
            return Err(
                Refusal::new(RefCode::Ref254, "missing or backdated placement approval").into(),
            );
        }
        let from_role = *roles
            .range(..=effective_on)
            .next_back()
            .ok_or_else(|| Refusal::new(RefCode::Ref118, "role change predates placement"))?
            .1;
        self.role_events.push(RoleChangeEvent {
            parcel_id: self.id.clone(),
            from_role,
            to_role,
            effective_on,
            known_from,
            approval_ref,
        });
        Ok(())
    }

    /// Effective placement role as known at `(valid_on, known_at)` (ADR-STREAM-04).
    pub fn placement_role_as_of(
        &self,
        valid_on: Date,
        known_at: TxTime,
    ) -> CoreResult<PlacementRole> {
        self.role_history(Some(known_at))?
            .range(..=valid_on)
            .next_back()
            .map(|(_, role)| *role)
            .ok_or_else(|| {
                Refusal::new(RefCode::Ref118, "no placement on the requested date").into()
            })
    }
}

/// Wire-serializable scale class mirror for custody movements (`ADR-CORE-02`, `OPEN-STREAM-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TicketScaleClass {
    #[serde(deserialize_with = "no_fields")]
    CertifiedStatic,
    InMotion {
        tol_ppm: u32,
        state_cleared: bool,
    },
    #[serde(deserialize_with = "no_fields")]
    Estimated,
    #[serde(deserialize_with = "no_fields")]
    VolumeDerived,
    #[serde(deserialize_with = "no_fields")]
    Unscaled,
}

impl TicketScaleClass {
    /// Enforce `OPEN-STREAM-2`: fail-closed default is that `InMotion` is NOT conservation-grade
    /// unless explicitly cleared under a state weights-and-measures tolerance rule.
    pub const fn is_conservation_grade(self) -> bool {
        match self {
            Self::CertifiedStatic => true,
            Self::InMotion { state_cleared, .. } => state_cleared,
            Self::Estimated | Self::VolumeDerived | Self::Unscaled => false,
        }
    }

    pub const fn to_core_scale_class(self) -> ScaleClass {
        match self {
            Self::CertifiedStatic => ScaleClass::CertifiedStatic,
            Self::InMotion { tol_ppm, .. } => ScaleClass::InMotion { tol_ppm },
            Self::Estimated => ScaleClass::Estimated,
            Self::VolumeDerived => ScaleClass::VolumeDerived,
            Self::Unscaled => ScaleClass::Unscaled,
        }
    }
}

/// Wire-serializable tare source mirror (`G-TICKET-1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketTareSource {
    Weighed,
    StoredTare,
    Estimated,
}

impl TicketTareSource {
    pub const fn to_core(self) -> TareSource {
        match self {
            Self::Weighed => TareSource::Weighed,
            Self::StoredTare => TareSource::StoredTare,
            Self::Estimated => TareSource::Estimated,
        }
    }
}

/// Basis of a [`CustodyMovement`] (`ADR-STREAM-01`, `INV-STREAM-1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MovementBasis {
    Scaled {
        ticket_id: String,
        scale: TicketScaleClass,
        tare: TicketTareSource,
        lane_id: String,
    },
    Estimated {
        method_id: MethodId,
        claim_id: ClaimId,
    },
}

/// Custody movement across two nodes (`ADR-STREAM-01`, `INV-STREAM-1`, `INV-STREAM-7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustodyMovement {
    pub id: String,
    pub from_node: String,
    pub to_node: String,
    pub parcel_id: String,
    pub basis: MovementBasis,
    /// `INV-STREAM-1`: `Some` iff `basis` is conservation-grade `Scaled`; `None` for `Estimated`.
    #[serde(with = "opt_custody_mass_str")]
    pub exact: Option<CustodyMass>,
    pub at: Date,
    #[serde(with = "tx_time_str")]
    pub known_from: TxTime,
    /// True for internal site transfers (recirculation, rehandle) that cancel at whole-system boundary (`INV-STREAM-7`).
    #[serde(default)]
    pub internal_transfer: bool,
}

impl CustodyMovement {
    /// Construct a conservation-grade `Scaled` custody movement (`INV-STREAM-1`, `OPEN-STREAM-2`, `G-TICKET-1`).
    #[allow(clippy::too_many_arguments)]
    pub fn scaled(
        id: impl Into<String>,
        from_node: impl Into<String>,
        to_node: impl Into<String>,
        parcel_id: impl Into<String>,
        ticket_id: impl Into<String>,
        scale: TicketScaleClass,
        tare: TicketTareSource,
        lane_id: impl Into<String>,
        mass: CustodyMass,
        at: Date,
        known_from: TxTime,
        internal_transfer: bool,
    ) -> CoreResult<Self> {
        let mov = Self {
            id: id.into(),
            from_node: from_node.into(),
            to_node: to_node.into(),
            parcel_id: parcel_id.into(),
            basis: MovementBasis::Scaled {
                ticket_id: ticket_id.into(),
                scale,
                tare,
                lane_id: lane_id.into(),
            },
            exact: Some(mass),
            at,
            known_from,
            internal_transfer,
        };
        mov.validate()?;
        Ok(mov)
    }

    /// Construct an `Estimated` movement (`INV-STREAM-1`: `exact` is strictly `None`; `OPEN-STREAM-1`).
    #[allow(clippy::too_many_arguments)]
    pub fn estimated(
        id: impl Into<String>,
        from_node: impl Into<String>,
        to_node: impl Into<String>,
        parcel_id: impl Into<String>,
        method_id: MethodId,
        claim_id: ClaimId,
        at: Date,
        known_from: TxTime,
        internal_transfer: bool,
    ) -> CoreResult<Self> {
        let mov = Self {
            id: id.into(),
            from_node: from_node.into(),
            to_node: to_node.into(),
            parcel_id: parcel_id.into(),
            basis: MovementBasis::Estimated {
                method_id,
                claim_id,
            },
            exact: None,
            at,
            known_from,
            internal_transfer,
        };
        mov.validate()?;
        Ok(mov)
    }

    /// Enforce `INV-STREAM-1`, `G-TICKET-1`, and `OPEN-STREAM-2` (catches tampered deserialized moves!).
    pub fn validate(&self) -> CoreResult<()> {
        if self.id.trim().is_empty()
            || self.from_node.trim().is_empty()
            || self.to_node.trim().is_empty()
            || self.parcel_id.trim().is_empty()
        {
            return Err(
                Refusal::new(RefCode::Ref254, "movement requires IDs and endpoints").into(),
            );
        }
        match &self.basis {
            MovementBasis::Scaled {
                ticket_id,
                scale,
                lane_id,
                tare,
            } => {
                if ticket_id.trim().is_empty() || lane_id.trim().is_empty() {
                    return Err(Refusal::new(
                        RefCode::Ref254,
                        format!(
                            "scaled movement {} missing ticket_id or lane_id (G-TICKET-1 quarantine)",
                            self.id
                        ),
                    )
                    .into());
                }
                if !scale.is_conservation_grade() || *tare == TicketTareSource::Estimated {
                    return Err(Refusal::new(
                        RefCode::Ref109,
                        format!(
                            "movement {} requires a conservation-grade scale and measured or stored tare, got {:?} and {:?}",
                            self.id, scale, tare
                        ),
                    )
                    .into());
                }
                match self.exact {
                    Some(m) if m.ug() >= 0 => Ok(()),
                    Some(m) => Err(Refusal::new(
                        RefCode::Ref146,
                        format!(
                            "scaled movement {} has negative exact mass {} ug",
                            self.id,
                            m.ug()
                        ),
                    )
                    .into()),
                    None => Err(Refusal::new(
                        RefCode::Ref109,
                        format!(
                            "scaled movement {} missing exact CustodyMass (INV-STREAM-1)",
                            self.id
                        ),
                    )
                    .into()),
                }
            }
            MovementBasis::Estimated { .. } => {
                if self.exact.is_some() {
                    return Err(Refusal::new(
                        RefCode::Ref109,
                        format!(
                            "estimated movement {} carries exact CustodyMass (INV-STREAM-1 violation)",
                            self.id
                        ),
                    )
                    .into());
                }
                Ok(())
            }
        }
    }
}

/// Sum exact `CustodyMass` over a slice of movements, strictly enforcing `INV-STREAM-1`:
/// any `Estimated` movement refuses with `FWASTE-REF-109` (exit 3) instead of entering `CustodyMass`.
pub fn sum_scaled_custody_mass(movements: &[CustodyMovement]) -> CoreResult<CustodyMass> {
    let mut total = CustodyMass::ZERO;
    for mov in distinct(movements.iter().collect(), movement_id)? {
        mov.validate()?;
        match (&mov.basis, mov.exact) {
            (MovementBasis::Scaled { .. }, Some(m)) => {
                total = total.checked_add(m)?;
            }
            _ => {
                return Err(Refusal::new(
                    RefCode::Ref109,
                    format!(
                        "estimated movement {} cannot sum into exact CustodyMass (INV-STREAM-1)",
                        mov.id
                    ),
                )
                .into());
            }
        }
    }
    Ok(total)
}

fn movement_id<'a>(movement: &&'a CustodyMovement) -> &'a str {
    &movement.id
}

/// Exact boundary flows for the selected observations. Internal movements cancel by their
/// endpoints, so they can be counted even when their individual masses have not been measured.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalCustody {
    pub incoming: u64,
    pub outgoing: u64,
    pub internal: u64,
    #[serde(with = "i128_str")]
    pub incoming_ug: i128,
    #[serde(with = "i128_str")]
    pub outgoing_ug: i128,
    #[serde(with = "i128_str")]
    pub net_ug: i128,
}

fn boundary(
    movements: Vec<&CustodyMovement>,
    system_nodes: &[&str],
) -> CoreResult<ExternalCustody> {
    let nodes: BTreeSet<_> = system_nodes.iter().copied().collect();
    if nodes.is_empty() || nodes.iter().any(|n| n.trim().is_empty()) {
        return Err(Refusal::new(RefCode::Ref254, "missing control-volume nodes").into());
    }
    let mut report = ExternalCustody::default();
    for mov in distinct(movements, movement_id)? {
        mov.validate()?;
        let from_in = nodes.contains(mov.from_node.as_str());
        let to_in = nodes.contains(mov.to_node.as_str());
        if from_in == to_in {
            report.internal += u64::from(from_in);
            continue;
        }
        let mass = mov.exact.ok_or_else(|| {
            Refusal::new(
                RefCode::Ref109,
                format!(
                    "estimated movement {} crosses the boundary without an exact mass",
                    mov.id
                ),
            )
        })?;
        let total = if to_in {
            report.incoming += 1;
            &mut report.incoming_ug
        } else {
            report.outgoing += 1;
            &mut report.outgoing_ug
        };
        *total = total
            .checked_add(mass.ug())
            .ok_or(crate::ArithError::Overflow)?;
    }
    // Both gross totals are nonnegative and representable, so their difference fits as well.
    report.net_ug = report.incoming_ug - report.outgoing_ug;
    Ok(report)
}

/// Compute net external custody for an already selected set of movements (INV-STREAM-7).
pub fn net_external_system_custody_ug(
    movements: &[CustodyMovement],
    system_nodes: &[&str],
) -> CoreResult<i128> {
    Ok(boundary(movements.iter().collect(), system_nodes)?.net_ug)
}

/// Select the half-open service interval and inclusive transaction cut before checking retries.
/// No visible movement touching these nodes gives `None`. Internal transfers alone give a
/// measured net contribution of zero. This account cannot establish completeness of the journal.
pub fn external_custody_at(
    movements: &[CustodyMovement],
    system_nodes: &[&str],
    window: TimeInterval,
    known_at: TxTime,
) -> CoreResult<Option<ExternalCustody>> {
    let selected = movements
        .iter()
        .filter(|m| m.known_from <= known_at && window.contains(m.at))
        .collect();
    let report = boundary(selected, system_nodes)?;
    Ok((report.incoming != 0 || report.outgoing != 0 || report.internal != 0).then_some(report))
}
/// Scale-house ticket (`ADR-STREAM-01`, `G-TICKET-1`, `ADR-STREAM-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleTicket {
    pub id: String,
    pub site_id: SiteId,
    pub lane_id: String,
    pub scale_class: Option<TicketScaleClass>,
    pub tare_source: Option<TicketTareSource>,
    pub basis: MassBasis,
    #[serde(with = "custody_mass_str")]
    pub gross: CustodyMass,
    #[serde(with = "custody_mass_str")]
    pub tare: CustodyMass,
    #[serde(with = "custody_mass_str")]
    pub net: CustodyMass,
    pub account_token: String,
    pub vehicle_id: String,
    pub material_id: String,
    pub source_class: SourceClass,
    pub commercial_treatment: CommercialTreatment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub price_lines: Vec<String>,
    pub at: Date,
    #[serde(with = "tx_time_str")]
    pub known_from: TxTime,
}

impl ScaleTicket {
    /// Mass that can enter an exact receipt or placement account. A valid scale-house
    /// record may still describe an estimate or use a different measurement basis.
    pub fn custody_net(&self) -> CoreResult<CustodyMass> {
        self.validate()?;
        if self.basis != MassBasis::AsReceived {
            return Err(Refusal::new(
                RefCode::Ref103,
                format!(
                    "ticket {} requires as-received mass, got {}",
                    self.id,
                    self.basis.as_str()
                ),
            )
            .into());
        }
        if !self
            .scale_class
            .is_some_and(TicketScaleClass::is_conservation_grade)
            || self.tare_source == Some(TicketTareSource::Estimated)
        {
            return Err(Refusal::new(
                RefCode::Ref109,
                format!(
                    "ticket {} lacks a conservation-grade scale or has estimated tare",
                    self.id
                ),
            )
            .into());
        }
        Ok(self.net)
    }

    /// Validate ticket integrity (`G-TICKET-1` quarantine `REF-254`, special-waste profile boundary
    /// `REF-808`, and exact `gross - tare == net` conservation `REF-146`).
    pub fn validate(&self) -> CoreResult<()> {
        if self.id.trim().is_empty()
            || self.account_token.trim().is_empty()
            || self.vehicle_id.trim().is_empty()
            || self.material_id.trim().is_empty()
        {
            return Err(Refusal::new(
                RefCode::Ref254,
                "incomplete ticket identity, account, vehicle or material",
            )
            .into());
        }
        // G-TICKET-1: missing scale class, tare source, or lane is quarantined (FWASTE-REF-254).
        if self.lane_id.trim().is_empty()
            || self.scale_class.is_none()
            || self.tare_source.is_none()
        {
            return Err(Refusal::new(
                RefCode::Ref254,
                format!(
                    "ticket {} missing scale_class, tare_source, or lane_id (G-TICKET-1 quarantine)",
                    self.id
                ),
            )
            .into());
        }
        // ADR-STREAM-06 boundary: unprofiled special waste is refused with FWASTE-REF-808!
        if self.source_class == SourceClass::Special
            && self
                .profile_id
                .as_deref()
                .is_none_or(|p| p.trim().is_empty())
        {
            return Err(Refusal::new(
                RefCode::Ref808,
                format!(
                    "special-waste ticket {} has no profile_id on file (ADR-STREAM-06)",
                    self.id
                ),
            )
            .into());
        }
        if self.gross.ug() < 0 || self.tare.ug() < 0 || self.net.ug() < 0 {
            return Err(Refusal::new(
                RefCode::Ref146,
                format!(
                    "ticket {} has negative gross/tare/net mass ({}/{}/{})",
                    self.id,
                    self.gross.ug(),
                    self.tare.ug(),
                    self.net.ug()
                ),
            )
            .into());
        }
        let expected_net = self.gross.checked_sub(self.tare)?;
        if expected_net != self.net {
            return Err(Refusal::new(
                RefCode::Ref146,
                format!(
                    "ticket {} gross ({}) - tare ({}) = {} != declared net ({})",
                    self.id,
                    self.gross.ug(),
                    self.tare.ug(),
                    expected_net.ug(),
                    self.net.ug()
                ),
            )
            .into());
        }
        Ok(())
    }
}

/// Service contract quantity kind (`ADR-STREAM-05`, `INV-STREAM-5`, `KA-WST-81`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceMeasureKind {
    Lift,
    Pull,
    LooseCy,
    ContainerDay,
}

/// Contract quantity billed on an account without pretending to be conserved mass (`ADR-STREAM-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceMeasure {
    pub account_token: String,
    pub kind: ServiceMeasureKind,
    pub qty: i64,
    pub volume_state: VolumeState,
    pub evidence: Vec<String>,
}

impl ServiceMeasure {
    pub fn new(
        account_token: impl Into<String>,
        kind: ServiceMeasureKind,
        qty: i64,
        volume_state: VolumeState,
        evidence: Vec<String>,
    ) -> CoreResult<Self> {
        let account_token = account_token.into();
        if account_token.trim().is_empty() {
            return Err(CoreError::Invalid(
                "ServiceMeasure account_token must not be empty".into(),
            ));
        }
        if qty < 0 {
            return Err(CoreError::Invalid(format!(
                "ServiceMeasure qty must be >= 0, got {qty}"
            )));
        }
        Ok(Self {
            account_token,
            kind,
            qty,
            volume_state,
            evidence,
        })
    }

    /// Enforce `INV-STREAM-5` / `ADR-STREAM-05`: a service measure is NEVER added to custody mass
    /// or converted to mass without an independently weighed disposition (`FWASTE-REF-157`, exit 3).
    pub fn try_add_to_custody_mass(&self, _custody: CustodyMass) -> CoreResult<CustodyMass> {
        Err(Refusal::new(
            RefCode::Ref157,
            format!(
                "service measure {:?} (qty={}) on account {} cannot be added to CustodyMass without \
                 a weighed disposition (ADR-STREAM-05, INV-STREAM-5)",
                self.kind, self.qty, self.account_token
            ),
        )
        .into())
    }
}

/// Enforce `INV-STREAM-3` on a scaled conservation balance: residuals are NEVER written as plugs
/// (`FWASTE-REF-108`), and exact scaled conservation mismatches raise `FWASTE-REF-146` (exit 8).
pub fn verify_scaled_balance(
    inflows_ug: i128,
    outflows_ug: i128,
    declared_residual_ug: i128,
    written_as_plug: bool,
) -> CoreResult<i128> {
    if written_as_plug {
        return Err(Refusal::new(
            RefCode::Ref108,
            "mass residual written as a plug (INV-STREAM-3, PX-WST-08: post signed residual account; \
             moisture loss requires a moisture claim)",
        )
        .into());
    }
    let actual_residual = inflows_ug
        .checked_sub(outflows_ug)
        .ok_or(crate::ratio::ArithError::Overflow)?;
    if actual_residual != declared_residual_ug {
        return Err(Refusal::new(
            RefCode::Ref146,
            format!(
                "scaled mass balance mismatch: inflows ({inflows_ug} ug) - outflows ({outflows_ug} ug) \
                 = {actual_residual} ug != declared residual ({declared_residual_ug} ug)"
            ),
        )
        .into());
    }
    Ok(actual_residual)
}

// ============================================================================
// GATE-STREAM-01: 10^6 seeded lb/kg tickets through Load -> LiftDay -> CohortYear (0 ug residual)
// ============================================================================

/// An individual source observation for the mixed-unit `GATE-STREAM-01` rollup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeededTicket {
    /// Stable before delivery. The generator encodes (seed, original sequence), never the mass or arrival order.
    pub occurrence: u128,
    /// Zero-based Gregorian day of the declared year. January 1 has index 0.
    pub day_index: u32,
    pub year: i32,
    pub literal: Decimal,
    pub unit: MassUnit,
}

/// One independently comparable bucket. Mass stays exact across the JSON boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupportMass<K> {
    pub support: K,
    #[serde(with = "i128_str")]
    pub mass_ug: i128,
}

/// Deterministic report from rolling up `Load -> LiftDay -> CohortYear` (`GATE-STREAM-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MultiSupportRollupReport {
    /// Distinct loads. Source unit counts cover explicit pound and kilogram literals only.
    pub total_tickets: u64,
    pub lb_tickets: u64,
    pub kg_tickets: u64,
    pub lift_day_count: u64,
    pub cohort_year_count: u64,
    pub lift_days: Vec<SupportMass<Date>>,
    pub cohort_years: Vec<SupportMass<i32>>,
    #[serde(with = "i128_str")]
    pub load_total_ug: i128,
    #[serde(with = "i128_str")]
    pub lift_day_total_ug: i128,
    #[serde(with = "i128_str")]
    pub cohort_year_total_ug: i128,
    #[serde(with = "i128_str")]
    pub load_to_lift_day_residual_ug: i128,
    #[serde(with = "i128_str")]
    pub lift_day_to_cohort_year_residual_ug: i128,
    pub report_digest: String,
}

/// Roll up an arbitrary iterator of `lb` and `kg` tickets through `Load -> LiftDay -> CohortYear`
/// in exact integer micrograms (`CustodyMass`, `ADR-STREAM-03`, `GATE-STREAM-01`).
/// Retransmissions of a load have no effect. A changed observation needs a separate correction.
pub fn rollup_loads_to_lift_day_and_cohort_year<I>(
    tickets: I,
) -> CoreResult<MultiSupportRollupReport>
where
    I: IntoIterator<Item = SeededTicket>,
{
    rollup_unique(
        tickets.into_iter().collect(),
        |t| t.occurrence,
        |t| {
            let year = t.year;
            let index = t.day_index;
            let date = Date::new(year, 1, 1)
                .ok()
                .and_then(|start| {
                    Date::from_days_since_epoch(start.days_since_epoch() + i64::from(index))
                })
                .filter(|d| d.year() == year)
                .ok_or_else(|| {
                    Refusal::new(
                        RefCode::Ref254,
                        format!("unmapped ticket day index {index} in year {year}"),
                    )
                })?;
            let mass = SourceQuantity::new(t.literal, t.unit).custody()?;
            Ok((date, mass, Some(t.unit)))
        },
    )
}

/// Reconcile a site's scale-house receipts as known at the cut. The ticket ID identifies a load
/// within this site. Pass the effective tickets after resolving corrections. A future observation
/// cannot affect an earlier report, even by introducing a conflict. No visible tickets gives `None`.
/// A receipt date groups receipts only. Cell placement still requires a separate [`Placement`].
pub fn rollup_scale_tickets_at(
    tickets: &[ScaleTicket],
    site: &SiteId,
    known_at: TxTime,
) -> CoreResult<Option<MultiSupportRollupReport>> {
    let visible: Vec<_> = tickets
        .iter()
        .filter(|t| &t.site_id == site && t.known_from <= known_at)
        .collect();
    if visible.is_empty() {
        return Ok(None);
    }
    rollup_unique(
        visible,
        |&t| t.id.as_str(),
        |&t| Ok((t.at, t.custody_net()?, None)),
    )
    .map(Some)
}

/// Compare the entire source payload before any conversion. Each payload's equality includes
/// its occurrence ID. After identical retries collapse, adjacent equal IDs imply a conflict.
fn distinct<T: Eq, K: Ord + std::fmt::Display>(
    mut items: Vec<T>,
    occurrence: impl Fn(&T) -> K,
) -> CoreResult<Vec<T>> {
    items.sort_unstable_by_key(&occurrence);
    items.dedup();
    if let Some(pair) = items
        .windows(2)
        .find(|p| occurrence(&p[0]) == occurrence(&p[1]))
    {
        return Err(Refusal::new(
            RefCode::Ref532,
            format!(
                "conflicting payloads for occurrence {}",
                occurrence(&pair[0])
            ),
        )
        .into());
    }
    Ok(items)
}

fn rollup_unique<T: Eq, K: Ord + std::fmt::Display>(
    tickets: Vec<T>,
    occurrence: impl Fn(&T) -> K,
    measure: impl Fn(&T) -> CoreResult<(Date, CustodyMass, Option<MassUnit>)>,
) -> CoreResult<MultiSupportRollupReport> {
    let tickets = distinct(tickets, &occurrence)?;
    let mut total_tickets: u64 = 0;
    let mut lb_tickets: u64 = 0;
    let mut kg_tickets: u64 = 0;
    let mut load_total = CustodyMass::ZERO;
    let mut lift_days: BTreeMap<Date, CustodyMass> = BTreeMap::new();
    for first in &tickets {
        let (date, mass, unit) = measure(first)?;
        if mass.ug() < 0 {
            return Err(Refusal::new(
                RefCode::Ref146,
                format!("negative ticket mass for occurrence {}", occurrence(first)),
            )
            .into());
        }
        load_total = load_total.checked_add(mass)?;
        let day_entry = lift_days.entry(date).or_insert(CustodyMass::ZERO);
        *day_entry = day_entry.checked_add(mass)?;

        total_tickets += 1;
        match unit {
            Some(MassUnit::Lb) => lb_tickets += 1,
            Some(MassUnit::Kg) => kg_tickets += 1,
            Some(MassUnit::St | MassUnit::T) | None => {}
        }
    }

    let mut lift_day_total = CustodyMass::ZERO;
    let mut cohort_years: BTreeMap<i32, CustodyMass> = BTreeMap::new();
    let mut days = Vec::with_capacity(lift_days.len());
    for (&date, &day_mass) in &lift_days {
        let year = date.year();
        days.push(SupportMass {
            support: date,
            mass_ug: day_mass.ug(),
        });
        lift_day_total = lift_day_total.checked_add(day_mass)?;
        let yr_entry = cohort_years.entry(year).or_insert(CustodyMass::ZERO);
        *yr_entry = yr_entry.checked_add(day_mass)?;
    }

    let mut cohort_year_total = CustodyMass::ZERO;
    let mut years = Vec::with_capacity(cohort_years.len());
    for (&year, &yr_mass) in &cohort_years {
        years.push(SupportMass {
            support: year,
            mass_ug: yr_mass.ug(),
        });
        cohort_year_total = cohort_year_total.checked_add(yr_mass)?;
    }

    let res_l_d = load_total.checked_sub(lift_day_total)?.ug();
    let res_d_y = lift_day_total.checked_sub(cohort_year_total)?.ug();
    if res_l_d != 0 || res_d_y != 0 {
        return Err(Refusal::new(
            RefCode::Ref146,
            format!("multi-support rollup drift: load->day={res_l_d} ug, day->year={res_d_y} ug"),
        )
        .into());
    }

    let digest_payload = serde_json::json!({
        "total_tickets": total_tickets,
        "lb_tickets": lb_tickets,
        "kg_tickets": kg_tickets,
        "lift_day_count": lift_days.len() as u64,
        "cohort_year_count": cohort_years.len() as u64,
        "lift_days": days,
        "cohort_years": years,
        "load_total_ug": load_total.ug().to_string(),
        "lift_day_total_ug": lift_day_total.ug().to_string(),
        "cohort_year_total_ug": cohort_year_total.ug().to_string(),
    });
    let report_digest = sha256_prefixed(&to_canonical_bytes(&digest_payload)?);

    Ok(MultiSupportRollupReport {
        total_tickets,
        lb_tickets,
        kg_tickets,
        lift_day_count: lift_days.len() as u64,
        cohort_year_count: cohort_years.len() as u64,
        lift_days: days,
        cohort_years: years,
        load_total_ug: load_total.ug(),
        lift_day_total_ug: lift_day_total.ug(),
        cohort_year_total_ug: cohort_year_total.ug(),
        load_to_lift_day_residual_ug: res_l_d,
        lift_day_to_cohort_year_residual_ug: res_d_y,
        report_digest,
    })
}

/// Deterministic seeded generator for `GATE-STREAM-01` (`count = 1_000_000` mixed `lb` and `kg`
/// tickets at admitted `0.1 lb` and `1 kg` quanta across 3 years × 312 operating days).
pub fn seeded_gate_stream_01_tickets(seed: u64, count: u64) -> impl Iterator<Item = SeededTicket> {
    let mut state = if seed == 0 {
        0x9e37_79b9_7f4a_7c15
    } else {
        seed
    };
    (0..count).map(move |i| {
        let occurrence = (u128::from(seed) << 64) | u128::from(i);
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let is_lb = (state & 1) == 0;
        let year = 2025 + ((i / 333_334) as i32);
        let day_index = ((state >> 8) % 312) as u32;
        if is_lb {
            // 1,000.0 lb .. 48,000.9 lb in 0.1 lb admitted quanta
            let tenths = 10_000 + ((state >> 20) % 470_010) as i128;
            SeededTicket {
                occurrence,
                day_index,
                year,
                literal: Decimal::new(tenths, 1).expect("scale 1"),
                unit: MassUnit::Lb,
            }
        } else {
            // 500 kg .. 22,000 kg in 1 kg admitted quanta
            let kgs = 500 + ((state >> 20) % 21_501) as i128;
            SeededTicket {
                occurrence,
                day_index,
                year,
                literal: Decimal::new(kgs, 0).expect("scale 0"),
                unit: MassUnit::Kg,
            }
        }
    })
}

#[cfg(test)]
mod rollup_tests {
    use super::rollup_loads_to_lift_day_and_cohort_year as rollup;
    use super::*;

    #[test]
    fn retransmission_does_not_double_the_load_or_change_a_support() {
        let mut tickets = seeded_gate_stream_01_tickets(60, 2);
        let first = tickets.next().unwrap();
        let second = tickets.next().unwrap();
        let once = rollup([first, second]).unwrap();
        let retried = rollup([second, first, second]).unwrap();
        assert_eq!(retried.total_tickets, 2);
        assert_eq!(retried, once);
    }

    #[test]
    fn million_mixed_tickets_reconcile_at_every_support() {
        let mut days = BTreeMap::<(i32, u32), i128>::new();
        let mut years = BTreeMap::<i32, i128>::new();
        let mut units = [0_u64; 2];
        let tickets = seeded_gate_stream_01_tickets(60, 1_000_000).inspect(|t| {
            // Independent integer conversions for tenths of a pound and whole kg.
            let factor = match (t.unit, t.literal.scale()) {
                (MassUnit::Lb, 1) => {
                    units[0] += 1;
                    45_359_237
                }
                (MassUnit::Kg, 0) => {
                    units[1] += 1;
                    1_000_000_000
                }
                _ => panic!("unexpected ticket {t:?}"),
            };
            let ug = t.literal.mantissa() * factor;
            *days.entry((t.year, t.day_index)).or_default() += ug;
            *years.entry(t.year).or_default() += ug;
        });
        let report = rollup(tickets).unwrap();
        assert_eq!(report.total_tickets, 1_000_000);
        assert_eq!([report.lb_tickets, report.kg_tickets], units);
        assert!(units.iter().all(|n| *n > 0));
        assert_eq!((report.lift_day_count, report.cohort_year_count), (936, 3));
        assert_eq!(report.load_to_lift_day_residual_ug, 0);
        assert_eq!(report.lift_day_to_cohort_year_residual_ug, 0);
        let total: i128 = years.values().sum();
        assert_eq!(
            [
                report.load_total_ug,
                report.lift_day_total_ug,
                report.cohort_year_total_ug
            ],
            [total; 3]
        );
        for day in &report.lift_days {
            let year = day.support.year();
            let index =
                day.support.days_since_epoch() - Date::new(year, 1, 1).unwrap().days_since_epoch();
            assert_eq!(
                days.remove(&(year, u32::try_from(index).unwrap())),
                Some(day.mass_ug)
            );
        }
        for year in &report.cohort_years {
            assert_eq!(years.remove(&year.support), Some(year.mass_ug));
        }
        assert!(days.is_empty() && years.is_empty());
    }

    fn kg(occurrence: u128, year: i32, day_index: u32, n: i128) -> SeededTicket {
        SeededTicket {
            occurrence,
            year,
            day_index,
            literal: Decimal::new(n, 0).unwrap(),
            unit: MassUnit::Kg,
        }
    }

    #[test]
    fn digest_commits_to_each_day_even_when_totals_and_counts_are_equal() {
        let mut rows = [kg(1, 2024, 59, 1), kg(2, 2024, 365, 3), kg(3, 2025, 0, 2)];
        let report = rollup(rows).unwrap();
        assert_eq!(report.lift_days[0].support, Date::new(2024, 2, 29).unwrap());
        assert_eq!(
            report.lift_days[1].support,
            Date::new(2024, 12, 31).unwrap()
        );
        assert_eq!(report.lift_days[2].support, Date::new(2025, 1, 1).unwrap());
        rows.reverse();
        assert_eq!(report, rollup(rows).unwrap());
        let moved = rollup([kg(1, 2024, 59, 2), kg(2, 2024, 365, 2), kg(3, 2025, 0, 2)]).unwrap();
        assert_eq!(report.cohort_years, moved.cohort_years);
        assert_ne!(report.lift_days, moved.lift_days);
        assert_ne!(report.report_digest, moved.report_digest);
    }

    #[test]
    fn unknown_day_or_overflow_cannot_produce_a_report() {
        for ticket in [
            kg(1, 2025, 365, 1),
            kg(2, 2024, 366, 1),
            kg(3, 0, 0, 1),
            kg(4, 9999, u32::MAX, 1),
        ] {
            let error = rollup([ticket]).unwrap_err();
            assert_eq!(error.refusal().unwrap().code, RefCode::Ref254);
        }
        assert!(rollup([kg(1, 2025, 0, i128::MAX)]).is_err());
    }
}
