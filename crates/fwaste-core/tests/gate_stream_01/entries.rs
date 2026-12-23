//! Whole-load identity is stronger than agreement of site totals.
use super::{clock, ticket};
use fwaste_core::ids::{ClaimId, MethodId, SiteId};
use fwaste_core::stream::parcels::{
    CellEntries, CommercialTreatment, CustodyMovement, CustodyParcel, MovementBasis,
    ParcelMeasurement, ParcelSupport, Placement, PlacementRole, ScaleTicket, SourceClass,
    TicketScaleClass, TicketTareSource, reconcile_cell_entries_at, rollup_scale_tickets_at,
};
use fwaste_core::time::Date;
use fwaste_core::units::CustodyMass;
use fwaste_core::{CoreResult, RefCode};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use proptest::prelude::*;

fn jan(day: u8) -> Date {
    Date::new(2025, 1, day).unwrap()
}

#[derive(Clone)]
struct Batch {
    tickets: Vec<ScaleTicket>,
    movements: Vec<CustodyMovement>,
    parcels: Vec<CustodyParcel>,
}

impl Batch {
    fn new(a: i128, b: i128) -> Self {
        let tickets = vec![ticket("a", 2, a), ticket("b", 2, b)];
        let mut movements = vec![];
        let mut parcels = vec![];
        for (t, d) in tickets.iter().zip([jan(1), jan(2)]) {
            let parcel_id = format!("load-{}", t.id);
            movements.push(
                CustodyMovement::scaled(
                    format!("move-{}", t.id),
                    "inbound",
                    "cell-1",
                    &parcel_id,
                    &t.id,
                    TicketScaleClass::CertifiedStatic,
                    TicketTareSource::Weighed,
                    &t.lane_id,
                    t.net,
                    d,
                    clock(if d == jan(1) { 5 } else { 86_405 }),
                    false,
                )
                .unwrap(),
            );
            let mut parcel = CustodyParcel {
                id: parcel_id,
                support: ParcelSupport::Load,
                material_id: t.material_id.clone(),
                source_class: t.source_class,
                commercial_treatment: t.commercial_treatment,
                measurement: ParcelMeasurement::Unmeasured,
                claims: vec![],
                created_at: clock(1),
                cohort: Some(Placement {
                    cell_id: "cell-1".into(),
                    zone_id: "north".into(),
                    lift_id: "lift-2".into(),
                    placed_on: d,
                    known_from: clock(if d == jan(1) { 6 } else { 86_406 }),
                    role: PlacementRole::Waste,
                }),
                role_events: vec![],
            };
            parcel
                .link_later_observation(&t.id, t.net, clock(3))
                .unwrap();
            parcels.push(parcel);
        }
        Self {
            tickets,
            movements,
            parcels,
        }
    }

    fn at(&self, d: Date, cut: i64) -> CoreResult<Option<CellEntries>> {
        reconcile_cell_entries_at(
            &SiteId::new("north").unwrap(),
            d,
            clock(cut),
            &self.tickets,
            &self.movements,
            &self.parcels,
        )
    }

    fn report(&self) -> CellEntries {
        self.at(jan(3), 200_000).unwrap().unwrap()
    }

    #[track_caller]
    fn refuses(&self, code: RefCode) {
        let error = self.at(jan(3), 200_000).unwrap_err();
        let refusal = error.refusal().unwrap();
        assert_eq!(refusal.code, code, "{error}");
        refusal.next().check().unwrap();
    }
}

#[test]
fn placement_has_its_own_day_year_and_role_without_reweighing_or_rebilling() {
    let mut b = Batch::new(10, 30);
    let receipts = rollup_scale_tickets_at(&b.tickets, &b.tickets[0].site_id, clock(100_000))
        .unwrap()
        .unwrap();
    assert_eq!(receipts.cohort_years[0].support, 2024);
    assert_eq!(receipts.lift_day_count, 1);
    b.parcels[0]
        .reclassify_role(PlacementRole::Adc, jan(2), clock(100_001), "approval-11")
        .unwrap();
    let before = b.at(jan(3), 100_000).unwrap().unwrap();
    let today = b.report();
    assert_eq!(before.waste_only.ug(), 40);
    assert_eq!(today.waste_only.ug(), 30);
    assert_eq!(today.placed, before.placed);
    assert_eq!(today.placed.load_total_ug, receipts.load_total_ug);
    assert_eq!(today.placed.cohort_years[0].support, 2025);
    assert_eq!(today.placed.lift_day_count, 2);
    assert_eq!(today.placed.lift_days[0].mass_ug, 10);
    assert_eq!(today.placed.lift_days[1].mass_ug, 30);
    assert_eq!(today.entries[0].placement.role, PlacementRole::Waste);
    assert_eq!(today.entries[0].effective_role, PlacementRole::Adc);
    assert_eq!(
        today.entries[0].commercial_treatment,
        CommercialTreatment::GateFeePaid
    );
    assert_eq!(
        today.entries[0].received_on,
        Date::new(2024, 12, 31).unwrap()
    );
    let bytes = to_canonical_bytes(&today).unwrap();
    assert_eq!(from_canonical_json::<CellEntries>(&bytes).unwrap(), today);
    assert!(!String::from_utf8(bytes).unwrap().contains("fixture-a"));
    assert!(b.at(jan(1), 4).unwrap().is_none());
    assert_eq!(
        b.at(jan(1), 5).unwrap_err().refusal().unwrap().code,
        RefCode::Ref118
    );
    let then = b.at(jan(1), 200_000).unwrap().unwrap();
    assert_eq!(then.placed.total_tickets, 1);
    assert_eq!(then.waste_only.ug(), 10);
}

#[test]
fn late_evidence_is_invisible_even_when_an_earlier_parcel_is_replayed() {
    let mut b = Batch::new(0, 30);
    let earlier = b.report();
    let mut amended = b.parcels[0].clone();
    amended
        .reclassify_role(PlacementRole::DailyCover, jan(1), clock(200_001), "new")
        .unwrap();
    b.parcels.push(amended);
    let mut late = b.tickets[0].clone();
    late.known_from = clock(200_002);
    late.lane_id.clear();
    b.tickets.push(late);
    let mut later = b.movements[1].clone();
    later.known_from = clock(200_003);
    later.exact = None;
    b.movements.push(later);
    assert_eq!(b.report(), earlier);
    b.parcels.reverse();
    assert_eq!(b.report(), earlier);
    assert_eq!(
        b.at(jan(3), 200_001).unwrap_err().refusal().unwrap().code,
        RefCode::Ref532
    );
    assert_eq!(earlier.placed.total_tickets, 2, "weighed zero is visible");
    let mut b = Batch::new(10, 30);
    if let ParcelMeasurement::Recorded { observed_at, .. } = &mut b.parcels[0].measurement {
        *observed_at = clock(200_001);
    }
    b.refuses(RefCode::Ref127);
    assert_eq!(
        b.at(jan(3), 200_001).unwrap().unwrap().placed.load_total_ug,
        40
    );
}

#[test]
fn swapping_equal_weight_links_and_tearing_a_cohort_are_detected() {
    let original = Batch::new(300, 300);
    let mut b = original.clone();
    let (a, right) = b.parcels.split_at_mut(1);
    std::mem::swap(&mut a[0].measurement, &mut right[0].measurement);
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.movements[0].to_node = "other-cell".into();
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.movements[0].at = jan(2);
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.parcels[0].cohort = None;
    b.refuses(RefCode::Ref118);
    let mut b = original.clone();
    b.parcels[0].source_class = SourceClass::Commercial;
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.parcels[0].support = ParcelSupport::Trailer;
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.parcels[0].measurement = ParcelMeasurement::Unmeasured;
    b.refuses(RefCode::Ref127);
    let mut b = original.clone();
    b.tickets[0].known_from = clock(8);
    b.refuses(RefCode::Ref127);
    let mut b = original.clone();
    b.tickets[0].site_id = SiteId::new("south").unwrap();
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.tickets[0].scale_class = Some(TicketScaleClass::InMotion {
        tol_ppm: 100,
        state_cleared: true,
    });
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.tickets[0].lane_id = "different".into();
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.tickets[0].tare_source = Some(TicketTareSource::StoredTare);
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.tickets[0].tare_source = Some(TicketTareSource::Estimated);
    b.refuses(RefCode::Ref109);
    let mut b = original.clone();
    b.movements[0].basis = MovementBasis::Estimated {
        method_id: MethodId::new("volume").unwrap(),
        claim_id: ClaimId::new("unscaled").unwrap(),
    };
    b.movements[0].exact = None;
    b.refuses(RefCode::Ref109);
    let mut b = original.clone();
    if let MovementBasis::Scaled { ticket_id, .. } = &mut b.movements[1].basis {
        *ticket_id = "a".into();
    }
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.movements[0].parcel_id = "load-b".into();
    b.refuses(RefCode::Ref254);
    let mut b = original.clone();
    b.movements.push(CustodyMovement {
        internal_transfer: true,
        ..b.movements[0].clone()
    });
    b.refuses(RefCode::Ref532);
    let mut b = original.clone();
    b.tickets.push(ScaleTicket {
        vehicle_id: "other".into(),
        ..b.tickets[1].clone()
    });
    b.refuses(RefCode::Ref532);
    let mut b = original;
    b.parcels[0].id = "other".into();
    b.refuses(RefCode::Ref254);
}

proptest! {
    #[test]
    fn retry_and_permutation_preserve_every_load_but_opposite_balance_errors_do_not(
        a in 1i128..=1_000_000_000_000_000, b in 1i128..=1_000_000_000_000_000,
        swap_t in any::<bool>(),swap_p in any::<bool>(),swap_m in any::<bool>()){
        let mut batch=Batch::new(a,b);
        let first=batch.report();
        batch.movements.push(batch.movements[0].clone());
        batch.parcels.push(batch.parcels[1].clone());
        batch.tickets.push(batch.tickets[1].clone());
        if swap_t{batch.tickets.swap(0,1)}
        if swap_m{batch.movements.swap(0,1)}
        if swap_p{batch.parcels.reverse()}
        prop_assert_eq!(batch.report(),first);
        let mut changed=Batch::new(a,b);
        changed.movements[0].exact=Some(CustodyMass::from_ug(a+1));
        changed.movements[1].exact=Some(CustodyMass::from_ug(b-1));
        let error=changed.at(jan(3),200_000).unwrap_err();
        let r=error.refusal().unwrap();
        prop_assert_eq!(r.code,RefCode::Ref146);
        prop_assert_eq!(&r.evidence,&["movement move-a","ticket a","parcel load-a"]);
        let mut changed=Batch::new(a,b);
        if let ParcelMeasurement::Recorded{amount,..}=&mut changed.parcels[1].measurement{
            *amount=CustodyMass::from_ug(b-1);
        }
        changed.refuses(RefCode::Ref146);
    }
}
