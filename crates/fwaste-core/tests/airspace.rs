//! Airspace between two surveys (BD-039): KA-WST-05 worked by hand, ranges that enclose every case they stand for, and
//! which zones may take waste.

use fwaste_core::airspace::{Construction, Cover, Period, Placement, Span, Zone};
use fwaste_core::ratio::Ratio;
use fwaste_core::refusal::RefCode;
use fwaste_core::units::{AufKind, UG_PER_ST, cm3_per_cy};
use proptest::prelude::*;

fn r(n: i128, d: i128) -> Ratio {
    Ratio::new(n, d).unwrap()
}

fn whole(n: i128) -> Ratio {
    Ratio::int(n).unwrap()
}

fn at(v: Ratio) -> Span {
    Span::new(v, v).unwrap()
}

/// Short tons, as the µg the module counts in.
fn st(n: i128) -> Span {
    at(whole(n * UG_PER_ST))
}

/// Cubic yards, as cm³.
fn yd3(v: Ratio) -> Ratio {
    v.checked_mul(cm3_per_cy()).unwrap()
}

/// 500,000 st at 0.65 st/yd³ under 120,000 yd³ of cover, 90,000 yd³ of which came back by settling (KA-WST-05).
fn worked() -> Period {
    let waste = r(10_000_000, 13);
    let surveyed = waste.checked_add(whole(30_000)).unwrap();
    Period {
        waste_mass: st(500_000),
        adc_mass: Span::ZERO,
        waste: at(yd3(waste)),
        cover: at(yd3(whole(120_000))),
        settled: at(yd3(whole(90_000))),
        surveyed: at(yd3(surveyed)),
    }
}

/// A factor in µg/cm³ as st/yd³.
fn st_per_yd3(v: Ratio) -> Ratio {
    v.checked_mul(cm3_per_cy())
        .unwrap()
        .checked_div(whole(UG_PER_ST))
        .unwrap()
}

#[test]
fn one_site_reads_three_ways_and_none_stands_for_another() {
    let p = worked();
    // 500,000 / (10,000,000/13 + 120,000), / (10,000,000/13 + 30,000), / (10,000,000/13).
    let by_hand = [
        (AufKind::Gross, r(6_500_000, 11_560_000)),
        (AufKind::NetApparent, r(6_500_000, 10_390_000)),
        (AufKind::WasteOnly, r(65, 100)),
    ];
    for (kind, expected) in by_hand {
        let a = p.auf(kind).unwrap();
        assert_eq!(st_per_yd3(a.factor.lo), expected, "{kind:?}");
        assert_eq!(a.factor.hi, Some(a.factor.lo), "{kind:?}");
        // One mass, whichever definition it is read back through.
        let back = a.factor.lo.checked_mul(a.volume.lo()).unwrap();
        assert_eq!(back, whole(500_000 * UG_PER_ST), "{kind:?}");
        let one = a.factor.lo.checked_mul(a.reciprocal.lo).unwrap();
        assert_eq!(one, whole(1), "{kind:?}");
    }
    assert_eq!(p.residual().unwrap(), Span::ZERO);
}

#[test]
fn a_gap_between_the_surveys_and_the_records_stays_signed() {
    let mut p = worked();
    p.surveyed = p.surveyed.minus(at(yd3(whole(5_000)))).unwrap();
    assert_eq!(p.residual().unwrap(), at(yd3(whole(-5_000))));
    // The factor from the records does not move to hide it.
    assert_eq!(
        p.auf(AufKind::Gross).unwrap(),
        worked().auf(AufKind::Gross).unwrap()
    );
}

#[test]
fn alternative_cover_never_counts_as_waste() {
    let mut p = worked();
    p.adc_mass = st(20_000);
    for kind in [AufKind::Gross, AufKind::WasteOnly] {
        assert_eq!(p.auf(kind).unwrap(), worked().auf(kind).unwrap());
    }
    let net = p.auf(AufKind::NetApparent).unwrap();
    assert_eq!(st_per_yd3(net.factor.lo), r(6_500_000, 10_390_000));
    assert_eq!(
        st_per_yd3(net.factor.hi.unwrap()),
        r(6_760_000, 10_390_000),
        "520,000 st over the same change"
    );
}

#[test]
fn a_volume_that_may_be_zero_leaves_no_upper_end() {
    let mut p = worked();
    p.surveyed = Span::new(whole(-1_000), yd3(whole(800_000))).unwrap();
    let net = p.auf(AufKind::NetApparent).unwrap();
    assert_eq!(net.factor.hi, None);
    assert_eq!(st_per_yd3(net.factor.lo), r(5, 8));
    assert_eq!(net.reciprocal.lo, Ratio::ZERO);
    assert_eq!(net.holds(at(yd3(whole(10)))).unwrap().unwrap().hi, None);
    // A surface that only fell has no factor at all.
    p.surveyed = Span::new(whole(-2_000), whole(-1_000)).unwrap();
    assert!(p.auf(AufKind::NetApparent).is_err());
}

#[test]
fn only_the_net_factor_turns_room_into_tons() {
    let p = worked();
    let room = at(yd3(whole(4_000_000)));
    let net = p.auf(AufKind::NetApparent).unwrap().holds(room).unwrap();
    let tons = net.unwrap().lo.checked_div(whole(UG_PER_ST)).unwrap();
    assert_eq!(tons, r(26_000_000_000, 10_390), "4,000,000 × 6,500/10,390");
    for kind in [AufKind::Gross, AufKind::WasteOnly] {
        assert_eq!(p.auf(kind).unwrap().holds(room).unwrap(), None);
    }
}

fn zone() -> Zone {
    Zone {
        id: "cell-1".into(),
        authorized: true,
        construction: Construction::Accepted,
        placement: Placement::Accepting,
        cover: Cover::Daily,
        remaining: at(whole(10)),
        settled: at(whole(3)),
        credited: true,
        refill: false,
    }
}

#[test]
fn a_zone_takes_waste_only_when_nothing_stops_it() {
    assert_eq!(zone().stopped_by(), Vec::<&str>::new());
    assert_eq!(zone().credit().unwrap(), at(whole(3)));
    let idle = Zone {
        placement: Placement::Idle,
        cover: Cover::Interim,
        ..zone()
    };
    assert!(idle.stopped_by().is_empty());
    let refused = |z: Zone| z.credit().unwrap_err().refusal().unwrap().code;

    let unbuilt = Zone {
        construction: Construction::Unbuilt,
        ..zone()
    };
    assert_eq!(unbuilt.stopped_by(), ["not_accepted"]);
    assert_eq!(refused(unbuilt), RefCode::Ref115);
    let unpermitted = Zone {
        authorized: false,
        ..zone()
    };
    assert_eq!(unpermitted.stopped_by(), ["not_authorized"]);
    assert_eq!(refused(unpermitted), RefCode::Ref115);
    let capped = Zone {
        cover: Cover::Final,
        remaining: Span::ZERO,
        ..zone()
    };
    assert_eq!(capped.stopped_by(), ["under_final_cover", "no_room_left"]);
    assert_eq!(refused(capped.clone()), RefCode::Ref165);
    // Settlement that nobody counts as room is a fact, not a claim.
    assert_eq!(
        Zone {
            credited: false,
            ..capped
        }
        .credit()
        .unwrap(),
        Span::ZERO
    );
    let reopened = Zone {
        cover: Cover::Final,
        refill: true,
        ..zone()
    };
    assert!(reopened.stopped_by().is_empty());
    assert_eq!(reopened.credit().unwrap(), at(whole(3)));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever the true mass and volumes were inside the filed ranges, their factor is inside the answer.
    #[test]
    fn the_answer_encloses_every_case_the_ranges_allow(
        mass in (1i128..1_000_000, 0i128..1_000_000),
        waste in (1i128..1_000_000, 0i128..1_000_000),
        cover in (0i128..500_000, 0i128..500_000),
        picks in (0i128..=16, 0i128..=16, 0i128..=16),
    ) {
        let span = |(lo, wide): (i128, i128)| Span::new(whole(lo), whole(lo + wide)).unwrap();
        let pick = |(lo, wide): (i128, i128), k: i128| r(lo * 16 + wide * k, 16);
        let p = Period {
            waste_mass: span(mass), adc_mass: Span::ZERO, waste: span(waste), cover: span(cover),
            settled: Span::ZERO, surveyed: span(waste),
        };
        let (m, w, c) = (pick(mass, picks.0), pick(waste, picks.1), pick(cover, picks.2));
        let gross = p.auf(AufKind::Gross).unwrap();
        let only = p.auf(AufKind::WasteOnly).unwrap();
        let truth = m.checked_div(w.checked_add(c).unwrap()).unwrap();
        prop_assert!(gross.factor.lo <= truth && truth <= gross.factor.hi.unwrap());
        prop_assert!(only.factor.lo <= m.checked_div(w).unwrap());
        // Cover only takes space, so the gross factor is never the larger.
        prop_assert!(gross.factor.lo <= only.factor.lo && gross.factor.hi <= only.factor.hi);
        // Ends pair up exactly: the least mass per volume is the most volume per mass.
        prop_assert_eq!(gross.factor.lo.checked_mul(gross.reciprocal.hi.unwrap()).unwrap(), whole(1));
        prop_assert_eq!(gross.factor.hi.unwrap().checked_mul(gross.reciprocal.lo).unwrap(), whole(1));
    }
}
