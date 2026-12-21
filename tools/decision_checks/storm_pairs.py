"""Controlled contrasts at directly linked landfill records. All annual inputs are local and pinned."""
import argparse
import base64
from collections import Counter
from functools import lru_cache
import hashlib
from hmac import compare_digest
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import storm_case as case
from storm import assets, canonical, load, payload, require, src, climate

FORMAT = "fwaste-storm-pairs-v1"


def joint(a, b, year):
    """Rank a shared station symmetrically, so interchanging A and B cannot change the anchor."""
    if not a["full"] or not b["full"]:
        return "terrain", []
    x, y = (dict(r["rain"].get(year, ())) for r in (a, b))
    if not x or not y:
        return "rain", []
    common = sorted(x.keys() & y.keys(), key=lambda k: (max(x[k], y[k]), x[k]+y[k], k))
    return ("ready" if common else "disjoint"), common


def contrast(values):
    """Use signed cubic metres for B minus A, G2 minus G1 and the difference of those changes."""
    require(len(values) in (1, 2) and all(len(v) == 2 for v in values), "incomplete comparison table")
    ab = [b-a for a, b in values]
    point_flip = any((a > 0) != (b > 0) for a, b in values)
    if len(values) < 2:
        return dict(delta=ab[0], point_flip=point_flip, gauge_flip=None, gauge=None, interaction=None)
    gauge_flip = any((x > 0) != (y > 0) for x, y in zip(*values, strict=True))
    return dict(delta=sum(ab)/2, point_flip=point_flip, gauge_flip=gauge_flip,
                gauge=(sum(values[1])-sum(values[0]))/2, interaction=ab[1]-ab[0])


def summarize(rows):
    states = Counter(r["status"] for r in rows)
    ready = [r for r in rows if r["status"] == "ready"]
    both = [r for r in ready if len(r["stations"]) == 2]
    return dict(pairs=len(rows), reasons=states, two=len(both),
                point_first=sum((r["values"][0][0] > 0) != (r["values"][0][1] > 0) for r in ready),
                point_any=sum(r["point_flip"] for r in ready),
                point_two=sum(r["point_flip"] for r in both),
                gauge_two=sum(r["gauge_flip"] for r in both),
                both_two=sum(r["point_flip"] and r["gauge_flip"] for r in both),
                reversal=sum((r["values"][0][1]-r["values"][0][0])*(r["values"][1][1]-r["values"][1][0]) < 0
                             for r in both))


def build(study, base, pin):
    """Both coordinates use a common complete gauge and the same four calendar days without an outlet."""
    records = study["records"]
    settings = case.options({})
    require(settings["start"] == -1 and settings["thermal"] is False, "different experiment calendar")
    response = study["response"]["coefficients"]

    @lru_cache(maxsize=None)
    def terrain(key):
        r = records[key]
        source = study if r["source"] == "echo" else base
        patch = source["patches"][r["grid"]]
        levels = struct.unpack("<4225h", base64.b64decode(patch["heights"], validate=True))
        return case.drainage(levels, settings)

    @lru_cache(maxsize=None)
    def outcome(key, year, station, start):
        _, rain, _ = case.forcing(study, key, year, station, False)
        solved = case.solve(rain, None, terrain(key), response, dict(settings, start=start))
        require((solved["first"] is None and solved["deficit"] == 0) or
                (solved["first"] is not None and solved["deficit"] > 0),
                "ambiguous numerical shortfall")
        return solved["start"], solved["deficit"]

    pairs = sorted((key, other) for key, rec in records.items() if rec["source"] == "echo"
                   for other in rec["links"] if other in records)
    require(len(pairs) == len(set(pairs)) and all(
        records[b]["source"] != "echo" and records[b]["links"].count(a) == 1 for a, b in pairs),
        "duplicate or asymmetric direct comparison")
    years, counts = {}, {}
    for y in map(str, climate.YEARS):
        result = []
        for a, b in pairs:
            status, stations = joint(records[a], records[b], y)
            row = dict(a=a, b=b, status=status, stations=stations)
            result.append(row)
            if status != "ready":
                continue
            require(len(stations) <= 2, "too many common gauges")
            values = []
            anchor = -1
            for station in stations:
                # The second gauge never picks a different interruption.
                start, left = outcome(a, y, station, anchor)
                other_start, right = outcome(b, y, station, anchor)
                require(start == other_start and (anchor < 0 or start == anchor), "different interruption dates")
                anchor = start
                values.append([left, right])
            row.update(start=anchor, values=values, **contrast(values))
            if records[a]["point"] == records[b]["point"]:
                require(all(x == z for x, z in values), "identical points generated different shortfalls")
        years[y] = result
        counts[y] = summarize(result)
    return dict(format=FORMAT, study=pin, settings=settings, years=years, counts=counts,
                distinct_runs=outcome.cache_info().misses, calibrated=False, decision_grade=False,
                export_authorized=False, identity_resolved=False)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--study", type=Path, required=True)
    ap.add_argument("--pin", required=True)
    ap.add_argument("--relief", type=Path, required=True)
    ap.add_argument("--as-of", required=True)
    ap.add_argument("--expect", help="digest of the paired calculations in the atlas receipt")
    ap.add_argument("--out", type=Path, help="fresh private output file for all pairs and exclusions")
    args = ap.parse_args()
    study = load(args.study, args.pin, args.as_of)
    base = src.debris.decode_json(payload.verified(args.relief, study["pins"]["relief"], assets.LIMIT), "terrain")
    result = build(study, base, args.pin)
    raw = canonical(result)
    pin = hashlib.sha256(raw).hexdigest()
    require(args.expect is None or compare_digest(args.expect, pin), "different paired comparisons")
    if args.out:
        assets.private(args.out, raw)
    return dict(pin=pin, **{k: v for k, v in result.items() if k != "years"})


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
