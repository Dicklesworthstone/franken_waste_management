"""Audit a complete dispatch experiment, then test how much overlap and point-level tradeoffs matter."""
import argparse
from collections import Counter
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_years as study
from dispatch_years import METRICS, YEARS, assets, canonical, fleet, litres, load, payload, require, src

SCOPES = ("service", "common", "yard", "reserve")
INTEGERS = {"trips", "duty_min", "queue_min", "road_m", "conflicts", "eligible", "partial", "empty"}
PAIRINGS = {
    "service": ("pressure", "extra_truck"),
    "common": ("pressure", "oldest"),
    "yard": ("yard", "bay"),
    "reserve": ("open", "reserve"),
}


def check_case(r):
    require(r.keys() == {*METRICS, "by_site", "delayed"} and len(r["by_site"]) == 3
            and r["delayed"].keys() == set(fleet.WAITS), "missing dispatch measurements")
    for value in [*(r[k] for k in METRICS), *r["by_site"], *r["delayed"].values()]:
        require(type(value) in (int, float) and value >= 0 and math.isfinite(value), "invalid dispatch measurement")
    require(all(type(v) is int for v in [*(r[k] for k in INTEGERS), *r["delayed"].values()])
            and r["trips"]+sum(r["delayed"].values()) == r["eligible"]
            and 0 <= r["empty"] <= r["partial"] <= r["trips"] and r["queue_min"] <= r["duty_min"]
            and r["hauled"] <= r["trips"]*fleet.cell.ASSUME["tanker"]+1e-7
            and math.isclose(r["deficit"], sum(r["by_site"]), abs_tol=1e-8, rel_tol=1e-11),
            "inconsistent cohort measurement")


def checked(data, pin, path, digest, scope):
    raw = payload.verified(path, digest, assets.LIMIT)
    info = src.debris.decode_json(raw, "annual dispatch comparisons")
    require(raw == canonical(info) and info["scope"] == scope and info["study"] == pin
            and info["calibrated"] is info["decision_grade"] is info["export_authorized"] is False
            and info["model"] == fleet.model_pin(), "different model, scope or study")
    rows = info["results"]
    keys = {k for k, g in data["groups"].items()
            if scope != "common" or all(data["records"][m]["common"] for m in g["members"])}
    if not keys or keys != rows.keys():
        raise payload.Refusal(531, 8, "incomplete "+scope+" comparison",
                              "Run dispatch_years.py --scope "+scope+" without --id. Use its full output and SHA-256.")
    config = dict(gauge="common") if scope == "common" else {}
    p = fleet.settings(config)
    labels = {label for label, _, _ in study.trials(scope, p)}
    for key, pair in rows.items():
        require(pair.keys() == set(YEARS), "missing comparison year")
        for y, record in pair.items():
            sites, _, day = fleet.inputs(data, key, y, p)
            require([r["station"] for r in sites] == record["gauges"] and day == record["start"]
                    and record["cases"].keys() == labels, "wrong dates, gauges or interventions")
            for r in record["cases"].values():
                check_case(r)
    require(info["summary"] == study.summarize(rows, scope), "annual comparison totals disagree")
    return info


def subsamples(data, rows, year):
    """Select before signs, sizes and geography. Greedy sets are deterministic, not independent samples."""
    names = ("all", "triples", "no_shared_points", "no_shared_points_or_gauges")
    sets = {name: {} for name in names}
    seen, points, limited, gauges = set(), set(), set(), set()
    for key, pair in sorted(rows.items()):
        members = tuple(sorted(data["groups"][key]["members"]))
        stations = set(pair[year]["gauges"])
        sets["all"][key] = pair
        if members not in seen:
            sets["triples"][key] = pair
            seen.add(members)
        if points.isdisjoint(members):
            sets["no_shared_points"][key] = pair
            points.update(members)
        if limited.isdisjoint(members) and gauges.isdisjoint(stations):
            sets["no_shared_points_or_gauges"][key] = pair
            limited.update(members)
            gauges.update(stations)
    return sets


def effects(rows, year, base, other):
    """Changes in rounded total litres and separately rounded point litres. No national sum."""
    totals = study.comparison(rows, year, base, other)
    signs = Counter()
    changes = []
    for pair in rows.values():
        cases = pair[year]["cases"]
        a, b = cases[base], cases[other]
        delta = litres(b)-litres(a)
        changes.append(delta)
        points = [int(y*1000+.5)-int(x*1000+.5) for x, y in zip(a["by_site"], b["by_site"], strict=True)]
        signs["improved_but_point_worse"] += delta < 0 < max(points)
        signs["equal_but_point_worse"] += delta == 0 < max(points)
        signs["worse_but_point_improved"] += min(points) < 0 < delta
        signs["opposite_signs"] += min(points) < 0 < max(points)
        signs["improved_points"] += sum(x < 0 for x in points)
        signs["worse_points"] += sum(x > 0 for x in points)
        signs["same_points"] += points.count(0)
    changes.sort()
    quantiles = {str(q): changes[max(0, math.ceil(len(changes)*q/100)-1)] for q in (0, 10, 50, 90, 100)}
    return dict(anchors=len(rows), **totals, **signs, change_litres=quantiles)


def review(data, info, year):
    rows, scope = info["results"], info["scope"]
    base, other = PAIRINGS[scope]
    subsets = subsamples(data, rows, year)
    first = next(iter(rows.values()))[year]["cases"]
    return dict(year=year, base=base, alternative=other,
                overlap={name: effects(sample, year, base, other) for name, sample in subsets.items()},
                comparisons={label: effects(rows, year, base, label) for label in first if label != base})


def pair_transfer(nearest, common):
    """Same anchors under two weather selection rules. Each policy is chosen anew on its own earlier year."""
    fixed = common["results"]
    paired = {k: nearest["results"][k] for k in fixed}
    changes = Counter()
    for key, left in paired.items():
        right = fixed[key]
        for y in YEARS:
            if left[y]["gauges"] == right[y]["gauges"]:
                require(all(left[y]["cases"][k] == right[y]["cases"][k] for k in study.POLICIES),
                        "identical weather, different schedules")
            changes[y+"_different_gauges"] += left[y]["gauges"] != right[y]["gauges"]
            changes[y+"_different_start"] += left[y]["start"] != right[y]["start"]
        changes["different_prior_choice"] += study.winner(left["2024"]["cases"]) != study.winner(right["2024"]["cases"])
    return dict(groups=len(fixed), nearest=study.transfer(paired), common=study.transfer(fixed), **changes)


def add_files(parser):
    for scope in SCOPES:
        parser.add_argument("--"+scope, required=True, type=Path)
        parser.add_argument("--"+scope+"-pin", required=True)


def read(data, pin, args):
    studies = {name: checked(data, pin, getattr(args, name), getattr(args, name+"_pin"), name) for name in SCOPES}
    for k, pair in studies["service"]["results"].items():
        for y in YEARS:
            require(pair[y]["cases"]["extra_truck"] == studies["reserve"]["results"][k][y]["cases"]["open"],
                    "two-truck baseline changed between studies")
    return studies


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    add_files(parser)
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    studies = read(data, args.pin, args)
    return dict(study=args.pin, model=fleet.model_pin(), inputs={s: getattr(args, s+"_pin") for s in SCOPES},
                paired=pair_transfer(studies["service"], studies["common"]),
                results={s: {y: review(data, info, y) for y in YEARS} for s, info in studies.items()},
                calibrated=False, decision_grade=False, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
