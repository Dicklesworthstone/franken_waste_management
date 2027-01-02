//! Direct finite differences, explicit dual alternatives and an exhaustive
//! small-integer control for the single-demand allocation (D.5).
use fwaste_core::Ratio;
use fwaste_core::airspace::Span;
use fwaste_core::airspace::paths::Network;

fn n(x: i128) -> Ratio {
    Ratio::int(x).unwrap()
}
fn q(x: i128, d: i128) -> Ratio {
    Ratio::new(x, d).unwrap()
}

fn paths(demand_st: Ratio) -> Network {
    Network {
        demand_st,
        own_st_per_cy: q(13, 20),
        transfer_limit_st: n(100_000),
        rival_limit_st: n(50_000),
        cost_per_st: [n(27), q(97, 2), n(59)],
    }
}

#[test]
fn at_the_transfer_breakpoint_each_dual_in_the_interval_is_valid() {
    let net = paths(n(165_000));
    let stock = n(100_000);
    let prices = net.prices(stock).unwrap().unwrap();
    assert_eq!(prices.witness.placed_st, [n(65000), n(100000), n(0)]);
    assert_eq!(prices.witness.cost_usd, n(6_605_000));
    assert_eq!(prices.min_per_cy, q(559, 40));
    assert_eq!(prices.max_per_cy, Some(q(104, 5)));
    assert_eq!(prices.plus_one_usd, Some(q(-559, 40)));
    assert_eq!(prices.minus_one_usd, Some(q(104, 5)));
    assert_eq!(prices.max_demand_price_per_st, Some(n(59)));
    for p in 96..=119 {
        let mut w = prices.witness;
        w.demand_price_per_st = q(p, 2);
        w.scarcity_per_st = [q(p - 54, 2), q(p - 97, 2), n(0)];
        assert_eq!(net.verify(stock, &w).is_ok(), (97..=118).contains(&p));
    }
    let mut wrong = prices.witness;
    wrong.cost_usd = n(6_605_001);
    assert!(net.verify(stock, &wrong).is_err());
    for i in 0..3 {
        for change in [n(1), n(-1)] {
            let mut wrong = prices.witness;
            wrong.placed_st[i] = wrong.placed_st[i].checked_add(change).unwrap();
            assert!(net.verify(stock, &wrong).is_err());
            let mut wrong = prices.witness;
            wrong.scarcity_per_st[i] = wrong.scarcity_per_st[i].checked_add(change).unwrap();
            assert!(net.verify(stock, &wrong).is_err());
        }
    }
    // Feasible, cost-consistent and more expensive. A feasibility check
    // without reduced costs would accept this move to the rival.
    let mut wrong = prices.witness;
    wrong.placed_st = [n(64999), n(100000), n(1)];
    wrong.cost_usd = n(6_605_032);
    assert!(net.verify(stock, &wrong).is_err());
}

#[test]
fn a_finite_change_can_cross_a_breakpoint_or_make_an_order_infeasible() {
    let stock = n(100_000);
    let net = paths(q(6_599_987, 40));
    let current = net.prices(stock).unwrap().unwrap();
    assert_eq!(current.max_per_cy, Some(current.min_per_cy));
    assert_eq!(current.min_per_cy, q(559, 40));
    // Half of a cy on each path.
    assert_eq!(current.minus_one_usd, Some(q(1391, 80)));
    assert_ne!(current.minus_one_usd, Some(current.min_per_cy));
    let block = Span::new(n(99999), stock).unwrap();
    assert_eq!(net.displaced_usd(block).unwrap(), current.minus_one_usd);
    let exhausted = paths(n(215_000));
    let edge = exhausted.prices(stock).unwrap().unwrap();
    assert_eq!(edge.min_per_cy, q(104, 5));
    assert_eq!(edge.max_per_cy, None);
    assert_eq!(edge.minus_one_usd, None);
    assert_eq!(edge.plus_one_usd, Some(q(-104, 5)));
    assert_eq!(exhausted.displaced_usd(block).unwrap(), None);
    assert_eq!(paths(n(215_001)).prices(stock).unwrap(), None);
    let closed = paths(n(1)).prices(n(0)).unwrap().unwrap();
    assert_eq!(closed.max_per_cy, None);
    assert_eq!(closed.minus_one_usd, None);
    assert!(paths(n(0)).prices(stock).is_err());
    assert!(paths(n(1)).prices(n(-1)).is_err());
}

#[test]
fn every_small_allocation_matches_direct_enumeration_including_tied_prices() {
    for costs in [
        [2, 4, 7],
        [7, 4, 2],
        [2, 2, 5],
        [2, 2, 2],
        [-1, 0, 1],
        [3, 1, 4],
    ] {
        for k in 0..=4 {
            for demand in 1..=11 {
                let lp = Network {
                    demand_st: n(demand),
                    own_st_per_cy: n(1),
                    transfer_limit_st: n(3),
                    rival_limit_st: n(2),
                    cost_per_st: costs.map(n),
                };
                let brute = |room: i128| {
                    let mut best = None;
                    for a in 0..=room {
                        for b in 0..=3 {
                            let c = demand - a - b;
                            if (0..=2).contains(&c) {
                                let cost = costs[0] * a + costs[1] * b + costs[2] * c;
                                best = Some(best.map_or(cost, |x: i128| x.min(cost)));
                            }
                        }
                    }
                    best
                };
                let result = lp.prices(n(k)).unwrap();
                assert_eq!(result.map(|p| p.witness.cost_usd), brute(k).map(n));
                if let Some(v) = brute(k) {
                    let p = result.unwrap();
                    assert_eq!(p.plus_one_usd, brute(k + 1).map(|x| n(x - v)));
                    assert_eq!(p.minus_one_usd, brute(k - 1).map(|x| n(x - v)));
                    assert_eq!(p.min_per_cy, n(v - brute(k + 1).unwrap()));
                    assert_eq!(p.max_per_cy, brute(k - 1).map(|x| n(x - v)));
                }
            }
        }
    }
}
