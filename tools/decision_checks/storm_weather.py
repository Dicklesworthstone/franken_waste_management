"""Select individual, complete climate years for an illustrative cell at each reported point."""
from array import array
from collections import Counter, defaultdict
from datetime import date, timedelta
import gzip
import io
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import weather
from weather import archive, require, DAYS, YEARS

GAP = -32768


def extrema(value, flag, quality):
    if quality or value == b"-9999" or flag not in (b"", b"H"):
        return GAP
    return int(value)


def read_year(stream, year, catalog):
    """One traverse per retained file. No climatology, carry-forward, or station mosaics."""
    dates = {(date(year, 1, 1) + timedelta(d)).strftime("%Y%m%d").encode(): d for d in range(DAYS[year])}
    values, seen, hourly = {}, {}, defaultdict(int)
    counts = Counter()
    lines = size = 0
    for lines, line in enumerate(stream, 1):
        size += len(line)
        element = line[21:25]
        if element not in (b"PRCP", b"TMAX", b"TMIN") or line[:11] not in catalog:
            continue
        key, day, kind, raw, flag, quality, source, clock = line.rstrip(b"\r\n").split(b",")
        require(kind == element and max(len(flag), len(quality), len(source)) <= 1, "changed GHCN-Daily layout")
        counts[element] += 1
        series = key, kind
        rain = kind == b"PRCP"
        if series not in values:
            seen[series] = bytearray(len(dates))
            values[series] = array("h", [weather.MISSING if rain else GAP])*len(dates)
        i = dates[day]
        require(not seen[series][i], "duplicate daily climate measurement")
        seen[series][i] = 1
        if rain:
            values[series][i] = weather.quantity(raw, flag, quality)
        else:
            hourly[key] += flag == b"H"
            values[series][i] = extrema(raw, flag, quality)
    rain = {key: seq for (key, k), seq in values.items() if k == b"PRCP"}
    temperatures = {}
    for (key, k), low in values.items():
        if k != b"TMIN" or GAP in low:
            continue
        high = values.get((key, b"TMAX"))
        if high is None or GAP in high or any(a > b for a, b in zip(low, high, strict=True)):
            continue
        temperatures[key] = (low, high, hourly[key])
    return rain, temperatures, dict(lines=lines, size=size, rain=counts[b"PRCP"], low=counts[b"TMIN"],
                                   high=counts[b"TMAX"], paired=len(temperatures))


def collect(folder, receipt, cut):
    files, known = archive.read(folder, receipt)
    require(cut >= known, "weather archive after the requested cutoff")
    rain, temperature, census = {}, {}, {}
    for name, page in archive.pages(folder, files, known):
        if name == "ghcn-stations":
            catalog = weather.stations(page["body"])
        elif name[-4:].isdigit():
            y = int(name[-4:])
            with gzip.GzipFile(fileobj=io.BytesIO(page["body"])) as f:
                rain[y], temperature[y], record = read_year(f, y, catalog)
            require((record["lines"], record["size"], record["rain"]) == weather.RAW[y],
                    "unexpected daily archive population")
            census[str(y)] = record
    return catalog, rain, temperature, census


def index(catalog, values, is_rain):
    valid = defaultdict(dict)
    for y, entries in values.items():
        for key, seq in entries.items():
            valid[key][y] = not is_rain or weather.complete(weather.counts(seq))
    return weather.Nearby(catalog, valid)


def attach(rows, original, catalog, rain, temperature):
    """Rebuild the original station assignment, then assign new points on the same terms."""
    precipitation = index(catalog, rain, True)
    thermometers = index(catalog, temperature, False)
    reference = {r["id"].split("/", 1)[1]: r for r in original["records"] if r["id"].startswith("national/")}
    stations, selected = {}, set()
    for key, row in rows.items():
        options = precipitation.match(row["point"])
        if row["source"] != "echo":
            require(reference[key]["links"] == options and reference[key]["point"] == row["point"],
                    "weather and relief locations differ")
        temps = thermometers.match(row["point"])
        row["rain"] = {}
        row["temp"] = {}
        for y in YEARS:
            year = str(y)
            good = [[name, distance] for name, distance in options.get(year, ())
                    if precipitation.available[name.encode()][y]]
            if not good:
                continue
            row["rain"][year] = good
            for name, _ in good:
                selected.add((name, year, "rain"))
            if year in temps:
                first = temps[year][0]
                row["temp"][year] = first
                selected.add((first[0], year, "temp"))
    for name, year, kind in sorted(selected):
        key = name.encode()
        station = stations.setdefault(name, dict(catalog[key], years={}))
        entry = station["years"].setdefault(year, {})
        if kind == "rain":
            seq = rain[int(year)][key]
            entry.update(rain=weather.pack(seq), trace=seq.count(weather.TRACE))
            prior = original["gauges"].get(name, {}).get("years", {}).get(year)
            if prior:
                require(prior["daily"] == entry["rain"], "different precipitation at shared gauge")
        else:
            low, high, hourly = temperature[int(year)][key]
            entry.update(minimum=weather.pack(low), maximum=weather.pack(high), hourly=hourly)
    return stations
