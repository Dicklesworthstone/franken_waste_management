"""Screen national landfill records against the USGS work-unit index and replay paired terrain."""
import argparse
from collections import Counter, defaultdict
import math
from statistics import median
from contextlib import closing
from datetime import date
from decimal import Decimal
import hashlib
from itertools import combinations
from pathlib import Path
import re
import sqlite3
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
CLAIMS = dict(complete_census=False, physical_capacity_claim=False, calibrated=False,
              consumption_claim=False, decision_grade=False, export_authorized=False)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def checked_file(path, pin):
    require(not path.is_symlink() and path.is_file() and 0 < path.stat().st_size <= 6*1024**3,
            "invalid work-unit archive")
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024**2), b""):
            h.update(block)
    require(h.hexdigest() == pin, "work-unit archive differs from receipt")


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


def compatible(a, b):
    return (all(u["sourcedem_category"] == "Meets" and u["sourcedem_link"] and u["sourcedem_pub_date"]
                and u["dem_gsd_meters"] in (.5, 1) for u in (a, b))
            and a["horiz_crs"] == b["horiz_crs"] and a["horiz_crs"].isdigit()
            and a["vert_crs"] == b["vert_crs"] == "5703"
            and a["geoid"].upper() == b["geoid"].upper() and a["geoid"].upper() in ("GEOID12A", "GEOID12B", "GEOID18"))


def classify(names, units):
    order = sorted(names, key=lambda k: (units[k]["collect_start"], k))
    repeat, short, aligned = [], [], []
    for i, j in combinations(order, 2):
        a, b = units[i], units[j]
        if (a["collect_end"] >= b["collect_start"] or a["project"] == b["project"]
                or a["project_id"] == b["project_id"]):
            continue
        repeat.append([i, j])
        if within_six(a["collect_start"], b["collect_end"]):
            short.append([i, j])
        if compatible(a, b):
            aligned.append([i, j])
    return dict(units=order, repeat=repeat, short=short, aligned=aligned)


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
    import shapely
    import pyproj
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


def choose(rows, units, keys):
    require(0 < len(keys) <= 200 and len(keys) == len(set(keys)), "missing or duplicate sample IDs")
    selected, windows = {}, defaultdict(set)
    for key in keys:
        row = rows[key]
        require(row["aligned"], "no comparable pair for "+key)
        pair = max(row["aligned"], key=lambda p: (p in row["short"], units[p[1]]["collect_end"],
                                                   units[p[0]]["collect_end"], p))
        origin = opr.bounds(row["point"], units[pair[0]]["horiz_crs"])
        selected[key] = dict(pair=pair, origin=list(origin))
        for name in pair:
            windows[name].add(origin)
    return selected, windows


def read_catalog(args, inv):
    raw = payload.verified(args.catalog, args.catalog_pin, assets.LIMIT)
    catalog = src.debris.decode_json(raw, "lidar matches")
    require(catalog["national_pin"] == args.national_pin and catalog["url"] == WESM and canonical(catalog) == raw,
            "wrong national inventory or WESM catalog")
    relief.check_time(catalog["captured_at"], args.as_of)
    return catalog, records(inv, catalog)


def span(pair, units):
    first, second = (units[k] for k in pair)
    def days(later, earlier):
        return (date.fromisoformat(later)-date.fromisoformat(earlier)).days

    return [days(second["collect_start"], first["collect_end"]), days(second["collect_end"], first["collect_start"])]


def account(grids, width):
    """Integrate over identical complete native supports. One mm over 100 m² is 0.1 m³."""
    require(width in range(200, 1001, 20), "choose an even number of tens of metres from 200 to 1000")
    margin = (1000-width)//20
    delta, rim = [], []
    for i, (old, new) in enumerate(zip(*grids, strict=True)):
        if old is not None and new is not None:
            y, x = divmod(i, opr.SIZE)
            d = min(x, y, opr.SIZE-1-x, opr.SIZE-1-y)
            if d < 10:
                rim.append(new-old)
            if d >= margin:
                delta.append(new-old)
    return dict(width_m=width, valid=len(delta), cells=(width//10)**2,
                rise_m3=sum(z for z in delta if z > 0)/10 if delta else None,
                fall_m3=-sum(z for z in delta if z < 0)/10 if delta else None,
                net_m3=sum(delta)/10 if delta else None, rim_cells=len(rim),
                rim_median_mm=median(rim) if rim else None,
                min_mm=min(delta, default=None), max_mm=max(delta, default=None))


def scenario(raw, days, responses, tau, bias_cm, settlement_cm):
    require(tau in airspace.TAUS and 0 <= bias_cm <= 100 and 0 <= settlement_cm <= 300,
            "invalid sensitivity controls")
    if not raw["valid"]:
        return None
    # Round the duration bounds outward to the half-year samples of the monotone response.
    left, right = math.floor(2*days[0]/365.25), math.ceil(2*days[1]/365.25)
    curve = responses[str(tau)]
    require(0 <= left <= right < len(curve), "duration outside simulation")
    net = raw["net_m3"]
    return dict(tau=tau, bias_cm=bias_cm, settlement_cm=settlement_cm, years=[left/2, right/2],
                adjusted_m3=[net+raw["valid"]*(settlement_cm*curve[i]+offset)
                             for i, offset in ((left, -bias_cm), (right, bias_cm))])


def response_curves(history):
    require(history["solver"] == landfill.SIM, "unexpected simulation version")
    return {str(tau): airspace.verify_trace(tau, trace["result"])["response"]
            for tau, trace in zip(airspace.TAUS, history["traces"], strict=True)}


def archive(args, catalog, windows, selected):
    raw = payload.verified(args.archive/"manifest.json", args.receipt, 8*1024**2)
    receipt = src.debris.decode_json(raw, "OPR manifest")
    require(receipt["catalog_pin"] == args.catalog_pin and raw == canonical(receipt), "wrong OPR manifest")
    files = receipt["files"]
    for url, rec in files.items():
        relief.check_time(rec["captured_at"], args.as_of)
        opr.read(args.archive, url, files)
    units = catalog["units"]
    listings = opr.paths(units, windows, args.archive, files)
    expected = {opr.folder(k, units[k])+k+".vrt" for k in windows}
    expected.update(url for w in listings.values() if isinstance(w, dict) for v in w.values() for url in v)
    require(set(files) == expected, "unexpected OPR inventory")
    for sample in selected.values():
        pair, point = sample["pair"], tuple(sample["origin"])
        sample["excluded"] = {k: listings[k] for k in pair if isinstance(listings[k], str)}
        if not sample["excluded"]:
            sample["tiles"] = [listings[k][point] for k in pair]
            sample["mm"] = [opr.sample(args.archive, files, urls, point, units[k])
                            for k, urls in zip(pair, sample["tiles"])]
            sample["days"] = span(pair, units)
            sample["full"] = account(sample["mm"], 1000)
    return receipt


def summary(data, pin):
    samples = list(data["samples"].values())
    valid = [s for s in samples if s.get("full", {}).get("valid")]
    return dict(pin=pin, national_pin=data["national_pin"], airspace_pin=data["airspace_pin"],
                known_from=data["known_from"], receipt=data["receipt"], catalog_pin=data["catalog_pin"],
                template=digest(Path(__file__).with_name("lidar.html").read_bytes()),
                runtime=landfill.RUNTIME, solver=landfill.SIM, cohorts=data["cohorts"],
                compared=len(valid), excluded=sum(bool(s["excluded"]) for s in samples),
                complete=sum(s["full"]["valid"] == opr.SIZE**2 for s in valid),
                paired_cells=sum(s["full"]["valid"] for s in valid), **CLAIMS)


def available(data, cut):
    relief.check_time(data["known_from"], cut)
    catalog, manifest = data["catalog"], data["manifest"]
    require(data["format"] == "fwaste-lidar-v1" and all(data[k] is False for k in CLAIMS)
            and catalog["national_pin"] == data["national_pin"] and catalog["url"] == WESM
            and re.fullmatch(r"[a-f0-9]{64}", catalog["sha256"])
            and digest(canonical(catalog)) == data["catalog_pin"] == manifest["catalog_pin"]
            and digest(canonical(manifest)) == data["receipt"] and data["solver"] == landfill.SIM,
            "wrong lidar release, source receipt or claim")
    relief.check_time(catalog["captured_at"], data["known_from"])
    for url, f in manifest["files"].items():
        opr.check_url(url)
        relief.check_time(f["captured_at"], data["known_from"])
        require(re.fullmatch(r"[a-f0-9]{64}", f["sha256"]) and 0 < f["size"] <= opr.LIMIT, "invalid OPR citation")


def metadata(data, inv, national_pin, history, airspace_pin, pin, cut):
    available(data, cut)
    cat, files = data["catalog"], data["manifest"]["files"]
    units = cat["units"]
    rows = records(inv, cat)
    require(national_pin == data["national_pin"] == history["national_pin"]
            and airspace_pin == data["airspace_pin"] and canonical(response_curves(history)) == canonical(data["responses"])
            and max(inv["known_from"], cat["captured_at"], history["known_from"],
                    max(r["captured_at"] for r in files.values())) == data["known_from"]
            and canonical(rows) == canonical(data["records"]) and canonical(cohorts(rows)) == canonical(data["cohorts"])
            and set(data["samples"]) == {k for k, r in rows.items() if r["aligned"]}, "inconsistent lidar cohort")
    for key, s in data["samples"].items():
        pair = s["pair"]
        require(pair == preferred(rows[key], units) and len(s["origin"]) == 2
                and all(type(x) is int and x % opr.STEP == 0 for x in s["origin"])
                and all(opr.folder(k, units[k])+k+".vrt" in files for k in pair), "incorrect work-unit pair")
        if s["excluded"]:
            require(set(s["excluded"]) <= set(pair) and set(s) == {"pair", "origin", "excluded"},
                    "excluded location includes terrain")
            continue
        require(len(s["mm"]) == len(s["tiles"]) == 2 and s["days"] == span(pair, units)
                and all(len(grid) == opr.SIZE**2 and all(v is None or type(v) is int and abs(v) < 10000000
                                                           for v in grid) for grid in s["mm"])
                and canonical(account(s["mm"], 1000)) == canonical(s["full"]), "invalid terrain comparison")
        for k, tiles in zip(pair, s["tiles"]):
            require(tiles and sorted(set(tiles)) == tiles and all(
                url in files and url.startswith(opr.folder(k, units[k])+"TIFF/") for url in tiles), "misbound DEM")
    return summary(data, pin)


def replay(args, rows, catalog, selected, windows, inv):
    raw = payload.verified(args.airspace, args.airspace_pin, assets.LIMIT)
    history = src.debris.decode_json(raw, "airspace")
    manifest = archive(args, catalog, windows, selected)
    known = max(inv["known_from"], catalog["captured_at"], history["known_from"],
                max(r["captured_at"] for r in manifest["files"].values()))
    data = dict(format="fwaste-lidar-v1", known_from=known, national_pin=args.national_pin,
                catalog_pin=args.catalog_pin, catalog=catalog, manifest=manifest, receipt=args.receipt,
                samples=selected, records=rows, cohorts=cohorts(rows), airspace_pin=args.airspace_pin,
                solver=landfill.SIM, responses=response_curves(history), **CLAIMS)
    body = canonical(data)
    require(len(body) <= assets.LIMIT, "oversized lidar study")
    info = metadata(data, inv, args.national_pin, history, args.airspace_pin, digest(body), args.as_of)
    private(args.out, body)
    return info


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
        raise payload.Refusal(909, 3, "terrain change cannot establish remaining capacity",
                              "Remove --remaining-capacity to see the observed surface change and its mask.")
    row, sample = data["records"][key], data["samples"].get(key)
    result = dict(id=key, record=row, units={k: data["catalog"]["units"][k] for k in row["units"]},
                  known_from=data["known_from"], pin=args.pin, difference=None, **CLAIMS)
    if sample:
        result.update(pair=sample["pair"], excluded=sample["excluded"])
        if not sample["excluded"]:
            raw = account(sample["mm"], args.width)
            result.update(difference=raw, days=sample["days"], tiles=sample["tiles"], origin=sample["origin"],
                          scenario=scenario(raw, sample["days"], data["responses"], args.tau, args.bias_cm,
                                            args.settlement_cm))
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
        command.add_argument("--id", action="append", required=True)
    build.add_argument("--archive", type=Path, required=True)
    build.add_argument("--receipt", required=True)
    for command in (index, capture, build):
        command.add_argument("--national", type=Path, required=True)
        command.add_argument("--national-pin", required=True)
        command.add_argument("--as-of", required=True)
        command.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    inv = assets.load(args.national, args.national_pin, args.as_of)
    if args.command == "inventory":
        return inventory(args, inv)
    catalog, rows = read_catalog(args, inv)
    selected, windows = choose(rows, catalog["units"], args.id)
    if args.command == "capture":
        return opr.capture(args.out, catalog["units"], windows, args.catalog_pin)
    return replay(args, rows, catalog, selected, windows, inv)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
