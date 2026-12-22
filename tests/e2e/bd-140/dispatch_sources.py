"""Reconstruct the dispatch geography and weather choices directly from the two pinned parent indexes."""
import argparse
import base64
from collections import Counter
from itertools import combinations
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
from dispatch import assets, canonical, load, payload, require, src


def xyz(point):
    x, y = map(math.radians, point)
    return math.cos(x)*math.cos(y), math.sin(x)*math.cos(y), math.sin(y)


def arc(a, b):
    chord = math.dist(xyz(a), xyz(b))
    return round(2*6371008.8*math.asin(min(chord/2, 1)))


def surface(patch):
    """Select neighbours by rise/run in float, then flood uphill through a reverse adjacency list."""
    n = 65
    require(patch["valid"] == n*n, "incomplete dispatch terrain")
    z = struct.unpack("<4225h", base64.b64decode(patch["heights"], validate=True))
    require(min(z) >= 0, "unexpected missing terrain code")
    upstream = [[] for _ in z]
    stops = set()
    moves = [(i+n*j, math.hypot(i, j)) for i in range(-1, 2) for j in range(-1, 2) if i or j]
    for y in range(1, n-1):
        for x in range(1, n-1):
            at = x+n*y
            slope, dest = max((((z[at]-z[at+d])/length, at+d) for d, length in moves), key=lambda pair: pair[0])
            if slope > 0:
                upstream[dest].append(at)
            else:
                stops.add(at)
    counts = []
    for shift in (0, -4, 4, -4*n, 4*n):
        square = {x+y*n+shift for x in range(28, 37) for y in range(28, 37)}
        stack, visited = list(square), set(square)
        while stack:
            current = stack.pop()
            for parent in upstream[current]:
                if parent not in visited:
                    visited.add(parent)
                    stack.append(parent)
        counts.append(len(visited-square)*625)
        if shift == 0:
            inside = len(square & stops)
    return dict(cell_m2=50625, upslope_m2=counts[0], offsets_m2=counts, interior_stops=inside,
                center_dm=z[2112]+patch["low_dm"])


def series(station, y, kind):
    raw = base64.b64decode(station["years"][y][kind], validate=True)
    return struct.unpack("<366h" if y == "2024" else "<365h", raw)


def gauges(record, stations, keys, counts):
    for y, pairs in record["rain"].items():
        require(y in ("2024", "2025") and 0 < len(pairs) <= 2
                and pairs == sorted(pairs, key=lambda p: (p[1], p[0])), "different station order")
        for name, distance in pairs:
            station = stations[name]
            rain = series(station, y, "rain")
            require(distance == arc(record["point"], station["point"]) <= 25000
                    and min(rain) >= -2 and -1 not in rain and rain.count(-2) == station["years"][y]["trace"],
                    "incomplete or displaced gauge")
            counts["rain_links"] += 1
            keys.add(name)
        if y in record["temp"]:
            name, distance = record["temp"][y]
            g = stations[name]
            require(distance == arc(record["point"], g["point"]) <= 25000 and
                    all(-32768 < lo <= hi for lo, hi in zip(series(g, y, "minimum"), series(g, y, "maximum"),
                                                          strict=True)), "invalid temperature pair")
            counts["thermal_links"] += 1
            keys.add(name)
    earlier, later = record["rain"]["2024"], record["rain"]["2025"]
    shared = [(max(da, db), da+db, a) for a, da in earlier for b, db in later if a == b]
    return min(shared)[-1] if shared else None


def audit(data, water, relief):
    source = {k: row for k, row in water["records"].items() if row["source"] == "hh"}
    require(data["records"].keys() == source.keys() and water["response"] == data["response"]
            and data["known_from"] == water["known_from"] and data["relief_pin"] == water["pins"]["relief"],
            "different HH universe, calendar or reflection of parents")
    series_keys, counts, ready, common = set(), Counter(), [], set()
    for k, record in source.items():
        actual = data["records"][k]
        require(all(actual[name] == record[name] for name in
                    ("point", "name", "city", "state", "grid", "rain", "temp", "links"))
                and relief["records"][k]["point"] == record["point"], "source row changed")
        if not record["full"]:
            counts["missing_terrain"] += 1
            require(actual["status"] == "missing_terrain" and k not in data["groups"], "terrain omission")
        elif set(record["rain"]) != {"2024", "2025"}:
            counts["missing_rain"] += 1
            require(actual["status"] == "missing_rain" and k not in data["groups"], "rain omission")
        else:
            ready.append(k)
            pin = gauges(record, water["stations"], series_keys, counts)
            require(actual["common"] == pin and surface(relief["patches"][record["grid"]]) == actual["cell"],
                    "common gauge or projected terrain differs at "+k)
            if pin:
                common.add(k)
    require(data["stations"].keys() == series_keys
            and all(data["stations"][k] == water["stations"][k] for k in series_keys), "different weather archive")
    candidates = {k: {} for k in ready}
    for a, b in combinations(ready, 2):
        dist = arc(source[a]["point"], source[b]["point"])
        if dist > 60000:
            continue
        counts["within_radius"] += 1
        if dist < 3000:
            counts["too_close"] += 1
        elif set(source[a]["links"]) & set(source[b]["links"]):
            counts["same_link"] += 1
        else:
            candidates[a][b] = candidates[b][a] = dist
    sets, members = set(), set()
    for k, around in candidates.items():
        require(len(around) == data["records"][k]["neighbours"], "wrong neighbour count")
        pairs = []
        for a, b in combinations(around, 2):
            if (arc(source[a]["point"], source[b]["point"]) >= 3000
                    and not set(source[a]["links"]) & set(source[b]["links"])):
                pairs.append(sorted([(around[a], a), (around[b], b)]))
        if not pairs:
            require(k not in data["groups"] and data["records"][k]["status"] == "no_pair", "invalid group")
            counts["no_pair"] += 1
            continue
        (da, a), (db, b) = min(pairs)
        ids = [k, a, b]
        second = arc(source[a]["point"], source[b]["point"])
        require(data["groups"][k] == dict(members=ids, radial_m=[0, da, db], separation_m=second)
                and data["records"][k]["status"] == "complete", "different group at "+k)
        members.update(ids)
        sets.add(frozenset(ids))
        counts["groups"] += 1
        counts["common"] += set(ids) <= common
        for year in ("2024", "2025"):
            counts["shared"+year] += len({source[x]["rain"][year][0][0] for x in ids}) < 3
            counts["alternate"+year] += all(len(source[x]["rain"][year]) > 1 for x in ids)
            counts["temperature"+year] += all(year in source[x]["temp"] for x in ids)
    summary = dict(anchors=len(source), members=len(members), distinct_sets=len(sets),
                   years={y: {k: counts[k+y] for k in ("shared", "temperature", "alternate")} for y in ("2024", "2025")},
                   **{k: counts[k] for k in ("groups", "common", "missing_terrain", "missing_rain", "no_pair")})
    require(summary == data["summary"] and counts["groups"] == len(data["groups"]), "different coverage totals")
    return dict(summary=summary, full_surfaces=len(ready), weather_stations=len(series_keys),
                **{k: counts[k] for k in ("rain_links", "thermal_links", "within_radius", "too_close", "same_link")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("study", "storm", "relief"):
        parser.add_argument("--"+name, type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    parents = []
    for name in ("storm", "relief"):
        raw = payload.verified(getattr(args, name), data[name+"_pin"], assets.LIMIT)
        parent = src.debris.decode_json(raw, name)
        require(canonical(parent) == raw and parent["export_authorized"] is parent["decision_grade"] is False,
                "unexpected study parent")
        parents.append(parent)
    return dict(audit(data, *parents), study=args.pin, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
