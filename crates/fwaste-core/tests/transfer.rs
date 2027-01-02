//! E118 and §20. Compare two costing bases, two models of the same
//! station day and an explicit next-free-server calculation.
use fwaste_core::transfer::queue::{Band, Delays, SingleBay, replay, replay_recorded};
use fwaste_core::transfer::{CollectionTrip, Fee, Transfer};
use fwaste_core::units::{CustodyMass, MassUnit, SourceQuantity};
use fwaste_core::{CoreError, Ratio, RefCode};

fn n(x: i128) -> Ratio {
    Ratio::int(x).unwrap()
}
fn q(x: i128, d: i128) -> Ratio {
    Ratio::new(x, d).unwrap()
}
fn mass(x: &str, unit: MassUnit) -> CustodyMass {
    SourceQuantity::parse(x, unit.symbol())
        .unwrap()
        .custody()
        .unwrap()
}
fn screen(per: MassUnit) -> (CollectionTrip, Transfer) {
    let fee = |x| Fee { usd: n(x), per };
    let truck = CollectionTrip {
        payload: mass("10", per),
        usd_per_hour: n(115),
        direct_minutes: n(70),
        gate: fee(55),
    };
    let transfer = Transfer {
        local_minutes: n(20),
        wait_minutes: n(0),
        handling: fee(8),
        destination: fee(38),
        trailer_payload: mass("24", per),
        round_trip_minutes: n(120),
        assumed_hourly_usd: Some(n(145)),
        remaining_intake: truck.payload,
    };
    (truck, transfer)
}
fn refused(error: CoreError, reason: RefCode, exit: u8) {
    let r = error.refusal().unwrap();
    assert_eq!(r.code, reason);
    assert_eq!(r.exit().code(), exit);
    assert!(!r.next().why.is_empty());
}

#[test]
fn one_load_budget_binds_but_is_not_a_surcharge() {
    let (truck, station) = screen(MassUnit::St);
    let exact = station.screen(truck).unwrap();
    assert_eq!(exact.comparison.direct_usd, q(821, 12));
    assert_eq!(exact.comparison.transfer_usd, q(743, 12));
    assert_eq!(exact.comparison.transfer_advantage_usd, q(13, 2));
    assert_eq!(exact.comparison.break_even_minutes, q(830, 23));
    assert_eq!(exact.collection_minutes_freed, n(50));
    let mut smaller = station;
    smaller.remaining_intake = truck.payload.checked_sub(mass("1", MassUnit::Lb)).unwrap();
    refused(smaller.screen(truck).unwrap_err(), RefCode::Ref845, 7);
    let mut extra = station;
    extra.remaining_intake = mass("500", MassUnit::St);
    assert_eq!(
        extra.screen(truck).unwrap().comparison.transfer_usd,
        exact.comparison.transfer_usd
    );
    refused(
        Transfer {
            assumed_hourly_usd: None,
            ..station
        }
        .screen(truck)
        .unwrap_err(),
        RefCode::Ref154,
        3,
    );
    refused(truck.against(None).unwrap_err(), RefCode::Ref154, 3);
}

#[test]
fn delays_and_payload_can_reverse_the_transport_choice() {
    let (mut truck, mut station) = screen(MassUnit::T);
    station.wait_minutes = n(15);
    let delayed = station.screen(truck).unwrap();
    assert_eq!(delayed.wait_usd, q(23, 8));
    assert_eq!(delayed.collection_minutes_freed, n(35));
    assert_eq!(delayed.comparison.break_even_minutes, q(1175, 23));
    truck.direct_minutes = n(45);
    station.wait_minutes = n(0);
    let price = |payload| {
        Transfer {
            trailer_payload: mass(payload, MassUnit::T),
            ..station
        }
        .screen(truck)
        .unwrap()
    };
    let full = price("24");
    let middle = price("21.6");
    let partial = price("20");
    assert_eq!(full.line_haul_usd, q(145, 12));
    assert_eq!(middle.line_haul_usd, q(725, 54));
    assert_eq!(partial.line_haul_usd, q(29, 2));
    assert_eq!(full.comparison.transfer_advantage_usd, q(41, 24));
    assert_eq!(partial.comparison.transfer_advantage_usd, q(-17, 24));
    assert_eq!(partial.collection_minutes_freed, n(25));
    assert_eq!(
        Transfer {
            wait_minutes: n(30),
            ..station
        }
        .screen(truck)
        .unwrap()
        .collection_minutes_freed,
        n(-5)
    );
}

#[test]
fn keep_the_sign_and_basis_of_the_screen() {
    let (truck, station) = screen(MassUnit::St);
    let same = truck.against(Some(truck.gate)).unwrap();
    assert_eq!(same.break_even_minutes, n(0));
    let free = truck
        .against(Some(Fee {
            usd: n(0),
            ..truck.gate
        }))
        .unwrap();
    assert_eq!(free.break_even_minutes, q(-6600, 23));
    assert_eq!(free.limit_gate_usd, q(-161, 12));
    for per in [MassUnit::T, MassUnit::Lb, MassUnit::Kg] {
        let other = Fee { per, ..truck.gate };
        refused(truck.against(Some(other)).unwrap_err(), RefCode::Ref100, 3);
        refused(
            Transfer {
                handling: other,
                ..station
            }
            .screen(truck)
            .unwrap_err(),
            RefCode::Ref100,
            3,
        );
        refused(
            Transfer {
                destination: other,
                ..station
            }
            .screen(truck)
            .unwrap_err(),
            RefCode::Ref100,
            3,
        );
    }
    // A physically converted mass is still admissible. Changing only its
    // source unit without changing its number changes the cost.
    let actual_st = CollectionTrip {
        payload: mass("20000", MassUnit::Lb),
        ..truck
    };
    assert_eq!(actual_st.against(Some(truck.gate)).unwrap(), same);
    assert_ne!(
        CollectionTrip {
            payload: mass("10", MassUnit::T),
            ..truck
        }
        .against(Some(truck.gate))
        .unwrap(),
        same
    );
    for wrong in [
        CollectionTrip {
            payload: CustodyMass::ZERO,
            ..truck
        },
        CollectionTrip {
            usd_per_hour: n(0),
            ..truck
        },
        CollectionTrip {
            direct_minutes: n(-1),
            ..truck
        },
    ] {
        assert!(station.screen(wrong).is_err());
    }
    for wrong in [
        Transfer {
            trailer_payload: CustodyMass::ZERO,
            ..station
        },
        Transfer {
            wait_minutes: n(-1),
            ..station
        },
        Transfer {
            assumed_hourly_usd: Some(n(-1)),
            ..station
        },
    ] {
        assert!(wrong.screen(truck).is_err());
    }
}

fn station(rate: i128) -> SingleBay {
    SingleBay {
        arrivals_per_hour: n(rate),
        mean_service_min: q(3, 2),
        service_cv: q(1, 2),
        peak_factor: n(1),
    }
}

#[test]
fn a_computable_formula_can_be_unsupported() {
    let flat = station(30);
    let report = flat.diagnostic().unwrap();
    assert_eq!(report.utilization, q(3, 4));
    assert_eq!(report.second_moment_min2, q(45, 16));
    assert_eq!(flat.stationary_wait_min().unwrap(), q(45, 16));
    assert_eq!(
        station(36).diagnostic().unwrap().formula_wait_min,
        q(135, 16)
    );
    for rate in [34, 36, 40, 41] {
        refused(
            station(rate).stationary_wait_min().unwrap_err(),
            RefCode::Ref152,
            4,
        );
        if rate >= 40 {
            refused(station(rate).diagnostic().unwrap_err(), RefCode::Ref152, 4);
        }
    }
    let near = SingleBay {
        arrivals_per_hour: q(33999, 1000),
        peak_factor: q(1199, 1000),
        ..flat
    };
    assert!(near.stationary_wait_min().is_ok());
    for peak_factor in [q(6, 5), q(5, 2)] {
        refused(
            SingleBay {
                peak_factor,
                ..near
            }
            .stationary_wait_min()
            .unwrap_err(),
            RefCode::Ref152,
            4,
        );
    }
    assert_eq!(station(0).stationary_wait_min().unwrap(), n(0));
    assert!(
        SingleBay {
            service_cv: n(-1),
            ..flat
        }
        .diagnostic()
        .is_err()
    );
}

fn band(minutes: i128, arrivals: u32) -> Band {
    Band {
        minutes: n(minutes),
        arrivals,
    }
}
#[test]
fn the_daily_average_hides_the_peak_and_its_gross_time_cost() {
    let run = |a, b| replay(&[band(60, a), band(60, b), band(30, 0)], 1, q(3, 2)).unwrap();
    let peak = run(60, 0);
    let even = run(30, 30);
    assert_eq!(peak.mean_per_hour, n(24));
    assert_eq!(peak.peak_factor, Some(q(5, 2)));
    assert_eq!(
        peak.fluid,
        Delays {
            total_truck_min: n(900),
            average_min: n(15),
            maximum_min: n(30),
            drain_min: n(0)
        }
    );
    assert_eq!(
        peak.events,
        Delays {
            total_truck_min: n(885),
            average_min: q(59, 4),
            maximum_min: q(59, 2),
            drain_min: n(0)
        }
    );
    assert_eq!(even.fluid.total_truck_min, n(0));
    assert_eq!(even.events.total_truck_min, n(0));
    assert_eq!(
        peak.gross_time_usd(even, n(115), n(250)).unwrap(),
        n(431250)
    );
    assert_eq!(
        even.gross_time_usd(peak, n(115), n(250)).unwrap(),
        n(-431250)
    );
    let mm1 = SingleBay {
        service_cv: n(1),
        peak_factor: peak.peak_factor.unwrap(),
        ..station(24)
    };
    assert_eq!(mm1.diagnostic().unwrap().formula_wait_min, q(9, 4));
    refused(mm1.stationary_wait_min().unwrap_err(), RefCode::Ref152, 4);
    for changed in [
        run(29, 30),
        replay(&[band(150, 60)], 2, q(3, 2)).unwrap(),
        replay(&[band(150, 60)], 1, n(1)).unwrap(),
        replay(&[band(149, 60)], 1, q(3, 2)).unwrap(),
    ] {
        assert!(peak.gross_time_usd(changed, n(115), n(250)).is_err());
    }
    assert!(peak.gross_time_usd(even, n(115), q(1, 2)).is_err());
}

#[test]
fn integrate_only_the_busy_fraction_and_drain_the_tail() {
    let first = band(2, 4);
    let day = replay(&[first, band(6, 2)], 1, n(1)).unwrap();
    assert_eq!(day.fluid.average_min, q(5, 6));
    assert_eq!(day.fluid.drain_min, n(0));
    assert_eq!(day.peak_factor, None);
    let last = replay(&[first], 1, n(1)).unwrap();
    assert_eq!(last.fluid.drain_min, n(2));
    assert_eq!(last.events.drain_min, n(2));
    let gap = replay(&[first, band(1, 0), band(1, 1)], 1, n(1)).unwrap();
    assert_eq!(gap.fluid.drain_min, n(1));
    assert_eq!(gap.fluid.total_truck_min, n(5));
    for bands in [
        &[][..],
        &[band(1, 0)],
        &[band(0, 3)],
        &[band(1, 2), band(2, 999999)],
    ] {
        assert!(replay(bands, 1, n(1)).is_err());
    }
    assert!(replay(&[first], 0, n(1)).is_err());
    assert!(replay(&[first], 1, n(0)).is_err());
}

#[test]
fn rolling_peak_crosses_bins_and_excludes_the_left_endpoint() {
    let bins = [band(60, 2), band(60, 2)];
    let day = replay_recorded(&bins, 1, n(3), &[n(0), n(59), n(60), n(61)]).unwrap();
    assert_eq!(day.peak_factor, Some(q(3, 2)));
    assert_eq!(day.events.total_truck_min, n(6));
    assert_eq!(day.fluid.total_truck_min, n(0));
    let grouped = replay_recorded(&bins, 1, n(3), &[n(0), n(0), n(60), n(60)]).unwrap();
    assert_eq!(grouped.peak_factor, Some(n(1)));
    for tape in [
        &[0, 1, 60][..],
        &[0, 1, 60, 60, 70],
        &[-1, 1, 60, 61],
        &[1, 0, 60, 61],
        &[0, 60, 61, 62],
        &[0, 1, 59, 70],
        &[0, 1, 60, 120],
    ] {
        assert!(
            replay_recorded(
                &bins,
                1,
                n(3),
                &tape.iter().copied().map(n).collect::<Vec<_>>()
            )
            .is_err()
        );
    }
}

#[test]
fn compare_cyclic_service_to_the_earliest_free_bay_at_every_arrival() {
    let mut count = 0;
    for bays in 1..=4 {
        for service in [1, 3, 6] {
            for seed in 0_i128..64 {
                let mut free = vec![0; usize::from(bays)];
                let mut times = vec![];
                let mut total = 0;
                let mut maximum = 0;
                let mut clock = 0;
                for step in 0..12 {
                    clock += (seed >> (step % 6)) & 1;
                    times.push(n(clock));
                    let bay = free.iter_mut().min().unwrap();
                    let start = clock.max(*bay);
                    total += start - clock;
                    maximum = maximum.max(start - clock);
                    *bay = start + service;
                }
                let day = replay_recorded(&[band(13, 12)], bays, n(service), &times).unwrap();
                assert_eq!(day.events.total_truck_min, n(total));
                assert_eq!(day.events.maximum_min, n(maximum));
                assert_eq!(
                    day.events.drain_min,
                    n((*free.iter().max().unwrap() - 13).max(0))
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 768);
}
