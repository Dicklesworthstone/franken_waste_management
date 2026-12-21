use super::{FACTOR, HEADER, csv, fixture, pounds, refused};
use fwaste_core::RefCode;
use fwaste_core::claim::{EvidenceClass, MethodFlag};
use fwaste_core::ids::{RefId, SiteId, SourceId};
use fwaste_core::stream::parcels::{CommercialTreatment, SourceClass};
use fwaste_core::stream::quickstart::{
    TicketMonthScope, parse_ticket_month_csv, read_ticket_month_at, run_ticket_month_quickstart,
};
use fwaste_core::time::TxTime;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use proptest::prelude::*;

const OPEN: &str = "2027-04-01T00:00:00Z";
const FIX: &str = "2027-04-02T00:00:00Z";
const LATER: &str = "2027-04-03T00:00:00Z";

fn scope() -> TicketMonthScope {
    TicketMonthScope {
        site_id: SiteId::new("sim-91").unwrap(),
        month: "2027-03".into(),
        source: EvidenceClass::Synthetic {
            world: RefId::new("ka-wst-91").unwrap(),
        },
        auf_lo_st_per_cy: Some(Decimal::parse("0.50").unwrap()),
        auf_hi_st_per_cy: Some(Decimal::parse("0.90").unwrap()),
    }
}

fn at(s: &str) -> TxTime {
    TxTime::parse(s).unwrap()
}

fn export(body: &[String]) -> String {
    format!(
        "{HEADER},site_id,known_at,corrects_known_at\n{}\n",
        body.join("\n")
    )
}

fn history() -> Vec<String> {
    let mut rows = fixture();
    let mut lines = csv(&rows)
        .lines()
        .skip(1)
        .map(|s| format!("{s},sim-91,{OPEN},"))
        .collect::<Vec<_>>();
    rows[139].placed_lb = rows[139].net_lb;
    let fixed = csv(&rows[139..140]);
    lines.push(format!(
        "{},sim-91,{FIX},{OPEN}",
        fixed.lines().nth(1).unwrap()
    ));
    lines
}

#[test]
fn the_before_cut_has_no_later_row_count_digest_or_balance() {
    let mut lines = history();
    let original = read_ticket_month_at(&export(&lines[..200]), scope(), at(OPEN)).unwrap();
    let before = read_ticket_month_at(&export(&lines), scope(), at(OPEN)).unwrap();
    assert_eq!(before, original);
    assert_eq!(before.report().input_rows, 200);
    assert_eq!(before.report().daily_balances[4].input_rows, 10);
    assert_eq!(before.report().daily_balances[4].ticket_count, 9);
    assert_eq!(
        (before.visible_rows(), before.corrections_applied()),
        (200, 0)
    );
    assert_eq!(before.report().total_signed_residual_ug, -4_000 * FACTOR);
    let after = read_ticket_month_at(&export(&lines), scope(), at(FIX)).unwrap();
    assert_eq!(
        (after.visible_rows(), after.corrections_applied()),
        (201, 1)
    );
    assert_eq!(
        (after.report().input_rows, after.report().total_tickets),
        (200, 199)
    );
    assert_eq!(after.report().total_signed_residual_ug, 0);
    assert_eq!(
        after.report().total_scaled_in_ug,
        before.report().total_scaled_in_ug
    );
    assert_eq!(after.report().leakages, before.report().leakages);
    assert!(after.report().monitor_events.is_empty());
    assert_ne!(before.replay_digest(), after.replay_digest());
    lines.reverse();
    assert_eq!(
        after,
        read_ticket_month_at(&export(&lines), scope(), at(FIX)).unwrap()
    );
    lines.push(lines[0].clone());
    let repeated = read_ticket_month_at(&export(&lines), scope(), at(FIX)).unwrap();
    assert_eq!(
        (repeated.visible_rows(), repeated.corrections_applied()),
        (202, 1)
    );
    assert_eq!(repeated.report().leakages.len(), 4);
    assert_eq!(repeated.report().daily_balances[13].ticket_count, 10);
    assert_eq!(
        repeated.report().total_placed_out_ug,
        after.report().total_placed_out_ug
    );
    assert_ne!(repeated.replay_digest(), after.replay_digest());
}

#[test]
fn reject_chronology_forks_orphans_and_same_clock_disagreement() {
    let mut lines = history();
    let fixed = lines.pop().unwrap();
    let original = lines[139].clone();
    for (mut history, code) in [
        (
            vec![
                original.clone(),
                fixed.replace(&format!("{FIX},{OPEN}"), &format!("{OPEN},")),
            ],
            RefCode::Ref532,
        ),
        (
            vec![
                original.clone(),
                fixed.replace(&format!("{FIX},{OPEN}"), &format!("{FIX},")),
            ],
            RefCode::Ref532,
        ),
        (vec![fixed.clone()], RefCode::Ref532),
        (
            vec![original.clone(), fixed.clone(), fixed.replace(FIX, LATER)],
            RefCode::Ref532,
        ),
        (
            vec![original.replace(OPEN, "2027-03-14T00:00:00Z")],
            RefCode::Ref254,
        ),
        (vec![original.replace(OPEN, "2027-03-14")], RefCode::Ref254),
        (vec![original.replace("sim-91", "another")], RefCode::Ref254),
        (
            vec![original.replace("2027-03-14", "2027-02-28")],
            RefCode::Ref254,
        ),
    ] {
        refused(
            read_ticket_month_at(&export(&history), scope(), at(LATER)),
            code,
        );
        history.reverse();
        refused(
            read_ticket_month_at(&export(&history), scope(), at(LATER)),
            code,
        );
    }
    let changed = fixed
        .replace("22500.0", "20000.0")
        .replace(FIX, LATER)
        .replace(OPEN, FIX);
    let versions = vec![original.clone(), fixed, changed];
    // The last record now has an invalid gross-net equation. Earlier cuts still reproduce.
    assert!(read_ticket_month_at(&export(&versions), scope(), at(FIX)).is_ok());
    refused(
        read_ticket_month_at(&export(&versions), scope(), at(LATER)),
        RefCode::Ref146,
    );
    refused(
        read_ticket_month_at(&export(&[original]), scope(), at("2027-03-31T00:00:00Z")),
        RefCode::Ref254,
    );
}

#[test]
fn receipt_bounds_file_observations_even_as_the_replay_cut_moves() {
    use fwaste_core::stream::quickstart::read_received_ticket_month_at;
    let text = export(&history());
    for (cut, arrived) in [(OPEN, FIX), (OPEN, OPEN), (LATER, OPEN)] {
        refused(
            read_received_ticket_month_at(&text, scope(), at(cut), at(arrived)),
            RefCode::Ref254,
        );
    }
    let settled = read_received_ticket_month_at(&text, scope(), at(LATER), at(FIX)).unwrap();
    assert_eq!(
        settled,
        read_ticket_month_at(&text, scope(), at(LATER)).unwrap()
    );
}

#[test]
fn a_cut_requires_an_explicit_clock_and_source_semantics() {
    let lines = history();
    let text = export(&lines);
    refused(parse_ticket_month_csv(&text), RefCode::Ref254);
    refused(
        read_ticket_month_at(&csv(&fixture()), scope(), at(FIX)),
        RefCode::Ref254,
    );
    let before = read_ticket_month_at(&text, scope(), at(OPEN)).unwrap();
    let mut s = scope();
    s.source = EvidenceClass::Reported {
        reporter: SourceId::new("scale").unwrap(),
        method: MethodFlag::Scales,
    };
    let reported = read_ticket_month_at(&text, s.clone(), at(OPEN)).unwrap();
    assert_eq!(reported.source(), &s.source);
    assert_eq!(reported.report(), before.report());
    assert_ne!(reported.replay_digest(), before.replay_digest());
    s.source = EvidenceClass::Derived {
        derivation: RefId::new("unknown").unwrap(),
    };
    refused(read_ticket_month_at(&text, s, at(FIX)), RefCode::Ref254);
}

#[test]
fn presence_of_weighing_information_never_substitutes_for_an_auf_or_profile() {
    let rows = fixture();
    for (lo, hi, plug, code) in [
        (None, Some("1"), false, RefCode::Ref906),
        (Some("0.50"), None, false, RefCode::Ref906),
        (Some("0"), Some("1"), false, RefCode::Ref906),
        (Some("1"), Some("0.9"), false, RefCode::Ref906),
        (Some("1"), Some("1"), true, RefCode::Ref108),
    ] {
        let d = |s: &str| Decimal::parse(s).unwrap();
        refused(
            run_ticket_month_quickstart(
                scope().site_id,
                "2027-03",
                &rows,
                lo.map(d),
                hi.map(d),
                plug,
            ),
            code,
        );
    }
    let mut row = rows[0].clone();
    row.source_class = SourceClass::Special;
    refused(super::run(&[row.clone()]), RefCode::Ref808);
    row.profile_id = Some("profile".into());
    row.commercial_treatment = CommercialTreatment::FreeApprovedAdc;
    row.billed_usd = pounds(0);
    row.price_line_count = 0;
    assert!(super::run(&[row.clone()]).unwrap().leakages.is_empty());
    row.placed_lb = Decimal::parse("0.01").unwrap();
    refused(super::run(&[row]), RefCode::Ref126);
}

#[test]
fn identity_and_basis_enter_the_digest_even_when_totals_and_contrasts_are_equal() {
    let mut rows = fixture();
    let original = super::run(&rows).unwrap();
    rows[0].account_token = "reassigned".into();
    let changed = super::run(&rows).unwrap();
    assert_eq!(original.daily_balances, changed.daily_balances);
    assert_eq!(original.leakages, changed.leakages);
    assert_ne!(original.selected_digest, changed.selected_digest);
    assert_ne!(original.report_digest, changed.report_digest);
    let mut value = serde_json::to_value(&changed).unwrap();
    value.as_object_mut().unwrap().remove("report_digest");
    assert_eq!(
        fwaste_wire::canonical::canonical_digest(&value).unwrap(),
        changed.report_digest
    );
}

#[test]
fn bad_shapes_and_rows_stay_out_of_mass() {
    let input = csv(&fixture()[..1]);
    for line in [
        "",
        HEADER,
        &input.replace("LANE-1", "\"LANE-1\""),
        &input.replace("LANE-1", "L\0ANE"),
        &input.replace("LANE-1", "LANE,1"),
        &input.replace("LANE-1", "LANE-1 "),
        &input.replace("T-202703-", " T-202703-"),
        &input.replace(",waste", ",commercial"),
        &input.replace("certified_static", "other"),
        &input.replace("2027-03-01", "2027-02-29"),
        &input.replace(",420,", ",1440,"),
        &input.replace("18000.0", "18e3"),
        &input.replace("18000.0", "NaN"),
    ] {
        refused(parse_ticket_month_csv(line), RefCode::Ref254);
    }
    for missing in [
        "LANE-1",
        "certified_static",
        "weighed",
        "T-202703-0001",
        "VEH-01",
        "acct:comm-01",
    ] {
        let parsed = parse_ticket_month_csv(&input.replace(missing, "")).unwrap();
        refused(super::run(&parsed), RefCode::Ref254);
    }
}

#[test]
fn waste_support_uses_declared_roles_and_keeps_custody_unchanged() {
    use fwaste_core::stream::parcels::PlacementRole;
    use fwaste_core::units::AufKind;
    let mut rows = fixture()[..4].to_vec();
    let all = super::run(&rows).unwrap();
    rows[0].source_class = SourceClass::CoverBorrow;
    rows[0].commercial_treatment = CommercialTreatment::FreeApprovedAdc;
    rows[1].placement_role = Some(PlacementRole::Adc);
    rows[2].placement_role = Some(PlacementRole::DailyCover);
    rows[3].placement_role = None;
    let report = super::run(&rows).unwrap();
    assert_eq!(report.auf_kind, AufKind::WasteOnly);
    assert_eq!(report.waste_in_ug, 18_000 * FACTOR);
    assert_eq!(report.adc_in_ug, 18_500 * FACTOR);
    assert_eq!(report.daily_cover_in_ug, 19_000 * FACTOR);
    assert_eq!(report.unclassified_in_ug, 19_500 * FACTOR);
    assert_eq!(
        report.total_scaled_in_ug,
        report.waste_in_ug
            + report.adc_in_ug
            + report.daily_cover_in_ug
            + report.unclassified_in_ug
    );
    assert_eq!(report.daily_balances, all.daily_balances);
    assert_eq!(report.leakages, all.leakages);
    assert_eq!(report.airspace_burn_cy_lo.to_string(), "10.00");
    assert_eq!(report.airspace_burn_cy_hi.to_string(), "37.50");
    assert_ne!(report.report_digest, all.report_digest);
    let body = csv(&fixture()[..1]);
    for role in ["adc", "daily_cover"] {
        let placed = parse_ticket_month_csv(&body.replace(",waste", &format!(",{role}"))).unwrap();
        let excluded = super::run(&placed).unwrap();
        assert_eq!(excluded.airspace_burn_cy_hi.to_string(), "0.00");
        assert_eq!(excluded.total_scaled_in_ug, 18_000 * FACTOR);
    }
}

#[test]
fn legacy_export_without_role_keeps_the_full_unclassified_range_and_canonical_digest() {
    let csv = csv(&fixture()[..2])
        .replace(",placement_role", "")
        .replace(",waste", "");
    let bare = parse_ticket_month_csv(&csv).unwrap();
    let report = super::run(&bare).unwrap();
    assert_eq!(report.waste_in_ug, 0);
    assert_eq!(report.unclassified_in_ug, 36_500 * FACTOR);
    assert_eq!(report.airspace_burn_cy_lo.to_string(), "0.00");
    assert_eq!(report.airspace_burn_cy_hi.to_string(), "36.50");
    assert_eq!(
        report.selected_digest,
        fwaste_wire::canonical::canonical_digest(&[(&bare[0], 1u64), (&bare[1], 1u64)]).unwrap()
    );
    let dated = export(&history()[..2])
        .replace(",placement_role", "")
        .replace(",waste", "");
    let at_cut = read_ticket_month_at(&dated, scope(), at(OPEN)).unwrap();
    assert_eq!(at_cut.report(), &report);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn reorder_preserves_every_result_and_retry_mass(offset in 0usize..201, invert in any::<bool>(), which in 0usize..200){
        let mut lines=history();
        let original=read_ticket_month_at(&export(&lines),scope(),at(FIX)).unwrap();
        lines.rotate_left(offset);
        if invert {lines.reverse();}
        let result=read_ticket_month_at(&export(&lines),scope(),at(FIX)).unwrap();
        prop_assert_eq!(to_canonical_bytes(&original).unwrap(),to_canonical_bytes(&result).unwrap());
        lines.push(lines[which].clone());
        let retry=read_ticket_month_at(&export(&lines),scope(),at(FIX)).unwrap();
        prop_assert_eq!(retry.report().total_scaled_in_ug,original.report().total_scaled_in_ug);
        prop_assert_eq!(retry.report().total_signed_residual_ug,original.report().total_signed_residual_ug);
        prop_assert_eq!(retry.visible_rows(),202);
    }

    #[test]
    fn malformed_csv_never_panics(text in ".{0,96}"){
        let input=format!("{HEADER}\n{text}");
        let _=parse_ticket_month_csv(&input);
        let _=read_ticket_month_at(&input,scope(),at(OPEN));
    }
}
