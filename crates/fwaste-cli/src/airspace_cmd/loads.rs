//! Whole loads placed between two start-of-day survey surfaces. A ticket can
//! precede the first survey. The movement, not the receipt, uses up room.
use super::{File, Span};
use fwaste_core::ids::SiteId;
use fwaste_core::stream::parcels::{
    CellEntries, CustodyMovement, CustodyParcel, PlacementRole, ScaleTicket,
    reconcile_cell_entries_at,
};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_core::units::CustodyMass;
use fwaste_core::{CoreError, CoreResult, Ratio, RefCode, Refusal};
use fwaste_wire::canonical::to_canonical_value;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Loads {
    unit: String,
    /// First availability of the surfaces and the operator's count of loads in the interval.
    known_from: String,
    expected_loads: usize,
    tickets: Vec<ScaleTicket>,
    movements: Vec<CustodyMovement>,
    parcels: Vec<CustodyParcel>,
}

pub(super) struct Reconciled {
    loads: CellEntries,
    adc: CustodyMass,
    daily_cover: CustodyMass,
    expected: usize,
}

fn quarantine(reason: &str) -> CoreError {
    Refusal::new(RefCode::Ref254, reason).into()
}

impl Loads {
    pub(super) fn reconcile(&self, file: &File, as_of: &str) -> CoreResult<Reconciled> {
        let cut = TxTime::parse(as_of)?;
        let known = TxTime::parse(&self.known_from)?;
        let [first, last] = &file.surveys;
        let period = TimeInterval::new(first.flown_on, last.flown_on)?;
        let through = Date::from_days_since_epoch(period.end().days_since_epoch() - 1)
            .ok_or_else(|| CoreError::Invalid("no last placement date".into()))?;
        if self.unit != "ug" {
            return Err(CoreError::Invalid(
                "supply cell entry masses in integer ug".into(),
            ));
        }
        if known.unix_seconds().div_euclid(86_400) < last.flown_on.days_since_epoch() || cut < known
        {
            return Err(quarantine(
                "supply both completed surveys and the load count available at this cut",
            ));
        }
        for m in self.movements.iter().filter(|m| m.known_from <= cut) {
            if m.internal_transfer || !period.contains(m.at) {
                return Err(Refusal::new(RefCode::Ref254,
                    "supply only direct placements from the first survey date up to, excluding, the second")
                    .with_evidence(format!("movement {}", m.id)).into());
            }
        }
        let loads = reconcile_cell_entries_at(
            &SiteId::new(&file.site)?,
            through,
            cut,
            &self.tickets,
            &self.movements,
            &self.parcels,
        )?
        .ok_or_else(|| quarantine("supply the whole-load movements visible at this cut"))?;
        if loads.entries.len() != self.expected_loads {
            return Err(quarantine(
                "reconcile the count of distinct whole loads against the survey register",
            ));
        }
        // Core intentionally accepts unrelated observations. Here the export declares
        // exactly the loads used by this survey, so a dangling observation matters.
        let mut tickets = BTreeSet::new();
        let mut parcels = BTreeSet::new();
        let cells: BTreeMap<_, _> = file
            .zones
            .iter()
            .filter_map(|z| Some((&z.id, z.cell_id.as_ref()?)))
            .collect();
        let mut adc = CustodyMass::ZERO;
        let mut daily_cover = CustodyMass::ZERO;
        for entry in &loads.entries {
            tickets.insert(&entry.ticket_id);
            parcels.insert(&entry.parcel_id);
            let placement = &entry.placement;
            if cells.get(&placement.zone_id).copied() != Some(&placement.cell_id) {
                return Err(Refusal::new(
                    RefCode::Ref254,
                    "map the receiving cell and zone to the same surveyed zone",
                )
                .with_evidence(format!("movement {}", entry.movement_id))
                .into());
            }
            match entry.effective_role {
                PlacementRole::Waste => {}
                PlacementRole::Adc => adc = adc.checked_add(entry.amount)?,
                PlacementRole::DailyCover => daily_cover = daily_cover.checked_add(entry.amount)?,
            }
        }
        if self
            .tickets
            .iter()
            .any(|t| t.known_from <= cut && !tickets.contains(&t.id))
            || self
                .parcels
                .iter()
                .any(|p| p.created_at <= cut && !parcels.contains(&p.id))
        {
            return Err(quarantine(
                "link every visible survey ticket and parcel to a measured placement",
            ));
        }
        Ok(Reconciled {
            loads,
            adc,
            daily_cover,
            expected: self.expected_loads,
        })
    }
}

fn measured(amount: CustodyMass) -> CoreResult<Span> {
    let ug = Ratio::int(amount.ug())?;
    Span::new(ug, ug)
}

impl Reconciled {
    pub(super) fn waste(&self) -> CoreResult<Span> {
        measured(self.loads.waste_only)
    }

    pub(super) fn adc(&self) -> CoreResult<Span> {
        measured(self.adc)
    }

    pub(super) fn describe(&self, claim: &mut Value) -> CoreResult<()> {
        claim["expected_loads"] = json!(self.expected);
        claim["alternative_cover_ug"] = json!(self.adc.ug().to_string());
        claim["daily_cover_ug"] = json!(self.daily_cover.ug().to_string());
        // CellEntries deliberately omits vehicle, account, prices and profile IDs.
        claim["reconciliation"] = to_canonical_value(&self.loads)?;
        Ok(())
    }
}
