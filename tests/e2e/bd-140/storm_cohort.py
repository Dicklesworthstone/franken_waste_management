"""Generate the private Python results that the offline browser must reproduce."""
import argparse
import base64
from collections import Counter
import hashlib
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import storm_case as case
from storm import assets, canonical, counts, load, payload, require, src

METRICS = ("rain", "runon", "input", "excluded", "surface", "held", "snow_m3", "peak", "peak_sump",
           "sump", "tank", "pumped", "treated", "hauled", "deficit", "first", "trips", "blocked_hours",
           "limited_hours", "input_kg", "treated_kg", "hauled_kg", "residual_kg", "uncontained_kg", "service_usd")


def check(r):
    """Check separately accumulated ledgers, with no conditioning on outcome."""
    water = sum(r[k] for k in ("excluded", "surface", "held", "treated", "hauled", "deficit"))
    tracer = sum(r[k] for k in ("treated_kg", "hauled_kg", "residual_kg", "uncontained_kg"))
    require(math.isclose(water, r["input"], rel_tol=1e-10, abs_tol=1e-6)
            and math.isclose(tracer, r["input_kg"], rel_tol=1e-10, abs_tol=1e-8)
            and math.isclose(r["pumped"], r["tank"]+r["treated"]+r["hauled"], abs_tol=1e-6)
            and r["peak"] <= case.DEFAULT["tank"]+1e-9 and r["peak_sump"] <= case.DEFAULT["sump"]+1e-9,
            "storm cohort ledger mismatch")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for k in ("study", "relief", "out"):
        parser.add_argument("--"+k, type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--thermal", action="store_true", help="only run paired temperature cases")
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    base = src.debris.decode_json(payload.verified(args.relief, data["pins"]["relief"], assets.LIMIT), "relief")
    params = case.options(dict(thermal=args.thermal))
    coeff = data["response"]["coefficients"]
    results = []
    years, deficits = Counter(), Counter()
    worst = dict(m3=0., kg=0.)
    for k, row in sorted(data["records"].items()):
        if not row["full"]:
            continue
        source = data if row["source"] == "echo" else base
        grid = source["patches"][row["grid"]]
        heights = struct.unpack("<4225h", base64.b64decode(grid["heights"], validate=True))
        terrain = case.drainage(heights, params)
        for year in sorted(row["temp"] if args.thermal else row["rain"]):
            station, rain, temperature = case.forcing(data, k, year, None, args.thermal)
            r = case.solve(rain, temperature, terrain, coeff, params)
            check(r)
            results.append([k, year, station, terrain["offsets_m2"], [r[f] for f in METRICS]])
            worst = {unit: max(err, r["error_"+unit]) for unit, err in worst.items()}
            years[year] += 1
            deficits[year] += r["first"] is not None
            if len(results) % 1000 == 0:
                print(len(results), "point-years checked", file=sys.stderr, flush=True)
    cohort = counts(list(data["records"].values()))["years"]
    require(years == {y: cohort[y]["thermal" if args.thermal else "runnable"] for y in cohort} and results,
            "different storm population")
    raw = canonical(dict(study=args.pin, params=params, metrics=list(METRICS), rows=results))
    assets.private(args.out, raw)
    return dict(sha256=hashlib.sha256(raw).hexdigest(), checked=len(results), thermal=args.thermal, years=years,
                max_errors=worst, scenarios_with_shortfalls=deficits, calibrated=False, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
