//! ADR-AIR-08. Compare a physical schedule with direct, independent
//! end-of-year arithmetic and a small integer capacity model.
use fwaste_core::airspace::value::{AnnualCurve, Capacity, Demand, Offer, ValuePerCy, Year};
use fwaste_core::ids::RefId;
use fwaste_core::time::Date;
use fwaste_core::{CoreError, Ratio, RefCode, Rounding};

fn n(v: i128) -> Ratio {
    Ratio::int(v).unwrap()
}
fn r(a: i128, b: i128) -> Ratio {
    Ratio::new(a, b).unwrap()
}

fn id() -> RefId {
    RefId::new("offer.e124").unwrap()
}

fn terms() -> Offer {
    Offer {
        price_per_st: n(45),
        variable_per_st: n(5),
        accrual_per_cy: n(0),
        st_per_cy: r(2, 5),
    }
}

fn year_end() -> Date {
    Date::new(2025, 12, 31).unwrap()
}
fn rate(value: Ratio) -> AnnualCurve {
    AnnualCurve::real_usd(year_end(), value).unwrap()
}

fn e124(capacity: Capacity) -> Vec<Year> {
    let orders: Vec<_> = (1..=10)
        .map(|year| Demand {
            incumbent_cy: n(1_000_000),
            offer_st: n(if year <= 5 { 100_000 } else { 0 }),
        })
        .collect();
    capacity
        .compare(&id(), terms(), ValuePerCy::Contribution(n(32)), &orders)
        .unwrap()
}

#[test]
fn lifetime_displaces_the_tail_and_the_gate_displaces_the_present() {
    let tail = e124(Capacity::Lifetime {
        remaining_cy: n(10_000_000),
    });
    let now = e124(Capacity::Contemporaneous {
        limit_cy: n(1_000_000),
    });
    assert_eq!(tail.len(), 10);
    for (i, (later, immediate)) in tail.iter().zip(&now).enumerate() {
        let special = n(if i < 5 { 250_000 } else { 0 });
        assert_eq!(later.offer_cy, special);
        assert_eq!(later.offer_usd, n(if i < 5 { 4_000_000 } else { 0 }));
        assert_eq!(immediate.displaced_cy, special);
        assert_eq!(immediate.remaining_cy, Ratio::ZERO);
        assert_eq!(
            later.displaced_cy,
            n(match i {
                8 => 250_000,
                9 => 1_000_000,
                _ => 0,
            })
        );
    }
    assert_eq!(tail[7].remaining_cy, n(750_000));
    assert_eq!(tail[8].retained_cy, n(750_000));
    assert_eq!(tail[8].displaced_usd, n(8_000_000));
    assert_eq!(tail[9].displaced_usd, n(32_000_000));
    for schedule in [&tail, &now] {
        assert_eq!(
            rate(n(0)).value(schedule).unwrap().net.exact_usd,
            Some(n(-20_000_000))
        );
    }
    let seven = rate(r(7, 100));
    let pv = seven.value(&tail).unwrap();
    assert_eq!(
        pv.net.exact_usd,
        Some(r(
            -829_716_419_488_198_157_200_000_000,
            196_715_135_728_956_532_249
        ))
    );
    assert_eq!(pv.net.lower.valued_at, year_end());
    assert_eq!(pv.offer.lower.curve, pv.displaced.upper.curve);
    assert_eq!(pv.net.lower.amount.ccy.as_str(), "USD");
    let exact = pv.net.exact_usd.unwrap();
    assert_eq!(exact.round(Rounding::HalfEven), -4_217_858);
    assert_eq!(
        seven.value(&now).unwrap().net.exact_usd,
        Some(pv.offer.exact_usd.unwrap().negated())
    );
    let ten = rate(r(1, 10)).value(&tail).unwrap();
    assert_eq!(
        ten.net.exact_usd,
        Some(r(-14_707_015_960_000_000, 25_937_424_601))
    );
    assert!(pv.net.upper.checked_add(&ten.net.upper).is_err());
    let net = |p| rate(r(p, 100_000)).value(&tail).unwrap().net.usd().unwrap();
    assert!(net(10575).hi() < Ratio::ZERO);
    assert!(net(10580).hi() < Ratio::ZERO);
    assert!(net(10585).lo() > Ratio::ZERO);
}

#[test]
fn late_and_irregular_orders_never_displace_earlier_waste_or_borrow_capacity() {
    let cash = ValuePerCy::Contribution(n(3));
    let request = id();
    let one = Offer {
        st_per_cy: Ratio::ONE,
        ..terms()
    };
    // Fill individual unit slots in chronological order as a control.
    // Exercise both capacities, all three-year offers in 0..=3 and both
    // bursts of demand and years of slack.
    for limit in 0..=8 {
        for first in 0..=3 {
            for second in 0..=3 {
                for last in 0..=3 {
                    let arrivals = [first, second, last];
                    let incumbent = [3, 0, 5];
                    let orders: Vec<_> = arrivals
                        .iter()
                        .zip(incumbent)
                        .map(|(&st, cy)| Demand {
                            offer_st: n(st),
                            incumbent_cy: n(cy),
                        })
                        .collect();
                    for annual in [false, true] {
                        let capacity = if annual {
                            Capacity::Contemporaneous { limit_cy: n(limit) }
                        } else {
                            Capacity::Lifetime {
                                remaining_cy: n(limit),
                            }
                        };
                        let actual = capacity.compare(&request, one, cash, &orders);
                        let (mut before, mut after) = (0, 0);
                        let mut expected = Vec::new();
                        for (&delivery, want) in arrivals.iter().zip(incumbent) {
                            if annual {
                                (before, after) = (0, 0);
                            }
                            after += delivery;
                            if after > limit {
                                break;
                            }
                            let mut lost = 0;
                            for _ in 0..want {
                                if before < limit {
                                    before += 1;
                                    lost += 1;
                                }
                                if after < limit {
                                    after += 1;
                                    lost -= 1;
                                }
                            }
                            expected.push((n(lost), n(limit - after)));
                        }
                        if expected.len() < orders.len() {
                            let err = actual.unwrap_err();
                            let refusal = err.refusal().unwrap();
                            assert_eq!(refusal.code, RefCode::Ref302);
                            assert_eq!(refusal.exit().code(), 6);
                            refusal.to_wire().check().unwrap();
                        } else {
                            let rows = actual.unwrap();
                            assert_eq!(
                                rows.iter()
                                    .map(|y| (y.displaced_cy, y.remaining_cy))
                                    .collect::<Vec<_>>(),
                                expected
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn unpriced_residuals_and_accounting_proxies_cannot_decide_a_delivery() {
    let order = Demand {
        incumbent_cy: n(4),
        offer_st: n(1),
    };
    let full = Capacity::Lifetime { remaining_cy: n(4) };
    for (basis, code) in [
        (ValuePerCy::GrossGate(n(32)), RefCode::Ref122),
        (ValuePerCy::Book(r(5083, 5027)), RefCode::Ref171),
        (ValuePerCy::Depletion(r(547, 86)), RefCode::Ref171),
    ] {
        let error = full.compare(&id(), terms(), basis, &[order]).unwrap_err();
        let refusal = error.refusal().unwrap();
        assert_eq!(refusal.code, code);
        refusal.to_wire().check().unwrap();
    }
    let ask = |limit, offer, orders: &[Demand]| {
        Capacity::Lifetime {
            remaining_cy: n(limit),
        }
        .compare(&id(), offer, ValuePerCy::Contribution(n(32)), orders)
    };
    assert!(matches!(
        ask(5, terms(), &[order]),
        Err(CoreError::Invalid(_))
    ));
    assert!(ask(4, terms(), &[]).is_err());
    assert!(
        ask(
            4,
            Offer {
                st_per_cy: n(0),
                ..terms()
            },
            &[order]
        )
        .is_err()
    );
    assert!(
        ask(
            4,
            terms(),
            &[Demand {
                offer_st: n(-1),
                ..order
            }]
        )
        .is_err()
    );
    assert!(
        ask(
            4,
            terms(),
            &[Demand {
                incumbent_cy: n(-1),
                ..order
            }]
        )
        .is_err()
    );
    assert!(
        ask(
            4,
            Offer {
                accrual_per_cy: n(-1),
                ..terms()
            },
            &[order]
        )
        .is_err()
    );
    let revised = Offer {
        accrual_per_cy: n(16),
        ..terms()
    };
    assert_eq!(ask(4, revised, &[order]).unwrap()[0].offer_usd, n(0));
    let loss = ask(
        4,
        Offer {
            accrual_per_cy: n(17),
            ..terms()
        },
        &[order],
    )
    .unwrap();
    assert_eq!(loss[0].offer_usd, r(-5, 2));
    assert_eq!(loss[0].displaced_usd, n(80));
}

#[test]
fn long_and_signed_streams_have_directed_bounds_even_after_exact_powers_overflow() {
    let mut payments = vec![n(0); 40];
    payments[39] = n(32);
    let curve = rate(r(7, 100));
    let pv = curve.present(&payments).unwrap();
    assert!(pv.exact_usd.is_none());
    let bounds = pv.usd().unwrap();
    assert!(bounds.contains(r(2_136_972_192_490, 1_000_000_000_000)));
    assert_eq!(bounds.lo(), r(2_136_972, 1_000_000));
    assert_eq!(bounds.hi(), r(2_136_973, 1_000_000));
    payments[39] = n(-32);
    let neg = curve.present(&payments).unwrap().usd().unwrap();
    assert_eq!(neg.lo(), bounds.hi().negated());
    assert_eq!(neg.hi(), bounds.lo().negated());
    let tiny = rate(n(9)).present(&payments).unwrap().usd().unwrap();
    assert!(tiny.lo() < Ratio::ZERO && tiny.hi().is_zero());
    let sub_micro = curve.present(&[r(-1, 3_000_000)]).unwrap();
    assert_eq!(
        (sub_micro.lower.amount.micros, sub_micro.upper.amount.micros),
        (-1, 0)
    );
    assert!(sub_micro.usd().unwrap().hi().is_negative());
    assert!(AnnualCurve::real_usd(year_end(), n(-1)).is_err());
}
