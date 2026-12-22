"""Audit all paired calendars and separate changes in opening inventory, service and reported shortfall."""
import argparse
from collections import Counter
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_continuity as span
from dispatch import assets, canonical, load, payload, require, src
from dispatch_book import close


def signed(x):
    return "lower" if x < 0 else "higher" if x > 0 else "same"


def finite(x):
    return type(x) in (int, float) and math.isfinite(x) and x >= 0


def check_result(pair, thermal):
    cells = pair["opening"]
    require(len(cells) == 3 and all(set(s) == set(span.STOCK) and all(map(finite, s.values())) and
            close(s["held"], sum(s[name] for name in ("fast", "slow", "snow_m3", "tank", "sump"))) and
            (thermal or s["snow_m3"] == 0) for s in cells), "invalid New Year opening")
    for name in ("reset", "continued"):
        r = pair[name]
        for inflow, sinks, end in [("input", span.WATER, "held"), ("input_kg", span.TRACER, "residual_kg")]:
            opening = 0 if name == "reset" else sum(s[end] for s in cells)
            require(close(opening+r[inflow], sum(r[k] for k in sinks)+r[end]), "calendar balance mismatch")
        require(set(r) == {*span.FLOWS, "held", "residual_kg", "prior_calls", "point_l", "month_l",
                           "deficit_l", "later_l"} and all(finite(r[k]) for k in (*span.FLOWS, "held", "residual_kg"))
                and len(r["point_l"]) == 3 and len(r["month_l"]) == 12
                and all(type(n) is int and n >= 0 for n in [r["later_l"], r["deficit_l"], r["trips"],
                         r["prior_calls"], r["duty_min"], r["queue_min"], r["road_m"], *r["point_l"], *r["month_l"]])
                and r["deficit_l"] == span.litres(r["deficit"])
                and abs(sum(r["point_l"])-r["deficit_l"]) <= 1
                and abs(sum(r["month_l"])-r["deficit_l"]) <= 6
                and abs(r["month_l"][0]+r["later_l"]-r["deficit_l"]) <= 1
                and r["prior_calls"] <= (3 if name == "continued" else 0)
                and r["prior_calls"] <= r["trips"] <= 365*6 and r["queue_min"] <= r["duty_min"],
                "inconsistent second-year outcomes")
    require(close(pair["reset"]["input"], pair["continued"]["input"]), "different second-year precipitation")
    for kind in ("pickups", "unmet"):
        d = pair["changes"][kind]
        count, a, b = d["count"], d["first"], d["last"]
        require(type(count) is int and ((count == 0 and a is b is None) or
                (type(a) is type(b) is int and 0 <= a <= b < 365 and 1 <= count <= b-a+1
                 and (a == b) == (count == 1))), "inconsistent calendar range")


def checked(data, pin, path, sha):
    raw = payload.verified(path, sha, assets.LIMIT)
    result = src.debris.decode_json(raw, "joined calendars")
    require(raw == canonical(result) and result["study"] == pin and result["model"] == span.fleet.model_pin()
            and result["method"] == span.method() and result["fixed_stations"] is result["fixed_fleet"] is True
            and result["measured_opening"] is result["calibrated"] is result["decision_grade"]
            is result["export_authorized"] is False and result["dates"] == ["2024-01-01", "2025-12-31"]
            and result["cut"] == ["2024-12-31", "2025-01-03"], "different two-year study")
    rows = result["results"]
    eligible = {key: span.supported(data, key) for key in data["groups"]}
    if (rows.keys() != {key for key, modes in eligible.items() if modes}
            or any(row.keys() != set(eligible[k]) for k, row in rows.items())):
        raise payload.Refusal(531, 8, "incomplete fixed-station comparisons",
                              "Run dispatch_continuity.py without --id or --mode. Use its full output and SHA-256.")
    counts = Counter()
    for key, v in rows.items():
        points = [data["records"][k] for k in data["groups"][key]["members"]]
        for mode, r in v.items():
            counts[mode] += 1
            require(r["gauges"] == [p["common"] for p in points]
                    and r["thermometers"] == ([p["temp"]["2024"][0] for p in points] if mode == "snow" else None),
                    "changed stations")
            for event in ("normal", "interrupted"):
                for fleet in ("one", "two"):
                    check_result(r[event][fleet], mode == "snow")
    require(result["groups"] == dict(counts) and counts["liquid"] == data["summary"]["common"]
            and result["calendars"] == 12*sum(counts.values()), "wrong calendar denominator")
    return rows


def selections(data, rows, matched):
    """A separate greedy pass in HH order. For a matched weather comparison, exclude thermometer reuse too."""
    sets = {"all": [], "triples": [], "separate": []}
    triples, sites, stations = set(), set(), set()
    for key in sorted(rows):
        r = rows[key]
        if matched and "snow" not in r:
            continue
        members = tuple(sorted(data["groups"][key]["members"]))
        sensors = set(r["liquid"]["gauges"])
        if matched:
            sensors.update(r["snow"]["thermometers"])
        sets["all"].append(key)
        if members not in triples:
            sets["triples"].append(key)
            triples.add(members)
        if sites.isdisjoint(members) and stations.isdisjoint(sensors):
            sites.update(members)
            stations.update(sensors)
            sets["separate"].append(key)
    return sets


def change(pairs):
    """Count paired changes without summing volumes across overlapping groups."""
    totals = Counter()
    signs = {k: Counter() for k in ("annual", "january", "later", "trips")}
    for before, after in pairs:
        a, b = before["deficit_l"], after["deficit_l"]
        for field, delta in (("annual", b-a), ("january", after["month_l"][0]-before["month_l"][0]),
                             ("later", after["later_l"]-before["later_l"]), ("trips", after["trips"]-before["trips"])):
            signs[field][signed(delta)] += 1
        points = [y-x for x, y in zip(before["point_l"], after["point_l"], strict=True)]
        totals["cleared"] += a > 0 == b
        totals["introduced"] += b > 0 == a
        totals["trips_changed_on_tie"] += a == b and before["trips"] != after["trips"]
        totals["opposite_point_changes"] += min(points) < 0 < max(points)
        totals["lower_with_worse_point"] += a > b and max(points) > 0
    return dict(totals, **{k: {name: counts[name] for name in ("lower", "same", "higher")}
                          for k, counts in signs.items()})


def carry(rows, keys, mode, event, fleet):
    plans = {k: rows[k][mode][event][fleet] for k in keys}
    stocks, snow, totals, differences = [], [], Counter(), {}
    for key, r in plans.items():
        stocks.append(span.litres(sum(x["held"] for x in r["opening"])))
        snow.append(span.litres(sum(x["snow_m3"] for x in r["opening"])))
        differences[key] = r["continued"]["deficit_l"]-r["reset"]["deficit_l"]
        totals["with_prior_calls"] += r["continued"]["prior_calls"] > 0
        totals["with_snow"] += snow[-1] > 0
        for kind, d in r["changes"].items():
            for month, threshold in (("any", 0), ("feb_on", 31), ("jul_on", 181), ("dec_on", 334)):
                totals[kind+"_"+month] += d["last"] is not None and d["last"] >= threshold
    stats = change((r["reset"], r["continued"]) for r in plans.values())
    extremes = {}
    for k, fn in [("min", min), ("max", max)]:
        key = fn(keys, key=differences.get)
        extremes[k] = dict(anchor=key, change_l=differences[key])
    return dict(stats, **totals, opening_l=sorted(stocks)[(len(keys)-1)//2], extremes=extremes)


def comparison(rows, keys, mode, event):
    cases = [rows[key][mode][event] for key in keys]
    matrix = Counter()
    for p in cases:
        a, b = [signed(p["two"][k]["deficit_l"]-p["one"][k]["deficit_l"]) for k in ("reset", "continued")]
        matrix[a+"_to_"+b] += 1
    sizes = {f: carry(rows, keys, mode, event, f) for f in ("one", "two")}
    fleet = {name: change((p["one"][name], p["two"][name]) for p in cases) for name in ("reset", "continued")}
    return dict(sizes, second_truck=fleet, direction=dict(matrix))


def analyze(data, rows):
    result = {}
    for matched, name in [(False, "rain"), (True, "rain_and_temperature")]:
        selections_by_scope = {}
        for scope, keys in selections(data, rows, matched).items():
            if not keys:
                continue
            detail = dict(groups=len(keys))
            for mode in (("liquid", "snow") if matched else ("liquid",)):
                detail[mode] = {event: comparison(rows, keys, mode, event) for event in ("normal", "interrupted")}
                detail[mode]["interruption_effect"] = {f: change((rows[k][mode]["normal"][f]["continued"],
                      rows[k][mode]["interrupted"][f]["continued"]) for k in keys) for f in ("one", "two")}
            if matched:
                detail["snow_effect"] = {event: {f: change((rows[k]["liquid"][event][f]["continued"],
                    rows[k]["snow"][event][f]["continued"]) for k in keys) for f in ("one", "two")}
                    for event in ("normal", "interrupted")}
            selections_by_scope[scope] = detail
        result[name] = selections_by_scope
    return result


def treatment(data, rows):
    """Exploratory follow-up. Keep every non-tie under one truck, liquid precipitation and no outage."""
    cases = {}
    settings = span.schedule(1, False, False)
    concentration, load = settings[0]["concentration"], settings[0]["load"]
    limits = {"default": (concentration, load), "concentration_relaxed": (1000, load),
              "load_relaxed": (concentration, 100), "both_relaxed": (1000, 100)}
    for key, modes in sorted(rows.items()):
        baseline = modes["liquid"]["normal"]["one"]
        if baseline["reset"]["deficit_l"] == baseline["continued"]["deficit_l"]:
            continue
        sites, series = span.forcing(data, key, "liquid")
        results = {}
        for label, (concentration_cap, load_cap) in limits.items():
            plans = [span.fleet.settings(dict(p, concentration=concentration_cap, load=load_cap)) for p in settings]
            r = span.pair(sites, series, data["response"]["coefficients"], plans)
            if label == "default":
                require(r == baseline, "treatment control does not reproduce the original comparison")
            a, b = r["reset"], r["continued"]
            results[label] = dict(reset_l=a["deficit_l"], continued_l=b["deficit_l"],
                                  change_l=b["deficit_l"]-a["deficit_l"],
                                  point_change_l=[y-x for x, y in zip(a["point_l"], b["point_l"], strict=True)],
                                  treated_change_m3=b["treated"]-a["treated"], trip_change=b["trips"]-a["trips"],
                                  unrounded_change_m3=b["deficit"]-a["deficit"])
        cases[key] = results
    return dict(exploratory=True, selection="liquid_normal_one_truck_non_ties_litres", eligible=len(rows),
                limits={k: dict(concentration_mg_l=c, load_kg_day=l) for k, (c, l) in limits.items()},
                comparisons=len(cases)*len(limits), cases=cases)


def add_files(parser):
    parser.add_argument("--calendars", required=True, type=Path)
    parser.add_argument("--calendars-pin", required=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--treatment", action="store_true",
                        help="explore both treatment limits in the one-truck non-ties only")
    add_files(parser)
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    rows = checked(data, args.pin, args.calendars, args.calendars_pin)
    return dict(study=args.pin, model=span.fleet.model_pin(), method=span.method(),
                calendars=args.calendars_pin, results=treatment(data, rows) if args.treatment else analyze(data, rows),
                calibrated=False, decision_grade=False, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
