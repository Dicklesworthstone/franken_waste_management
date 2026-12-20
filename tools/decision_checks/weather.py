"""Attach GHCN-Daily history to pinned atlas points and test transient storage scenarios."""
import argparse
from array import array
import base64
from collections import defaultdict
from datetime import date, datetime, timedelta
import gzip
import hashlib
from hmac import compare_digest
import io
import math
from pathlib import Path
import re
import struct
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landfill
from landfill import digest, payload, private, canonical, require, src
import us_assets as assets
import precipitation as archive

FORMAT = "fwaste-weather-v1"
YEARS = (2024, 2025)
DAYS = {y: (date(y+1, 1, 1)-date(y, 1, 1)).days for y in YEARS}
LIMIT_M = 25000
MISSING, TRACE, BAD_QUALITY, OTHER = -1, -2, -3, -4
# Raw lines, bytes after gunzip, PRCP rows for the state/territory metadata subset.
RAW = {2024: (38456072, 1382873440, 8320463), 2025: (36431093, 1313076125, 8168492)}


def stations(raw):
    result = {}
    for row, line in enumerate(raw.splitlines(), 1):
        require(len(line) == 85, "changed GHCN station layout")
        state = line[38:40].decode("ascii")
        if state not in src.STATES:
            continue
        key = line[:11]
        lon, lat = float(line[21:30]), float(line[12:20])
        elevation = float(line[31:37])
        require(re.fullmatch(rb"\w{11}", key) and key not in result and -90 <= lat <= 90 and -180 <= lon <= 180,
                "duplicate or invalid station")
        result[key] = dict(point=[lon, lat], state=state, name=line[41:71].decode("ascii").strip(),
                           elevation_m=None if elevation == -999.9 else elevation, row=row)
    return result


def quantity(value, measurement, quality):
    if quality:
        return BAD_QUALITY
    if value == b"-9999":
        return MISSING
    if measurement == b"T" and int(value) == 0:
        return TRACE
    if measurement not in (b"", b"D"):
        return OTHER
    n = int(value)
    require(0 <= n <= 32767, "unexpected GHCN precipitation")
    return n


def year_data(stream, year, catalog):
    """Only retained, digest-checked by_year files are admitted by observations()."""
    days = {(date(year, 1, 1)+timedelta(i)).strftime("%Y%m%d").encode(): i for i in range(DAYS[year])}
    size = lines = reports = 0
    values, seen = {}, {}
    for lines, line in enumerate(stream, 1):
        size += len(line)
        if line[20:26] != b",PRCP," or line[:11] not in catalog:
            continue
        key, day, _, value, measure, quality, source, clock = line.rstrip(b"\r\n").split(b",")
        if key not in values:
            values[key] = array("h", [MISSING])*len(days)
            seen[key] = bytearray(len(days))
        i = days[day]
        require(not seen[key][i] and len(measure) <= 1 and len(quality) <= 1 and len(source) <= 1,
                "duplicate station day or invalid flags")
        seen[key][i] = 1
        values[key][i] = quantity(value, measure, quality)
        reports += 1
    return values, (lines, size, reports)


def observations(folder, pin, as_of):
    files, cut = archive.read(folder, pin)
    if as_of < cut:
        raise payload.Refusal(253, 5, "weather release unavailable", "Retry at "+cut+" or later.")
    results, sources = {}, {}
    for key, page in archive.pages(folder, files, cut):
        sources[key] = dict(url=page["url"], sha256=page["sha256"], captured_at=page["date"])
        if key == "ghcn-stations":
            catalog = stations(page["body"])
        elif key[-4:].isdigit():
            year = int(key[-4:])
            with gzip.GzipFile(fileobj=io.BytesIO(page["body"])) as stream:
                results[year], metrics = year_data(stream, year, catalog)
            require(metrics == RAW[year], "unexpected GHCN population")
        del page
    return cut, sources, catalog, results


def counts(seq):
    return dict(missing=seq.count(MISSING), trace=seq.count(TRACE), flagged=seq.count(BAD_QUALITY),
                unsupported=seq.count(OTHER))


def complete(tally):
    return not (tally["missing"] or tally["flagged"] or tally["unsupported"])


def pack(seq):
    # Fixed-width signed tenths retain trace amounts and reasons for exclusions.
    return base64.b64encode(struct.pack("<"+"h"*len(seq), *seq)).decode("ascii")


def unpack(code, year):
    data = base64.b64decode(code, validate=True)
    require(len(data) == 2*DAYS[year], "wrong number of station days")
    seq = struct.unpack("<"+"h"*DAYS[year], data)
    require(min(seq) >= OTHER, "unknown precipitation flag")
    return seq


def bucket(point):
    return math.floor(point[0]*4) % 1440, math.floor(point[1]*4)


class Nearby:
    """Quarter-degree candidate bins, with a spherical distance check and deterministic ties."""
    def __init__(self, catalog, available):
        self.catalog = catalog
        self.available = available
        self.bins = defaultdict(list)
        for key in available:
            self.bins[bucket(catalog[key]["point"])].append(key)

    def match(self, point):
        if point is None:
            return {}
        x, y = bucket(point)
        # A 25 km arc spans <0.23 degrees latitude. Use the poleward bound for longitude.
        require(abs(point[1]) < 89, "outside supported atlas latitudes")
        dx = math.ceil(.92/math.cos(math.radians(abs(point[1])+.23)))
        options = []
        for col in range(x-dx, x+dx+1):
            for row in range(y-1, y+2):
                for g in self.bins.get((col % 1440, row), ()):
                    dist = assets.meters(point, self.catalog[g]["point"])
                    if dist <= LIMIT_M:
                        options.append((dist, g))
        out = {}
        options.sort()
        for year in YEARS:
            active = [(d, k) for d, k in options if year in self.available[k]]
            if not active:
                continue
            full = [(d, k) for d, k in active if self.available[k][year]]
            # Keep the closest reporting station visible even if its year is incomplete.
            out[str(year)] = [[g.decode(), d] for d, g in sorted(set(active[:1]+full[:2]))]
        return out


def points(inventory, areas):
    for name in ("national", "massachusetts"):
        for r in inventory[name]["records"]:
            if r["state"] not in src.STATES:
                continue
            yield dict(id=name+"/"+r["id"], name=r["name"], state=r["state"], city=r["city"],
                       point=r["point"], area=None)
    for (r, geometry), s in zip(landfill.footprints(inventory["massachusetts"]), areas, strict=True):
        require(s["row"] == geometry["row"] and s["id"] == r["id"], "wrong weather polygon")
        yield dict(id="terrain/"+str(s["row"]), name=r["name"], state="MA", city=r["city"],
                   point=geometry["point"], area=None if s["flags"] else s["polygon_m2"])


def link(inventory, areas, catalog, results):
    available = defaultdict(dict)
    for year, data in results.items():
        for k, seq in data.items():
            available[k][year] = complete(counts(seq))
    index = Nearby(catalog, available)
    selected, rows = set(), []
    for record in points(inventory, areas):
        links = index.match(record["point"])
        selected.update((int(y), key.encode()) for y, choices in links.items() for key, _ in choices)
        rows.append(dict(record, links=links))
    gauges = {}
    for year, k in sorted(selected):
        seq = results[year][k]
        gauge = gauges.setdefault(k.decode(), dict(catalog[k], years={}))
        gauge["years"][str(year)] = dict(counts(seq), daily=pack(seq))
    return rows, gauges


# Constant hourly supply, twelve implicit midpoint steps per hour.
def factors(tau):
    h = landfill.STEP / 3600
    decay = ((2*tau-h)/(2*tau+h))**round(1/h)
    return decay, tau*(1-decay)


COEFF = [factors(hours) for hours in landfill.TAU.values()]


def balance(seq, share=55, capacity=10, pump=3, start=0, duration=0, smooth=False):
    """Water depths in mm per m². Cold start. Account for all water through the last hour."""
    require(seq and all(n >= 0 or n == TRACE for n in seq) and share in landfill.SHARES
            and min(capacity, pump, start, duration) >= 0 and start+duration <= len(seq), "invalid storage case")
    daily = [max(0, n)/10 for n in seq]
    mean = sum(daily)/len(seq)
    (a, b), (c, d) = COEFF
    fast = slow = tank = peak = rain = pumped = excess = runoff = 0.
    backlog = needed = 0.
    rows = []
    for day, obs in enumerate(daily):
        rate = (mean if smooth else obs)/24
        x, y = rate*share/100, rate*(100-share)/100
        service = 0 if start <= day < start+duration else pump/24
        for _ in range(24):
            nf, ns = a*fast+b*x, c*slow+d*y
            runoff += fast+x-nf
            available = tank+(slow+y-ns)
            backlog = max(0., backlog+(slow+y-ns)-service)
            needed = max(needed, backlog)
            served = min(available, service)
            over = max(0., available-served-capacity)
            tank = min(capacity, available-served)
            peak = max(peak, tank)
            pumped += served
            excess += over
            rain += rate
            fast, slow = nf, ns
            require(abs(rain-(runoff+fast+slow+pumped+tank+excess)) < 1e-6 and min(fast, slow, tank) >= 0,
                    "water balance failed")
        rows.append([fast, slow, tank, excess, pumped, runoff])
    return dict(rain=rain, peak=peak, needed=needed, end=tank, held=fast+slow,
                pumped=pumped, excess=excess, runoff=runoff, rows=rows)


def observed_week(records, gauges):
    # Keep the comparison polygon and year stable across builds.
    site = next(r for r in records if r["id"] == "terrain/648")
    station = next(k for k, dist in site["links"]["2025"] if complete(gauges[k]["years"]["2025"]))
    seq = unpack(gauges[station]["years"]["2025"]["daily"], 2025)
    seq = [max(0, n) for n in seq]
    first = max(range(len(seq)-6), key=lambda i: sum(seq[i:i+7]))
    return station, first, seq[first:first+7]


def wet_scene(seq):
    model = landfill.scene(50, 55)
    model["duration"] = f"{86400*len(seq)} s"
    for i, fraction in ((0, .55), (3, .45)):
        model["elements"][i]["flow"]["held_table"] = [
            [f"{d*86400} s", f"{-v*fraction/864000000:.18f} m^3/s"] for d, v in enumerate(seq)]
    return model


def check_wet(result, seq):
    step = landfill.STEP
    n = len(seq)*86400//step
    require(result["steps"] == result["ledger_steps"] == n == len(result["samples"])-1
            and result["time_s"] == n*step and abs(result["totals"]["energy_residual_j"]) < 1e-9,
            "incomplete or unbalanced week")
    errors = []
    for j, key in enumerate(landfill.TAU):
        fraction = (.55, .45)[j]
        stored = predicted = 0.
        a, b = COEFF[j]
        for i, sample in enumerate(result["samples"]):
            t = i*step
            require(sample["time_s"] == t, "incorrect solver time")
            values = sample["values"]
            v = values[key+".volume_m3"]*1000
            q = values[key+"_out.flow_m3_s"]
            out = 0 if i == 0 and q is None else q*step*1000
            rate = seq[(t-1)//86400]*fraction/240 if t else 0
            require(min(v, out) >= 0 and abs(stored+rate*step/3600-out-v) < 1e-8, "unbalanced solver step")
            stored = v
            if t % 3600 == 0:
                predicted = a*predicted+b*rate
                errors.append(abs(v-predicted))
    require(max(errors) < 1e-7, "hourly recurrence disagrees with FrankenSim")
    return max(errors)


def proof(binary, folder, records, gauges):
    with binary.open("rb") as stream:
        require(compare_digest(hashlib.file_digest(stream, "sha256").hexdigest(), landfill.SIM),
                "unexpected FrankenSim executable")
    station, start, seq = observed_week(records, gauges)
    folder.mkdir(mode=0o700)
    path = folder/"week.json"
    private(path, canonical(wet_scene(seq)))

    def run(*flags):
        try:
            proc = subprocess.run([str(binary.resolve()), "--json", "system", path.name, *flags],
                                  cwd=folder, capture_output=True, check=False, timeout=45)
        except subprocess.TimeoutExpired as exc:
            raise payload.Refusal(253, 5, "solver timeout", "Retry the pinned solver.") from exc
        require(proc.returncode == 0, "FrankenSim failed on week.json")
        return proc.stdout

    valid = src.debris.decode_json(run("--validate"), "validation")
    raw = run()
    require(raw == run(), "solver disagreement")
    result = src.debris.decode_json(raw, "wet week")
    require(valid["valid"] is True and valid["schema"] == "frankensim.system.validation.v1"
            and result["schema"] == "frankensim.system.result.v1"
            and valid["scene_schema"] == result["scene_schema"] == "frankensim.system.v1"
            and valid["scene_digest"] == result["scene_digest"], "incorrect solver proof")
    private(folder/"week.result.json", raw)
    return dict(station=station, start=start, input_sha256=digest(canonical(wet_scene(seq))),
                output_sha256=digest(raw), scene=result["scene_digest"], max_error_mm=check_wet(result, seq))


def summarize(records, gauges):
    summary = {}
    for name in ("national", "massachusetts", "terrain"):
        rows = [r for r in records if r["id"].startswith(name+"/")]
        years = {}
        for year in map(str, YEARS):
            reporting = eligible = paired = farther = scaled = 0
            for r in rows:
                choices = r["links"].get(year, [])
                ok = [k for k, distance in choices if complete(gauges[k]["years"][year])]
                reporting += bool(choices)
                eligible += bool(ok)
                paired += len(ok) == 2
                farther += bool(ok) and ok[0] != choices[0][0]
                scaled += bool(ok) and bool(r["area"])
            years[year] = dict(reporting=reporting, eligible=eligible, paired=paired, alternate=farther, scaled=scaled)
        summary[name] = dict(records=len(rows), located=sum(bool(r["point"]) for r in rows), years=years)
    return summary


def validate_links(records, gauges, expected):
    used = set()
    available = defaultdict(dict)
    catalog = {}
    for key, gauge in gauges.items():
        require(re.fullmatch(r"[a-zA-Z0-9_]{11}", key) and gauge["state"] in src.STATES and gauge["years"]
                and -180 <= gauge["point"][0] <= 180 and -90 <= gauge["point"][1] <= 90
                and gauge["row"] in range(1, 133042), "invalid gauge")
        catalog[key.encode()] = gauge
        for year, series in gauge["years"].items():
            seq = unpack(series["daily"], int(year))
            require(year == str(int(year)) and series == dict(counts(seq), daily=pack(seq)), "invalid daily series")
            available[key.encode()][int(year)] = complete(series)
    index = Nearby(catalog, available)
    seen = set()
    for r in records:
        original = next(expected, None)
        require(original and r["id"] not in seen and r == dict(original, links=index.match(original["point"])),
                "changed asset, scaling, distance or station order")
        seen.add(r["id"])
        used.update((k, y) for y, pairs in r["links"].items() for k, _ in pairs)
    require(next(expected, None) is None and used == {(k, y) for k, s in gauges.items() for y in s["years"]},
            "missing asset or unused gauge-year")


def metadata(data, inventory, terrain, pins, pin, as_of):
    known = data["known_from"]
    if as_of < known:
        raise payload.Refusal(253, 5, "weather release unavailable", "Retry at "+known+" or later.")
    require(data["format"] == FORMAT and data["export_authorized"] is data["calibrated"]
            is data["decision_grade"] is False and data["pins"] == pins and data["solver"] == landfill.SIM
            and re.fullmatch(r"[0-9a-f]{64}", data["capture_pin"])
            and known == datetime.strptime(known, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z"
            and max(terrain["known_from"], *(d["known_from"] for d in inventory.values())) <= known
            and data["coefficients"] == [list(c) for c in COEFF], "wrong weather study, pins, clock or claim")
    require(set(data["sources"]) == set(archive.RELEASE), "incomplete GHCN release")
    last = ""
    for key, (path, sha) in archive.RELEASE.items():
        page = data["sources"][key]
        require(page["url"] == archive.ROOT+path and compare_digest(page["sha256"], sha)
                and last <= page["captured_at"] <= known, "wrong NOAA source")
        last = page["captured_at"]
    records, gauges = data["records"], data["gauges"]
    validate_links(records, gauges, points(inventory, terrain["sites"]))
    station, first, seq = observed_week(records, gauges)
    checked = data["proof"]
    require(checked["station"] == station and checked["start"] == first
            and compare_digest(checked["input_sha256"], digest(canonical(wet_scene(seq))))
            and all(re.fullmatch(r"[0-9a-f]{64}", checked[k]) for k in ("scene", "output_sha256"))
            and 0 <= checked["max_error_mm"] < 1e-7, "wrong solver case")
    return dict(known_from=known, pin=pin, pins=pins, solver=landfill.SIM, stations=len(gauges),
                coverage=summarize(records, gauges), template=digest(Path(__file__).with_name("weather.html").read_bytes()))


def pulse(share):
    """Half-hour samples of a one mm daily pulse and 24 dry hours, for the 3D viewer."""
    states = [0., 0., 0., 0.]
    rows = [states.copy()]
    for i in range(96):
        for j, tau in enumerate(landfill.TAU.values()):
            rate = (share if not j else 100-share)/2400 if i < 48 else 0.
            decay = math.sqrt(COEFF[j][0])
            store = decay*states[j] + tau*(1-decay)*rate
            states[j+2] += states[j]+rate/2-store
            states[j] = store
        rows.append(states.copy())
    return rows


def terrain_input(data, pin):
    series = {}
    links = {}
    for r in data["records"]:
        if not r["id"].startswith("terrain/"):
            continue
        choices = []
        for year, stations in sorted(r["links"].items(), reverse=True):
            for k, m in stations:
                info = data["gauges"][k]["years"][year]
                if complete(info):
                    seq = unpack(info["daily"], int(year))
                    tag = year+"/"+k
                    series[tag] = dict(daily=info["daily"], wet=seq.index(max(seq)))
                    choices.append(dict(key=tag, meters=m))
        links[r["id"].split("/")[1]] = choices
    return dict(pin=pin, links=links, series=series, response={str(s): pulse(s) for s in landfill.SHARES})


def render(data, pin, summary):
    template = Path(__file__).with_name("weather.html").read_bytes()
    require(template.count(b"__WEATHER__") == 1, "invalid weather template")
    content = canonical(dict(data, pin=pin, coverage=summary["coverage"])).replace(b"<", b"\\u003c")
    return template.replace(b"__WEATHER__", content)


def prepare(args):
    cut = args.as_of
    require(datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == cut, "invalid cutoff")
    pins = {k: getattr(args, k+"_pin") for k in ("national", "massachusetts", "terrain")}
    inventories = {k: assets.load(getattr(args, k), pins[k], cut) for k in ("national", "massachusetts")}
    require(inventories["national"]["scope"] == "rcra" and inventories["massachusetts"]["scope"] == "massdep"
            and inventories["national"]["base_pin"] == inventories["massachusetts"]["base_pin"], "mixed inventories")
    terrain = src.debris.decode_json(payload.verified(args.terrain, pins["terrain"], assets.LIMIT), "terrain")
    landfill.metadata(terrain, inventories["massachusetts"], pins["massachusetts"], pins["terrain"], cut)
    stamp, sources, catalog, results = observations(args.capture, args.receipt, cut)
    rows, gauges = link(inventories, terrain["sites"], catalog, results)
    run = proof(args.binary, args.scenes, rows, gauges)
    study = dict(format=FORMAT, export_authorized=False, decision_grade=False, calibrated=False, pins=pins,
                 capture_pin=args.receipt, known_from=max(stamp, terrain["known_from"], inventories["national"]["known_from"]),
                 sources=sources, records=rows, gauges=gauges, solver=landfill.SIM, proof=run,
                 coefficients=[list(c) for c in COEFF])
    raw = canonical(study)
    pin = digest(raw)
    meta = metadata(study, inventories, terrain, pins, pin, cut)
    private(args.out, raw)
    return dict(pin=pin, known_from=study["known_from"], stations=len(gauges), coverage=meta["coverage"],
                proof=run, export_authorized=False)


def original_day(stream, station, day, expected):
    prefix = f"{station},{day:%Y%m%d},PRCP,".encode("ascii")
    match = None
    for row, raw in enumerate(stream, 1):
        if raw.startswith(prefix):
            require(match is None, "duplicate station day")
            value, measure, quality, source, clock = raw[len(prefix):].rstrip(b"\r\n").split(b",")
            require(quantity(value, measure, quality) == expected, "gauge-day disagrees with NOAA")
            match = dict(row=row, row_sha256=digest(raw), reported_value=int(value),
                         measurement=measure.decode("ascii"), quality=quality.decode("ascii"),
                         source=source.decode("ascii"), observation_time=clock.decode("ascii") or None)
    require(match is not None or expected == MISSING, "absent station day represented as data")
    return match


def audit(args):
    day, key = date.fromisoformat(args.date), args.station
    require(day.year in YEARS and day.isoformat() == args.date and re.fullmatch(r"[a-zA-Z0-9_]{11}", key)
            and datetime.strptime(args.as_of, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == args.as_of,
            "invalid day, station or cutoff")
    study = src.debris.decode_json(payload.verified(args.study, args.pin, assets.LIMIT), "weather")
    require(study["format"] == FORMAT and study["export_authorized"] is study["decision_grade"]
            is study["calibrated"] is False, "incorrect weather study")
    files, stamp = archive.read(args.capture, study["capture_pin"])
    if max(stamp, study["known_from"]) > args.as_of:
        raise payload.Refusal(253, 5, "study unavailable", "Retry at "+max(stamp, study["known_from"])+" or later.")
    station = study["gauges"].get(key)
    if not station or str(day.year) not in station["years"]:
        raise payload.Refusal(253, 5, "series unavailable", "Choose a gauge and year shown together in this edition.")
    seq = unpack(station["years"][str(day.year)]["daily"], day.year)
    value = seq[(day-date(day.year, 1, 1)).days]
    status = {MISSING: "missing", TRACE: "trace", OTHER: "unsupported", BAD_QUALITY: "flagged"}.get(value, "reported")
    for name, page in archive.pages(args.capture, files, stamp):
        require(study["sources"][name] == dict(url=page["url"], sha256=page["sha256"], captured_at=page["date"]),
                "changed NOAA provenance")
        if name == "ghcn-stations":
            source = stations(page["body"])[key.encode()]
            require(station == dict(source, years=station["years"]), "station metadata disagrees with NOAA")
        if name == f"ghcn-{day.year}":
            with gzip.GzipFile(fileobj=io.BytesIO(page["body"])) as stream:
                match = original_day(stream, key, day, value)
        del page
    return dict(date=args.date, station=key, station_row=station["row"], element="PRCP", status=status,
                tenths_mm=value if value >= 0 else None, original=match, study=args.pin, capture=study["capture_pin"],
                annual=study["sources"][f"ghcn-{day.year}"], export_authorized=False)


def main():
    root = argparse.ArgumentParser(description=__doc__)
    sub = root.add_subparsers(dest="command", required=True)
    parser = sub.add_parser("build", help="build a pinned precipitation study")
    day = sub.add_parser("day", help="verify the original gauge-day in the retained NOAA archive")
    day.add_argument("--study", type=Path, required=True)
    day.add_argument("--capture", type=Path, required=True)
    for key in ("station", "date", "pin", "as-of"):
        day.add_argument("--"+key, required=True)
    for key in ("national", "massachusetts", "terrain"):
        parser.add_argument("--"+key, type=Path, required=True)
        parser.add_argument("--"+key+"-pin", required=True)
    for key in ("out", "scenes", "binary", "capture"):
        parser.add_argument("--"+key, type=Path, required=True)
    for key in ("receipt", "as-of"):
        parser.add_argument("--"+key, required=True)
    args = root.parse_args()
    return audit(args) if args.command == "day" else prepare(args)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
