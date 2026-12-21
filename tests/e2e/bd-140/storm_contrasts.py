"""Reconstruct controls and denominators from the original records. Replay every retained contrast in Chrome."""
import base64
from collections import Counter
from hmac import compare_digest
import math
import struct

import atlas_release as atlas
from atlas_release import assets, payload, require


def read_pairs(entry, receipt):
    view = receipt["views"]["storm"]
    html = payload.verified(entry / "storm.html", receipt["files"]["storm.html"], 2*assets.LIMIT)
    tag = b'<script type="application/json" id="study">'
    require(html.count(tag) == 1, "ambiguous embedded study")
    raw, end, _ = html.split(tag, 1)[1].partition(b"</script>")
    require(end and raw, "missing embedded data")
    page = assets.src.debris.decode_json(raw, "browser study")
    pairs = page["pairs"]
    require(compare_digest(page["pin"], view["pin"]) and compare_digest(pairs["study"], view["pin"])
            and compare_digest(page["model_pin"], view["model"]) and pairs["settings"] == page["defaults"]
            and compare_digest(page["pair_pin"], view["pairs"])
            and compare_digest(view["pairs"], atlas.digest(atlas.canonical(pairs)))
            and pairs["format"] == "fwaste-storm-pairs-v1"
            and all(pairs[k] is False for k in ("identity_resolved", "calibrated", "decision_grade", "export_authorized")),
            "unexpected paired result or claims")
    return pairs


def classify(left, right, year):
    if not all(r["full"] for r in (left, right)):
        return "terrain", []
    if any(not r["rain"].get(year) for r in (left, right)):
        return "rain", []
    ranks = [(max(x, y), x+y, a) for a, x in left["rain"][year] for b, y in right["rain"][year] if a == b]
    return ("ready" if ranks else "disjoint"), [key for _, _, key in sorted(ranks)]


def wettest(encoded, year):
    days = 366 if year == "2024" else 365
    rain = [max(0, v) for v in struct.unpack("<"+"h"*days, base64.b64decode(encoded, validate=True))]
    totals = [x+y+z for x, y, z in zip(rain[:-2], rain[1:-1], rain[2:], strict=True)]
    return totals.index(max(totals))


def verify_cases(page, rows, year, records, stations):
    attempts = set()
    order = []
    reasons = Counter()
    choices = {}
    for row in rows:
        a, b = row["a"], row["b"]
        state, gauges = classify(records[a], records[b], year)
        require((row["status"], row["stations"]) == (state, gauges), "different common gauge or omission")
        reasons[state] += 1
        if not gauges:
            require(set(row) == {"a", "b", "status", "stations"}, "unsupported contrast contains a result")
            continue
        if gauges[0] not in choices:
            choices[gauges[0]] = wettest(stations[gauges[0]]["years"][year]["rain"], year)
        start = choices[gauges[0]]
        require(row["start"] == start and 1 <= len(gauges) == len(row["values"]) <= 2, "wrong interruption or pair")
        for i, gauge in enumerate(gauges):
            requests = [(k, year, gauge, start if i else -1) for k in (a, b)]
            attempts.update(requests)
            order.append((requests, start))
    # Do not reuse the stored shortfalls or areas. Force the interactive implementation to derive them.
    output = {}
    tasks = sorted(attempts)
    for offset in range(0, len(tasks), 125):
        chunk = tasks[offset:offset+125]
        result = page.evaluate("requests=>window.StormStudy.replay(requests,false)", chunk)
        for req, computed in zip(chunk, result, strict=True):
            key, y, gauge, _, op = computed
            require((key, y, gauge) == req[:3] and op["days"] == (366 if y == "2024" else 365)
                    and (op["first"] is None) == (op["deficit"] == 0) and op["deficit"] >= 0,
                    "wrong paired trial or inconsistent first event")
            output[req] = (op["start"], op["deficit"])
    stats = dict(pairs=len(rows), reasons=reasons, two=0, point_first=0, point_any=0, point_two=0,
                 gauge_two=0, both_two=0, reversal=0)
    errors = Counter()
    numbers = Counter()

    def check(k, observed, expected):
        require(type(observed) in (float, int) and math.isclose(observed, expected, abs_tol=1e-8, rel_tol=1e-11),
                "browser disagrees on "+k)
        if k == "volume":
            require((observed > 0) == (expected > 0), "different storage status")
        errors[k] = max(errors[k], abs(observed-expected))
        numbers[k] += 1

    pending = iter(order)
    for r in rows:
        if r["status"] != "ready":
            continue
        values = []
        for reported in r["values"]:
            trials, date = next(pending)
            require(all(output[t][0] == date for t in trials), "browser changed the comparison dates")
            pair = [output[t][1] for t in trials]
            for x, y in zip(pair, reported, strict=True):
                check("volume", x, y)
            values.append(pair)
        flags = [(x == 0) != (y == 0) for x, y in values]
        stats["point_first"] += flags[0]
        stats["point_any"] += any(flags)
        require(r["point_flip"] is any(flags), "different location sensitivity")
        a, b = values[0]
        if len(values) == 1:
            require(all(r[k] is None for k in ("gauge_flip", "gauge", "interaction")), "invented second gauge")
            check("delta", b-a, r["delta"])
            continue
        c, d = values[1]
        changed = ((a == 0) != (c == 0)) or ((b == 0) != (d == 0))
        require(r["gauge_flip"] is changed, "different precipitation sensitivity")
        check("delta", (b+d-a-c)/2, r["delta"])
        check("gauge", (d-b+c-a)/2, r["gauge"])
        check("interaction", a+d-b-c, r["interaction"])
        stats["two"] += 1
        stats["point_two"] += any(flags)
        stats["gauge_two"] += changed
        stats["both_two"] += changed and any(flags)
        stats["reversal"] += (a < b and d < c) or (b < a and c < d)
    require(next(pending, None) is None, "extra comparisons")
    return dict(counts=stats, runs=len(attempts), checks=numbers, max_abs_differences=errors)


def audit(page, entry, release):
    view = release["views"]["storm"]
    study = atlas.storm.load(entry / "storm.json", view["pin"], view["known_from"])
    records = study["records"]
    pairs = read_pairs(entry, atlas.inspect(entry.parent, release["release"]))

    def source(name):
        raw = payload.verified(entry / (name+".json"), view["pins"][name], assets.LIMIT)
        return assets.src.debris.decode_json(raw, name)["records"]

    base = set(source("relief"))
    epa = source("facilities")
    expected = sorted((k, link["to"]) for k, r in epa.items() if k in records
                      for link in r["links"] if link["to"] in base)
    require(len(expected) == len(set(expected)) > 0 and pairs["years"].keys() == pairs["counts"].keys()
            == {"2024", "2025"}, "wrong contrast denominator")
    results = {}
    for year in sorted(pairs["years"]):
        rows = pairs["years"][year]
        require([(r["a"], r["b"]) for r in rows] == expected, "missing, duplicate or unordered links")
        v = verify_cases(page, rows, year, records, study["stations"])
        require(atlas.canonical(v["counts"]) == atlas.canonical(pairs["counts"][year]), "wrong contrast summary")
        results[year] = v
    require(sum(v["runs"] for v in results.values()) == pairs["distinct_runs"], "wrong number of trials")
    return dict(pin=view["pairs"], years=results)
