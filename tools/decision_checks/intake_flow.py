"""Two simultaneous intake interruptions. Integer kg, rounded metres, no road or spare-capacity claim."""

from bisect import bisect_left
from fractions import Fraction
from math import ceil, floor

from us_assets import require

DAYS = (7, 30, 90, 365)
RADII = (25, 50, 100, 150)
SHARES = (25, 50, 100)
SURGES = (10, 25, 50, 100)
MODES = ("pace", "reserve", "peak")
POLICIES = ("proportional", "first", "second")
DEFAULT = {"days": 30, "radius": 50, "loss": 100, "surge": 25, "mode": "reserve", "priority": "proportional"}


def rules():
    return {"days": DAYS, "radius": RADII, "loss": SHARES, "surge": SURGES, "mode": MODES, "priority": POLICIES}


def settings(**changes):
    chosen = DEFAULT | changes
    require(
        chosen.keys() == DEFAULT.keys()
        and all(type(chosen[k]) is type(v[0]) and chosen[k] in v for k, v in rules().items()),
        "unsupported intake setting",
    )
    return chosen


def quantity(annual, days, pct, rounding):
    return rounding(Fraction(annual) * 1000 * days * pct / 36500)


def limits(row, days, surge):
    """Separate caps. Reserve normal receipts for all 365 days, even for a one-week disruption."""
    annual = Fraction(row["annual_t"])
    require(annual > 0, "nonpositive receiving pace")
    pace = quantity(annual, days, surge, floor)
    reserve = None if row["balance_t"] is None else max(0, floor((Fraction(row["balance_t"]) - annual) * 1000))
    peak = None if row["peak_t"] is None else quantity(max(0, Fraction(row["peak_t"]) - annual), days, 100, floor)
    return {"pace": pace, "reserve": reserve, "peak": peak}


def available(caps, mode):
    require(mode in MODES, "unknown receiving assumption")
    use = MODES[: MODES.index(mode) + 1]
    return min(caps[k] or 0 for k in use)


def bounds(demand, pools, priority):
    """All four cuts, then choose a feasible share of the maximum flow. A tie favours the first ID."""
    a, b = demand
    left, right, common = pools
    require(
        priority in POLICIES and all(type(n) is int and n >= 0 for n in (*demand, *pools)), "invalid intake cut"
    )
    cuts = {
        "demand": a + b,
        "first": b + left + common,
        "second": a + right + common,
        "combined": left + right + common,
    }
    moved = min(cuts.values())
    lo = max(0, moved - b, moved - right - common)
    hi = min(a, left + common, moved)
    require(lo <= hi, "empty shared allocation")
    target = (2 * moved * a + a + b) // (2 * (a + b)) if a + b else 0
    x = {"first": hi, "second": lo, "proportional": max(lo, min(hi, target))}[priority]
    apart = min(a, left + common) + min(b, right + common)
    return {
        "demand_kg": list(demand),
        "pools_kg": list(pools),
        "cuts_kg": cuts,
        "moved_kg": moved,
        "missed_kg": a + b - moved,
        "apart_kg": apart,
        "overcount_kg": apart - moved,
        "first_range_kg": [lo, hi],
        "quota_kg": [x, moved - x],
    }


def allocate(quota, receivers):
    """Minimize kg·m at the chosen split. Solve A first, then augment B along shortest residual paths.

    With two origins a simple path to a free slot is either direct or replaces some A at a shared
    receiver and moves the displaced A to a free slot. Ties prefer direct, then the smaller ID.
    """
    keys = sorted(receivers)
    free = {k: receivers[k]["accepted_kg"] for k in keys}
    flow = {k: [0, 0] for k in keys}
    dist = {k: receivers[k]["distance_m"] for k in keys}
    residual = list(quota)
    changes = []
    for i in range(2):
        while residual[i]:
            choices = [
                min(((dist[k][i], 0, k, "") for k in keys if free[k] and dist[k][i] is not None), default=None)
            ]
            if i == 1:
                alt = min(((dist[k][0], k) for k in keys if free[k] and dist[k][0] is not None), default=None)
                swap = min(
                    ((dist[k][1] - dist[k][0], k) for k in keys if flow[k][0] and dist[k][1] is not None),
                    default=None,
                )
                if swap and alt and swap[1] != alt[1]:
                    choices.append((swap[0] + alt[0], 1, swap[1], alt[1]))
            route = min((c for c in choices if c is not None), default=None)
            require(route is not None, "intake maximum lacks a flow witness")
            cost, via, dest, replace = route
            amount = min(residual[i], free[replace or dest])
            if via:
                amount = min(amount, flow[dest][0])
                flow[dest][0] -= amount
                flow[replace][0] += amount
            free[replace or dest] -= amount
            flow[dest][i] += amount
            residual[i] -= amount
            changes.append(
                {"origin": i, "receiver": dest, "reassign_to": replace or None, "kg": amount, "delta_m": cost}
            )
    return flow, changes


def certify(quotas, receivers, flow):
    """A feasible flow plus no cheaper residual cycle certifies this split's minimum distance.

    Collapse each receiver into arcs between its users, including unused space as a third user
    with zero price. Any strictly cheaper allocation would give a negative two- or three-cycle.
    """
    require(flow.keys() == receivers.keys(), "missing receiving record")
    totals, cost, arcs = [0, 0], 0, {}
    for k, (a, b) in flow.items():
        cap, d = receivers[k]["accepted_kg"], receivers[k]["distance_m"]
        require(all(type(v) is int and v >= 0 for v in (a, b, cap)) and a + b <= cap, "receiving limit exceeded")
        prices = [*d, 0]
        for i, amount in enumerate((a, b, cap - a - b)):
            if not amount:
                continue
            require(prices[i] is not None, "flow outside distance screen")
            if i < 2:
                totals[i] += amount
                cost += prices[i] * amount
            for j, p in enumerate(prices):
                if p is not None and i != j:
                    delta = p - prices[i]
                    arcs[i, j] = min(delta, arcs.get((i, j), delta))
    require(totals == list(quotas), "wrong delivered totals")
    for loop in ((0, 1), (1, 2), (2, 0), (0, 1, 2), (0, 2, 1)):
        edges = list(zip(loop, loop[1:] + loop[:1]))
        require(not all(e in arcs for e in edges) or sum(arcs[e] for e in edges) >= 0, "shorter exchange exists")
    return cost


def neighbors(data, key, radius):
    rows = data["neighbors"][key]
    stop = bisect_left(rows, [radius * 1000 + 1])
    return {k: d for d, k in rows[:stop]}


def group(data, origins, radius):
    require(
        isinstance(origins, (list, tuple))
        and len(origins) in (1, 2)
        and all(isinstance(k, str) and k in data["neighbors"] for k in origins)
        and len(set(origins)) == len(origins),
        "choose one or two different open, located 2023 reporters with intake",
    )
    screens = [neighbors(data, key, radius) for key in origins]
    if len(screens) == 1:
        screens.append({})
    return {
        k: [s.get(k) for s in screens] for k in sorted((screens[0].keys() | screens[1].keys()) - set(origins))
    }


def pool_index(d):
    return 0 if d[1] is None else 1 if d[0] is None else 2


def without(demand, pools, idx, amount):
    """Recompute the binding cut if one of the remaining destinations declines."""
    a, b = demand
    left, right, common = pools
    return min(
        a + b,
        b + left + common - (amount if idx != 1 else 0),
        a + right + common - (amount if idx != 0 else 0),
        left + right + common - amount,
    )


def compare(data, origins, *, excluded=(), **changes):
    cfg = settings(**changes)
    edges = group(data, origins, cfg["radius"])
    require(
        isinstance(excluded, (tuple, list))
        and all(type(k) is str and k in edges for k in excluded)
        and len(set(excluded)) == len(excluded),
        "unknown or repeated receiver exclusion",
    )
    sites = data["sites"]
    demand = [quantity(sites[k]["annual_t"], cfg["days"], cfg["loss"], ceil) for k in origins]
    if len(demand) == 1:
        demand.append(0)
    pools = {name: [0, 0, 0] for name in MODES}
    rows = {}
    for k, d in edges.items():
        idx = pool_index(d)
        caps = limits(sites[k], cfg["days"], cfg["surge"])
        if k not in excluded:
            for name in MODES:
                pools[name][idx] += available(caps, name)
        rows[k] = {
            "distance_m": d,
            "limits_kg": caps,
            "excluded": k in excluded,
            "accepted_kg": 0 if k in excluded else available(caps, cfg["mode"]),
        }
    results = {name: bounds(demand, pool, cfg["priority"]) for name, pool in pools.items()}
    quotas = results[cfg["mode"]]["quota_kg"]
    for r in rows.values():
        r["loss_if_removed_kg"] = sum(quotas) - without(
            demand, pools[cfg["mode"]], pool_index(r["distance_m"]), r["accepted_kg"]
        )
    flow, changes = allocate(quotas, rows)
    cost = certify(quotas, rows, flow)
    require(cost == sum(step["delta_m"] * step["kg"] for step in changes), "exchange costs do not reconcile")
    return {
        "origins": list(origins),
        "settings": cfg,
        "tests": results,
        "receivers": rows,
        "allocation_kg": flow,
        "kg_m": str(cost),
        "steps": changes,
    }
