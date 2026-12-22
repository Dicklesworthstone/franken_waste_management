"""Move a four-day outage through one supported station year. Compare both fleet sizes under both clocks."""
import argparse
from collections import Counter
from datetime import date
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hourly
from hourly import YEARS, assets, canonical, payload, require, rt, src
import hourly_model as model

FORMAT = "fwaste-hourly-interruption-dates-v1"
MODES = ("uniform", "measured")


def method():
    return rt.digest(canonical(dict(model=model.pin(), procedure=rt.digest(Path(__file__).read_bytes()))))


def summarize(rows):
    counts, signs = Counter(), Counter()
    for row in rows:
        counts["starts"] += 1
        for label in MODES:
            left, right = row[label]
            savings = left["deficit_l"]-right["deficit_l"]
            signs[label] = (savings > 0)-(savings < 0)
            counts[label+("_lower" if savings > 0 else "_higher" if savings < 0 else "_level")] += 1
            counts[label+"_newly_fits"] += not left["feasible"] and right["feasible"]
            counts[label+"_no_longer_fits"] += left["feasible"] and not right["feasible"]
        for a, b in zip(row["uniform"], row["measured"], strict=True):
            counts["uniform_only_fits"] += a["feasible"] and not b["feasible"]
            counts["measured_only_fits"] += b["feasible"] and not a["feasible"]
        counts["reversals"] += signs["uniform"]*signs["measured"] < 0
        counts["only_uniform_tied"] += signs["uniform"] == 0 and signs["measured"] != 0
        counts["only_measured_tied"] += signs["uniform"] != 0 and signs["measured"] == 0
        counts["both_tied"] += signs["uniform"] == signs["measured"] == 0
    return dict(counts)


def one(op):
    return dict(deficit_l=model.litres(op), feasible=op["deficit"] <= 1e-9,
                by_site_l=[model.litres(r) for r in op["sites"]], trips=op["trips"],
                deferred=sum(op["waiting"]), queue_min=op["queue_min"])


def experiment(data, key, year, when=None, trace=False):
    sites, weather, measured, defaults, wet = model.prepare(data, key, year, 1, "outlet")
    length = len(weather[0][0])
    starts = range(length-model.DAYS+1)
    if when is not None:
        d = (when-date(int(year), 1, 1)).days
        if d not in starts:
            raise payload.Refusal(253, 5, "four-day interruption outside this station year",
                                  "Choose a start from January 1 through December 28 of the selected year.")
        starts = [d]
    require(not trace or when is not None, "select one --date before requesting every booking")
    rows = []
    for day in starts:
        row = dict(day=day)
        for label in MODES:
            row[label] = []
            for trucks in (1, 2):
                p = dict(defaults, start=day, fleet=trucks)
                op = model.fleet.season(sites, weather, data["response"]["coefficients"], p, trace=True,
                                        hourly=measured if label == "measured" else None)
                witness = model.book.check(dict(settings=p, operation=op, inputs=sites))
                result = one(op)
                if trace:
                    result.update(book=witness, operation=op)
                row[label].append(result)
        rows.append(row)
    return dict(anchor=key, year=year, inputs=sites, settings=defaults, wettest=wet, rows=rows,
                counts=summarize(rows), full_year=when is None, trace=trace)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--id", required=True)
    parser.add_argument("--year", choices=YEARS, required=True)
    parser.add_argument("--date", type=date.fromisoformat, help="one local starting date, otherwise every valid date")
    parser.add_argument("--trace", action="store_true", help="include every booking and daily stock for one date")
    parser.add_argument("--expect-method")
    parser.add_argument("--out", type=Path, required=True)
    a = parser.parse_args()
    before = method()
    if a.expect_method is not None and a.expect_method != before:
        raise payload.Refusal(530, 8, "different calendar method", "Use the saved software and observations.")
    data = hourly.load(a.study, a.pin, a.as_of)
    result = experiment(data, a.id, a.year, a.date, a.trace)
    require(before == method(), "interruption method changed during replay")
    info = dict(format=FORMAT, study=a.pin, model=model.pin(), method=before, probability_model=False, **hourly.CLAIMS)
    raw = canonical(dict(info, **result))
    require(len(raw) <= assets.LIMIT, "oversized calendar comparison")
    assets.private(a.out, raw)
    return dict(info, pin=rt.digest(raw), counts=result["counts"], anchor=a.id, year=a.year)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
