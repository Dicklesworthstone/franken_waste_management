"""Hold daily depth fixed and compare the drainage layer with measured hours or uniform rain at one point."""
import argparse
from collections import Counter
from math import isclose
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hourly
import hourly_model
import storm_drainage as drain
from hourly import YEARS, assets, canonical, payload, require, rt, src

FORMAT = "fwaste-hourly-drainage-v1"
OUTAGES = ("none", "outlet", "pump")
TIMING = ("uniform", "measured")
# storm_case.drainage uses increasing rows to the south. These are east and north distances in metres.
MOVES = dict(center=(0, 0), west=(-100, 0), east=(100, 0), north=(0, 100), south=(0, -100))
CLAIMS = {**hourly.CLAIMS, **drain.EXCLUSIONS, "shared_fleet": False, "probability_model": False}


def method():
    names = ("hourly_drainage.py", "storm_drainage.py", "storm_drainage.js")
    sources = {name: rt.digest(Path(__file__).with_name(name).read_bytes()) for name in names}
    return rt.digest(canonical(dict(model=hourly_model.pin(), sources=sources)))


def supported(data, year):
    """A point needs its own complete gauge. A neighbor without a gauge makes no difference here."""
    return sorted(k for k, links in data["links"].items() if links[year]["eligible"])


def coverage(data, year):
    members = {i for key, status in data["support"][year].items() if status == "complete"
               for i in data["groups"][key]["members"]}
    points = supported(data, year)
    gauges = {data["links"][i][year]["eligible"][0][0] for i in points}
    require(len(points) == data["summary"][year]["linked"] and members.issubset(points),
            "different point coverage")
    return dict(points=len(points), gauges=len(gauges), complete_group_points=sorted(members))


def forcing(data, key, year, position="center"):
    if year not in YEARS or key not in data["links"] or not data["links"][key][year]["eligible"]:
        raise payload.Refusal(253, 5, "no complete hourly gauge for this point and year",
                              "Choose a point and year with a complete station within 25 km.")
    name, distance = data["links"][key][year]["eligible"][0]
    station = data["catalog"][name]
    info = station["years"][year]
    amounts, hours = hourly_model.climate(info, year)
    wet = max(range(len(amounts)-2), key=lambda i: sum(amounts[i:i+3]))
    original = data["records"][key]["cell"]
    areas = original["offsets_m2"]
    require(position in MOVES and type(original["cell_m2"]) is int and original["cell_m2"] == 225**2
            and type(original["upslope_m2"]) is int and len(areas) == len(MOVES)
            and all(type(v) is int and 0 <= v <= (65**2-81)*625 and v % 625 == 0 for v in areas)
            and areas[0] == original["upslope_m2"], "invalid drainage catchments")
    # Only area and contributing area enter the calculation. Do not export the center
    # elevation or interior sink count of the original placement as if those moved too.
    site = dict(cell_m2=original["cell_m2"], upslope_m2=dict(zip(MOVES, areas, strict=True))[position])
    inputs = dict(id=key, year=year, position=position, station=name, gauge_m=distance, offset=station["offset"], cell=site,
                  hundredths=info["total"], wettest=wet, start=min(wet, len(amounts)-hourly_model.DAYS))
    return inputs, [n*hourly_model.MM for n in amounts], hours


def simulate(inputs, rain, hours, coeff, k, outage, trace=False):
    """The existing fixed haul slots apply here, with no shared reservations or travel times."""
    drain.check_k(k)
    require(k in drain.CONDUCTIVITY and outage in OUTAGES, "unsupported drainage assumption")
    p = drain.case.options(dict(thermal=False, trucks=2, outage=outage, start=inputs["start"], days=hourly_model.DAYS))
    require(0 <= p["start"] <= len(rain)-p["days"], "outage crosses year end")
    terrain = inputs["cell"]
    layer = drain.Drain(terrain["cell_m2"], k, drain.GEOMETRY, trace)
    clock = [] if trace else None
    service = next(drain.case.sequence(rain, None, terrain, coeff, p, drain=layer, hourly=hours, hour_log=clock))
    service.pop("rows")
    stats = layer.summary()
    require(layer.hours == 24*len(rain) and abs(stats["delivery"]-service["pumped"]-service["sump"]) < 1e-6
            and abs(stats["outside"]-service["deficit"]) < 1e-6
            and stats["first_excess"] == service["first"]
            and (stats["hours_at_mark"] > 0) == (stats["first_mark"] is not None)
            and (stats["max_height"] >= drain.MARK-1e-12) == (stats["hours_at_mark"] > 0),
            "inconsistent layer and service ledgers")
    result = dict(layer=stats, service=service)
    if trace:
        require(len(layer.samples) == len(clock) == layer.hours, "incomplete drainage trace")
        result.update(hours=layer.samples, service_hours=clock)
    return result


def pair(inputs, rain, hours, coeff, k, outage, trace=False):
    a = simulate(inputs, rain, None, coeff, k, outage, trace)
    b = simulate(inputs, rain, hours, coeff, k, outage, trace)
    # The slow store can carry some of a December storm into January. Include it in the comparison.
    for field in ("input", "input_kg", "rain", "runon"):
        require(isclose(a["service"][field], b["service"][field], abs_tol=1e-8, rel_tol=1e-10),
                "different input to paired drainage runs")
    require(isclose(a["layer"]["inflow"] + a["service"]["slow"], b["layer"]["inflow"] + b["service"]["slow"],
                    abs_tol=1e-6, rel_tol=1e-10), "changed slow-path input")
    return dict(k=k, outage=outage, uniform=a, measured=b)


def contrast(a, b):
    """Take B relative to A. Count mark and excess separately, before any display rounding."""
    totals = Counter(pairs=1, trips_changed=int(a["service"]["trips"] != b["service"]["trips"]))
    for label, field, tolerance in (("marked", "hours_at_mark", 0), ("excess", "outside", 1e-9)):
        left, right = a["layer"][field] > tolerance, b["layer"][field] > tolerance
        for suffix, values in (("neither", (False, False)), ("both", (True, True)),
                               ("first_only", (True, False)), ("second_only", (False, True))):
            totals[label+"_"+suffix] = int((left, right) == values)
    delta = b["layer"]["hours_at_mark"]-a["layer"]["hours_at_mark"]
    totals.update(longer=int(delta > 0), shorter=int(delta < 0), equal_duration=int(delta == 0))
    return totals


def summarize(rows):
    timing, interruptions = {}, {}
    for row in rows:
        runs = {(c["k"], c["outage"]): c for c in row["scenarios"]}
        require(len(runs) == len(row["scenarios"]) == len(OUTAGES)*len(drain.CONDUCTIVITY),
                "repeated or incomplete point experiment")
        for k in drain.CONDUCTIVITY:
            for outage in OUTAGES:
                result = runs[k, outage]
                group = f"{k:g}-{outage}"
                timing.setdefault(group, Counter()).update(contrast(result["uniform"], result["measured"]))
                if outage != "none":
                    for mode in TIMING:
                        interruptions.setdefault(group+"-"+mode, Counter()).update(
                            contrast(runs[k, "none"][mode], result[mode]))
    return dict(timing=timing, interruptions=interruptions)


def population(data):
    rows, counts = [], {}
    for position in MOVES:
        group = []
        for year in YEARS:
            for key in supported(data, year):
                inputs, rain, hours = forcing(data, key, year, position)
                scenarios = [pair(inputs, rain, hours, data["response"]["coefficients"], k, outage)
                             for k in drain.CONDUCTIVITY for outage in OUTAGES]
                group.append(dict(inputs=inputs, scenarios=scenarios))
        counts[position] = summarize(group)
        rows.extend(group)
    if not rows:
        raise payload.Refusal(253, 5, "no eligible station years", "Inspect hourly gauge coverage.")
    return dict(rows=rows, counts=counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--expect-method")
    parser.add_argument("--out", type=Path, required=True)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("population", help="each matched point-year at five placements, all service and layer hypotheses")
    one = actions.add_parser("point", help="one paired comparison with hour-by-hour drainage and service")
    one.add_argument("--id", required=True)
    one.add_argument("--year", required=True, choices=YEARS)
    one.add_argument("--position", choices=MOVES, default="center", help="shift the square 100 m, keeping its gauge")
    one.add_argument("--k", type=float, choices=drain.CONDUCTIVITY,
                     help="required assumed conductivity in m/s, never inferred from the point")
    one.add_argument("--outage", choices=OUTAGES, required=True)
    args = parser.parse_args()
    before = method()
    if args.expect_method is not None and args.expect_method != before:
        raise payload.Refusal(530, 8, "different drainage calculation", "Use the recorded method and study.")
    data = hourly.load(args.study, args.pin, args.as_of)
    meta = dict(format=FORMAT, study=args.pin, method=before, receipt=data["receipt"], known_from=data["known_from"],
                geometry=drain.GEOMETRY, mark_m=drain.MARK, local_defaults=drain.case.DEFAULT, east_north_m=MOVES,
                coverage={y: coverage(data, y) for y in YEARS}, action=args.action, **CLAIMS)
    if args.action == "population":
        result = population(data)
        facts = dict(point_years=sum(row["points"] for row in meta["coverage"].values()),
                     placements=len(result["rows"]), annual_runs=sum(len(r["scenarios"])*2 for r in result["rows"]))
    else:
        inputs, rain, hours = forcing(data, args.id, args.year, args.position)
        result = dict(inputs=inputs, **pair(inputs, rain, hours, data["response"]["coefficients"],
                                          args.k, args.outage, trace=True))
        facts = dict(id=args.id, year=args.year, position=args.position, k=args.k, outage=args.outage, annual_runs=2)
    require(before == method(), "drainage method changed during replay")
    raw = canonical(dict(meta, **result))
    require(len(raw) <= assets.LIMIT, "oversized point drainage report")
    assets.private(args.out, raw)
    return dict(study=args.pin, method=before, pin=rt.digest(raw), **facts, **CLAIMS)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
