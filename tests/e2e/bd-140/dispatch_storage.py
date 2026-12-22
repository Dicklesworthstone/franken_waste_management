"""Check New Year inventory by accumulating daily weather pulses, without replaying hourly dispatch."""
import argparse
from collections import Counter
from functools import lru_cache
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_sources as sources
import dispatch_continuity_review as review
from dispatch import load, payload, require, src


def daily(coefficient):
    """Advance a store through 24 equal hourly doses by summing a geometric series."""
    a, b = coefficient
    require(0 < a < 1 and 0 < b < 1, "unexpected unit response")
    return a**24, b*(1-a**24)/(24*(1-a))


def weather(data, point, rain, thermometer, year, opening):
    cell = point["cell"]
    whole = (cell["upslope_m2"]+cell["cell_m2"])/1000
    contact = (cell["upslope_m2"]/16+cell["cell_m2"])/1000
    depths = sources.series(data["stations"][rain], year, "rain")
    snow = opening["snow_m3"]/whole
    amounts = [max(0, q)*.1 for q in depths]
    if thermometer:
        station = data["stations"][thermometer]
        extrema = zip(sources.series(station, year, "minimum"), sources.series(station, year, "maximum"), strict=True)
        available = []
        for precipitation, (lo, hi) in zip(amounts, extrema, strict=True):
            t = (lo+hi)/20
            stored = snow
            frozen = precipitation if t <= -1 else 0 if t >= 2 else precipitation*(2-t)/3
            snow = max(0., stored+frozen-3*max(0., t))
            available.append(precipitation+stored-snow)
    else:
        available = amounts
    # Superposition at year end, evaluated from the last observation backwards.
    def stock(previous, response, portion):
        decay, gain = daily(response)
        doses = math.fsum(q*decay**i for i, q in enumerate(reversed(available)))
        return previous*decay**len(available)+portion*contact*gain*doses
    quick, delayed = data["response"]["coefficients"]
    fast = stock(opening["fast"], quick, .831)
    slow = stock(opening["slow"], delayed, .169)
    exposed = math.fsum(available)*contact
    moisture = 4*len(depths)
    return dict(fast=fast, slow=slow, snow_m3=snow*whole, input=whole*math.fsum(amounts)+moisture,
                excluded=math.fsum(available)*(whole-contact), surface=exposed*.831+opening["fast"]-fast,
                input_kg=moisture*.350+exposed*.169*.020,
                drainage=exposed*.169+opening["slow"]-slow+moisture)


def check(data, rows):
    counts, errors = Counter(), {}
    dry = dict(fast=0., slow=0., snow_m3=0.)

    @lru_cache(maxsize=None)
    def climates(point, rain, thermometer):
        row = data["records"][point]
        a = weather(data, row, rain, thermometer, "2024", dry)
        b = weather(data, row, rain, thermometer, "2025", dry)
        c = weather(data, row, rain, thermometer, "2025", a)
        return a, b, c

    def near(name, actual, expected):
        error = abs(actual-expected)
        require(math.isclose(actual, expected, abs_tol=1e-7, rel_tol=1e-10),
                f"{name} differs by {error:.5g} in the daily calculation")
        errors[name] = max(errors.get(name, 0.), error)
        counts["comparisons"] += 1

    def tracer(water, kg):
        require(.02*water-1e-7 <= kg <= .35*water+1e-7, "implausible tracer concentration")

    for key, modes in rows.items():
        ids = data["groups"][key]["members"]
        for scenario in modes.values():
            histories = [climates(*entry) for entry in zip(ids, scenario["gauges"],
                         scenario["thermometers"] or [None]*3, strict=True)]
            counts["group_weather_pairs"] += 1
            for event in ("normal", "interrupted"):
                for pair in scenario[event].values():
                    counts["plans"] += 1
                    for record, (prefix, _, _) in zip(pair["opening"], histories, strict=True):
                        for name in dry:
                            near(name, record[name], prefix[name])
                        require(record["tank"] <= 450+1e-8 and record["sump"] <= 150+1e-8,
                                "opening storage above capacity")
                        tracer(record["tank"]+record["sump"], record["residual_kg"]-prefix["slow"]*.02)
                    for idx, name in enumerate(("reset", "continued"), 1):
                        annual = pair[name]
                        end = [h[idx] for h in histories]
                        for field in ("input", "excluded", "surface", "input_kg"):
                            near(field, annual[field], math.fsum(s[field] for s in end))
                        stock = annual["held"]-math.fsum(r[k] for r in end for k in dry)
                        require(-1e-7 <= stock <= 1800+1e-7, "second-year tank and sump stock outside capacity")
                        tracer(stock, annual["residual_kg"]-.02*math.fsum(r["slow"] for r in end))
                        for flow, mass in (("hauled", "hauled_kg"), ("treated", "treated_kg"),
                                           ("deficit", "uncontained_kg")):
                            tracer(annual[flow], annual[mass])
                        opening = sum(s["tank"]+s["sump"] for s in pair["opening"]) if idx == 2 else 0.
                        near("collected", opening+math.fsum(s["drainage"] for s in end),
                             annual["treated"]+annual["hauled"]+annual["deficit"]+stock)
                        counts["second_years"] += 1
    return dict(counts=dict(counts), distinct_station_point_choices=climates.cache_info().misses,
                max_absolute_error=errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    review.add_files(parser)
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    rows = review.checked(data, args.pin, args.calendars, args.calendars_pin)
    return dict(study=args.pin, calendars=args.calendars_pin, **check(data, rows),
                calibrated=False, decision_grade=False, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
