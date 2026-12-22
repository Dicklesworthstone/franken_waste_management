"""Check the HPD screen from every CSV row and recompute nearest stations using 3D chords."""
import argparse
from calendar import isleap
from collections import Counter, defaultdict
import csv
from datetime import date
import gzip
import hashlib
import io
from pathlib import Path
import sys
import tarfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch_sources import arc, assets, canonical, load, payload, require, src
import precipitation

YEARS = ("2024", "2025")


def inspect_csv(data, station, body, tallies):
    record = data["catalog"][station]
    require(hashlib.sha256(body).hexdigest() == record["sha256"], "different HPD member")
    found = defaultdict(list)
    # Deliberately parse every row, including years the study's byte filter skips.
    with io.TextIOWrapper(io.BytesIO(body), encoding="ascii", newline="") as stream:
        rows = csv.DictReader(stream, strict=True)
        for row in rows:
            require(row["STATION"] == station and None not in row, "foreign or extra HPD fields")
            year = row["DATE"][:4]
            if year in YEARS:
                found[year].append((rows.line_num, row))
        tallies["rows"] += rows.line_num-1
    for year in YEARS:
        observed = record["years"][year]
        expected = found[year]
        n = len(expected)
        tallies["year_rows"] += n
        require(observed["rows"] == n, "different source calendar count")
        if n:
            require((expected[0][0], expected[-1][0]) == (observed["first_row"], observed["last_row"]),
                    "wrong HPD row references")
        start = date(int(year), 1, 1).toordinal()
        coords = {(float(r["LONGITUDE"]), float(r["LATITUDE"])) for _, r in expected}
        if not n:
            status = "absent"
        elif (n != 365+isleap(int(year)) or expected[-1][0]-expected[0][0]+1 != n
              or any(date.fromisoformat(r["DATE"]).toordinal() != start+i for i, (_, r) in enumerate(expected))):
            status = "calendar"
        elif len(coords) != 1:
            status = "moved"
        else:
            wet, failures = {}, {}
            for day, (line, r) in enumerate(expected):
                total = 0
                for hour in range(24):
                    prefix = "HR"+str(hour).zfill(2)
                    depth = int(r[prefix+"Val"])
                    if depth == -9999:
                        failures[line] = "missing"
                    elif r[prefix+"MF"].strip() or r[prefix+"QF"].strip():
                        failures[line] = "flag"
                    elif r[prefix+"S1"]+r[prefix+"S2"] != "HC":
                        failures[line] = "source"
                    if line in failures:
                        break
                    require(depth >= 0, "negative HPD depth")
                    total += depth
                    if depth:
                        wet[24*day+hour] = depth
                if line not in failures:
                    if any(r[k].strip() for k in ("DlySumMF", "DlySumQF", "DlySumS1")) or r["DlySumS2"] != "C":
                        failures[line] = "partial"
                    elif int(r["DlySum"]) != total:
                        failures[line] = "sum"
            if failures:
                first = min(failures)
                require(first == observed["first_bad_row"] and Counter(failures.values()) == observed["failed_days"],
                        "different flagged observation dates")
                status = failures[first]
            else:
                status = "complete"
                require(tuple(observed["point"]) in coords and sum(wet.values()) == observed["total"],
                        "wrong annual point or depth")
                tallies["complete_hours"] += 24*n
                if "wet" in observed:
                    require(observed["wet"] == [[h, q] for h, q in wet.items()], "changed hourly amount or clock")
                    tallies["retained_years"] += 1
                    tallies["retained_hours"] += 24*n
                    tallies["wet_hours"] += len(wet)
        require(observed["status"] == status, "different HPD screen for "+station+" in "+year)
        tallies["station_years"] += 1


def sources(data, folder):
    files, stamp = precipitation.read(folder, data["receipt"], precipitation.HOURLY)
    require(stamp == data["received_at"], "different archive cutoff")
    totals, seen = Counter(), set()
    for name, page in precipitation.pages(folder, files, stamp, precipitation.HOURLY):
        require(data["sources"][name] == dict(bytes=len(page["body"]), url=page["url"], sha256=page["sha256"],
                                               captured_at=page["date"]), "different HPD archive metadata")
        if name == "hpd-stations":
            with gzip.open(io.BytesIO(page["body"]), "rt", encoding="ascii", newline="") as source:
                for line, row in enumerate(csv.DictReader(source, strict=True), 2):
                    s = data["catalog"][row["StnID"]]
                    require(s["inventory_row"] == line and s["name"] == row["Name"] and s["state"] == row["State/Province"]
                            and [float(row["Lon"]), float(row["Lat"])] == s["inventory_point"]
                            and int(row["UTC_Offset"]) == s["offset"], "changed station metadata")
                    totals["stations"] += 1
        elif name == "hpd-hourly":
            with tarfile.open(fileobj=io.BytesIO(page["body"]), mode="r|gz", bufsize=512 << 10) as archive:
                for member in archive:
                    key = Path(member.name).stem
                    require(member.name == key+".csv" and member.isfile() and key not in seen
                            and 0 < member.size < 20 << 20, "unexpected HPD member")
                    seen.add(key)
                    with archive.extractfile(member) as source:
                        inspect_csv(data, key, source.read(member.size), totals)
    require(totals["stations"] == len(seen) == 2116 and data["catalog"].keys() == seen, "incomplete station replay")
    return totals


def choices(data, fleet):
    require(data["groups"] == fleet["groups"] and data["response"] == fleet["response"]
            and data["records"].keys() == data["links"].keys() ==
            {i for g in fleet["groups"].values() for i in g["members"]}, "changed comparison population")
    kept, totals = set(), Counter()
    for key, record in data["records"].items():
        original = fleet["records"][key]
        require(record == {k: original[k] for k in ("name", "city", "state", "point", "cell")}, "changed HH source")
        for year in YEARS:
            candidates, bad = [], []
            for k, site in data["catalog"].items():
                info = site["years"][year]
                ok = info["status"] == "complete"
                dist = arc(original["point"], info["point"] if ok else site["inventory_point"])
                if dist <= 25000:
                    (candidates if ok else bad).append((dist, k))
                totals["station_distances"] += 1
            observed = data["links"][key][year]
            for field, pairs in (("eligible", candidates), ("rejected", bad)):
                require(observed[field] == [[k, d] for d, k in sorted(pairs)], "changed hourly candidates")
            if candidates:
                kept.add((min(candidates)[1], year))
                totals["linked_"+year] += 1
    require(kept == {(k, y) for k, r in data["catalog"].items() for y in YEARS if "wet" in r["years"][y]},
            "retained station series differ")
    for year in YEARS:
        for key, group in fleet["groups"].items():
            gauges = [data["links"][k][year]["eligible"] for k in group["members"]]
            clocks = {data["catalog"][g[0][0]]["offset"] for g in gauges if g}
            status = "missing" if [] in gauges else "complete" if len(clocks) == 1 else "clock"
            require(status == data["support"][year][key], "different group clock or coverage")
            totals[status+"_"+year] += 1
    return totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("study", "archive", "dispatch"):
        parser.add_argument("--"+name, type=Path, required=True)
    for name in ("pin", "dispatch-pin", "receipt", "as-of"):
        parser.add_argument("--"+name, required=True)
    a = parser.parse_args()
    data = src.debris.decode_json(payload.verified(a.study, a.pin, assets.LIMIT), "HPD")
    parent = load(a.dispatch, a.dispatch_pin, a.as_of)
    require(data["dispatch_pin"] == a.dispatch_pin and data["receipt"] == a.receipt
            and data["known_from"] == max(data["received_at"], parent["known_from"]) <= a.as_of
            and data["measured_leachate"] is data["onsite_weather"] is data["export_authorized"] is False,
            "different hourly observations or claims")
    try:
        counts = sources(data, a.archive)
    except (csv.Error, tarfile.TarError, zlib.error) as exc:
        raise ValueError("invalid HPD source") from exc
    counts.update(choices(data, parent))
    return dict(pin=a.pin, counts=dict(counts), decision_grade=False, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
