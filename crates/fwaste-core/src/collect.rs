//! Fleet size, truck availability, a truck's economic life and the adjacency screen for removing a route (BD-072,
//! BD-073, BD-075; KA-WST-20, 21, 25, 31 and 83; ADR-ROUTE-02). Plan §46.2 puts these in `fwaste-collect`, which
//! opens at M1. Until then they live here, next to [`crate::route`], so the workspace stays within the seven crates
//! M0 allows.

use crate::ratio::{Ratio, Rounding};
use crate::{CoreError, CoreResult};

/// What a spare percentage is a percentage of (KA-WST-20, ADJ-07). The two readings give different fleets, so the
/// caller names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpareBasis {
    /// The fraction is of every truck owned: `peak / (1 - spare)`.
    OfTotalFleet,
    /// The fraction is of the trucks on route: `peak * (1 + spare)`.
    OfActiveRoutes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FleetSizing {
    pub exact_trucks: Ratio,
    pub required_trucks: i128,
}

pub fn fleet_size_for_spares(
    peak_routes: u64,
    spare_fraction: Ratio,
    basis: SpareBasis,
) -> CoreResult<FleetSizing> {
    if peak_routes == 0 || spare_fraction.is_negative() || spare_fraction >= Ratio::ONE {
        return Err(CoreError::Invalid(
            "peak routes must be positive and the spare fraction in [0, 1)".into(),
        ));
    }
    let peak = Ratio::int(i128::from(peak_routes))?;
    let exact_trucks = match basis {
        SpareBasis::OfTotalFleet => peak.checked_div(Ratio::ONE.checked_sub(spare_fraction)?)?,
        SpareBasis::OfActiveRoutes => peak.checked_mul(Ratio::ONE.checked_add(spare_fraction)?)?,
    };
    Ok(FleetSizing {
        exact_trucks,
        required_trucks: exact_trucks.round(Rounding::Ceiling),
    })
}

/// `P(at least need trucks are available)` when each of `fleet` trucks is available independently with the same
/// probability (KA-WST-21). Trucks that fail together make this optimistic.
pub fn fleet_availability(fleet: u32, need: u32, availability: f64) -> CoreResult<f64> {
    if fleet == 0 || fleet > 10_000 || need > fleet || !(0.0..=1.0).contains(&availability) {
        return Err(CoreError::Invalid(
            "need 1 to 10,000 trucks, no more needed than owned, and availability in [0, 1]".into(),
        ));
    }
    if need == 0 || availability == 1.0 {
        return Ok(1.0);
    }
    if availability == 0.0 {
        return Ok(0.0);
    }
    // Work in logs: (1 - availability)^fleet underflows for a large fleet long before the tail does.
    let (up, down) = (availability.ln(), (1.0 - availability).ln());
    let mut log_choose = 0.0_f64;
    let mut tail = 0.0_f64;
    for k in 0..=fleet {
        if k >= need {
            tail += (log_choose + f64::from(k) * up + f64::from(fleet - k) * down).exp();
        }
        if k < fleet {
            log_choose += f64::from(fleet - k).ln() - f64::from(k + 1).ln();
        }
    }
    Ok(tail.min(1.0))
}

/// What a truck costs to own and run, year by year (KA-WST-31). Years count from 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruckCosts {
    pub purchase_usd: f64,
    /// Resale after `n` years is `purchase * resale_start * resale_keep^n`.
    pub resale_start: f64,
    pub resale_keep: f64,
    /// Upkeep in year `y` is `upkeep_usd + upkeep_growth_usd * (y - 1)`.
    pub upkeep_usd: f64,
    pub upkeep_growth_usd: f64,
    /// Lost service in year `y` is `downtime_usd * (y - 1)^downtime_power`.
    pub downtime_usd: f64,
    pub downtime_power: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EconomicLife {
    pub years: u32,
    pub usd_per_yr: f64,
}

/// The replacement age with the least equivalent annual cost, trying 1 to `longest` years.
pub fn economic_life(
    costs: TruckCosts,
    discount_rate: f64,
    longest: u32,
) -> CoreResult<EconomicLife> {
    let c = costs;
    let amounts = [
        c.purchase_usd,
        c.resale_start,
        c.resale_keep,
        c.upkeep_usd,
        c.upkeep_growth_usd,
        c.downtime_usd,
        c.downtime_power,
    ];
    if amounts.iter().any(|v| !v.is_finite() || *v < 0.0)
        || c.purchase_usd <= 0.0
        || c.resale_start > 1.0
        || c.resale_keep > 1.0
        || !(discount_rate > 0.0 && discount_rate.is_finite())
        || !(1..=100).contains(&longest)
    {
        return Err(CoreError::Invalid(
            "a truck needs a price, resale shares in [0, 1], costs of zero or more, a positive rate and 1 to 100 years"
                .into(),
        ));
    }
    let (mut spent, mut annuity, mut discount) = (c.purchase_usd, 0.0, 1.0);
    let mut resale = c.purchase_usd * c.resale_start;
    let mut best = EconomicLife {
        years: 0,
        usd_per_yr: f64::INFINITY,
    };
    for years in 1..=longest {
        let before = f64::from(years - 1);
        discount /= 1.0 + discount_rate;
        resale *= c.resale_keep;
        // 0^0 is one, which would charge downtime in a year that has none.
        let downtime = if years == 1 {
            0.0
        } else {
            c.downtime_usd * before.powf(c.downtime_power)
        };
        spent += (c.upkeep_usd + c.upkeep_growth_usd * before + downtime) * discount;
        annuity += discount;
        let usd_per_yr = (spent - resale * discount) / annuity;
        if usd_per_yr < best.usd_per_yr {
            best = EconomicLife { years, usd_per_yr };
        }
    }
    Ok(best)
}

/// How much of a removed route's work its neighbors can absorb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlackFlow {
    pub work_h: Ratio,
    pub placed_h: Ratio,
}

impl SlackFlow {
    pub fn places_everything(self) -> bool {
        self.placed_h == self.work_h
    }
}

/// The adjacency screen of ADR-ROUTE-02. Work leaves `removed` and moves between adjacent routes, at most `hops`
/// times when a limit is given; each route keeps up to its own slack. Nothing limits an adjacency itself, so the
/// smallest cut is either the removed work or the slack of every route it can reach, and the maximum flow is the
/// lesser of the two.
pub fn slack_flow(
    work_h: Ratio,
    slack_h: &[Ratio],
    adjacent: &[(usize, usize)],
    removed: usize,
    hops: Option<usize>,
) -> CoreResult<SlackFlow> {
    if work_h.is_negative()
        || removed >= slack_h.len()
        || adjacent
            .iter()
            .any(|&(a, b)| a >= slack_h.len() || b >= slack_h.len())
    {
        return Err(CoreError::Invalid(
            "the removed route and every adjacency must name a known route".into(),
        ));
    }
    let mut neighbors = vec![Vec::new(); slack_h.len()];
    for &(a, b) in adjacent {
        neighbors[a].push(b);
        neighbors[b].push(a);
    }
    let mut reached = vec![false; slack_h.len()];
    reached[removed] = true;
    let mut frontier = vec![removed];
    let mut capacity = Ratio::ZERO;
    let mut hop = 0;
    while !frontier.is_empty() && hops.is_none_or(|limit| hop < limit) {
        let mut next = Vec::new();
        for route in frontier {
            for &n in &neighbors[route] {
                if !reached[n] {
                    reached[n] = true;
                    capacity = capacity.checked_add(slack_h[n].max(Ratio::ZERO))?;
                    next.push(n);
                }
            }
        }
        frontier = next;
        hop += 1;
    }
    Ok(SlackFlow {
        work_h,
        placed_h: work_h.min(capacity),
    })
}

/// Routes a screen would remove: −1 or 0. None of these is a saving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsolidationScreen {
    /// All hours pooled, ignoring where the routes are.
    pub aggregate_delta: i32,
    /// The removed route's work may move only to the two routes next to it.
    pub one_hop_delta: i32,
    /// Work may be handed on around one ring of routes.
    pub ring_flow_delta: i32,
    /// The same, when the routes form two rings that do not touch.
    pub two_islands_delta: i32,
}

/// What is known about removing a route. No variant admits a removal: that takes a `ScheduleWitness` with sequence,
/// times, capacity and hours of service for every affected route (ADR-ROUTE-02), which this screen never builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovalVerdict {
    /// The flow screen already finds no room.
    NoRoom,
    /// The flow screen passes. Nothing has been scheduled.
    ScreenOnly,
    /// No assignment of the work fits the shift once every receiving route also drives the detour, so no schedule
    /// exists.
    ScheduleInfeasible,
}

/// Screen the removal of one route from `routes` equal routes on a ring (KA-WST-25). `detour_min` is extra driving
/// on every route that takes some of the work (KA-WST-83); the flow screen does not see it.
pub fn screen_route_removal(
    routes: usize,
    hours_per_route: Ratio,
    shift_cap_h: Ratio,
    overhead_h: Ratio,
    detour_min: Ratio,
) -> CoreResult<(ConsolidationScreen, RemovalVerdict)> {
    if !(2..=10_000).contains(&routes)
        || hours_per_route <= Ratio::ZERO
        || overhead_h.is_negative()
        || shift_cap_h <= overhead_h
        || detour_min.is_negative()
    {
        return Err(CoreError::Invalid(
            "need 2 to 10,000 routes with positive hours, and a shift longer than its overhead"
                .into(),
        ));
    }
    let usable = shift_cap_h.checked_sub(overhead_h)?;
    let slack = usable.checked_sub(hours_per_route)?;
    let count = |n: usize| -> CoreResult<Ratio> {
        let n = i128::try_from(n).map_err(|_| CoreError::Invalid("too many routes".into()))?;
        Ok(Ratio::int(n)?)
    };
    let delta = |removes: bool| if removes { -1 } else { 0 };
    let on_ring = |n: usize, hops: Option<usize>| -> CoreResult<i32> {
        let ring: Vec<_> = (0..n).map(|i| (i, (i + 1) % n)).collect();
        let flow = slack_flow(hours_per_route, &vec![slack; n], &ring, 0, hops)?;
        Ok(delta(flow.places_everything()))
    };
    let pooled =
        count(routes)?.checked_mul(hours_per_route)? <= count(routes - 1)?.checked_mul(usable)?;
    let screen = ConsolidationScreen {
        aggregate_delta: delta(pooled),
        one_hop_delta: on_ring(routes, Some(1))?,
        ring_flow_delta: on_ring(routes, None)?,
        // The larger island has the most slack, so if it cannot give up a route neither can.
        two_islands_delta: on_ring(routes - routes / 2, None)?,
    };
    if screen.ring_flow_delta == 0 {
        return Ok((screen, RemovalVerdict::NoRoom));
    }
    let room = slack.checked_sub(detour_min.checked_div(Ratio::int(60)?)?)?;
    let most = count(routes - 1)?.checked_mul(room.max(Ratio::ZERO))?;
    let verdict = if most < hours_per_route {
        RemovalVerdict::ScheduleInfeasible
    } else {
        RemovalVerdict::ScreenOnly
    };
    Ok((screen, verdict))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: i128, d: i128) -> Ratio {
        Ratio::new(n, d).unwrap()
    }

    fn ka_25(routes: usize, detour_min: i128) -> (ConsolidationScreen, RemovalVerdict) {
        screen_route_removal(
            routes,
            r(864, 100),
            r(10, 1),
            r(1, 2),
            Ratio::int(detour_min).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn the_same_spare_percentage_buys_a_different_fleet_on_each_basis() {
        let size = |basis| {
            fleet_size_for_spares(50, r(8, 100), basis)
                .unwrap()
                .required_trucks
        };
        assert_eq!(size(SpareBasis::OfTotalFleet), 55);
        assert_eq!(size(SpareBasis::OfActiveRoutes), 54);
        assert!(fleet_size_for_spares(50, Ratio::ONE, SpareBasis::OfTotalFleet).is_err());
    }

    #[test]
    fn availability_sums_the_tail_and_survives_a_large_fleet() {
        // Two trucks at 1/2: both 1/4, at least one 3/4.
        assert!((fleet_availability(2, 2, 0.5).unwrap() - 0.25).abs() < 1e-12);
        assert!((fleet_availability(2, 1, 0.5).unwrap() - 0.75).abs() < 1e-12);
        assert_eq!(fleet_availability(3, 0, 0.0).unwrap(), 1.0);
        assert_eq!(fleet_availability(3, 1, 0.0).unwrap(), 0.0);
        // 0.08^5000 is zero in an f64; the answer is still close to one.
        assert!(fleet_availability(5_000, 4_000, 0.92).unwrap() > 0.999_999);
        assert!(fleet_availability(5, 6, 0.9).is_err());
        assert!(fleet_availability(5, 1, f64::NAN).is_err());
    }

    #[test]
    fn a_truck_is_kept_until_another_year_raises_the_average() {
        let truck = TruckCosts {
            purchase_usd: 100.0,
            resale_start: 0.0,
            resale_keep: 0.0,
            upkeep_usd: 10.0,
            upkeep_growth_usd: 0.0,
            downtime_usd: 0.0,
            downtime_power: 0.0,
        };
        // Nothing gets worse with age, so the longest life is the cheapest.
        assert_eq!(economic_life(truck, 0.07, 15).unwrap().years, 15);
        // One year by hand: the price grown a year, plus upkeep.
        let once = economic_life(truck, 0.07, 1).unwrap();
        assert!((once.usd_per_yr - 117.0).abs() < 1e-9);
        // At almost no interest the averages over 1 to 4 years are 110, 75, 73.33 and 80.
        let worn = TruckCosts {
            upkeep_growth_usd: 30.0,
            ..truck
        };
        let life = economic_life(worn, 1e-9, 15).unwrap();
        assert_eq!(life.years, 3);
        assert!((life.usd_per_yr - 220.0 / 3.0).abs() < 1e-5);
        let broken = TruckCosts {
            resale_keep: 1.1,
            ..truck
        };
        assert!(economic_life(broken, 0.07, 15).is_err());
        assert!(economic_life(truck, 0.0, 15).is_err());
    }

    #[test]
    fn the_flow_stops_at_the_hop_limit_and_at_the_edge_of_an_island() {
        // A line 0-1-2 and a separate route 3. Work of 5 leaves route 1.
        let slack = [r(1, 1), r(9, 1), r(2, 1), r(50, 1)];
        let line = [(0, 1), (1, 2)];
        let placed = |removed, hops| {
            slack_flow(r(5, 1), &slack, &line, removed, hops)
                .unwrap()
                .placed_h
        };
        assert_eq!(placed(1, None), r(3, 1));
        assert_eq!(placed(2, None), r(5, 1));
        assert_eq!(placed(0, Some(1)), r(5, 1));
        assert_eq!(placed(3, None), Ratio::ZERO);
        // A route already over its shift takes nothing and does not reduce what the others take.
        let over = [Ratio::ZERO, r(-4, 1), r(2, 1)];
        let flow = slack_flow(r(5, 1), &over, &line, 0, None).unwrap();
        assert_eq!(flow.placed_h, r(2, 1));
        assert!(slack_flow(r(5, 1), &slack, &[(0, 9)], 1, None).is_err());
    }

    #[test]
    fn the_ring_flow_differs_from_the_pooled_hours_only_where_adjacency_binds() {
        let (screen, verdict) = ka_25(12, 0);
        assert_eq!(
            screen,
            ConsolidationScreen {
                aggregate_delta: -1,
                one_hop_delta: 0,
                ring_flow_delta: -1,
                two_islands_delta: 0,
            }
        );
        // Passing the screen never admits the removal.
        assert_eq!(verdict, RemovalVerdict::ScreenOnly);
        // 24 routes leave twelve on each island, which is enough to give one up.
        assert_eq!(ka_25(24, 0).0.two_islands_delta, -1);
        // Ten receiving routes hold 8.60 h of the 8.64 h; eleven are needed.
        assert_eq!(ka_25(11, 0).1, RemovalVerdict::NoRoom);
        assert_eq!(ka_25(11, 0).0.aggregate_delta, 0);
    }

    #[test]
    fn a_detour_the_screen_cannot_see_makes_every_schedule_infeasible() {
        // Eleven routes have 0.82 h to spare between them, so the detour may cost each about 4.47 minutes.
        assert_eq!(ka_25(12, 4).1, RemovalVerdict::ScreenOnly);
        assert_eq!(ka_25(12, 5).1, RemovalVerdict::ScheduleInfeasible);
        let (screen, verdict) = ka_25(12, 40);
        assert_eq!(screen.ring_flow_delta, -1);
        assert_eq!(verdict, RemovalVerdict::ScheduleInfeasible);
    }
}
