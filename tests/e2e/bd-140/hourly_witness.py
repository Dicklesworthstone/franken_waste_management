"""Replay every hourly comparison, reconstruct water stocks and search feasible yard minutes."""
import argparse
from collections import Counter
from itertools import product
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_witness
import hourly
import hourly_model
from hourly import assets, canonical, payload, require, src


def profiles(study, pair):
    year, anchor = pair["year"], pair["anchor"]
    days = 366 if year == "2024" else 365
    group = study["groups"][anchor]
    require(group["members"] == [site["id"] for site in pair["inputs"]], "different shared fleet")
    profiles = {"uniform": {}, "measured": {}}
    scores = [0]*(days-2)
    for site in pair["inputs"]:
        key = site["id"]
        gauge, distance = study["links"][key][year]["eligible"][0]
        info = study["catalog"][gauge]["years"][year]
        require(site["station"] == gauge and site["gauge_m"] == distance
                and site["hundredths"] == info["total"], "different station or depth")
        quantities = dict(info["wet"])
        hours = [quantities.get(i, 0) for i in range(days*24)]
        rain = [sum(hours[i:i+24])*254/1000 for i in range(0, len(hours), 24)]
        for i in range(len(scores)):
            scores[i] += sum(hours[i*24:i*24+72])
        profiles["uniform"][key] = rain, None
        profiles["measured"][key] = rain, [n*254/1000 for n in hours]
    first = scores.index(max(scores))
    require(pair["wettest"] == first and pair["settings"]["start"] == min(first, days-4)
            and pair["settings"]["days"] == 4, "different group outage dates")
    return profiles


def check(study, report):
    expected = {(key, y, n, cut) for y, n, cut in product(("2024", "2025"), (1, 2), ("none", "outlet"))
                for key, status in study["support"][y].items() if status == "complete"}
    totals, flips = Counter(), set()
    for saved in report["rows"]:
        ident = saved["anchor"], saved["year"], saved["settings"]["fleet"], saved["settings"]["outage"]
        require(ident in expected, "extra or duplicate HPD comparison")
        expected.remove(ident)
        pair = hourly_model.compare(study, *ident, trace=True)
        evidence = profiles(study, pair)
        for mode, forcing in evidence.items():
            result = pair[mode]
            run = dict(pair, operation=result.pop("operation"), hours=result.pop("hours"))
            result.pop("book")
            totals.update(dispatch_witness.check(study, run, profiles=forcing))
        require(canonical(saved) == canonical(pair), "summary differs from checked ledgers")
        left, right = pair["uniform"], pair["measured"]
        totals["trips_changed"] += left["trips"] != right["trips"]
        totals["higher"] += right["deficit_l"] > left["deficit_l"]
        totals["lower"] += right["deficit_l"] < left["deficit_l"]
        if left["feasible"] != right["feasible"]:
            totals["uniform_only" if left["feasible"] else "measured_only"] += 1
            flips.add(tuple(sorted(site["id"] for site in pair["inputs"])))
    require(not expected, "missing supported HPD comparisons")
    totals["distinct_sets_switching"] = len(flips)
    return dict(totals)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("study", "report", "out"):
        parser.add_argument("--"+name, type=Path, required=True)
    for name in ("pin", "report-pin", "as-of"):
        parser.add_argument("--"+name, required=True)
    args = parser.parse_args()
    study = hourly.load(args.study, args.pin, args.as_of)
    report = src.debris.decode_json(payload.verified(args.report, args.report_pin, assets.LIMIT), "paired cases")
    require(report["model"] == hourly_model.pin() and report["pin"] == args.pin
            and all(report[k] is v for k, v in hourly.CLAIMS.items()), "unrelated paired cases")
    totals = check(study, report)
    require(report["model"] == hourly_model.pin(), "hourly model changed during replay")
    result = dict(pin=args.pin, report=args.report_pin, model=report["model"], totals=totals,
                  decision_grade=False, export_authorized=False)
    assets.private(args.out, canonical(result))
    return result


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
