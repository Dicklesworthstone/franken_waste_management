//! GATE-STREAM-04. Exercise the complete CSV dialect and the actual ticket-month computations.
use fwaste_core::ids::SiteId;
use fwaste_core::stream::parcels::{TicketScaleClass, TicketTareSource};
use fwaste_core::stream::quickstart::{
    LeakageFindingKind, ResidualMonitorKind, TicketMonthQuickstartReport, TicketMonthRow,
    canonical_ka_wst_91_200_ticket_fixture, parse_ticket_month_csv, run_ticket_month_quickstart,
};
use fwaste_core::time::Date;
use fwaste_core::{CoreResult, RefCode};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use std::fmt::Write;

#[path = "gate_stream_04/replay.rs"]
mod replay;

const HEADER: &str = "ticket_id,date,timestamp_minute,lane_id,scale_class,tare_source,vehicle_id,account_token,source_class,commercial_treatment,profile_id,gross_lb,tare_lb,net_lb,placed_lb,billed_usd,price_line_count,placement_role";
const FACTOR: i128 = 453_592_370;

fn pounds(lb: i128) -> Decimal {
    Decimal::new(lb * 10, 1).unwrap()
}

fn fixture() -> Vec<TicketMonthRow> {
    canonical_ka_wst_91_200_ticket_fixture().unwrap()
}

fn csv(rows: &[TicketMonthRow]) -> String {
    let mut text = format!("{HEADER}\r\n");
    for row in rows {
        let source = match row.tare_source {
            Some(TicketTareSource::Weighed) => "weighed",
            Some(TicketTareSource::StoredTare) => "stored_tare",
            _ => panic!("unexpected fixture tare"),
        };
        writeln!(
            text,
            "{},{},{},{},certified_static,{},{},{},commercial,gate_fee_paid,,{},{},{},{},{},{},waste\r",
            row.ticket_id,
            row.date,
            row.timestamp_minute,
            row.lane_id,
            source,
            row.vehicle_id,
            row.account_token,
            row.gross_lb,
            row.tare_lb,
            row.net_lb,
            row.placed_lb,
            row.billed_usd,
            row.price_line_count
        )
        .unwrap();
    }
    text
}

fn run(rows: &[TicketMonthRow]) -> CoreResult<TicketMonthQuickstartReport> {
    run_ticket_month_quickstart(
        SiteId::new("sim-91")?,
        "2027-03",
        rows,
        Some(Decimal::parse("0.50")?),
        Some(Decimal::parse("0.90")?),
        false,
    )
}

fn refused<T>(result: CoreResult<T>, expected: RefCode) {
    let err = result.err().expect("case must refuse");
    assert_eq!(err.refusal().map(|r| r.code), Some(expected), "{err:?}");
}

#[test]
fn ka_wst_91_recovers_the_three_distinct_contrasts_and_signed_day_from_csv() {
    let rows = fixture();
    let raw = csv(&rows);
    let parsed = parse_ticket_month_csv(&raw).unwrap();
    assert_eq!(parsed, rows);
    assert_eq!(parsed.len(), 200);
    let actual = run(&parsed).unwrap();
    assert_eq!(actual.no_claim, NoClaimFlags::NONE);
    assert_eq!(
        actual
            .leakages
            .iter()
            .map(|f| (f.kind, f.ticket_id.as_str()))
            .collect::<Vec<_>>(),
        [
            (LeakageFindingKind::DuplicateTicketBilling, "T-202703-0044"),
            (LeakageFindingKind::UnbilledCommercialDrop, "T-202703-0103"),
            (LeakageFindingKind::TareDriftUnderweight, "T-202703-0158")
        ]
    );
    assert!(
        actual
            .leakages
            .iter()
            .all(|f| f.contrast_note.contains("no billing determination"))
    );
    assert_eq!(actual.monitor_events.len(), 1);
    let neg = &actual.monitor_events[0];
    assert_eq!(neg.kind, ResidualMonitorKind::NegativeResidualDay);
    assert_eq!(neg.start_date, Date::new(2027, 3, 14).unwrap());
    assert_eq!(neg.total_residual_ug, -4_000 * FACTOR);
    assert_eq!(actual.total_tickets, 199);
    assert_eq!(actual.total_scaled_in_ug, 4_027_500 * FACTOR);
    assert_eq!(actual.total_placed_out_ug, 4_031_500 * FACTOR);
    assert_eq!(actual.total_signed_residual_ug, -4_000 * FACTOR);
    assert_eq!(actual.airspace_burn_cy_lo.to_string(), "2237.50");
    assert_eq!(actual.airspace_burn_cy_hi.to_string(), "4027.50");
    assert_eq!(actual.daily_balances.len(), 20);
    for d in &actual.daily_balances {
        let day = d.date.day();
        let mass = 202_500
            - if day == 5 {
                20_000
            } else if day == 16 {
                2_500
            } else {
                0
            };
        let placed = mass + if day == 14 { 4_000 } else { 0 };
        assert_eq!(d.ticket_count, if day == 5 { 9 } else { 10 });
        assert_eq!(d.scaled_in_ug, mass * FACTOR);
        assert_eq!(d.placed_out_ug, placed * FACTOR);
        assert_eq!(d.signed_residual_ug, (mass - placed) * FACTOR);
        assert_eq!(d.negative_residual_monitor, day == 14);
    }
    let mut rev = parsed;
    rev.reverse();
    let reversed = run(&parse_ticket_month_csv(&csv(&rev)).unwrap()).unwrap();
    assert_eq!(
        to_canonical_bytes(&actual).unwrap(),
        to_canonical_bytes(&reversed).unwrap()
    );
}

#[test]
fn unit_and_schema_drift_in_any_column_are_quarantined_without_echoing_input() {
    let raw = csv(&fixture()[..1]);
    for (i, _) in HEADER.split(',').enumerate() {
        let mut columns = HEADER.split(',').collect::<Vec<_>>();
        columns[i] = "owner-private-marker";
        let changed = raw.replacen(HEADER, &columns.join(","), 1);
        let result = parse_ticket_month_csv(&changed);
        let e = result.expect_err("every heading must be bound");
        assert!(!format!("{e:?}").contains("owner-private-marker"));
        assert_eq!(
            e.refusal().unwrap().code,
            if (11..=14).contains(&i) {
                RefCode::Ref100
            } else {
                RefCode::Ref254
            }
        );
    }
    for (wrong, original) in [
        ("tare_kg", "tare_lb"),
        ("net_t", "net_lb"),
        ("placed_ton", "placed_lb"),
    ] {
        refused(
            parse_ticket_month_csv(&raw.replace(original, wrong)),
            RefCode::Ref100,
        );
    }
}

#[test]
fn conflicting_ids_cannot_use_arrival_order_and_matching_signatures_cannot_merge_ids() {
    let rows = fixture();
    let mut input = vec![rows[0].clone(); 3];
    let r = run(&input).unwrap();
    assert_eq!(r.total_scaled_in_ug, 18_000 * FACTOR);
    assert_eq!(r.leakages.len(), 1);
    input[1].placed_lb = pounds(100);
    refused(run(&input), RefCode::Ref532);
    input.reverse();
    refused(run(&input), RefCode::Ref532);
    input[1].ticket_id = "another-load".into();
    let r = run(&input[..2]).unwrap();
    assert_eq!(r.total_tickets, 2);
    assert_eq!(r.total_scaled_in_ug, 36_000 * FACTOR);
    assert_eq!(r.leakages.len(), 1);
    assert_eq!(
        r.leakages[0].kind,
        LeakageFindingKind::DuplicateTicketBilling
    );
}

#[test]
fn calendar_gaps_are_not_consecutive_windows() {
    let mut rows = fixture();
    rows.truncate(3);
    for (r, d) in rows.iter_mut().zip([1, 2, 4]) {
        r.date = Date::new(2027, 3, d).unwrap();
        r.placed_lb = pounds(0);
    }
    assert!(run(&rows).unwrap().monitor_events.is_empty());
    rows[2].date = Date::new(2027, 3, 3).unwrap();
    let r = run(&rows).unwrap();
    assert_eq!(r.monitor_events.len(), 1);
    let e = &r.monitor_events[0];
    assert_eq!(e.kind, ResidualMonitorKind::ConsecutiveSameSignRun);
    assert_eq!((e.window_days, e.total_residual_ug), (3, 55_500 * FACTOR));
}

#[test]
fn stored_tare_uses_average_of_middle_pair_and_a_strict_threshold() {
    let mut rows = fixture();
    rows.truncate(4);
    for (r, lb) in rows.iter_mut().zip([20_000, 20_000, 22_000, 22_001]) {
        r.vehicle_id = "same".into();
        r.tare_source = Some(TicketTareSource::StoredTare);
        r.tare_lb = pounds(lb);
        r.gross_lb = pounds(lb + r.net_lb.mantissa() / 10);
    }
    let r = run(&rows).unwrap();
    assert_eq!(r.leakages.len(), 1);
    assert_eq!(r.leakages[0].ticket_id, "T-202703-0004");
    assert_eq!(r.leakages[0].kind, LeakageFindingKind::TareDriftUnderweight);
}

#[test]
fn reported_or_estimated_values_cannot_enter_exact_mass_without_clearance() {
    let mut row = fixture()[0].clone();
    for class in [
        TicketScaleClass::Unscaled,
        TicketScaleClass::Estimated,
        TicketScaleClass::VolumeDerived,
        TicketScaleClass::InMotion {
            tol_ppm: 2_000,
            state_cleared: false,
        },
    ] {
        row.scale_class = Some(class);
        refused(run(&[row.clone()]), RefCode::Ref109);
    }
    row.scale_class = Some(TicketScaleClass::CertifiedStatic);
    row.tare_source = Some(TicketTareSource::Estimated);
    refused(run(&[row]), RefCode::Ref109);
}

#[test]
fn check_month_minute_and_empty_inputs() {
    let mut row = fixture()[0].clone();
    refused(run(&[]), RefCode::Ref254);
    row.timestamp_minute = 1440;
    refused(run(&[row.clone()]), RefCode::Ref254);
    row.timestamp_minute = 1439;
    row.date = Date::new(2027, 4, 1).unwrap();
    refused(run(&[row]), RefCode::Ref254);
}

#[test]
fn burn_rounding_always_encloses_the_exact_support() {
    let mut row = fixture()[0].clone();
    row.net_lb = pounds(1);
    row.placed_lb = pounds(1);
    row.gross_lb = pounds(29_001);
    let r = run(&[row]).unwrap();
    assert_eq!(r.airspace_burn_cy_lo.to_string(), "0.00");
    assert_eq!(r.airspace_burn_cy_hi.to_string(), "0.01");
}
