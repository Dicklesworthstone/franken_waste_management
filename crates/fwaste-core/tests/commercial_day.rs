//! Boundary checks on the commercial schedule itself. The verifier also
//! compares every leg against the independent §57.65 enumerator.
use fwaste_core::route::{Binding, CommercialDay, Stop, Truck};
use fwaste_core::units::{CustodyMass, MassUnit};
use fwaste_core::{CoreError, Ratio, RefCode};

fn q(n: i128, d: i128) -> Ratio {
    Ratio::new(n, d).unwrap()
}

fn counts(n: i128) -> CustodyMass {
    CustodyMass::from_ug(n * MassUnit::St.quantum_ug())
}

fn example() -> CommercialDay {
    CommercialDay {
        truck: Truck {
            legal: counts(9000),
            body_cy: q(32, 1),
            in_truck_st_cy: q(3, 10),
        },
        mandatory: counts(8850),
        lift: counts(150),
        tare: counts(16500),
        placed_st_cy: q(1, 2),
        detour: 0,
        gate_opens: 480,
        gate_closes: 580,
        crew_back: 600,
        fee_usd: q(38, 1),
        crew_usd_hour: q(110, 1),
        disposal_usd_st: q(60, 1),
        transfer_usd_st: Ratio::ZERO,
    }
}

#[test]
fn one_scale_count_and_one_minute_change_the_decision() {
    let mut day = example();
    let at_limit = day.compare().unwrap();
    assert_eq!(at_limit.payload.binding(), Binding::Legal);
    assert_eq!(at_limit.best.unwrap().delta_usd, q(119, 6));
    assert_eq!(at_limit.selected(), Some(1));
    day.mandatory = counts(8851);
    let extra = day.compare().unwrap();
    assert_eq!(extra.best.unwrap().delta_usd, q(-188, 3));
    assert_eq!(extra.selected(), Some(0));
    for i in [1, 3] {
        let full = &extra.routes[i];
        assert_eq!(full.outcome.as_ref().unwrap_err().code, RefCode::Ref841);
        assert_eq!(full.legs.len(), 2);
        assert!(full.legs[1].after.is_none());
    }
    for i in [2, 4] {
        let route = &extra.routes[i];
        let totals = route.outcome.as_ref().unwrap();
        assert_eq!(
            (totals.disposed, totals.residual),
            (counts(9001), CustodyMass::ZERO)
        );
        assert_eq!(route.legs[3].finish, 580);
        assert_eq!(route.legs[4].after, Some(CustodyMass::ZERO));
        assert_eq!(route.legs[4].finish, 600);
    }
    day.gate_closes = 579;
    let late = day.compare().unwrap();
    assert_eq!((late.selected(), late.best), (Some(0), None));
    for i in [2, 4] {
        let missed = &late.routes[i];
        assert_eq!(missed.outcome.as_ref().unwrap_err().code, RefCode::Ref815);
        assert_eq!(missed.legs.len(), 4);
        assert!(missed.legs[3].ticket.is_none());
    }
    day.gate_closes = 529;
    let failed = day.compare().unwrap();
    assert_eq!((failed.selected(), failed.best), (None, None));
}

#[test]
fn payload_uses_in_truck_density_and_the_debit_uses_placed_density() {
    let mut day = example();
    day.truck.body_cy = q(30, 1);
    let full = day.compare().unwrap();
    assert_eq!(full.payload.binding(), Binding::Both);
    day.placed_st_cy = q(1, 3);
    let light = day.compare().unwrap();
    assert_eq!(light.best, full.best);
    for (run, expected) in [(&full, 18), (&light, 27)] {
        let gate = &run.routes[1].legs[2];
        assert_eq!(gate.stop, Stop::Gate);
        assert_eq!(gate.ticket.as_ref().unwrap().debit_cy, q(expected, 1));
    }
    day.truck.body_cy = q(29999, 1000);
    let tight = day.compare().unwrap();
    assert_eq!(tight.payload.binding(), Binding::Body);
    assert_eq!(tight.payload.limit_st(), q(89997, 10000));
    assert_eq!(
        tight.routes[1].outcome.as_ref().unwrap_err().code,
        RefCode::Ref840
    );
    assert_eq!(tight.best.unwrap().delta_minutes, 50);
    assert_eq!(tight.payload.minimum_dumps(counts(9000)).unwrap(), 2);
    assert_eq!(tight.payload.minimum_dumps(counts(0)).unwrap(), 0);
    assert!(tight.payload.minimum_dumps(counts(-1)).is_err());
}

#[test]
fn wait_changes_the_winning_order_and_only_a_strict_gain_wins() {
    let mut day = CommercialDay {
        mandatory: counts(8851),
        fee_usd: q(120, 1),
        detour: 15,
        gate_opens: 529,
        gate_closes: 595,
        crew_back: 615,
        ..example()
    };
    for (open, minutes, net, decision) in [(529, 61, q(-5, 6), 0), (530, 60, Ratio::ONE, 4)] {
        day.gate_opens = open;
        let r = day.compare().unwrap();
        let best = r.best.unwrap();
        assert_eq!(
            (best.route, best.delta_minutes, best.delta_usd),
            (4, minutes, net)
        );
        assert_eq!(r.selected(), Some(decision));
        assert!(r.routes[2].outcome.is_err());
    }
    day.gate_opens += 1;
    assert!(day.compare().unwrap().best.is_none());
    let mut day = CommercialDay {
        crew_usd_hour: q(348, 1),
        ..example()
    };
    day.transfer_usd_st = q(1000000, 1);
    let tie = day.compare().unwrap();
    assert_eq!(tie.best.unwrap().delta_usd, Ratio::ZERO);
    assert_eq!(tie.selected(), Some(0));
    day.fee_usd = q(38000001, 1000000);
    assert_eq!(day.compare().unwrap().selected(), Some(1));
}

#[test]
fn never_round_a_scale_reading_or_silently_repair_a_bad_day() {
    let d = example();
    let off_scale = CommercialDay {
        lift: CustodyMass::from_ug(1),
        ..d
    };
    assert_eq!(
        off_scale.compare().unwrap_err().refusal().unwrap().code,
        RefCode::Ref126
    );
    for bad in [
        CommercialDay {
            mandatory: counts(0),
            ..d
        },
        CommercialDay {
            gate_opens: 581,
            ..d
        },
        CommercialDay {
            crew_back: 1440,
            ..d
        },
        CommercialDay {
            placed_st_cy: Ratio::ZERO,
            ..d
        },
        CommercialDay {
            transfer_usd_st: q(-1, 1),
            ..d
        },
        CommercialDay {
            truck: Truck {
                in_truck_st_cy: Ratio::ZERO,
                ..d.truck
            },
            ..d
        },
    ] {
        assert!(matches!(bad.compare(), Err(CoreError::Invalid(_))));
    }
}
