"""A retrospective screen for competing intake demands. Program records remain distinct."""

import sys
from collections import Counter
from decimal import Decimal
from fractions import Fraction
from itertools import combinations
from math import ceil
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import airspace
import intake_flow as flow
from us_assets import meters, require, src

FORMAT = "fwaste-intake-study-v1"
CLAIMS = {
    "export_authorized": False,
    "decision_grade": False,
    "spare_capacity_claim": False,
    "road_access_claim": False,
    "complete_census": False,
    "observed_transfers": False,
}
PAIR_RADIUS = 50
YEARS = tuple(range(2010, 2024))


def peak(reports, end):
    """Largest receipt over five complete consecutive open years, including the baseline year."""
    rows = [reports.get(t) for t in range(end - 4, end + 1)]
    if any(f is None or f["open"] != "Y" or f["annual_t"] is None for f in rows):
        return None
    return max((f["annual_t"] for f in rows), key=Decimal)


def reason(row):
    if row is None:
        return "no_report"
    if row["open"] != "Y":
        return "closed" if row["open"] == "N" else "unknown_status"
    if row["annual_t"] is None:
        return "missing_intake"
    if not Decimal(row["annual_t"]):
        return "zero_intake"
    return "active"


def bridge(old, now):
    """Separate intake surprise from changes to design and earlier reports, using original quantities."""
    step = now["bridge"]
    if step["status"] != "comparable":
        return {"status": step["status"]}
    require(
        old is not None and old["year"] + 1 == now["year"] and old["start"] == now["start"],
        "nonconsecutive intake bridge",
    )
    prior = Fraction(old["balance_t"])
    annual = Fraction(old["annual_t"])
    new = Fraction(now["annual_t"])
    delta = Fraction(now["design"]) - Fraction(old["design"])
    revision = Fraction(now["submitted_t"]) - new - Fraction(old["submitted_t"])
    actual = Fraction(now["balance_t"])
    predicted = prior - annual
    error = new - annual + revision - delta
    require(
        predicted - actual == error
        and all(
            Fraction(step[k]) == v
            for k, v in {
                "prior_t": prior,
                "placed_t": new,
                "carry_t": predicted,
                "error_t": error,
                "revision_t": revision,
                "design_delta_t": delta,
                "change_t": actual - prior,
            }.items()
        ),
        "intake carry does not reconcile",
    )
    return {k: step[k] for k in ("status", "carry_t", "error_t", "revision_t", "design_delta_t", "revised_years")}


def history(series):
    rows = {f["year"]: f for f in series}
    require(len(rows) == len(series) > 0 and rows.keys() <= set(YEARS), "missing or repeated filing")
    out = {}
    for year, f in sorted(rows.items()):
        require(f["annual_t"] is None or Decimal(f["annual_t"]) >= 0, "negative annual intake")
        out[str(year)] = {
            "open": f["open"],
            "annual_t": f["annual_t"],
            "balance_t": f["balance_t"],
            "design_t": f["design"],
            "peak_t": peak(rows, year),
            "ref": f["ref"],
            "change": bridge(rows.get(year - 1), f),
        }
    return out


def observed(row, later, pct):
    """Annual replay. Eligibility sees only the starting report and its trailing four years."""
    annual = Fraction(row["annual_t"])
    target = annual * (100 + pct) / 100
    stock = row["balance_t"]
    maximum = row["peak_t"]
    room = stock is not None and Fraction(stock) >= target
    prior = maximum is not None and Fraction(maximum) >= target
    timed = later is not None and later["annual_t"] is not None
    result = None if not timed else Fraction(later["annual_t"]) >= target
    return {"pace": True, "reserve": room, "peak": room and prior, "observed": result}


def backtest(sites):
    """A missing outcome remains missing. A new filing can change reported stock in either direction."""
    years = {}
    for y in YEARS[:-1]:
        counts, changes = Counter(), Counter()
        tests = {str(p): {k: Counter() for k in flow.MODES} for p in flow.SURGES}
        for site in sites.values():
            rows = site["history"]
            now = rows.get(str(y))
            later = rows.get(str(y + 1))
            counts[reason(now)] += 1
            if now and later:
                shift = later["change"]
                changes[shift["status"]] += 1
                if shift["status"] == "comparable":
                    estimate, actual = Decimal(shift["carry_t"]), Decimal(later["balance_t"])
                    changes["overstated"] += estimate > actual
                    changes["understated"] += estimate < actual
                    changes["missed_negative"] += estimate >= 0 > actual
                    changes["false_negative_balance"] += estimate < 0 <= actual
                    changes["design_change"] += Decimal(shift["design_delta_t"]) != 0
                    changes["net_revision"] += Decimal(shift["revision_t"]) != 0
            if reason(now) != "active":
                continue
            for p in flow.SURGES:
                result = observed(now, later, p)
                for mode in flow.MODES:
                    row = tests[str(p)][mode]
                    eligible = result[mode]
                    key = "screened_in" if eligible else "outside"
                    observed_key = {True: "met", False: "lower", None: "unobserved"}[result["observed"]]
                    row[key + "_" + observed_key] += 1
        require(
            sum(counts.values()) == len(sites)
            and all(sum(c.values()) == counts["active"] for by_p in tests.values() for c in by_p.values()),
            "lost a filing in the historical screen",
        )
        years[str(y)] = {"baselines": counts, "balance": changes, "tests": tests}
    return years


def geography(sites):
    keys = sorted(k for k, record in sites.items() if record["status"] == "active")
    edges = {k: [] for k in keys}
    nearby = []
    for a, b in combinations(keys, 2):
        distance = meters(sites[a]["point"], sites[b]["point"])
        require(distance is not None and distance >= 0, "active site lacks coordinates")
        if distance <= 1000 * max(flow.RADII):
            edges[a].append([distance, b])
            edges[b].append([distance, a])
        if distance <= 250:
            nearby.append([a, b, distance])
    for neighbors in edges.values():
        neighbors.sort()
    return edges, nearby


def study(inventory, filings, pins):
    require(
        filings["national_pin"] == pins["national"]
        and inventory["scope"] == "rcra"
        and filings["ghgrp_warc_sha256"] == src.ghgrp.DIGEST,
        "different inventory or airspace release",
    )
    rows = {r["id"]: r for r in inventory["records"] if r["source"] == "hh" and r["state"] in src.STATES}
    require(rows.keys() == filings["records"].keys(), "different municipal reporters")
    sites = {}
    counts = Counter()
    for hh, filing in sorted(filings["records"].items()):
        record = rows[hh]
        key = hh.removeprefix("hh:")
        require(hh == "hh:" + key and key.isdecimal() and key.isascii() and key not in sites, "invalid HH ID")
        series = history(filing["reports"])
        last = series.get("2023")
        require(
            record["year"] == max(map(int, series))
            and record["name"] == filing["name"]
            and record["state"] == filing["state"],
            "different reporting identity",
        )
        if last is not None:
            require(
                all(record[k] == last[k] for k in ("open", "annual_t"))
                and airspace.fixed(airspace.number(record["design"])) == last["design_t"],
                "different 2023 HH measurements",
            )
        why = reason(last)
        if why == "active" and not record["point"]:
            why = "no_point"
        counts[why] += 1
        sites[key] = dict(
            name=record["name"],
            state=record["state"],
            city=record["city"],
            point=record["point"],
            frs=record["frs"],
            status=why,
            history=series,
            **{k: last[k] if last else None for k in ("balance_t", "annual_t", "peak_t")},
        )
    edges, nearby = geography(sites)
    summary = {
        "records": len(sites),
        "filings": sum(len(s["history"]) for s in sites.values()),
        "status": counts,
        "pairs": sum(1 for k, d in edges.items() for dist, v in d if v > k and dist <= 1000 * PAIR_RADIUS),
        "close_points": nearby,
    }
    return dict(
        format=FORMAT,
        pins=pins,
        known_from=max(inventory["known_from"], filings["known_from"]),
        sites=sites,
        neighbors=edges,
        pair_radius_km=PAIR_RADIUS,
        summary=summary,
        retrospective=backtest(sites),
        **CLAIMS,
    )


def cases(data):
    """Fixed origin frame regardless of the selected receiving screen. Pairs are unordered."""
    for a, rows in sorted(data["neighbors"].items()):
        yield (a,)
        for d, b in rows:
            if a < b and d <= 1000 * PAIR_RADIUS:
                yield (a, b)


def sweep(data, **changes):
    cfg = flow.settings(**changes)
    capacities = {k: flow.limits(data["sites"][k], cfg["days"], cfg["surge"]) for k in data["neighbors"]}
    demands = {
        k: flow.quantity(data["sites"][k]["annual_t"], cfg["days"], cfg["loss"], ceil) for k in data["neighbors"]
    }
    output = []
    for ids in cases(data):
        group = flow.group(data, ids, cfg["radius"])
        rows = {}
        demand = [demands[ids[0]], demands[ids[1]] if len(ids) == 2 else 0]
        for mode in flow.MODES:
            pool = [0, 0, 0]
            for k, d in group.items():
                pool[flow.pool_index(d)] += flow.available(capacities[k], mode)
            result = flow.bounds(demand, pool, cfg["priority"])
            worst = min(
                (
                    flow.without(demand, pool, flow.pool_index(d), flow.available(capacities[k], mode))
                    for k, d in group.items()
                ),
                default=0,
            )
            rows[mode] = [result["missed_kg"], result["overcount_kg"], sum(demand) - worst]
        output.append(dict(origins=list(ids), demand_kg=sum(demand), receivers=len(group), **rows))
    totals = {}
    for size, name in ((1, "singles"), (2, "pairs")):
        batch = [r for r in output if len(r["origins"]) == size]
        totals[name] = {"count": len(batch), "no_neighbor": sum(not r["receivers"] for r in batch)}
        for mode in flow.MODES:
            totals[name][mode] = {
                "covered": sum(r[mode][0] == 0 for r in batch),
                "survives_any_one": sum(r[mode][2] == 0 for r in batch),
                "double_counted": sum(r[mode][1] > 0 for r in batch),
                "false_fit": sum(r[mode][0] == r[mode][1] > 0 for r in batch),
            }
    return {"totals": totals, "rows": output, "settings": cfg}
