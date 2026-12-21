//! BD-136. Model the checkpoint without recording a real operator decision.
use fwaste_core::time::Date;
use fwaste_ingest::field::join_report::{
    ConsentedSampleBundle, GateField02Outcome, PlacementCellRecord, ScaleTicketRecord,
    build_join_report, evaluate_gate_field_02_m1, parse_scale_tickets_csv,
    request_per_account_point_mass,
};
use fwaste_wire::exact::Decimal;

fn day(s: &str) -> Date {
    Date::parse(s).expect("valid calendar date")
}
fn ticket(id: &str, parent: Option<&str>) -> ScaleTicketRecord {
    ScaleTicketRecord {
        ticket_id: id.into(),
        tenant_id: "tenant".into(),
        site_id: "site".into(),
        vehicle_id: None,
        route_id: None,
        net_tons: Decimal::parse("12.75").unwrap(),
        ticket_date: day("2027-03-01"),
        weighed_account_id: Some("dedicated".into()),
        is_correction: parent.is_some(),
        corrects_ticket_id: parent.map(str::to_owned),
    }
}
fn sample(tickets: Vec<ScaleTicketRecord>) -> ConsentedSampleBundle {
    ConsentedSampleBundle {
        sample_id: "artificial".into(),
        tenant_id: "tenant".into(),
        consent_ref: "fixture-not-an-approval".into(),
        sample_received_date: day("2027-04-08"),
        month_label: "2027-03".into(),
        tickets,
        stops: vec![],
        invoices: vec![],
        placements: vec![],
    }
}

#[test]
fn no_sample_is_pending_until_m1_and_a_late_check_keeps_its_date() {
    let deadline = day("2027-05-31");
    for cut in ["2027-01-15", "2027-04-11", "2027-05-30"] {
        let value =
            serde_json::to_value(evaluate_gate_field_02_m1(None, day(cut), deadline).unwrap())
                .unwrap();
        assert_eq!(value["outcome"], "awaiting_sample");
        assert_eq!(value["checkpoint_date"], cut);
        assert_eq!(value["m1_deadline"], "2027-05-31");
        assert!(value.get("kill_id").is_none());
    }
    for cut in ["2027-05-31", "2027-06-02"] {
        let GateField02Outcome::KillWedgeDataFired(kill) =
            evaluate_gate_field_02_m1(None, day(cut), deadline).unwrap()
        else {
            panic!("missed deadline without a sample")
        };
        assert_eq!(kill.triggered_on, day(cut));
        assert_eq!(kill.m1_deadline, deadline);
    }
}

#[test]
fn changing_the_deadline_cannot_accelerate_the_miss_or_admit_a_late_delivery() {
    let mut late = sample(vec![ticket("late", None)]);
    late.sample_received_date = day("2027-06-01");
    for (input, today, changed) in [
        (None, "2027-01-15", "2027-01-15"),
        (Some(&late), "2027-06-02", "2027-06-02"),
    ] {
        let error = evaluate_gate_field_02_m1(input, day(today), day(changed)).unwrap_err();
        assert_eq!(error.exit().code(), 2);
        assert!(error.to_string().contains("2027-05-31"));
    }
}

#[test]
fn an_empty_sample_cannot_establish_a_contract() {
    assert!(
        evaluate_gate_field_02_m1(Some(&sample(vec![])), day("2027-04-11"), day("2027-05-31"))
            .is_err()
    );
}

#[test]
fn receipt_cannot_travel_back_to_checkpoint_or_m1() {
    let deadline = day("2027-05-31");
    let mut b = sample(vec![ticket("A", None)]);
    for (received, cut) in [("2027-04-08", "2027-04-07"), ("2027-06-01", "2027-06-02")] {
        b.sample_received_date = day(received);
        let err = evaluate_gate_field_02_m1(Some(&b), day(cut), deadline).unwrap_err();
        assert_eq!(err.refusal().unwrap().code, 253);
    }
}

#[test]
fn bad_replacements_never_cancel_or_multiply_a_load() {
    let a = ticket("A", None);
    let replacement = ticket("B", Some("A"));
    let mut unmarked = replacement.clone();
    unmarked.is_correction = false;
    let mut negative = replacement.clone();
    negative.net_tons = Decimal::parse("-1").unwrap();
    let mut moved = replacement.clone();
    moved.site_id = "other-site".into();
    for history in [
        vec![replacement.clone()],
        vec![a.clone(), replacement.clone(), ticket("C", Some("A"))],
        vec![a.clone(), ticket("C", Some("B")), ticket("B", Some("C"))],
        vec![a.clone(), unmarked],
        vec![a.clone(), negative],
        vec![a.clone(), moved],
    ] {
        assert!(build_join_report(&sample(history)).is_err());
    }
    let mut terminal = ticket("C", Some("B"));
    terminal.net_tons = Decimal::parse("10").unwrap();
    let mut b = sample(vec![terminal, a, replacement]);
    let first = build_join_report(&b).unwrap();
    assert_eq!(first.1.effective_ticket_count, 1);
    assert_eq!(first.1.corrections_applied, 2);
    assert_eq!(first.1.total_net_tons, Decimal::parse("10.000000").unwrap());
    b.tickets.reverse();
    assert_eq!(build_join_report(&b).unwrap(), first);
}

#[test]
fn placement_at_another_site_cannot_balance_a_ticket() {
    let mut b = sample(vec![ticket("A", None)]);
    b.placements.push(PlacementCellRecord {
        placement_id: "split".into(),
        tenant_id: "tenant".into(),
        ticket_id: "A".into(),
        site_id: "other".into(),
        cell_id: "c".into(),
        placed_tons: Decimal::parse("12.75").unwrap(),
        placement_date: day("2027-03-01"),
    });
    assert!(build_join_report(&b).is_err());
}

#[test]
fn a_ticket_from_another_month_cannot_become_an_in_period_load() {
    let mut b = sample(vec![ticket("A", None)]);
    for label in ["2027-04", "2027-3", "March", "2027-13", "2027-03-01"] {
        b.month_label = label.into();
        assert!(build_join_report(&b).is_err(), "{label}");
    }
}

#[test]
fn parser_does_not_reinterpret_or_drop_columns() {
    let title = "ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id";
    let values = "A,site,route,truck,2027-03-01,12.75,account";
    let valid = format!("{title}\n{values}\n");
    assert_eq!(parse_scale_tickets_csv(&valid, "tenant").unwrap().len(), 1);
    for bad in [
        valid.replace("route_id,vehicle_id", "vehicle_id,route_id"),
        valid.replace("weighed_account_id", "billing_account_id"),
        format!("{title},voided\n{values},true\n"),
        format!("{valid}{values}\n"),
        valid.replace("12.75", " 12.75"),
        valid.replace("truck", "\"truck\""),
    ] {
        assert!(parse_scale_tickets_csv(&bad, "tenant").is_err());
    }
}

#[test]
fn a_sub_microton_weighing_cannot_be_reported_as_zero() {
    let mut t = ticket("A", None);
    t.net_tons = Decimal::parse("0.0000001").unwrap();
    let (report, first) = build_join_report(&sample(vec![t])).unwrap();
    assert_eq!(first.total_net_tons.to_string(), "0.0000001");
    assert_eq!(
        request_per_account_point_mass(&report, "dedicated").unwrap(),
        first.total_net_tons
    );
}

#[test]
fn a_changed_input_is_visible_when_decision_totals_coincide() {
    let mut b = sample(vec![ticket("A", None), ticket("B", None)]);
    let before = build_join_report(&b).unwrap();
    b.tickets[0].net_tons = Decimal::parse("11.75").unwrap();
    b.tickets[1].net_tons = Decimal::parse("13.75").unwrap();
    let after = build_join_report(&b).unwrap();
    assert_eq!(before.1, after.1);
    assert_ne!(before.0.report_digest, after.0.report_digest);
}

#[test]
fn edited_claim_fails_before_an_account_read() {
    let (mut report, _) = build_join_report(&sample(vec![ticket("A", None)])).unwrap();
    report.account_mass_claims.clear();
    let err = request_per_account_point_mass(&report, "dedicated").unwrap_err();
    assert_eq!(err.refusal().unwrap().code, 530);
}

#[test]
fn display_rounding_cannot_award_the_cell_coverage_threshold() {
    use fwaste_ingest::field::join_report::{DecisionClassId, JoinEdgeKind};
    let mut b = sample((0..4004).map(|i| ticket(&format!("T{i}"), None)).collect());
    b.placements = (0..3203)
        .map(|i| PlacementCellRecord {
            placement_id: format!("P{i}"),
            ticket_id: format!("T{i}"),
            site_id: "site".into(),
            tenant_id: "tenant".into(),
            cell_id: "cell".into(),
            placed_tons: Decimal::parse("12.75").unwrap(),
            placement_date: day("2027-03-01"),
        })
        .collect();
    let (report, _) = build_join_report(&b).unwrap();
    let edge = report
        .joins
        .iter()
        .find(|e| e.edge == JoinEdgeKind::TicketToCell)
        .unwrap();
    assert_eq!(edge.coverage_pct.to_string(), "80.00");
    assert_eq!((edge.left_matched, edge.left_total), (3203, 4004));
    assert!(
        !report
            .supportable
            .contains(&DecisionClassId::CellAirspaceBurn)
    );
}
