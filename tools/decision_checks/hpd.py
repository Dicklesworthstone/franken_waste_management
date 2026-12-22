"""Replay the dated NOAA hourly release. Keep source coverage even when a station cannot be used."""
from collections import Counter
import csv
from datetime import date, timedelta
import gzip
import io
from pathlib import Path
import re
import sys
import tarfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch import YEARS, assets, cell, payload, require, rt
import precipitation as archive

LIMIT_M = cell.weather.LIMIT_M
MEMBERS = 2116
CSV_BYTES = 21_282_798_728
MAX_MEMBER = 18 << 20
INVENTORY = ("StnID,Lat,Lon,Elev,State/Province,Name,WMO_ID,Sample_Interval (min),UTC_Offset,"
             "POR_Date_Range,PCT_POR_Good,Last_Half_POR,PCT_Last_Half_Good,Last_Qtr_POR,PCT_Last_Qtr_Good").split(",")
SUFFIXES = ("Val", "MF", "QF", "S1", "S2")
HEADER = (["STATION", "NAME", "LATITUDE", "LONGITUDE", "ELEVATION", "DATE"]
          + [f"HR{hour:02}{suffix}" for hour in range(24) for suffix in SUFFIXES]
          + ["DlySum", "DlySumMF", "DlySumQF", "DlySumS1", "DlySumS2"])
CSV_HEADER = ('"'+'","'.join(HEADER)+'"').encode("ascii")
DATES = {y: [(date(int(y), 1, 1)+timedelta(days=i)).isoformat() for i in range(cell.weather.DAYS[int(y)])]
         for y in YEARS}
REASONS = ("absent", "calendar", "moved", "missing", "flag", "source", "partial", "sum")


def point(latitude, longitude):
    lat, lon = float(latitude), float(longitude)
    require(-90 <= lat <= 90 and -180 <= lon <= 180, "invalid hourly station coordinates")
    return [lon, lat]


def inventory(raw):
    result = {}
    with gzip.GzipFile(fileobj=io.BytesIO(raw)) as zipped:
        text = zipped.read((1 << 20)+1)
    require(len(text) <= 1 << 20, "oversized hourly inventory")
    rows = csv.reader(io.StringIO(text.decode("ascii")), strict=True)
    require(next(rows, None) == INVENTORY, "changed hourly inventory layout")
    for i, row in enumerate(rows, 2):
        require(len(row) == len(INVENTORY) and re.fullmatch("[A-Z]{3}[0-9]{8}", row[0])
                and row[0] not in result and row[7] == "15" and -12 <= int(row[8]) <= 14,
                "duplicate or invalid hourly station")
        result[row[0]] = dict(inventory_row=i, inventory_point=point(row[1], row[2]),
                              state=row[4], name=row[5], offset=int(row[8]))
    return result


def values(row):
    """Return all valid hundredths of an inch or the first failed screen on a date."""
    amounts = []
    for i in range(6, 126, 5):
        reading, measure, quality, primary, secondary = row[i:i+5]
        if reading == "-9999":
            return "missing"
        if quality != " " or measure != " ":
            return "flag"
        if (primary, secondary) != ("H", "C"):
            return "source"
        require(reading.isascii() and reading.isdecimal() and int(reading) < 9999, "invalid HPD quantity")
        amounts.append(int(reading))
    if row[127:] != [" ", " ", " ", "C"]:
        return "partial"
    if row[126] != str(sum(amounts)):
        return "sum"
    return amounts


def annual(year, records):
    """Rows must cover a whole calendar in file order. Keep the first failure and all day counts."""
    if not records:
        return dict(status="absent", rows=0)
    first, last = records[0][0], records[-1][0]
    info = dict(rows=len(records), first_row=first, last_row=last)
    if last-first+1 != len(records) or [row[5] for _, row in records] != DATES[year]:
        return dict(info, status="calendar")
    position = point(*records[0][1][2:4])
    if any(point(*row[2:4]) != position for _, row in records):
        return dict(info, status="moved")
    wet, bad = [], Counter()
    for day, (number, row) in enumerate(records):
        amounts = values(row)
        if isinstance(amounts, str):
            if not bad:
                info.update(first_bad_row=number, status=amounts)
            bad[amounts] += 1
        else:
            wet.extend([day*24+h, n] for h, n in enumerate(amounts) if n)
    if bad:
        return dict(info, failed_days=dict(bad))
    return dict(info, status="complete", point=position, wet=wet, total=sum(n for _, n in wet))


def station(key, raw):
    lines = raw.splitlines()
    require(lines and lines[0] == CSV_HEADER, "changed HPD fields")
    records = {y: [] for y in YEARS}
    for number, line in enumerate(lines[1:], 2):
        if b'","2024-' not in line and b'","2025-' not in line:
            continue
        row, = csv.reader([line.decode("ascii")], strict=True)
        require(len(row) == len(HEADER) and row[0] == key and row[5][:4] in records, "wrong HPD station or row")
        records[row[5][:4]].append((number, row))
    return {y: annual(y, rows) for y, rows in records.items()}


def members(body, catalog):
    """Consume the pinned tar in order, without writing a member to the filesystem."""
    seen, size = set(), 0
    with tarfile.open(fileobj=io.BytesIO(body), mode="r|gz", bufsize=1 << 20) as stream:
        for member in stream:
            key = member.name.removesuffix(".csv")
            require(member.name == key+".csv" and key in catalog and key not in seen and member.isfile()
                    and not member.sparse and 0 < member.size <= MAX_MEMBER, "unexpected hourly archive member")
            size += member.size
            require(size <= CSV_BYTES, "hourly archive too large")
            seen.add(key)
            with stream.extractfile(member) as source:
                raw = source.read(member.size)
            require(len(raw) == member.size, "incomplete hourly station file")
            catalog[key].update(sha256=rt.digest(raw), years=station(key, raw))
    require(seen == catalog.keys() and size == CSV_BYTES, "incomplete HPD archive")


def observations(folder, pin, cut):
    files, stamp = archive.read(folder, pin, archive.HOURLY)
    if stamp > cut:
        raise payload.Refusal(253, 5, "hourly observations unavailable", f"Retry at {stamp} or later.")
    sources, catalog = {}, {}
    try:
        for key, page in archive.pages(folder, files, stamp, archive.HOURLY):
            sources[key] = dict(url=page["url"], sha256=page["sha256"], captured_at=page["date"],
                                bytes=len(page["body"]))
            if key == "hpd-stations":
                catalog = inventory(page["body"])
                require(len(catalog) == MEMBERS, "incomplete HPD station inventory")
            elif key == "hpd-hourly":
                members(page["body"], catalog)
            del page
    except (csv.Error, tarfile.TarError, zlib.error) as exc:
        raise ValueError("invalid HPD archive") from exc
    return catalog, sources, stamp


def choose(position, catalog, year):
    """Use dated coordinates for eligibility. Inventory distances explain rejected years only."""
    matches, rejected = [], []
    for key, station_info in catalog.items():
        info = station_info["years"][year]
        complete = info["status"] == "complete"
        coordinate = info["point"] if complete else station_info["inventory_point"]
        if abs(position[1]-coordinate[1]) > .25:  # over 27 km along the meridian alone
            continue
        distance = assets.meters(position, coordinate)
        if distance <= LIMIT_M:
            (matches if complete else rejected).append((distance, key))
    return dict(eligible=[[k, d] for d, k in sorted(matches)], rejected=[[k, d] for d, k in sorted(rejected)])


def match(records, groups, catalog):
    keys = sorted({k for g in groups.values() for k in g["members"]})
    links = {k: {y: choose(records[k]["point"], catalog, y) for y in YEARS} for k in keys}
    status, summary = {}, {}
    for year in YEARS:
        status[year] = {}
        for key, group in groups.items():
            picks = [links[k][year]["eligible"] for k in group["members"]]
            if not all(picks):
                reason = "missing"
            elif len({catalog[p[0][0]]["offset"] for p in picks}) != 1:
                reason = "clock"
            else:
                reason = "complete"
            status[year][key] = reason
        eligible = [groups[k]["members"] for k, v in status[year].items() if v == "complete"]
        selected = [tuple(links[k][year]["eligible"][0][0] for k in g) for g in eligible]
        summary[year] = dict(stations=dict(Counter(s["years"][year]["status"] for s in catalog.values())),
                             linked=sum(bool(r[year]["eligible"]) for r in links.values()),
                             missing=sum(v == "missing" for v in status[year].values()),
                             clock=sum(v == "clock" for v in status[year].values()), groups=len(eligible),
                             distinct_sets=len({tuple(sorted(g)) for g in eligible}),
                             shared=sum(len(set(g)) < 3 for g in selected),
                             gauges=len({s for g in selected for s in g}))
    return links, status, summary
