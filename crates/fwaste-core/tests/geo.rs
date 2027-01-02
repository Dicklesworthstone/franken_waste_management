//! Recorded haul paths (BD-039): one worked by hand, what stops a path, and cost ranges that hold every case.

use fwaste_core::airspace::Span;
use fwaste_core::geo::{
    Haul, Law, LawKind, Leg, PathKind, Stage, Standing, Stop, along, drive, least, standing,
};
use fwaste_core::ratio::Ratio;
use proptest::prelude::*;

fn r(n: i128, d: i128) -> Ratio {
    Ratio::new(n, d).unwrap()
}

fn span(lo: Ratio, hi: Ratio) -> Span {
    Span::new(lo, hi).unwrap()
}

fn whole(lo: i128, hi: i128) -> Span {
    span(r(lo, 1), r(hi, 1))
}

fn names(stops: &[&str]) -> Vec<String> {
    stops.iter().map(|s| s.to_string()).collect()
}

fn leg(from: &str, to: &str, lo: i128, hi: i128) -> Leg {
    Leg {
        from: from.into(),
        to: to.into(),
        minutes: whole(lo, hi),
        miles: r(15, 2),
    }
}

/// Town to junction to landfill, both ways.
fn roads() -> Vec<Leg> {
    vec![
        leg("town", "junction", 12, 15),
        leg("junction", "town", 12, 15),
        leg("junction", "landfill", 18, 24),
        leg("landfill", "junction", 18, 24),
    ]
}

/// $1.80 to $2.20 a minute, 9 to 10 st a load, $42 at the gate.
fn direct() -> Haul {
    Haul {
        id: "direct".into(),
        kind: PathKind::DirectHaul,
        stages: vec![Stage {
            out: names(&["town", "junction", "landfill"]),
            back: names(&["landfill", "junction", "town"]),
            per_minute: span(r(9, 5), r(11, 5)),
            load: whole(9, 10),
        }],
        charges: vec![whole(42, 42)],
        law: vec![Law {
            kind: LawKind::FlowControl,
            allows: true,
            source: "ordinance 9".into(),
        }],
    }
}

#[test]
fn a_direct_haul_costs_what_it_does_by_hand() {
    let haul = direct();
    haul.check().unwrap();
    let roads = roads();
    let out = drive(along(&roads, &haul.stops()).unwrap()).unwrap();
    assert_eq!((out.minutes, out.miles), (whole(30, 39), r(15, 1)));
    // Out and back: 60 × 1.80 / 10 + 42 = 52.80, and 78 × 2.20 / 9 + 42 = 61.0666…
    let cost = haul.delivered(&roads).unwrap().unwrap();
    assert_eq!(cost, span(r(264, 5), r(916, 15)));
}

#[test]
fn zero_daily_capacity_has_no_cost_even_if_the_road_is_open() {
    let haul = direct();
    let open = roads();
    let closed = haul.quote(&open, Some(Ratio::ZERO)).unwrap();
    assert_eq!(closed.stops(), [Stop::ZeroCapacity]);
    assert_eq!(closed.cost(), None);
    let available = haul.quote(&open, Some(r(1, 1_000_000_000))).unwrap();
    assert_eq!(available.cost(), Some(span(r(264, 5), r(916, 15))));
    assert!(available.stops().is_empty());
    assert_eq!(available, haul.quote(&open, None).unwrap());
    assert!(haul.quote(&open, Some(r(-1, 10))).is_err());
}

#[test]
fn a_constraint_does_not_hide_another_or_change_the_outbound_time() {
    let mut haul = direct();
    let mut legs = roads();
    legs.remove(1);
    haul.law[0].allows = false;
    let stopped = haul.quote(&legs, Some(Ratio::ZERO)).unwrap();
    assert_eq!(stopped.cost(), None);
    assert_eq!(
        stopped.stops(),
        [
            Stop::Law(LawKind::FlowControl),
            Stop::NoRoad(["junction".into(), "town".into()]),
            Stop::ZeroCapacity
        ]
    );
    assert_eq!(
        drive(along(&legs, &haul.stops()).unwrap()).unwrap().minutes,
        whole(30, 39)
    );
}

#[test]
fn a_negative_leg_cannot_cancel_a_positive_one() {
    let mut legs = roads();
    legs[0].miles = r(-1, 10);
    assert!(drive(&legs).is_err());
    legs[0].miles = Ratio::ZERO;
    legs[2].minutes = whole(-1, 5);
    assert!(drive(&legs).is_err());
    assert!(direct().quote(&legs, None).is_err());
}

#[test]
fn a_one_way_road_stops_only_the_paths_that_need_the_other_way() {
    let haul = direct();
    let mut roads = roads();
    roads.retain(|l| !(l.from == "junction" && l.to == "town"));
    let gap = Stop::NoRoad(["junction".into(), "town".into()]);
    assert_eq!(haul.stopped_by(&roads), [gap]);
    assert_eq!(haul.delivered(&roads).unwrap(), None);
    // The loaded way is still there, and takes as long as it did.
    let out = drive(along(&roads, &haul.stops()).unwrap()).unwrap();
    assert_eq!(out.minutes, whole(30, 39));
    // Coming home another way is another path, and it can be driven.
    roads.push(leg("landfill", "town", 40, 50));
    let mut round = direct();
    round.stages[0].back = names(&["landfill", "town"]);
    round.check().unwrap();
    // (30 + 40) × 1.80 / 10 + 42 = 54.60.
    let cost = round.delivered(&roads).unwrap().unwrap();
    assert_eq!(cost.lo(), r(273, 5));
    assert_eq!(haul.delivered(&roads).unwrap(), None);
}

#[test]
fn a_path_the_law_forbids_has_a_reason_and_no_price() {
    let mut haul = direct();
    haul.law[0].allows = false;
    assert_eq!(haul.stopped_by(&roads()), [Stop::Law(LawKind::FlowControl)]);
    assert_eq!(haul.delivered(&roads()).unwrap(), None);
}

#[test]
fn a_path_whose_parts_do_not_join_is_not_read() {
    let broken: [fn(&mut Haul); 6] = [
        |h| h.kind = PathKind::Barge,
        |h| h.stages.clear(),
        |h| h.stages[0].back = names(&["landfill", "junction"]),
        |h| h.stages[0].load = whole(0, 10),
        |h| h.charges.push(whole(-1, 3)),
        |h| {
            h.kind = PathKind::TransferLongHaul;
            let again = h.stages[0].clone();
            h.stages.push(again);
        },
    ];
    for (i, change) in broken.into_iter().enumerate() {
        let mut haul = direct();
        change(&mut haul);
        assert!(haul.check().is_err(), "case {i}");
    }
}

#[test]
fn a_node_holds_an_origin_only_when_no_other_can_be_cheaper() {
    let us = Some(whole(50, 60));
    assert_eq!(standing(us, &[whole(61, 70)]), Standing::Dominated);
    assert_eq!(standing(us, &[whole(60, 70)]), Standing::Contested);
    assert_eq!(standing(us, &[whole(40, 50)]), Standing::Contested);
    assert_eq!(
        standing(us, &[whole(61, 70), whole(40, 49)]),
        Standing::Lost
    );
    assert_eq!(standing(us, &[]), Standing::Dominated);
    assert_eq!(standing(None, &[whole(1, 2)]), Standing::Unreachable);
    assert_eq!(least(&[]).unwrap(), None);
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever the true minutes, rate, load and gate price were, the cost they make is inside the range, and so is
    /// the least of several.
    #[test]
    fn a_cost_range_holds_every_case(
        ends in prop::collection::vec((1i128..200, 0i128..100), 4),
        picks in prop::collection::vec(0i128..=8, 4),
        other in (1i128..500, 0i128..200, 0i128..=8),
    ) {
        let range = |i: usize| whole(ends[i].0, ends[i].0 + ends[i].1);
        let pick = |i: usize| r(ends[i].0 * 8 + ends[i].1 * picks[i], 8);
        let mut haul = direct();
        haul.stages[0].out = names(&["town", "landfill"]);
        haul.stages[0].back = names(&["landfill", "town"]);
        haul.stages[0].per_minute = range(1);
        haul.stages[0].load = range(2);
        haul.charges = vec![range(3)];
        let one = |from: &str, to: &str| Leg { minutes: range(0), ..leg(from, to, 0, 0) };
        let roads = [one("town", "landfill"), one("landfill", "town")];
        let cost = haul.delivered(&roads).unwrap().unwrap();
        let trip = pick(0).checked_add(pick(0)).unwrap().checked_mul(pick(1)).unwrap();
        let truth = trip.checked_div(pick(2)).unwrap().checked_add(pick(3)).unwrap();
        prop_assert!(cost.contains(truth), "{truth} is outside [{}, {}]", cost.lo(), cost.hi());

        let rival = whole(other.0, other.0 + other.1);
        let rival_truth = r(other.0 * 8 + other.1 * other.2, 8);
        let best = least(&[cost, rival]).unwrap().unwrap();
        prop_assert!(best.contains(truth.min(rival_truth)));
        // A standing the ranges settle is the one the true costs have.
        match standing(Some(cost), &[rival]) {
            Standing::Dominated => prop_assert!(truth < rival_truth),
            Standing::Lost => prop_assert!(rival_truth < truth),
            stands => prop_assert_eq!(stands, Standing::Contested),
        }
    }
}
