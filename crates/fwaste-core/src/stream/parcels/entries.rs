//! Direct weighed loads only. A ticket may measure a whole trailer without
//! measuring any of its constituent parcels (ADR-STREAM-07).
use super::{
    CommercialTreatment, CustodyMovement, CustodyParcel, MovementBasis, MultiSupportRollupReport,
    ParcelMeasurement, ParcelSupport, Placement, PlacementRole, ScaleTicket, SourceClass, distinct,
    movement_id, rollup_unique, verify_scaled_balance,
};
use crate::ids::SiteId;
use crate::stream::{custody_mass_str, tx_time_str};
use crate::time::{Date, TxTime};
use crate::units::CustodyMass;
use crate::{CoreError, CoreResult, RefCode, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// An observed path to one cell. Keep the original role and the role at the selected
/// cut separate. The source account, customer and vehicle are unnecessary for this query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellEntry {
    pub movement_id: String,
    pub ticket_id: String,
    pub parcel_id: String,
    pub received_on: Date,
    pub material_id: String,
    pub source_class: SourceClass,
    pub commercial_treatment: CommercialTreatment,
    pub placement: Placement,
    pub effective_role: PlacementRole,
    #[serde(with = "custody_mass_str")]
    pub amount: CustodyMass,
}

/// Only the supplied cell entries, with one trace per load in movement-ID order.
/// The placement rollup covers all roles. The waste-only numerator is a separate filter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellEntries {
    pub site: SiteId,
    pub valid_on: Date,
    #[serde(with = "tx_time_str")]
    pub known_at: TxTime,
    pub entries: Vec<CellEntry>,
    pub placed: MultiSupportRollupReport,
    #[serde(with = "custody_mass_str")]
    pub waste_only: CustodyMass,
}

fn unmapped(reason: &str) -> Refusal {
    Refusal::new(RefCode::Ref254, reason)
}

/// Project before comparing retransmissions. A later observation or approval may
/// not even change whether an earlier cut reports a conflict.
fn visible_parcel(p: &CustodyParcel, known_at: TxTime) -> CoreResult<CustodyParcel> {
    let mut visible = p.clone();
    visible.measurement = p
        .measurement_as_known_at(known_at)?
        .ok_or_else(|| unmapped("no visible parcel for the cell entry"))?;
    visible.cohort = visible.cohort.filter(|c| c.known_from <= known_at);
    visible.role_events.retain(|r| r.known_from <= known_at);
    Ok(visible)
}

fn check_entry(
    m: &CustodyMovement,
    t: &ScaleTicket,
    p: &CustodyParcel,
    valid_on: Date,
    known_at: TxTime,
) -> CoreResult<CellEntry> {
    let MovementBasis::Scaled {
        ticket_id,
        scale,
        tare,
        lane_id,
    } = &m.basis
    else {
        return Err(Refusal::new(
            RefCode::Ref109,
            "an estimated cell entry needs a mass claim",
        )
        .into());
    };
    let amount = t.custody_net()?;
    if ticket_id != &t.id
        || lane_id != &t.lane_id
        || Some(*scale) != t.scale_class
        || Some(*tare) != t.tare_source
    {
        return Err(
            unmapped("movement and ticket disagree on scale, tare, lane or identity").into(),
        );
    }
    if p.support != ParcelSupport::Load {
        return Err(unmapped("direct placement requires a separately weighed load").into());
    }
    if (&p.material_id, p.source_class, p.commercial_treatment)
        != (&t.material_id, t.source_class, t.commercial_treatment)
    {
        return Err(unmapped(
            "load and ticket disagree on material, source or commercial treatment",
        )
        .into());
    }
    let measured = p.custody_mass_as_known_at(known_at)?;
    let ParcelMeasurement::Recorded {
        observation_ticket_id,
        observed_at,
        ..
    } = &p.measurement
    else {
        return Err(Refusal::new(RefCode::Ref127, "no linked observation at this cut").into());
    };
    if observation_ticket_id != ticket_id {
        return Err(unmapped("parcel references a different observation ticket").into());
    }
    if t.at > m.at || t.known_from > m.known_from || t.known_from > *observed_at {
        return Err(Refusal::new(RefCode::Ref127, "the scale ticket postdates its use").into());
    }
    if p.cohort.as_ref().is_none_or(|c| c.known_from > known_at) {
        return Err(Refusal::new(RefCode::Ref118, "no visible placement for this load").into());
    }
    let placement = p.require_cell_placement()?;
    if placement.cell_id != m.to_node || m.to_node == m.from_node || placement.placed_on != m.at {
        return Err(unmapped("the placement needs the movement's receiving cell and date").into());
    }
    let moved = m
        .exact
        .ok_or_else(|| Refusal::new(RefCode::Ref109, "no exact movement mass"))?;
    verify_scaled_balance(amount.ug(), moved.ug(), 0, false)?;
    verify_scaled_balance(moved.ug(), measured.ug(), 0, false)?;
    Ok(CellEntry {
        movement_id: m.id.clone(),
        ticket_id: t.id.clone(),
        parcel_id: p.id.clone(),
        received_on: t.at,
        material_id: p.material_id.clone(),
        source_class: p.source_class,
        commercial_treatment: p.commercial_treatment,
        placement: placement.clone(),
        effective_role: p.placement_role_as_of(valid_on, known_at)?,
        amount,
    })
}

/// Reconcile an explicit set of whole-load entries into cells at one site. The caller
/// selects the receiving site's cell movements and effective revisions. A movement
/// gives a ticket ID but no site, so a referenced ID in multiple sites is ambiguous.
/// An unrelated ticket is not evidence of placement. No visible movement gives None.
///
/// Exact retries are inert. One ticket cannot support two entries, even in different
/// cells. Rehandles, splits, blends and partial allocations need their own evidence.
/// Reports group by the physical placement date, which may follow the weigh date.
pub fn reconcile_cell_entries_at(
    site: &SiteId,
    valid_on: Date,
    known_at: TxTime,
    tickets: &[ScaleTicket],
    movements: &[CustodyMovement],
    parcels: &[CustodyParcel],
) -> CoreResult<Option<CellEntries>> {
    let selected = movements
        .iter()
        .filter(|m| m.known_from <= known_at && m.at <= valid_on)
        .collect();
    let selected = distinct(selected, movement_id)?;
    if selected.is_empty() {
        return Ok(None);
    }
    let mut ticket_ids = BTreeSet::new();
    let mut parcel_ids = BTreeSet::new();
    let mut links = Vec::with_capacity(selected.len());
    for m in selected {
        m.validate()?;
        let MovementBasis::Scaled { ticket_id, .. } = &m.basis else {
            return Err(Refusal::new(
                RefCode::Ref109,
                "an estimated cell entry needs a mass claim",
            )
            .into());
        };
        if !ticket_ids.insert(ticket_id.as_str()) || !parcel_ids.insert(m.parcel_id.as_str()) {
            return Err(unmapped(
                "multiple cell entries share a ticket or parcel, reconcile the allocation",
            )
            .into());
        }
        links.push((m, ticket_id));
    }
    let mut at_scale = BTreeMap::new();
    for t in tickets.iter().filter(|t| {
        t.known_from <= known_at && t.at <= valid_on && ticket_ids.contains(t.id.as_str())
    }) {
        if &t.site_id != site {
            return Err(unmapped("referenced ticket belongs to another site").into());
        }
        if let Some(prev) = at_scale.insert(t.id.as_str(), t)
            && prev != t
        {
            return Err(
                Refusal::new(RefCode::Ref532, "conflicting scale ticket for a cell entry").into(),
            );
        }
    }
    let mut loads = BTreeMap::new();
    for p in parcels
        .iter()
        .filter(|p| p.created_at <= known_at && parcel_ids.contains(p.id.as_str()))
    {
        // Retain references for ordinary reads. Project only for a disputed retry.
        if let Some(previous) = loads.insert(p.id.as_str(), p)
            && previous != p
            && visible_parcel(previous, known_at)? != visible_parcel(p, known_at)?
        {
            return Err(
                Refusal::new(RefCode::Ref532, "conflicting parcel for a cell entry").into(),
            );
        }
    }
    let mut waste_only = CustodyMass::ZERO;
    let mut entries = Vec::with_capacity(links.len());
    for (m, id) in links {
        let linked = || {
            let t = at_scale
                .get(id.as_str())
                .ok_or_else(|| unmapped("no visible ticket for the cell entry"))?;
            let p = loads
                .get(m.parcel_id.as_str())
                .ok_or_else(|| unmapped("no visible parcel for the cell entry"))?;
            check_entry(m, t, p, valid_on, known_at)
        };
        let entry = linked().map_err(|error| match error {
            CoreError::Refused(r) => CoreError::Refused(
                r.with_evidence(format!("movement {}", m.id))
                    .with_evidence(format!("ticket {id}"))
                    .with_evidence(format!("parcel {}", m.parcel_id)),
            ),
            other => other,
        })?;
        if entry.effective_role == PlacementRole::Waste {
            waste_only = waste_only.checked_add(entry.amount)?;
        }
        entries.push(entry);
    }
    let placed = rollup_unique(
        entries.iter().collect(),
        |&e| e.movement_id.as_str(),
        |&e| Ok((e.placement.placed_on, e.amount, None)),
    )?;
    Ok(Some(CellEntries {
        site: site.clone(),
        valid_on,
        known_at,
        entries,
        placed,
        waste_only,
    }))
}
