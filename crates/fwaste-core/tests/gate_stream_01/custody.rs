//! Exercise the public types, including values that arrived on the wire without constructors.
use super::{clock, step};
use fwaste_core::ids::{ClaimId, MethodId};
use fwaste_core::stream::parcels::{
    CommercialTreatment, CustodyMovement, CustodyParcel, MovementBasis, ParcelMeasurement,
    ParcelSupport, Placement, PlacementRole, ServiceMeasure, ServiceMeasureKind, SourceClass,
    TicketScaleClass, TicketTareSource, external_custody_at, net_external_system_custody_ug as net,
    sum_scaled_custody_mass as sum, verify_scaled_balance,
};
use fwaste_core::time::{Date, TimeInterval};
use fwaste_core::units::{CustodyMass, VolumeState};
use fwaste_core::{CoreResult, RefCode};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use proptest::prelude::*;
use serde_json::json;

const NODES: &[&str] = &["yard", "cell"];

fn day(n: u8) -> Date {
    Date::new(2025, 1, n).unwrap()
}

fn parcel() -> CustodyParcel {
    CustodyParcel {
        id: "load-a".into(),
        support: ParcelSupport::Load,
        material_id: "green-waste".into(),
        source_class: SourceClass::Commercial,
        commercial_treatment: CommercialTreatment::GateFeePaid,
        measurement: ParcelMeasurement::Unmeasured,
        claims: vec![],
        created_at: clock(10),
        cohort: Some(Placement {
            cell_id: "cell".into(),
            zone_id: "east".into(),
            lift_id: "lift-8".into(),
            placed_on: day(2),
            known_from: clock(86_401),
            role: PlacementRole::Waste,
        }),
        role_events: vec![],
    }
}

fn scaled(id: &str, from: &str, to: &str, mass: i128) -> CustodyMovement {
    CustodyMovement::scaled(
        id,
        from,
        to,
        "load-a",
        format!("ticket-{id}"),
        TicketScaleClass::CertifiedStatic,
        TicketTareSource::Weighed,
        "lane-2",
        CustodyMass::from_ug(mass),
        day(1),
        clock(20),
        false,
    )
    .unwrap()
}

fn unscaled(from: &str, to: &str) -> CustodyMovement {
    CustodyMovement::estimated(
        "borrow",
        from,
        to,
        "borrow-1",
        MethodId::new("volume").unwrap(),
        ClaimId::new("soil-density").unwrap(),
        day(1),
        clock(100),
        false,
    )
    .unwrap()
}

fn refusal<T>(result: CoreResult<T>) -> Option<RefCode> {
    result.err().and_then(|e| e.refusal().map(|r| r.code))
}

#[test]
fn report_scopes_both_clocks_before_testing_duplicates() {
    let mut exit = scaled("sale", "cell", "road", 1_250_000_000);
    exit.known_from = clock(25);
    let arrival = scaled("in", "road", "yard", 10_000_000_000);
    let mut future = scaled("in", "road", "yard", 10_500_000_000);
    future.known_from = clock(101);
    let mut tomorrow = unscaled("road", "cell");
    tomorrow.at = day(2);
    tomorrow.known_from = clock(86_405);
    let rows = [
        exit,
        arrival.clone(),
        unscaled("yard", "cell"),
        future,
        tomorrow,
        arrival,
    ];
    let window = TimeInterval::new(day(1), day(2)).unwrap();
    let at = |seconds| external_custody_at(&rows, NODES, window, clock(seconds));
    assert_eq!(at(19).unwrap(), None);
    assert_eq!(at(20).unwrap().unwrap().net_ug, 10_000_000_000);
    assert_eq!(at(25).unwrap().unwrap().net_ug, 8_750_000_000);
    assert_eq!(refusal(at(101)), Some(RefCode::Ref532));
    assert_eq!(
        refusal(external_custody_at(
            &rows,
            NODES,
            TimeInterval::new(day(2), day(3)).unwrap(),
            clock(86_405)
        )),
        Some(RefCode::Ref109)
    );
    assert_eq!(
        external_custody_at(&rows, &["other"], window, clock(100)).unwrap(),
        None
    );
    let zero = external_custody_at(&rows[2..3], NODES, window, clock(100))
        .unwrap()
        .unwrap();
    assert_eq!((zero.internal, zero.net_ug), (1, 0));
    let report = at(100).unwrap().unwrap();
    step("boundary", None, || {
        assert_eq!(
            (report.incoming, report.outgoing, report.internal),
            (1, 1, 1)
        );
        assert_eq!(
            verify_scaled_balance(report.incoming_ug, report.outgoing_ug, 8_750_000_000, false)?,
            report.net_ug
        );
        Ok(json!(report))
    });
    step("plug", Some(RefCode::Ref108), || {
        Ok(json!(
            verify_scaled_balance(report.incoming_ug, report.outgoing_ug, report.net_ug, true)?
                .to_string()
        ))
    });
    step("unbalanced", Some(RefCode::Ref146), || {
        Ok(json!(
            verify_scaled_balance(
                report.incoming_ug,
                report.outgoing_ug,
                report.net_ug - 1,
                false
            )?
            .to_string()
        ))
    });
}

#[test]
fn estimated_crossing_is_not_a_zero_flow() {
    let incoming = scaled("in", "road", "yard", 17_000_000_000);
    let borrowing = unscaled("yard", "cell");
    let events = [incoming, borrowing];
    assert_eq!(net(&events, NODES).unwrap(), 17_000_000_000);
    step("estimated-crossing", Some(RefCode::Ref109), || {
        Ok(json!(net(&events, &["cell"])?.to_string()))
    });
}

#[test]
fn movement_retry_and_conflict() {
    let incoming = scaled("in", "road", "yard", 200);
    let outgoing = scaled("out", "cell", "road", 50);
    let rows = [incoming.clone(), outgoing, incoming.clone()];
    assert_eq!(net(&rows, NODES).unwrap(), 150);
    assert_eq!(sum(&rows).unwrap().ug(), 250);
    let changed = scaled("in", "road", "yard", 201);
    step("movement-conflict", Some(RefCode::Ref532), || {
        Ok(json!(net(&[incoming, changed], NODES)?.to_string()))
    });
}

#[test]
fn estimated_tare_does_not_become_scaled_in_transit() {
    let mut movement = scaled("in", "road", "yard", 200);
    if let MovementBasis::Scaled { tare, .. } = &mut movement.basis {
        *tare = TicketTareSource::Estimated;
    }
    assert_eq!(refusal(movement.validate()), Some(RefCode::Ref109));
    assert_eq!(refusal(net(&[movement], NODES)), Some(RefCode::Ref109));
}

#[test]
fn observation_is_idempotent_and_never_rewritten() {
    let mut p = parcel();
    let ug = CustodyMass::from_ug(3_500_000_000);
    let unknown = p.custody_mass_as_known_at(clock(12)).unwrap_err();
    p.link_later_observation("obs-a", ug, clock(20)).unwrap();
    let original = p.clone();
    p.link_later_observation("obs-a", ug, clock(20)).unwrap();
    assert_eq!(p, original);
    step("observation-conflict", Some(RefCode::Ref532), || {
        p.link_later_observation("obs-a", ug, clock(21))?;
        Ok(json!(p))
    });
    assert_eq!(p, original);
    assert_eq!(p.custody_mass_as_known_at(clock(12)).unwrap_err(), unknown);
    assert_eq!(
        refusal(p.link_later_observation("obs-b", CustodyMass::ZERO, clock(22))),
        Some(RefCode::Ref532)
    );
    assert_eq!(p, original);
}

#[test]
fn earlier_estimate_survives_weighing_and_round_trip() {
    let mut p = parcel();
    let estimate = ParcelMeasurement::Estimated {
        claim_id: ClaimId::new("weigh-later").unwrap(),
        lo: CustodyMass::from_ug(1234),
        hi: CustodyMass::from_ug(5678),
    };
    p.measurement = estimate.clone();
    let before = p.custody_mass_as_known_at(clock(11));
    assert_eq!(refusal(before.clone()), Some(RefCode::Ref109));
    p.link_later_observation("obs-b", CustodyMass::from_ug(6000), clock(50))
        .unwrap();
    let decoded: CustodyParcel = from_canonical_json(&to_canonical_bytes(&p).unwrap()).unwrap();
    assert_eq!(decoded.measurement_as_known_at(clock(9)).unwrap(), None);
    assert_eq!(
        decoded.measurement_as_known_at(clock(49)).unwrap(),
        Some(estimate)
    );
    assert_eq!(decoded.custody_mass_as_known_at(clock(49)), before);
    assert_eq!(
        decoded.custody_mass_as_known_at(clock(50)).unwrap().ug(),
        6000
    );
}

#[test]
fn roles_are_approvals_on_two_clocks() {
    use PlacementRole::{Adc, DailyCover, Waste};
    let mut p = parcel();
    let now = clock(600_000);
    assert_eq!(
        refusal(p.placement_role_as_of(day(1), now)),
        Some(RefCode::Ref118)
    );
    assert_eq!(
        refusal(p.placement_role_as_of(day(3), clock(86_400))),
        Some(RefCode::Ref118)
    );
    assert_eq!(
        p.placement_role_as_of(day(2), clock(86_401)).unwrap(),
        Waste
    );
    p.reclassify_role(Adc, day(3), clock(200_000), "approval-1")
        .unwrap();
    p.reclassify_role(DailyCover, day(5), clock(400_000), "approval-2")
        .unwrap();
    assert_eq!(p.role_events[1].from_role, Adc);
    // A late entry applies prospectively in knowledge time, only within its valid interval.
    p.reclassify_role(Waste, day(4), clock(500_000), "approval-3")
        .unwrap();
    assert_eq!(p.role_events[2].from_role, Adc);
    assert_eq!(p.placement_role_as_of(day(4), clock(499_999)).unwrap(), Adc);
    assert_eq!(
        p.placement_role_as_of(day(4), clock(500_000)).unwrap(),
        Waste
    );
    assert_eq!(p.placement_role_as_of(day(6), now).unwrap(), DailyCover);
    let original = p.clone();
    p.reclassify_role(Waste, day(4), clock(500_000), "approval-3")
        .unwrap();
    assert_eq!(p, original);
    assert!(
        p.reclassify_role(Adc, day(1), now, "before-placement")
            .is_err()
    );
    assert!(
        p.reclassify_role(Adc, day(3), clock(100), "before-knowledge")
            .is_err()
    );
    assert_eq!(p, original);
    let stamped = to_canonical_bytes(&p).unwrap();
    assert_eq!(from_canonical_json::<CustodyParcel>(&stamped).unwrap(), p);
    p.role_events[1].from_role = Waste;
    assert!(p.validate().is_err());
    assert!(p.placement_role_as_of(day(5), now).is_err());
    assert_eq!(p.placement_role_as_of(day(5), clock(399_999)).unwrap(), Adc);
    let mut foreign = original;
    foreign.role_events[0].parcel_id = "load-b".into();
    assert!(foreign.validate().is_err());
}

#[test]
fn unknown_mass_cannot_hide_an_amount_in_json() {
    let mut value = json!(parcel());
    value["measurement"]["amount"] = json!("9000000000");
    assert!(from_canonical_json::<CustodyParcel>(&to_canonical_bytes(&value).unwrap()).is_err());
}

#[test]
fn missing_placement_and_weight() {
    let mut p = parcel();
    p.cohort.as_mut().unwrap().zone_id.clear();
    assert_eq!(refusal(p.require_cell_placement()), Some(RefCode::Ref118));
    p.cohort = None;
    step("missing-placement", Some(RefCode::Ref118), || {
        Ok(json!(p.require_cell_placement()?))
    });
    step("unmeasured", Some(RefCode::Ref127), || {
        Ok(json!(
            p.custody_mass_as_known_at(clock(11))?.ug().to_string()
        ))
    });
    let service = ServiceMeasure::new(
        "account",
        ServiceMeasureKind::LooseCy,
        8,
        VolumeState::Loose,
        vec![],
    )
    .unwrap();
    step("service", Some(RefCode::Ref157), || {
        Ok(json!(
            service
                .try_add_to_custody_mass(CustodyMass::ZERO)?
                .ug()
                .to_string()
        ))
    });
}

proptest! {
    // INV-STREAM-1. Check both directions, also after a corrupted wire round trip.
    #[test]
    fn only_scaled_has_exact_mass(ug in 0_i128..100_000_000_000_000) {
        let weighed = scaled("receipt","road","cell",ug);
        let estimated = unscaled("road","cell");
        prop_assert_eq!(sum(std::slice::from_ref(&weighed)).unwrap().ug(),ug);
        prop_assert_eq!(refusal(sum(std::slice::from_ref(&estimated))),Some(RefCode::Ref109));
        for mut movement in [weighed,estimated] {
            movement.exact = if movement.exact.is_some() {None} else {Some(CustodyMass::from_ug(ug))};
            let bytes=to_canonical_bytes(&movement).unwrap();
            let changed:CustodyMovement=from_canonical_json(&bytes).unwrap();
            prop_assert_eq!(refusal(changed.validate()),Some(RefCode::Ref109));
            prop_assert_eq!(refusal(net(&[changed],NODES)),Some(RefCode::Ref109));
        }
    }

    // INV-STREAM-5. Never add a contract quantity to custody, even when quantities coincide.
    #[test]
    fn contract_measure_cannot_supply_weight(qty in 0_i64..1_000_000, ug in 0_i128..100_000_000_000_000) {
        use ServiceMeasureKind::*;
        for kind in [Lift,Pull,LooseCy,ContainerDay] {
            let amount=ServiceMeasure::new("contract",kind,qty,VolumeState::Loose,vec![]).unwrap();
            prop_assert_eq!(refusal(amount.try_add_to_custody_mass(CustodyMass::from_ug(ug))),Some(RefCode::Ref157));
        }
    }

    // INV-STREAM-6. The precise transaction second is inclusive. Backdating must not mutate custody.
    #[test]
    fn weight_becomes_visible_at_measurement(ug in 0_i128..100_000_000_000_000,delay in 1_i64..31_536_000) {
        let mut p=parcel();
        let t=10+delay;
        let mass=CustodyMass::from_ug(ug);
        prop_assert!(p.validate().is_ok());
        let before=p.custody_mass_as_known_at(clock(t-1));
        prop_assert_eq!(refusal(before.clone()),Some(RefCode::Ref127));
        prop_assert_eq!(refusal(p.link_later_observation("ticket",mass,clock(9))),Some(RefCode::Ref127));
        prop_assert_eq!(&p.measurement,&ParcelMeasurement::Unmeasured);
        p.link_later_observation("ticket",mass,clock(t)).unwrap();
        prop_assert_eq!(p.custody_mass_as_known_at(clock(t-1)),before);
        prop_assert_eq!(p.custody_mass_as_known_at(clock(t)).unwrap(),mass);
        prop_assert_eq!(p.custody_mass_as_known_at(clock(t+1)).unwrap(),mass);
        prop_assert_eq!(p.material_id,"green-waste");
        prop_assert_eq!(p.commercial_treatment,CommercialTreatment::GateFeePaid);
    }

    // INV-STREAM-7. Membership of the endpoints, never a flag, defines the control volume.
    #[test]
    fn internal_transfer_cancels_at_the_site_but_crosses_the_cell(
        inbound in 1_i128..1_000_000_000_000,
        outbound in 1_i128..1_000_000_000_000,
        moved in 1_i128..1_000_000_000_000
    ) {
        let mut moves=[scaled("arrival","road","yard",inbound),scaled("rehandle","yard","cell",moved),
            scaled("sale","cell","road",outbound)];
        prop_assert_eq!(net(&moves,NODES).unwrap(),inbound-outbound);
        for m in &mut moves {m.internal_transfer=true;}
        prop_assert_eq!(net(&moves,NODES).unwrap(),inbound-outbound);
        prop_assert_eq!(net(&moves,&["cell"]).unwrap(),moved-outbound);
        prop_assert_eq!(net(&moves,&["yard"]).unwrap(),inbound-moved);
        moves[1].from_node="road".into();
        prop_assert_eq!(net(&moves,NODES).unwrap(),inbound+moved-outbound);
    }
}
