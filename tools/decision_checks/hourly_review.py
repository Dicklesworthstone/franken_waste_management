"""Compare complete outage calendars with continuous treatment and the wettest three-day windows."""
import argparse
from collections import Counter
from datetime import date, timedelta
from hmac import compare_digest
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hourly
import hourly_model as model
import hourly_timing as timing
from hourly import YEARS, assets, canonical, payload, require, rt, src

FORMAT = "fwaste-hourly-calendar-review-v2"
FIELDS = ("deficit_l", "by_site_l", "trips", "deferred", "queue_min", "feasible")
EFFECTS = ("lower", "tied", "higher")
STORAGE = ("neither", "uniform_only", "measured_only", "both")


def reviewer_pin():
    return rt.digest(Path(__file__).read_bytes())


def same_reviewer(recorded):
    return isinstance(recorded, str) and recorded.isascii() and compare_digest(recorded, reviewer_pin())


def index(raw, support):
    """Only open names derived from the study, never a path supplied by a checksum file."""
    expected = {f"{y}-{k.removeprefix('hh:')}.json": (k, y)
                for y, groups in support.items() for k, status in groups.items() if status == "complete"}
    pins = {}
    for line in raw.decode("utf-8").splitlines():
        digest, sep, path = line.partition("  ")
        name = Path(path).name
        require(sep and re.fullmatch("[a-f0-9]{64}", digest) and name in expected and name not in pins
                and ".." not in Path(path).parts, "duplicate or unexpected calendar file")
        pins[name] = digest
    require(pins and pins.keys() == expected.keys(), "incomplete set of outage calendars")
    return [(name, pins[name], *expected[name]) for name in sorted(pins)]


def read(path, pin):
    require(not path.is_symlink() and path.is_file(), "missing or linked comparison file")
    raw = payload.verified(path, pin, assets.LIMIT)
    data = src.debris.decode_json(raw, "hourly comparison")
    require(raw == canonical(data), "noncanonical hourly comparison")
    return data


def rainfall_change(uniform, measured):
    delta = measured["deficit_l"]-uniform["deficit_l"]
    return dict(pairs=1, higher_l=int(delta > 0), lower_l=int(delta < 0), same_l=int(delta == 0),
                trips_changed=int(measured["trips"] != uniform["trips"]),
                deferred_changed=int(measured["deferred"] != uniform["deferred"]),
                uniform_only_feasible=int(uniform["feasible"] and not measured["feasible"]),
                measured_only_feasible=int(measured["feasible"] and not uniform["feasible"]))


def references(data, pin, report):
    require(report["pin"] == pin and report["model"] == model.pin() and report["receipt"] == data["receipt"]
            and report["known_from"] == data["known_from"] and report["dispatch_pin"] == data["dispatch_pin"]
            and canonical(report["summary"]) == canonical(data["summary"])
            and all(report[k] is v for k, v in hourly.CLAIMS.items()), "different population or model")
    want = {(k, y, n, o) for y in YEARS for k, s in data["support"][y].items() if s == "complete"
            for n in (1, 2) for o in ("outlet", "none")}
    cases, counts = {}, {}
    for case in report["rows"]:
        p = case["settings"]
        key = case["anchor"], case["year"], p["fleet"], p["outage"]
        require(type(p["fleet"]) is int and key in want, "unexpected or repeated population row")
        want.remove(key)
        a, b = case["uniform"], case["measured"]
        for result in (a, b):
            require(result["deficit"] >= 0 and result["deficit_l"] == model.litres(result)
                    and result["feasible"] is (result["deficit"] <= 1e-9)
                    and result["deferred"] == sum(result["waiting"]) == sum(result["delayed"].values()),
                    "inconsistent paired water or deferrals")
        diff = {k: b[k]-a[k] for k in ("deficit_l", "trips", "deferred", "queue_min", "duty_min")}
        require(canonical(case["change"]) == canonical(diff), "different paired changes")
        name = f'{case["year"]}-{p["outage"]}-{p["fleet"]}'
        counts.setdefault(name, Counter()).update(rainfall_change(a, b))
        cases[key] = case
    require(not want, "missing population row")
    require(canonical(counts) == canonical(report["counts"]), "wrong population counts")
    return cases


def check_case(case, n, days, p):
    require(case.keys() == set(FIELDS) and isinstance(case["feasible"], bool)
            and isinstance(case["by_site_l"], list) and len(case["by_site_l"]) == 3,
            "bad calendar case")
    values = [case[k] for k in ("deficit_l", "trips", "deferred", "queue_min")]
    require(all(type(v) is int and v >= 0 for v in values + case["by_site_l"])
            and abs(sum(case["by_site_l"])-case["deficit_l"]) <= 1
            and (not case["feasible"] or not any([case["deficit_l"], *case["by_site_l"]]))
            and case["trips"] <= days*p["loads"] and case["trips"]+case["deferred"] <= days*p["shift"]*3
            and case["queue_min"] <= min(case["trips"], days*n)*p["shift"]*60, "inconsistent calendar totals")


def check_calendar(data, pin, method, key, year, doc, refs):
    inputs, weather, _, p, wet = model.prepare(data, key, year, 1, "outlet")
    days = len(weather[0][0])
    header = dict(format=timing.FORMAT, study=pin, model=model.pin(), method=method, probability_model=False,
                  anchor=key, year=year, inputs=inputs, settings=p, wettest=wet, full_year=True, trace=False,
                  **hourly.CLAIMS)
    require(canonical({k: v for k, v in doc.items() if k not in ("rows", "counts")}) == canonical(header),
            "wrong station, model, coverage or claims in outage calendar")
    rows = doc["rows"]
    require(isinstance(rows, list) and len(rows) == days-p["days"]+1, "incomplete calendar")
    for day, row in enumerate(rows):
        require(row.keys() == {"day", *timing.MODES} and type(row["day"]) is int and row["day"] == day,
                "missing, repeated or out-of-order outage date")
        for label in timing.MODES:
            require(isinstance(row[label], list) and len(row[label]) == 2, "missing fleet size")
            for n, case in enumerate(row[label], 1):
                check_case(case, n, days, p)
    require(canonical(doc["counts"]) == canonical(timing.summarize(rows)), "wrong calendar counts")
    for n in (1, 2):
        control = refs[key, year, n, "none"]
        require(canonical([control["inputs"], control["settings"], control["wettest"]]) ==
                canonical([inputs, dict(p, fleet=n, outage="none"), wet]), "different open outlet control")
        for label in timing.MODES:
            check_case({field: control[label][field] for field in FIELDS}, n, days, p)
        ref = refs[key, year, n, "outlet"]
        require(canonical([ref["inputs"], ref["settings"], ref["wettest"]]) ==
                canonical([inputs, dict(p, fleet=n), wet]), "wet window uses different assumptions")
        for label in timing.MODES:
            expected = {field: ref[label][field] for field in FIELDS}
            require(canonical(expected) == canonical(rows[p["start"]][label][n-1]), "wet window replay changed")
    return rows


def effect(pair):
    a, b = [r["deficit_l"] for r in pair]
    return "lower" if b < a else "higher" if b > a else "tied"


def storage(uniform, measured):
    """Use the raw water tolerance, including shortfalls below half a litre."""
    return STORAGE[int(uniform["feasible"]) + 2*int(measured["feasible"])]


def open_outlet(cases, refs):
    """Match each start to its own group, year and fleet with continuous treatment."""
    matrix = {before: {after: 0 for after in STORAGE} for before in STORAGE}
    controls = dict.fromkeys(STORAGE, 0)
    dates = []
    groups, sets, gauges = set(), set(), set()
    for doc in cases:
        key, year = doc["anchor"], doc["year"]
        for i in (0, 1):
            base = refs[key, year, i+1, "none"]
            before = storage(base["uniform"], base["measured"])
            controls[before] += 1
            for row in doc["rows"]:
                a, b = row["uniform"][i], row["measured"][i]
                after = storage(a, b)
                matrix[before][after] += 1
                if before != "both" or a["feasible"] == b["feasible"]:
                    continue
                groups.add((key, year))
                sets.add(tuple(sorted(p["id"] for p in doc["inputs"])))
                gauges.update(p["station"] for p in doc["inputs"])
                when = date(int(year), 1, 1) + timedelta(days=row["day"])
                dates.append(dict(anchor=key, start=when.isoformat(), trucks=i+1,
                                  wet_window=row["day"] == doc["settings"]["start"], fits=after,
                                  uniform_l=a["deficit_l"], measured_l=b["deficit_l"]))
    require(sum(controls.values()) == 2*len(cases)
            and sum(sum(row.values()) for row in matrix.values()) == 2*sum(len(c["rows"]) for c in cases)
            and len(dates) == matrix["both"]["uniform_only"] + matrix["both"]["measured_only"],
            "incomplete comparisons with continuous treatment")
    return dict(controls=controls, matrix=matrix,
                disagreements_after_both_fit=dict(group_years=len(groups), point_sets=len(sets),
                                                  gauges=len(gauges), dates=dates))


def stress(rows, wet, n, mode):
    """Keep every maximum in integer litres. Retain the unrounded feasibility tests separately."""
    cases = [r[mode][n-1] for r in rows]
    loss = [c["deficit_l"] for c in cases]
    maximum = max(loss)
    return dict(minimum_l=min(loss), maximum_l=maximum, wet_l=loss[wet], gap_l=maximum-loss[wet],
                maximum_days=[i for i, v in enumerate(loss) if v == maximum],
                above_wet=sum(v > loss[wet] for v in loss),
                fits=sum(c["feasible"] for c in cases), wet_fits=cases[wet]["feasible"])


def extremes(cases):
    results = {}
    for mode in timing.MODES:
        for n in (1, 2):
            counts = Counter()
            largest = None
            for item in cases:
                rows, wet = item["rows"], item["settings"]["start"]
                r = stress(rows, wet, n, mode)
                counts["calendar_count"] += 1
                counts["all_tied"] += r["minimum_l"] == r["maximum_l"]
                counts["wet_below_max"] += r["gap_l"] > 0
                counts["wet_only_max"] += r["minimum_l"] < r["maximum_l"] and r["maximum_days"] == [wet]
                counts["wet_joint_max"] += (r["gap_l"] == 0 and r["minimum_l"] < r["maximum_l"]
                                             and len(r["maximum_days"]) > 1)
                counts["wet_fits"] += r["wet_fits"]
                counts["wet_fits_some_dont"] += r["wet_fits"] and r["fits"] < len(rows)
                counts["all_fit"] += r["fits"] == len(rows)
                counts["none_fit"] += r["fits"] == 0
                counts["fit_starts"] += r["fits"]
                counts["starts"] += len(rows)
                counts["starts_above_wet"] += r["above_wet"]
                if r["gap_l"] and (largest is None or largest["gap_l"] < r["gap_l"]):
                    largest = dict(anchor=item["anchor"], year=item["year"], automatic_day=wet, **r)
            require(counts["all_tied"] + counts["wet_below_max"] + counts["wet_only_max"]
                    + counts["wet_joint_max"] == len(cases)
                    and counts["wet_fits"] == counts["all_fit"] + counts["wet_fits_some_dont"],
                    "missing calendar outcomes")
            results[f"{mode}-{n}"] = dict(counts=counts, largest_gap=largest)
    return results


def summary(cases):
    """Outcome signs refer to the change from one to two trucks. Feasibility uses unrounded water."""
    matrix = {u: {m: 0 for m in EFFECTS} for u in EFFECTS}
    timing_by_fleet = {"1": Counter(), "2": Counter()}
    totals = Counter()
    reversals = []
    changed = set()
    groups = set()
    points = set()
    stations = set()
    sets = set()
    for entry in cases:
        group, year = entry["anchor"], entry["year"]
        groups.add(group)
        members = tuple(sorted(i["id"] for i in entry["inputs"]))
        sets.add(members)
        points.update(members)
        stations.update(i["station"] for i in entry["inputs"])
        totals.update(entry["counts"])
        for r in entry["rows"]:
            u, m = effect(r["uniform"]), effect(r["measured"])
            matrix[u][m] += 1
            if u != m and "tied" not in (u, m):
                when = date(int(year), 1, 1)+timedelta(days=r["day"])
                reversals.append(dict(anchor=group, start=when.isoformat(), wet_window=r["day"] == entry["settings"]["start"],
                                      **{k: [f["deficit_l"] for f in r[k]] for k in timing.MODES}))
            for n, (a, b) in enumerate(zip(r["uniform"], r["measured"], strict=True), 1):
                timing_by_fleet[str(n)].update(rainfall_change(a, b))
                if a["feasible"] != b["feasible"]:
                    changed.add((group, year, members))
    require(sum(sum(row.values()) for row in matrix.values()) == totals["starts"]
            and len(reversals) == totals["reversals"] and matrix["tied"]["tied"] == totals["both_tied"],
            "calendar effect table disagrees with individual results")
    return dict(group_years=len(cases), anchors=len(groups), point_sets=len(sets), points=len(points), gauges=len(stations),
                starts=totals["starts"], annual_runs=4*totals["starts"], wet_window_runs=4*len(cases),
                matrix=matrix, timing_by_fleet=timing_by_fleet, counts=dict(totals), reversals=reversals,
                wet_window=extremes(cases),
                reversal_anchors=len({r["anchor"] for r in reversals}),
                changed_feasibility_group_years=len(changed), changed_feasibility_sets=len({r[2] for r in changed}))


def subsets(cases):
    """Within one year, take the first complete anchor by ID before consulting any outcome."""
    unique, separate = [], []
    seen, points, gauges = set(), set(), set()
    for doc in sorted(cases, key=lambda d: d["anchor"]):
        members = tuple(sorted(i["id"] for i in doc["inputs"]))
        stations = {i["station"] for i in doc["inputs"]}
        if members not in seen:
            seen.add(members)
            unique.append(doc)
        if points.isdisjoint(members) and gauges.isdisjoint(stations):
            points.update(members)
            gauges.update(stations)
            separate.append(doc)
    return dict(all=cases, first_per_set=unique, no_reused_points_or_gauges=separate)


def options(parser):
    parser.add_argument("--calendars", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True, help="SHA-256 list for YYYY-HHNUMBER.json files")
    parser.add_argument("--manifest-pin", required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--report-pin", required=True)


def review(data, pin, args, replay=None):
    method = timing.method()
    reviewer = reviewer_pin()
    refs = references(data, pin, read(args.report, args.report_pin))
    items = index(payload.verified(args.manifest, args.manifest_pin, 1 << 20), data["support"])
    cases = []
    for name, digest, key, year in items:
        doc = read(args.calendars/name, digest)
        rows = check_calendar(data, pin, method, key, year, doc, refs)
        if replay:
            replay(key, year, rows)
        cases.append(doc)
    by_year = {}
    for y in YEARS:
        samples = subsets([c for c in cases if c["year"] == y])
        by_year[y] = {k: dict(selected=[v["anchor"] for v in sample], open_outlet=open_outlet(sample, refs),
                              **summary(sample))
                      for k, sample in samples.items()}
    combined = dict(open_outlet=open_outlet(cases, refs), **summary(cases))
    require(method == timing.method() and same_reviewer(reviewer), "changed calendar method or review")
    return dict(format=FORMAT, study=pin, model=model.pin(), method=method, reviewer=reviewer,
                probability_model=False, report=args.report_pin, manifest=args.manifest_pin,
                combined=combined, by_year=by_year,
                **hourly.CLAIMS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--out", type=Path, required=True)
    options(parser)
    a = parser.parse_args()
    result = review(hourly.load(a.study, a.pin, a.as_of), a.pin, a)
    raw = canonical(result)
    require(len(raw) <= assets.LIMIT, "oversized review")
    assets.private(a.out, raw)
    counts = result["combined"]
    return dict(pin=rt.digest(raw), study=a.pin, method=result["method"], reviewer=result["reviewer"], **hourly.CLAIMS,
                **{k: counts[k] for k in ("group_years", "starts", "annual_runs", "wet_window_runs", "counts")})


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
