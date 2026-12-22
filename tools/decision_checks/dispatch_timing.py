"""Move a fixed interruption through every permitted start date. Keep the two schedules paired by date."""
import argparse
from collections import Counter
from datetime import date, timedelta
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_fleet as fleet
from dispatch import YEARS, assets, canonical, controls, load, payload, require, rt, src
from dispatch_years import litres


def method():
    sources = ("dispatch_timing.py", "dispatch_timing.js", "dispatch_years.py")
    return rt.digest(canonical({s: rt.digest(Path(__file__).with_name(s).read_bytes()) for s in sources}))


def totals(r):
    return dict(deficit_l=litres(r), point_l=[litres(s) for s in r["sites"]],
                trips=r["trips"], duty_min=r["duty_min"], conflict_hours=r["conflicts"],
                held_m3=r["held"], tracer_kg=r["uncontained_kg"])


def summary(rows):
    require(rows and all(r["day"] == i for i, r in enumerate(rows)), "incomplete interruption dates")
    n = Counter()
    for r in rows:
        a, b = r["base"], r["alternative"]
        d = b["deficit_l"]-a["deficit_l"]
        deltas = [y-x for x, y in zip(a["point_l"], b["point_l"], strict=True)]
        require(len(deltas) == 3 and d == r["change_l"], "inconsistent timing result")
        n["improved" if d < 0 else "worse" if d > 0 else "equal"] += 1
        n["base_short"] += a["deficit_l"] > 0
        n["alternative_short"] += b["deficit_l"] > 0
        n["cleared"] += a["deficit_l"] > 0 == b["deficit_l"]
        n["introduced"] += b["deficit_l"] > 0 == a["deficit_l"]
        n["opposite_signs"] += min(deltas) < 0 < max(deltas)
        n["improved_but_point_worse"] += d < 0 < max(deltas)
    def first_high(k):
        return max(rows, key=lambda row: row[k]["deficit_l"])["day"]
    return dict(starts=len(rows), **{k: n[k] for k in ("improved", "equal", "worse", "base_short",
                "alternative_short", "cleared", "introduced", "opposite_signs", "improved_but_point_worse")},
                peak_base=first_high("base"), peak_alternative=first_high("alternative"),
                low_change=min(rows, key=lambda row: row["change_l"])["day"],
                high_change=max(rows, key=lambda row: row["change_l"])["day"])


def sweep(data, key, year, changes, against):
    p = fleet.settings(changes)
    if not p["days"] or p["outage"] == p["interruption"] == "none":
        raise payload.Refusal(253, 5, "no interruption to move", "Select a loss of service lasting at least one day.")
    sites, weather, wet = fleet.inputs(data, key, year, p)
    variants = {name: (trial, separate) for name, trial, separate in fleet.variants(p)}
    if against not in variants:
        raise payload.Refusal(253, 5, "comparison unavailable for these settings",
                              "Choose an available alternative in Shared haulage.")
    other, dedicated = variants[against]
    days = len(weather[0][0])
    year_start = date(int(year), 1, 1)
    selected = p["start"] if p["start"] >= 0 else wet
    coefficients = data["response"]["coefficients"]
    stable = None
    rows = []
    for d in range(days-p["days"]+1):
        a = totals(fleet.season(sites, weather, coefficients, dict(p, start=d)))
        if stable is None:
            b = totals(fleet.season(sites, weather, coefficients, dict(other, start=d), dedicated=dedicated))
            if other["interruption"] == other["outage"] == "none":
                stable = b
        else:
            b = stable
        rows.append(dict(day=d, start=str(year_start+timedelta(days=d)), base=a, alternative=b,
                         change_l=b["deficit_l"]-a["deficit_l"]))
    return dict(anchor=key, year=year, settings=p, comparison=against, wettest=wet, selected=selected,
                summary=summary(rows), results=rows, annual_reset=True, probability_model=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--id", required=True)
    parser.add_argument("--year", choices=YEARS, required=True)
    parser.add_argument("--settings", default="{}")
    parser.add_argument("--versus", required=True)
    parser.add_argument("--expect-model", required=True)
    parser.add_argument("--expect-method", help="Check the timing comparison implementation too")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    model, calculation = fleet.model_pin(), method()
    if args.expect_model != model or args.expect_method is not None and args.expect_method != calculation:
        raise payload.Refusal(530, 8, "different timing model", "Reopen the atlas for this model and method.")
    changes = controls(args.settings, args.year)
    report = sweep(data, args.id, args.year, changes, args.versus)
    require(fleet.model_pin() == model and method() == calculation, "model changed during calendar replay")
    info = dict(study=args.pin, model=model, method=calculation, calibrated=False, decision_grade=False,
                export_authorized=False)
    raw = canonical(dict(report, **info))
    assets.private(args.out, raw)
    return dict(info, sha256=rt.digest(raw), summary=report["summary"], wettest=report["wettest"],
                selected=report["selected"])


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
