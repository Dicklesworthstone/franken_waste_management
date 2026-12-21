"""Screen national landfill records against the USGS work-unit index and replay paired terrain."""
import argparse
from collections import Counter, defaultdict
from contextlib import closing
from datetime import date
from decimal import Decimal
import hashlib
from hmac import compare_digest
from itertools import combinations
import math
from pathlib import Path
import re
import sqlite3
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import airspace
import landfill
import relief
import us_assets as assets
import lidar_capture as opr
from us_assets import canonical, payload, private, require, src

WESM = "https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/metadata/WESM.gpkg"
FIELDS = ("workunit", "workunit_id", "project", "project_id", "collect_start", "collect_end", "ql", "p_method",
          "dem_gsd_meters", "horiz_crs", "vert_crs", "geoid", "sourcedem_category", "sourcedem_pub_date",
          "sourcedem_link", "lpc_category", "lpc_pub_date", "metadata_link")
STATES = ("MI", "OH", "IL", "GA", "NC", "CA")
WIDTHS = range(200, 1001, 20)
FORMAT = "fwaste-lidar-v1"
CLAIMS = dict(complete_census=False, physical_capacity_claim=False, calibrated=False,
              consumption_claim=False, decision_grade=False, export_authorized=False)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def geospatial_inputs():
    try:
        import pyproj
        import rasterio
        import shapely
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing geospatial dependency",
                              "Use the Python environment with rasterio, pyproj and shapely listed in the field guide.") from exc
    return pyproj, rasterio, shapely


def checked_file(path, pin):
    require(not path.is_symlink() and path.is_file() and 0 < path.stat().st_size <= 6*1024**3,
            "invalid work-unit archive")
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024**2), b""):
            h.update(block)
    require(compare_digest(h.hexdigest(), pin), "work-unit archive differs from receipt")


def intersect(path, points):
    """One polygon at a time. Use strict interiors, preserving holes and disconnected components."""
    import pyproj
    import shapely
    lon, lat = zip(*points)
    x, y = pyproj.Transformer.from_crs(4326, 4269, always_xy=True).transform(lon, lat, errcheck=True)
    tree = shapely.STRtree(shapely.points(x, y))
    hits = [[] for _ in points]
    units, methods = {}, Counter()
    with closing(sqlite3.connect(path.resolve().as_uri()+"?mode=ro&immutable=1", uri=True)) as db:
        db.execute("pragma trusted_schema=off")
        meta = list(db.execute("select column_name,geometry_type_name,srs_id from gpkg_geometry_columns "
                               "where table_name='WESM'"))
        require(meta == [("geometry", "MULTIPOLYGON", 4269)], "unsupported WESM coordinates")
        for raw, *fields in db.execute("select geometry,"+",".join(FIELDS)+" from WESM order by fid"):
            u = dict(zip(FIELDS, fields))
            methods[u["p_method"]] += 1
            if "lidar" not in u["p_method"].lower():
                continue
            require(raw[:4] == b"GP\x00\x03" and int.from_bytes(raw[4:8], "little") == 4269,
                    "unsupported WESM geometry header")
            shape = shapely.from_wkb(raw[40:])
            require(shape.geom_type == "MultiPolygon" and not shape.is_empty, "invalid work-unit geometry")
            indices = tree.query(shape, predicate="contains")
            if len(indices):
                name = u.pop("workunit")
                require(name not in units, "duplicate work-unit name")
                units[name] = u
                for i in indices:
                    hits[i].append(name)
    require(units and methods, "no lidar work units intersect the cohort")
    return dict(units=units, hits=[sorted(v) for v in hits], methods=dict(methods))


def within_six(start, end):
    first = date.fromisoformat(start)
    last = date.fromisoformat(end)
    return (last.year-6, last.month, last.day) <= (first.year, first.month, first.day)


def mismatches(a, b):
    """Retain all failed criteria, even if more than one explains the exclusion."""
    issues = []
    if not all(u["sourcedem_category"] == "Meets" and u["sourcedem_link"] and u["sourcedem_pub_date"]
               for u in (a, b)):
        issues.append("Missing qualifying source DEM, link or publication date")
    if not all(u["dem_gsd_meters"] in (.5, 1) for u in (a, b)):
        issues.append("Spacing other than 0.5 or 1 m")
    if not (a["horiz_crs"] == b["horiz_crs"] and a["horiz_crs"].isdigit()):
        issues.append("Different or unknown horizontal CRS")
    if not a["vert_crs"] == b["vert_crs"] == "5703":
        issues.append("Missing common NAVD88 metre reference")
    geoid = (a["geoid"] or "").upper()
    if geoid != (b["geoid"] or "").upper() or geoid not in ("GEOID12A", "GEOID12B", "GEOID18"):
        issues.append("Different or unsupported geoid")
    return issues


def classify(names, units):
    order = sorted(names, key=lambda k: (units[k]["collect_start"], k))
    repeat, short, aligned, rejected = [], [], [], []
    for i, j in combinations(order, 2):
        a, b = units[i], units[j]
        if (a["collect_end"] >= b["collect_start"] or a["project"] == b["project"]
                or a["project_id"] == b["project_id"]):
            continue
        repeat.append([i, j])
        if within_six(a["collect_start"], b["collect_end"]):
            short.append([i, j])
        issues = mismatches(a, b)
        if issues:
            rejected.append(dict(pair=[i, j], reasons=issues))
        else:
            aligned.append([i, j])
    return dict(units=order, repeat=repeat, short=short, aligned=aligned, rejected=rejected)


def records(inv, catalog):
    rows, points = relief.records(inv)
    units, hits = catalog["units"], catalog["hits"]
    require(len(hits) == len(points) and set(units) == {name for v in hits for name in v}
            and all(v == sorted(set(v)) for v in hits), "unbound work-unit matches")
    for u in units.values():
        require(set(u) == set(FIELDS)-{"workunit"} and "lidar" in u["p_method"].lower()
                and u["project"] and type(u["project_id"]) is int
                and date.fromisoformat(u["collect_start"]) <= date.fromisoformat(u["collect_end"])
                and u["collect_end"] <= catalog["captured_at"][:10], "bad work-unit chronology or method")
    ranked = sorted((r for r in inv["records"] if r["id"] in rows and r["source"] == "hh"
                     and r["year"] == 2023 and r["annual_status"] == "reported"),
                    key=lambda r: (-Decimal(r["annual_t"]), int(r["reporter"])))
    for rank, r in enumerate(ranked, 1):
        rows[r["id"]].update(rank=rank, annual_t=r["annual_t"], annual_citations=r["annual_citations"])
    by_id = {r["id"]: r for r in inv["records"]}
    for key, r in rows.items():
        r["links"] = [link for link in by_id[key]["links"] if link["to"] in rows]
        idx = r.pop("grid")
        r.update(classify(hits[idx] if idx is not None else [], units))
    repeated = (rows[r["id"]] for r in ranked if rows[r["id"]]["repeat"])
    for rank, r in enumerate(repeated, 1):
        r["repeat_rank"] = rank
    return rows


def counts(rows):
    return dict(records=len(rows), **{k: sum(bool(r[k]) for r in rows)
                                     for k in ("point", "units", "repeat", "short", "aligned")},
                short_aligned=sum(any(p in r["short"] for p in r["aligned"]) for r in rows))


def cohorts(rows):
    all_rows = list(rows.values())
    eligible = sorted((r for r in all_rows if "rank" in r), key=lambda r: r["rank"])
    return dict(all=counts(all_rows), reporters=counts(eligible), top=counts(eligible[:50]),
                repeat_top=counts([r for r in eligible if r["repeat"]][:50]),
                states={s: counts([r for r in all_rows if r["state"] == s]) for s in STATES})


def inventory(args, inv):
    pyproj, _, shapely = geospatial_inputs()
    relief.check_time(args.captured_at, args.as_of)
    checked_file(args.wesm, args.sha256)
    _, points = relief.records(inv)
    try:
        catalog = intersect(args.wesm, points)
    except (sqlite3.Error, shapely.errors.ShapelyError, pyproj.exceptions.ProjError) as exc:
        raise ValueError("unreadable work-unit geometry") from exc
    checked_file(args.wesm, args.sha256)
    catalog.update(url=WESM, sha256=args.sha256, captured_at=args.captured_at, national_pin=args.national_pin)
    rows = records(inv, catalog)
    raw = canonical(catalog)
    private(args.out, raw)
    return dict(pin=digest(raw), matched_units=len(catalog["units"]), methods=catalog["methods"],
                cohorts=cohorts(rows), **CLAIMS)


def preferred(row, units):
    """Prefer short spans, then newest acquisitions. Never select by observed change."""
    return max(row["aligned"], key=lambda p: (p in row["short"], units[p[1]]["collect_end"],
                                               units[p[0]]["collect_end"], p))


def choose(rows, units, keys=None):
    if keys is None:
        keys = sorted(k for k, row in rows.items() if row["aligned"])
    require(0 < len(keys) <= 200 and len(keys) == len(set(keys)), "missing or duplicate sample IDs")
    require(all(key in rows and rows[key]["aligned"] for key in keys), "sample without a comparable pair")
    geospatial_inputs()
    selected, windows = {}, defaultdict(set)
    for key in keys:
        row = rows[key]
        pair = preferred(row, units)
        origin = opr.bounds(row["point"], units[pair[0]]["horiz_crs"])
        selected[key] = dict(pair=pair, origin=list(origin))
        for name in pair:
            windows[name].add(origin)
    return selected, windows


def read_catalog(args):
    raw = payload.verified(args.catalog, args.catalog_pin, assets.LIMIT)
    catalog = src.debris.decode_json(raw, "lidar matches")
    require(compare_digest(catalog["national_pin"], args.national_pin) and catalog["url"] == WESM and canonical(catalog) == raw,
            "wrong national inventory or WESM catalog")
    relief.check_time(catalog["captured_at"], args.as_of)
    return catalog


def span(pair, units):
    first, second = (units[k] for k in pair)
    def days(later, earlier):
        return (date.fromisoformat(later)-date.fromisoformat(earlier)).days

    return [days(second["collect_start"], first["collect_end"]), days(second["collect_end"], first["collect_start"])]


def account(grids, width):
    """Integrate over identical complete native supports. One mm over 100 m² is 0.1 m³."""
    require(type(width) is int and width in WIDTHS, "choose a multiple of 20 m from 200 to 1000")
    require(len(grids) == 2 and all(len(g) == opr.SIZE**2 for g in grids), "two complete grid extents required")
    margin = (1000-width)//20
    delta, rim = [], []
    earlier = later = 0
    for i, (old, new) in enumerate(zip(*grids, strict=True)):
        y, x = divmod(i, opr.SIZE)
        d = min(x, y, opr.SIZE-1-x, opr.SIZE-1-y)
        if d >= margin:
            earlier += old is not None
            later += new is not None
        if old is not None and new is not None:
            if d < 10:
                rim.append(new-old)
            if d >= margin:
                delta.append(new-old)
    return dict(width_m=width, valid=len(delta), cells=(width//10)**2, earlier=earlier, later=later,
                mean_mm=sum(delta)/len(delta) if delta else None,
                median_mm=median(delta) if delta else None,
                rise_m3=sum(z for z in delta if z > 0)/10 if delta else None,
                fall_m3=-sum(z for z in delta if z < 0)/10 if delta else None,
                net_m3=sum(delta)/10 if delta else None, rim_cells=len(rim),
                rim_median_mm=median(rim) if rim else None,
                min_mm=min(delta, default=None), max_mm=max(delta, default=None))


def sensitivity(grids):
    """Grow a centered square one ring at a time, without extrapolating over gaps."""
    bins = [[0, 0] for _ in WIDTHS]
    for i, (old, new) in enumerate(zip(*grids, strict=True)):
        if old is None or new is None:
            continue
        row, col = divmod(i, opr.SIZE)
        edge = min(row, col, opr.SIZE-1-row, opr.SIZE-1-col)
        ring = bins[max(0, len(bins)-1-edge)]
        ring[0] += 1
        ring[1] += new-old
    count = total = 0
    series = []
    for width, (n, delta) in zip(WIDTHS, bins, strict=True):
        count += n
        total += delta
        series.append(dict(width_m=width, valid=count, net_m3=total/10 if count else None))
    return series


def scenario(raw, days, responses, tau, bias_cm, settlement_cm):
    require(tau in airspace.TAUS and 0 <= bias_cm <= 100 and 0 <= settlement_cm <= 300,
            "invalid sensitivity controls")
    if not raw["valid"]:
        return None
    # Round the duration bounds outward to the half-year samples of the monotone response.
    left, right = math.floor(2*days[0]/365.25), math.ceil(2*days[1]/365.25)
    curve = responses[str(tau)]
    require(0 < days[0] <= days[1] and 0 <= left <= right < len(curve), "duration outside simulation")
    net = raw["net_m3"]
    return dict(tau=tau, bias_cm=bias_cm, settlement_cm=settlement_cm, years=[left/2, right/2],
                adjusted_m3=[net+raw["valid"]*(settlement_cm*curve[i]+offset)
                             for i, offset in ((left, -bias_cm), (right, bias_cm))])


def response_curves(history):
    require(compare_digest(history["solver"], landfill.SIM), "unexpected simulation version")
    return {str(tau): airspace.verify_trace(tau, trace["result"])["response"]
            for tau, trace in zip(airspace.TAUS, history["traces"], strict=True)}


def archive(directory, pin, catalog, windows, selected, cut):
    require(not directory.is_symlink() and not (directory/"manifest.json").is_symlink(), "linked OPR archive")
    raw = payload.verified(directory/"manifest.json", pin, 8*1024**2)
    receipt = src.debris.decode_json(raw, "OPR manifest")
    require(compare_digest(receipt["catalog_pin"], digest(canonical(catalog))) and raw == canonical(receipt),
            "wrong OPR manifest")
    files = receipt["files"]
    for url, rec in files.items():
        relief.check_time(rec["captured_at"], cut)
        require(catalog["captured_at"] <= rec["captured_at"], "OPR capture predates the work-unit catalog")
        opr.read(directory, url, files)
    units = catalog["units"]
    footprints = {}
    listings = opr.paths(units, windows, directory, files, footprints)
    expected = {opr.folder(k, units[k])+k+".vrt" for k in windows}
    expected.update(url for w in listings.values() if isinstance(w, dict) for v in w.values() for url in v)
    require(set(files) == expected, "unexpected OPR inventory")
    for sample in selected.values():
        pair, point = sample["pair"], tuple(sample["origin"])
        sample["excluded"] = {k: listings[k] for k in pair if isinstance(listings[k], str)}
        if not sample["excluded"]:
            sample["tiles"] = [listings[k][point] for k in pair]
            sample["mm"] = [opr.sample(directory, files, urls, point, units[k], footprints)
                            for k, urls in zip(pair, sample["tiles"], strict=True)]
            sample["days"] = span(pair, units)
            sample["full"] = account(sample["mm"], 1000)
            sample["widths"] = sensitivity(sample["mm"])
    return receipt


def summary(data, pin):
    samples = list(data["samples"].values())
    valid = [s for s in samples if s.get("full", {}).get("valid")]
    return dict(pin=pin, national_pin=data["national_pin"], airspace_pin=data["airspace_pin"],
                known_from=data["known_from"], receipt=data["receipt"], catalog_pin=data["catalog_pin"],
                runtime=landfill.RUNTIME, solver=landfill.SIM, cohorts=data["cohorts"],
                compared=len(valid), excluded=sum(bool(s["excluded"]) for s in samples),
                unique_windows=len({(*s["pair"], *s["origin"]) for s in valid}),
                sign_changes=sum(any((w["net_m3"] or 0) < 0 for w in s["widths"]) and
                                 any((w["net_m3"] or 0) > 0 for w in s["widths"]) for s in valid),
                complete=sum(s["full"]["valid"] == opr.SIZE**2 for s in valid),
                paired_cells=sum(s["full"]["valid"] for s in valid), **CLAIMS)


def available(data, cut):
    relief.check_time(data["known_from"], cut)
    catalog, manifest = data["catalog"], data["manifest"]
    require(data["format"] == FORMAT and all(data[k] is False for k in CLAIMS)
            and compare_digest(catalog["national_pin"], data["national_pin"]) and catalog["url"] == WESM
            and re.fullmatch(r"[a-f0-9]{64}", catalog["sha256"])
            and compare_digest(digest(canonical(catalog)), data["catalog_pin"])
            and compare_digest(data["catalog_pin"], manifest["catalog_pin"])
            and compare_digest(digest(canonical(manifest)), data["receipt"])
            and compare_digest(data["solver"], landfill.SIM),
            "wrong lidar release, source receipt or claim")
    relief.check_time(catalog["captured_at"], data["known_from"])
    for url, f in manifest["files"].items():
        opr.check_url(url)
        relief.check_time(f["captured_at"], data["known_from"])
        require(re.fullmatch(r"[a-f0-9]{64}", f["sha256"]) and 0 < f["size"] <= opr.LIMIT, "invalid OPR citation")


def study(national, catalog, placements, capture, cut, keys=None):
    """Recreate the complete cohort from the inputs, including every file-level exclusion."""
    inv, national_pin = national
    history, airspace_pin = placements
    directory, receipt_pin = capture
    airspace.available(history, cut)
    relief.check_time(catalog["captured_at"], cut)
    require(compare_digest(history["national_pin"], national_pin)
            and compare_digest(catalog["national_pin"], national_pin), "different national inventories")
    rows = records(inv, catalog)
    selected, windows = choose(rows, catalog["units"], keys)
    require(set(selected) == {k for k, r in rows.items() if r["aligned"]}, "incomplete lidar cohort")
    manifest = archive(directory, receipt_pin, catalog, windows, selected, cut)
    known = max(inv["known_from"], catalog["captured_at"], history["known_from"],
                max(r["captured_at"] for r in manifest["files"].values()))
    data = dict(format=FORMAT, known_from=known, national_pin=national_pin,
                catalog_pin=manifest["catalog_pin"], catalog=catalog, manifest=manifest, receipt=receipt_pin,
                samples=selected, records=rows, cohorts=cohorts(rows), airspace_pin=airspace_pin,
                solver=landfill.SIM, responses=response_curves(history), **CLAIMS)
    available(data, cut)
    return data


def metadata(data, pin, national, placements, capture, cut):
    """A new JSON digest alone cannot authorize a moved window, altered mask or invented observation."""
    available(data, cut)
    require(compare_digest(data["receipt"], capture[1]), "wrong OPR capture receipt")
    rebuilt = study(national, data["catalog"], placements, capture, cut)
    require(canonical(rebuilt) == canonical(data), "lidar study differs from archived elevation replay")
    return dict(summary(data, pin), template=digest(Path(__file__).with_name("lidar.html").read_bytes()))


def replay(args, catalog, inv):
    raw = payload.verified(args.airspace, args.airspace_pin, assets.LIMIT)
    history = src.debris.decode_json(raw, "airspace")
    require(canonical(history) == raw, "noncanonical airspace study")
    data = study((inv, args.national_pin), catalog, (history, args.airspace_pin),
                 (args.archive, args.receipt), args.as_of, args.id)
    body = canonical(data)
    require(len(body) <= assets.LIMIT, "oversized lidar study")
    private(args.out, body)
    return summary(data, digest(body))


def render(data, pin, renderer, views):
    template = Path(__file__).with_name("lidar.html").read_bytes()
    require(template.count(b"__LIDAR__") == 1, "invalid lidar template")
    view = dict(data, pin=pin, runtime=landfill.runtime_bytes(renderer), views=sorted(views))
    return template.replace(b"__LIDAR__", canonical(view).replace(b"<", b"\\u003c"))


def inspect(data, args):
    available(data, args.as_of)
    key = args.id
    if key not in data["records"]:
        raise payload.Refusal(253, 5, "unknown landfill record", "Choose a landfill ID in the national inventory.")
    if args.remaining_capacity:
        retry = ["python3", "-I", "-B", "tools/decision_checks/lidar.py", "inspect", "--study", str(args.study),
                 "--pin", args.pin, "--as-of", args.as_of, "--id", key, "--width", str(args.width),
                 "--tau", str(args.tau), "--bias-cm", str(args.bias_cm), "--settlement-cm", str(args.settlement_cm)]
        raise payload.Refusal(909, 3, "terrain change cannot establish remaining capacity",
                              "Inspect the observed surface change and its mask.", argv=retry)
    row, sample = data["records"][key], data["samples"].get(key)
    result = dict(id=key, record=row, units={k: data["catalog"]["units"][k] for k in row["units"]},
                  known_from=data["known_from"], pin=args.pin, difference=None, receipt=data["receipt"],
                  catalog_pin=data["catalog_pin"], national_pin=data["national_pin"], **CLAIMS)
    if sample:
        result.update(pair=sample["pair"], excluded=sample["excluded"])
        urls = [opr.folder(k, result["units"][k])+k+".vrt" for k in sample["pair"]]
        if not sample["excluded"]:
            raw = account(sample["mm"], args.width)
            urls.extend(url for tiles in sample["tiles"] for url in tiles)
            result.update(difference=raw, days=sample["days"], tiles=sample["tiles"], origin=sample["origin"],
                          widths=sample["widths"],
                          scenario=scenario(raw, sample["days"], data["responses"], args.tau, args.bias_cm,
                                            args.settlement_cm))
        result["sources"] = {url: data["manifest"]["files"][url] for url in urls}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True, dest="command")
    index = commands.add_parser("inventory")
    index.add_argument("--wesm", type=Path, required=True)
    index.add_argument("--sha256", required=True)
    index.add_argument("--captured-at", required=True)
    capture = commands.add_parser("capture")
    build = commands.add_parser("build")
    for command in (capture, build):
        command.add_argument("--catalog", type=Path, required=True)
        command.add_argument("--catalog-pin", required=True)
        command.add_argument("--id", action="append", help="default to all records with matching DEM metadata")
    build.add_argument("--archive", type=Path, required=True)
    build.add_argument("--receipt", required=True)
    build.add_argument("--airspace", type=Path, required=True)
    build.add_argument("--airspace-pin", required=True)
    lookup = commands.add_parser("inspect")
    lookup.add_argument("--study", type=Path, required=True)
    lookup.add_argument("--pin", required=True)
    lookup.add_argument("--as-of", required=True)
    lookup.add_argument("--id", required=True)
    lookup.add_argument("--width", type=int, choices=WIDTHS, default=1000)
    lookup.add_argument("--tau", type=int, choices=airspace.TAUS, default=8)
    lookup.add_argument("--bias-cm", type=int, default=5)
    lookup.add_argument("--settlement-cm", type=int, default=0)
    lookup.add_argument("--remaining-capacity", action="store_true")
    for command in (index, capture, build):
        command.add_argument("--national", type=Path, required=True)
        command.add_argument("--national-pin", required=True)
        command.add_argument("--as-of", required=True)
        command.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "inspect":
        if not (0 <= args.bias_cm <= 100 and 0 <= args.settlement_cm <= 300):
            lookup.error("choose bias from 0 to 100 cm and settlement from 0 to 300 cm")
        raw = payload.verified(args.study, args.pin, assets.LIMIT)
        data = src.debris.decode_json(raw, "lidar")
        require(canonical(data) == raw, "noncanonical lidar study")
        return inspect(data, args)
    inv = assets.load(args.national, args.national_pin, args.as_of)
    if args.command == "inventory":
        return inventory(args, inv)
    catalog = read_catalog(args)
    if args.command == "capture":
        _, windows = choose(records(inv, catalog), catalog["units"], args.id)
        return opr.capture(args.out, catalog["units"], windows, args.catalog_pin)
    return replay(args, catalog, inv)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
