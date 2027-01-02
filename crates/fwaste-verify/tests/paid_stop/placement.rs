//! The ticket is for the whole load at the gate, never a measured weight per customer.
//! Read the original commits again to check the service and placement behind every debit.
use super::{Date, EffectKind, Path, TxTime, Value, journal, json, mass};
use fwaste_core::ids::SiteId;
use fwaste_core::stream::parcels::{
    CommercialTreatment, CustodyMovement, CustodyParcel, ParcelMeasurement, ParcelSupport,
    Placement, PlacementRole, ScaleTicket, SourceClass, TicketScaleClass, TicketTareSource,
    reconcile_cell_entries_at,
};
use fwaste_core::units::{CustodyMass, MassBasis, UG_PER_ST};
use fwaste_ledger::cas::Cas;
use fwaste_ledger::retention::Retention;
use fwaste_wire::canonical::from_canonical_json;

pub(super) const COMPANY: &str = "reference-hauler";
pub(super) const TRUCK: &str = "commercial-FEL-1";

fn site() -> SiteId {
    SiteId::new("gate-1").unwrap()
}

pub(super) fn day() -> Date {
    Date::new(2026, 12, 1).unwrap()
}

pub(super) fn unload(leg: &Value, number: usize, load: CustodyMass) -> (Value, Value) {
    let reading = &leg["ticket"];
    let scale = TicketScaleClass::CertifiedStatic;
    let tare = TicketTareSource::Weighed;
    let at = |minute| TxTime::from_unix_seconds(day().days_since_epoch() * 86_400 + minute * 60);
    let weighed = at(leg["arrival"].as_i64().unwrap() + leg["wait"].as_i64().unwrap());
    let placed = at(leg["finish"].as_i64().unwrap());
    let ticket = ScaleTicket {
        id: format!("ticket-{number}"),
        site_id: site(),
        lane_id: "inbound".into(),
        scale_class: Some(scale),
        tare_source: Some(tare),
        basis: MassBasis::AsReceived,
        gross: mass(&reading["gross"]),
        tare: mass(&reading["tare"]),
        net: load,
        account_token: COMPANY.into(),
        vehicle_id: TRUCK.into(),
        material_id: "mixed-msw".into(),
        source_class: SourceClass::Commercial,
        commercial_treatment: CommercialTreatment::InternalTransfer,
        profile_id: None,
        price_lines: vec![],
        at: day(),
        known_from: weighed,
    };
    let measured = ticket.custody_net().unwrap();
    assert_eq!(ticket.gross.checked_sub(ticket.tare).unwrap(), load);
    assert_eq!(
        measured.ug(),
        i128::from(reading["net_ug"].as_u64().unwrap())
    );
    assert_eq!(reading["cell"], "cell-1");
    let mut parcel = CustodyParcel {
        id: format!("load-{number}"),
        support: ParcelSupport::Load,
        material_id: ticket.material_id.clone(),
        source_class: ticket.source_class,
        commercial_treatment: ticket.commercial_treatment,
        measurement: ParcelMeasurement::Unmeasured,
        claims: vec![],
        created_at: weighed,
        cohort: Some(Placement {
            cell_id: reading["cell"].as_str().unwrap().into(),
            zone_id: "working-face".into(),
            lift_id: "cell-lift-1".into(),
            placed_on: day(),
            known_from: placed,
            role: PlacementRole::Waste,
        }),
        role_events: vec![],
    };
    parcel
        .link_later_observation(&ticket.id, measured, weighed)
        .unwrap();
    let movement = CustodyMovement::scaled(
        format!("entry-{number}"),
        leg["stop"].as_str().unwrap(),
        "cell-1",
        &parcel.id,
        &ticket.id,
        scale,
        tare,
        &ticket.lane_id,
        measured,
        day(),
        placed,
        true,
    )
    .unwrap();
    let entries = |cut| {
        reconcile_cell_entries_at(
            &site(),
            day(),
            cut,
            std::slice::from_ref(&ticket),
            std::slice::from_ref(&movement),
            std::slice::from_ref(&parcel),
        )
        .unwrap()
    };
    assert!(
        entries(weighed).is_none(),
        "the vehicle is still at the scale"
    );
    let debit = entries(placed).unwrap();
    assert_eq!(debit.waste_only, load);
    // The reference places waste at exactly 0.50 st/cy.
    let cy = reading["debit_cy"].as_str().unwrap();
    let (n, d) = cy.split_once('/').unwrap_or((cy, "1"));
    let (n, d) = (n.parse::<i128>().unwrap(), d.parse::<i128>().unwrap());
    assert!(n > 0 && d > 0);
    assert_eq!(n * UG_PER_ST, 2 * d * debit.waste_only.ug());
    (
        json!({"unload":leg,"ticket":ticket,"movement":movement,"parcel":parcel}),
        json!({"entry":debit.entries[0],"debit_cy":cy}),
    )
}

pub(super) fn census(path: &Path, case: &str, route: usize, fee: Option<u64>) -> Value {
    let (cas, retention) = (Cas::at(path), Retention::load(path).unwrap());
    let records = journal::records(path).unwrap();
    let mut tickets: Vec<ScaleTicket> = vec![];
    let mut movements: Vec<CustodyMovement> = vec![];
    let mut parcels: Vec<CustodyParcel> = vec![];
    let mut debits = vec![];
    let mut services = 0;
    let mut pickups = CustodyMass::ZERO;
    let mut previous = Value::Null;
    for (i, (body, _)) in records.iter().enumerate() {
        assert_eq!(body.cell, COMPANY);
        assert_eq!(body.world, fwaste_wire::envelope::World::Sim);
        assert_eq!(body.valid_start, day());
        let parent = i.checked_sub(1).map(|j| records[j].0.key());
        assert_eq!(body.parents, parent.as_slice());
        let value: Value =
            from_canonical_json(&cas.get(&body.payload, &retention).unwrap()).unwrap();
        match body.kind {
            EffectKind::ServiceEvent => {
                assert_eq!(previous["stop"], "lift");
                assert_eq!(value, json!({"stop":"lift","fee_usd":fee.unwrap()}));
                services += 1;
            }
            EffectKind::CustodyMove if value.get("unload").is_some() => {
                tickets.push(serde_json::from_value(value["ticket"].clone()).unwrap());
                movements.push(serde_json::from_value(value["movement"].clone()).unwrap());
                parcels.push(serde_json::from_value(value["parcel"].clone()).unwrap());
            }
            EffectKind::CustodyMove => {
                pickups = pickups.checked_add(mass(&value["pickup"])).unwrap();
            }
            kind => {
                assert_eq!(kind, EffectKind::AirspaceDebit, "unexpected effect at {i}");
                assert_eq!(previous["ticket"]["id"], value["entry"]["ticket_id"]);
                assert_eq!(previous["unload"]["ticket"]["debit_cy"], value["debit_cy"]);
                debits.push(value["entry"].clone());
            }
        }
        previous = value;
    }
    let cut = TxTime::from_unix_seconds(records.last().unwrap().0.tx_time);
    let report = reconcile_cell_entries_at(&site(), day(), cut, &tickets, &movements, &parcels)
        .unwrap()
        .unwrap();
    assert_eq!(report.entries.len(), tickets.len());
    assert_eq!(json!(report.entries), json!(debits));
    assert_eq!(report.waste_only, pickups);
    assert_eq!(report.placed.cohort_year_total_ug, pickups.ug());
    assert!(services <= 1);
    assert_eq!(services, usize::from(fee.is_some()));
    let loads: Vec<_> = report.entries.iter().map(|e| e.amount.ug()).collect();
    json!({"case":case,"route":route,"placed_ug":report.waste_only.ug(),
           "loads_ug":loads,"debits":debits.len(),"services":services,"entries":records.len()})
}
