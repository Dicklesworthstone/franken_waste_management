"""Reconcile every intake interruption on an intact private atlas. No operator or network inputs."""

import argparse
import sys
from collections import Counter
from decimal import Decimal, localcontext
from hashlib import sha256
from itertools import combinations, product
from math import ceil, floor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as atlas
import capacity_data
import intake
import intake_flow
import truck_ledger
from us_assets import canonical, meters, payload, require, src


def check_rows(data):
    """Recover positive baselines, peak witnesses, later quantities and all edges without the producer's index."""
    active = []
    rows = data["sites"]
    observed = Counter()
    for k, site in sorted(rows.items()):
        reports = site["history"]

        def eligible(f):
            return f and f["open"] == "Y" and f["annual_t"] is not None

        for year, start in reports.items():
            window = [reports.get(str(int(year) - i)) for i in range(5)]
            maximum = max(Decimal(f["annual_t"]) for f in window) if all(map(eligible, window)) else None
            require(
                maximum == (None if start["peak_t"] is None else Decimal(start["peak_t"])), "peak changed at " + k
            )
            if not eligible(start) or Decimal(start["annual_t"]) <= 0:
                continue
            if year == "2023":
                require(
                    site["point"]
                    and (site["annual_t"], site["balance_t"], site["peak_t"])
                    == (start["annual_t"], start["balance_t"], start["peak_t"]),
                    "wrong 2023 starting row",
                )
                active.append(k)
                continue
            following = reports.get(str(int(year) + 1))
            future = following and following["annual_t"]
            for pct in (10, 25, 50, 100):
                target = Decimal(start["annual_t"]) * (100 + pct)
                stock = start["balance_t"] is not None and Decimal(start["balance_t"]) * 100 >= target
                prior = maximum is not None and maximum * 100 >= target
                outcome = (
                    "unobserved" if future is None else "met" if Decimal(future) * 100 >= target else "lower"
                )
                for mode, admitted in (("pace", True), ("reserve", stock), ("peak", prior and stock)):
                    observed[year, str(pct), mode, ("screened_in_" if admitted else "outside_") + outcome] += 1
    stored = {
        (year, pct, mode, name): n
        for year, entry in data["retrospective"].items()
        for pct, group in entry["tests"].items()
        for mode, cells in group.items()
        for name, n in cells.items()
    }
    require(
        observed == stored and active == sorted(data["neighbors"]), "different filing eligibility or later result"
    )
    distances = {k: {} for k in active}
    origins = [(i,) for i in active]
    for i, j in combinations(active, 2):
        d = meters(rows[i]["point"], rows[j]["point"])
        if d <= 150000:
            distances[i][j] = distances[j][i] = d
        if d <= 50000:
            origins.append((i, j))
    require(
        all(sorted([n, j] for j, n in v.items()) == data["neighbors"][k] for k, v in distances.items()),
        "different program neighbors",
    )
    return origins, distances


def frame(data, radius):
    singles = {k: {j for n, j in edges if n <= radius * 1000} for k, edges in data["neighbors"].items()}
    result = {}
    for k, choices in singles.items():
        result[(k,)] = (choices, set(), set())
        for d, j in data["neighbors"][k]:
            if k < j and d <= 50000:
                a, b = choices - {j}, singles[j] - {k}
                result[(k, j)] = (a - b, b - a, a & b)
    return result


def quantities(site, days, loss, surge):
    annual = Decimal(site["annual_t"])
    demand = ceil(annual * days * loss * 10 / 365)
    margin = max(0, floor((Decimal(site["balance_t"] or "0") - annual) * 1000))
    fastest = max(0, floor((Decimal(site["peak_t"] or "0") - annual) * 1000 * days / 365))
    supply = floor(annual * days * surge * 10 / 365)
    return demand, {"pace": supply, "reserve": min(supply, margin), "peak": min(supply, margin, fastest)}


def direct(demand, pool):
    """First exhaust exclusive receivers then share the remainder. Remove the biggest in each group in turn."""
    a, b = demand
    left, right, shared = (sum(group) for group in pool)

    def gap(x, y, z):
        return max(0, max(0, a - x) + max(0, b - y) - z)

    missing = gap(left, right, shared)
    worst = max(
        gap(left - max(pool[0], default=0), right, shared),
        gap(left, right - max(pool[1], default=0), shared),
        gap(left, right, shared - max(pool[2], default=0)),
    )
    return [missing, missing - max(0, a - left - shared) - max(0, b - right - shared), worst]


def check_plan(data, ids, mode, priority, radius, summary, counts):
    opts = {"radius": radius, "mode": mode, "priority": priority}
    plan = intake_flow.compare(data, ids, **opts)
    totals = plan["tests"][mode]
    rows = plan["receivers"]
    loads = {k: [0, 0] for k in rows}
    for step in plan["steps"]:
        k, amount, origin = step["receiver"], step["kg"], step["origin"]
        require(amount > 0, "empty step")
        if step["reassign_to"]:
            loads[k][0] -= amount
            loads[step["reassign_to"]][0] += amount
            counts["exchanges"] += 1
        loads[k][origin] += amount
        require(min(loads[k]) >= 0, "negative interim quantity")
    require(
        loads == plan["allocation_kg"]
        and [sum(v[i] for v in loads.values()) for i in (0, 1)] == totals["quota_kg"]
        and all(sum(v) <= rows[k]["accepted_kg"] for k, v in loads.items()),
        "unreconciled receiving load",
    )
    missed, over, worst = summary
    require(
        missed == totals["missed_kg"]
        and over == totals["overcount_kg"]
        and worst == missed + max((v["loss_if_removed_kg"] for v in rows.values()), default=0),
        "wrong loss after removal",
    )
    if mode == "reserve" and priority == "proportional":
        for k, v in rows.items():
            if v["loss_if_removed_kg"]:
                alt = intake_flow.compare(data, ids, excluded=[k], **opts)
                require(
                    alt["tests"][mode]["missed_kg"] == missed + v["loss_if_removed_kg"],
                    "wrong receiver loss at " + k,
                )
                counts["withdrawals"] += 1
    counts["plans"] += 1
    counts["steps"] += len(plan["steps"])


def check_all(data, full):
    counts = Counter()
    observations, distances = check_rows(data)
    require(len(observations) == 1746 and len(distances) == 916, "unexpected reference population")
    fingerprint = sha256()
    for r in (25, 50, 100, 150):
        groups = frame(data, r)
        require(set(observations) == groups.keys(), "origin pairs changed with receiving radius")
        configs = product((7, 30, 90, 365), (25, 50, 100), (10, 25, 50, 100)) if full else [(30, 100, 25)]
        for days, loss, surge in configs:
            caps = {k: quantities(data["sites"][k], days, loss, surge) for k in distances}
            sweep = intake.sweep(data, radius=r, days=days, loss=loss, surge=surge)
            fingerprint.update(canonical(sweep))
            seen = set()
            for row in sweep["rows"]:
                ids = tuple(row["origins"])
                require(ids in groups and ids not in seen, "foreign or repeated interruption")
                seen.add(ids)
                demand = [caps[k][0] for k in ids] + [0] * (2 - len(ids))
                require(
                    sum(demand) == row["demand_kg"] and sum(map(len, groups[ids])) == row["receivers"],
                    "wrong demand or count",
                )
                for mode in ("pace", "reserve", "peak"):
                    expected = direct(demand, [[caps[k][1][mode] for k in g] for g in groups[ids]])
                    require(row[mode] == expected, "different joint cut for " + ",".join(ids))
                    counts["mode_cases"] += 1
                    if (days, loss, surge) == (30, 100, 25):
                        for policy in ("proportional", "first", "second")[: 1 if len(ids) == 1 else 3]:
                            check_plan(data, ids, mode, policy, r, expected, counts)
            require(seen == groups.keys(), "missing interruption")
            counts["settings"] += 1
    return {
        "counts": counts,
        "sweep_sha256": fingerprint.hexdigest(),
        "trucks": truck_ledger.run(data, observations, full),
    }


def run(opts):
    before = atlas.verify(opts.root, opts.expect)
    folder = opts.root / "releases" / opts.expect
    studies = capacity_data.replay(
        folder, before["views"], max(v["known_from"] for v in before["views"].values())
    )
    if not opts.before_install:
        capacity_data.validate(studies, before["views"])
    else:
        require(not set(capacity_data.NAMES) & before["views"].keys(), "use the installed edition check")
    with localcontext() as ctx:
        ctx.prec = 60
        result = check_all(studies["intake"], opts.full)
    require(atlas.verify(opts.root, opts.expect) == before, "atlas changed during the replay")
    return dict(
        **result,
        release=opts.expect,
        study_pins={k: capacity_data.pin(v) for k, v in studies.items()},
        edition=before["edition"],
        embedded_studies_checked=not opts.before_install,
        decision_grade=False,
        export_authorized=False,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--expect", required=True)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--full", action="store_true", help="include all 192 scenario screens")
    parser.add_argument(
        "--before-install",
        action="store_true",
        help="test against a verified earlier edition without these views",
    )
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(parser.parse_args()))))
