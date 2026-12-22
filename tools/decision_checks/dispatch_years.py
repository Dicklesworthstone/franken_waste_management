"""Run paired dispatch years. Select a priority on the earlier year without consulting the later result."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch import YEARS, assets, canonical, load, payload, require, rt, src
import dispatch_fleet as fleet

# First order by modelled storage shortfall in litres, with a fixed tie order.
POLICIES = fleet.POLICIES
METRICS = ("deficit", "trips", "hauled", "treated", "held", "service_usd", "uncontained_kg", "duty_min",
           "queue_min", "road_m", "conflicts", "eligible", "partial", "empty")
YARD = dict(fleet=3, unload=75, loads=8)


def trials(scope, p):
    if scope == "reserve":
        yield "open", p, False
        yield "reserve", dict(p, booking="reserve"), False
        yield "slot", dict(p, loads=p["loads"]+1), False
        yield "both", dict(p, booking="reserve", loads=p["loads"]+1), False
        return
    if scope == "yard":
        yield "yard", p, False
        yield "bay", dict(p, bays=p["bays"]+1), False
        yield "slot", dict(p, loads=p["loads"]+1), False
        yield "both", dict(p, bays=p["bays"]+1, loads=p["loads"]+1), False
        return
    yield "pressure", p, False
    for label, changes, separate in fleet.variants(p):
        if label in POLICIES or scope == "service" and label in {
                "dedicated", "no_haul", "extra_truck", "extra_bay", "extra_slot", "no_outage"}:
            yield label, changes, separate


def years(data, key, scope):
    config = {"common": dict(gauge="common"), "yard": YARD, "service": {}, "reserve": dict(fleet=2)}[scope]
    result = {}
    for year in YEARS:
        p = fleet.settings(config)
        sites, weather, wet = fleet.inputs(data, key, year, p)
        p["start"] = wet
        cases = {}
        for label, changed, separate in trials(scope, p):
            r = fleet.season(sites, weather, data["response"]["coefficients"], changed, dedicated=separate)
            cases[label] = dict({k: r[k] for k in METRICS}, delayed=r["delayed"],
                                by_site=[s["deficit"] for s in r["sites"]])
        result[year] = dict(cases=cases, gauges=[s["station"] for s in sites], start=wet)
    return result


def litres(case):
    return int(case["deficit"]*1000+.5)


def winner(cases):
    return min(POLICIES, key=lambda label: litres(cases[label]))


def comparison(rows, year, baseline, alternative):
    counts = Counter()
    for pair in rows.values():
        base = litres(pair[year]["cases"][baseline])
        other = litres(pair[year]["cases"][alternative])
        counts["improved" if other < base else "worse" if other > base else "equal"] += 1
        counts["cleared"] += base > 0 == other
        counts["introduced"] += other > 0 == base
        counts["both_short"] += other > 0 and base > 0
    return {k: counts[k] for k in ("improved", "equal", "worse", "cleared", "introduced", "both_short")}


def transfer(rows):
    choices, ties, outcomes = Counter(), Counter(), Counter()
    for pair in rows.values():
        earlier, later = (pair[y]["cases"] for y in YEARS)
        pick = winner(earlier)
        choices[pick] += 1
        for year, cases in zip(YEARS, (earlier, later), strict=True):
            ties[year] += sum(litres(cases[k]) == litres(cases[winner(cases)]) for k in POLICIES) > 1
        fixed = litres(later[POLICIES[0]])
        actual = litres(later[pick])
        best = litres(later[winner(later)])
        outcomes["better" if actual < fixed else "worse" if actual > fixed else "equal"] += 1
        outcomes["off_best"] += actual > best
        outcomes["avoidable_shortfall"] += actual > 0 == best
        outcomes["picked_shortfall"] += actual > 0
        outcomes["fixed_shortfall"] += fixed > 0
        outcomes["best_shortfall"] += best > 0
    return dict(selected={k: choices[k] for k in POLICIES}, multiple_best=dict(ties),
                **{k: outcomes[k] for k in ("better", "worse", "equal", "off_best", "avoidable_shortfall",
                                           "picked_shortfall", "fixed_shortfall", "best_shortfall")})


def summarize(rows, scope):
    require(rows, "empty dispatch study selection")
    baseline = {"yard": "yard", "reserve": "open"}.get(scope, "pressure")
    names = list(next(iter(rows.values()))[YEARS[0]]["cases"])
    result = dict(groups=len(rows), cases=len(rows)*len(names)*len(YEARS),
                  gauge_changes=sum(pair[YEARS[0]]["gauges"] != pair[YEARS[1]]["gauges"] for pair in rows.values()))
    for y in YEARS:
        result[y] = dict(shortfall=sum(litres(row[y]["cases"][baseline]) > 0 for row in rows.values()),
                         simultaneous=sum(row[y]["cases"][baseline]["conflicts"] > 0 for row in rows.values()),
                         comparisons={k: comparison(rows, y, baseline, k) for k in names if k != baseline})
    if scope in ("service", "common"):
        result["transfer"] = transfer(rows)
    if scope == "common":
        require(not result["gauge_changes"], "different gauges in a fixed-gauge comparison")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--scope", choices=("service", "common", "yard", "reserve"), required=True)
    parser.add_argument("--id", help="limit the comparison to a single anchor")
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    model = fleet.model_pin()
    keys = [k for k, g in sorted(data["groups"].items()) if args.scope != "common"
            or all(data["records"][m]["common"] for m in g["members"])]
    require(len(keys) == data["summary"]["common" if args.scope == "common" else "groups"],
            "different dispatch cohort")
    if args.id is not None:
        if args.id not in keys:
            raise payload.Refusal(253, 5, "missing dispatch comparison",
                                  "Choose a listed group with complete gauges for this comparison.")
        keys = [args.id]
    rows = {}
    for i, k in enumerate(keys, 1):
        rows[k] = years(data, k, args.scope)
        if i % 25 == 0:
            print(i, "of", len(keys), "groups replayed", file=sys.stderr, flush=True)
    require(fleet.model_pin() == model, "model changed during replay")
    info = dict(study=args.pin, scope=args.scope, model=model, summary=summarize(rows, args.scope),
                calibrated=False, decision_grade=False, export_authorized=False)
    raw = canonical(dict(info, results=rows))
    require(len(raw) <= assets.LIMIT, "oversized dispatch comparison")
    assets.private(args.out, raw)
    return dict(info, sha256=rt.digest(raw))


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
