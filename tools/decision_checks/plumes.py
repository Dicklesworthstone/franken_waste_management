"""Compare US landfill program points with NASA EMIT V002 scene and plume footprints."""
import argparse
from base64 import b64encode
from collections import Counter, defaultdict
from datetime import timedelta
from decimal import Decimal
from hashlib import sha256
from hmac import compare_digest
import math
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import methane
import relief
import us_assets as assets
import emit_capture as emit
from us_assets import canonical, payload, private, require, src

FORMAT = "fwaste-emit-v1"
RADII = (250, 500, 1000, 2000, 5000)
PRIMARY = 1000
CLAIMS = dict(complete_census=False, attributed=False, annualized=False, decision_grade=False,
              export_authorized=False, calibrated=False)
SCENE = r"EMIT_L2B_CH4ENH_V002_\d{8}T\d{6}_\d{7}_\d{3}"


def digest(body):
    return sha256(body).hexdigest()


def references(parts):
    """CMR splits a multi-scene list into Values entries. Never evaluate the source as code."""
    require(isinstance(parts, list) and 1 <= len(parts) <= 16 and all(isinstance(s, str) for s in parts),
            "expected plume source scenes")
    value = ",".join(parts)
    require(re.fullmatch(r"\['"+SCENE+r"'(?:, *'"+SCENE+r"')*\]", value), "malformed plume scene list")
    names = [s.replace("_V002_", "_002_") for s in re.findall(SCENE, value)]
    require(len(names) == len(set(names)), "duplicate plume source scene")
    return names


def number(value, low, high):
    require(isinstance(value, str) and re.fullmatch(r"[0-9]{1,3}(?:\.[0-9]{1,6})?", value)
            and low <= Decimal(value) <= high, "invalid solar angle")
    return value


def footprint(umm):
    """Keep native WGS84 vertices and unwrap dateline scenes before spatial indexing."""
    import shapely
    geometry = umm["SpatialExtent"]["HorizontalSpatialDomain"]["Geometry"]
    polygons = geometry["GPolygons"]
    require(set(geometry) == {"GPolygons"} and len(polygons) == 1 and set(polygons[0]) == {"Boundary"},
            "unsupported EMIT footprint")
    ring = [[v["Longitude"], v["Latitude"]] for v in polygons[0]["Boundary"]["Points"]]
    require(4 <= len(ring) <= 10000 and ring[0] == ring[-1] and all(
        type(x) in (int, float) and type(y) in (int, float) and -180 <= x <= 180 and -90 <= y <= 90
        for x, y in ring), "invalid or unclosed EMIT footprint")
    lon = [x for x, _ in ring]
    wraps = max(lon)-min(lon) > 180
    shape = shapely.Polygon([(x+360 if wraps and x < 0 else x, y) for x, y in ring])
    l, b, r, t = shape.bounds
    require(shape.is_valid and 0 < r-l < 6 and 0 < t-b < 6, "invalid or oversized EMIT footprint")
    return shape, ring, wraps


def observation(kind, index, row):
    item, meta = row["umm"], row["meta"]
    fields = item["AdditionalAttributes"]
    attrs = {a["Name"]: a["Values"] for a in fields}
    require(len(attrs) == len(fields) and all(isinstance(v, list) and len(v) == 1 for k, v in attrs.items()
                                             if k != "SOURCE_SCENES"), "ambiguous EMIT fields")
    orbit, name = attrs["ORBIT"][0], item["GranuleUR"]
    instrument = item["Platforms"]
    require(len(instrument) == 1 and instrument[0]["ShortName"] == "ISS"
            and [i["ShortName"] for i in instrument[0]["Instruments"]] == ["EMIT Imaging Spectrometer"]
            and item["DataGranule"]["DayNightFlag"] == "Day" and re.fullmatch(r"\d{7}", orbit)
            and attrs["Identifier_product_doi"][0] == "10.5067/EMIT/EMITL2BCH4"+kind+".002"
            and type(item["CloudCover"]) is int and 0 <= item["CloudCover"] <= 100,
            "wrong instrument, orbit, product or cloud field")
    poly, ring, wraps = footprint(item)
    obs = dict(name=name, orbit=orbit, cloud=item["CloudCover"], ring=ring, wraps=wraps,
               solar_zenith=number(attrs["SOLAR_ZENITH"][0], 0, 180),
               solar_azimuth=number(attrs["SOLAR_AZIMUTH"][0], 0, 360),
               row=index, concept=meta["concept-id"], revision=meta["revision-id"], revised=meta["revision-date"])
    extent = item["TemporalExtent"]
    if kind == "PLM":
        stamp = extent["SingleDateTime"]
        plume = attrs["PLUME_ID"][0]
        require(plume.isdigit() and name.endswith(f"_{int(plume):06d}"), "wrong plume identifier")
        obs.update(plume=plume, start=stamp, scenes=references(attrs["SOURCE_SCENES"]))
    else:
        span = extent["RangeDateTime"]
        stamp, end = span["BeginningDateTime"], span["EndingDateTime"]
        scene = attrs["SCENE"][0]
        require(scene.isdigit() and name.endswith(f"_{orbit}_{int(scene):03d}")
                and 0 <= (emit.utc(end)-emit.utc(stamp)).total_seconds() <= 120, "wrong scene or time range")
        obs.update(start=stamp, end=end)
    instant = emit.utc(stamp)
    # Orbit IDs can retain the preceding UTC day across midnight. Never split a pass by date.
    orbit_days = (instant.strftime("%y%j"), (instant-timedelta(hours=2)).strftime("%y%j"))
    require(name.split("_")[4] == instant.strftime("%Y%m%dT%H%M%S") and orbit[:5] in orbit_days,
            "inconsistent observation time or orbit")
    return obs, poly


def local_ring(geod, point, ring):
    """Azimuthal equidistant coordinates centred at the record, in metres."""
    import numpy as np
    lon, lat = point
    xy = np.asarray(ring, dtype=float)
    azimuth, _, dist = geod.inv(np.full(len(ring), float(lon)), np.full(len(ring), float(lat)),
                                xy[:, 0], xy[:, 1])
    angle = np.radians(azimuth)
    return np.column_stack((dist*np.sin(angle), dist*np.cos(angle)))


class Locations:
    def __init__(self, points):
        import pyproj
        import shapely
        self.geod = pyproj.Geod(ellps="WGS84")
        self.points = points
        # At the highest included latitude, 0.25 degrees of longitude still exceeds 5 km.
        require(all(any(l+.25 < x < r-.25 and b+.25 < y < t-.25 for l, b, r, t in emit.BOXES)
                    for x, y in points), "location outside the buffered scene searches")
        indexed = list(enumerate(points))
        indexed.extend((i, (x+360, y)) for i, (x, y) in enumerate(points) if x < -170)
        self.keys, positions = zip(*indexed)
        self.tree = shapely.STRtree(shapely.points(positions))

    def search(self, shape, predicate=None):
        return sorted({self.keys[i] for i in self.tree.query(shape, predicate=predicate)})

    def nearby(self, shape, ring):
        """Screen by a generous box then measure distance to boundary segments or the filled interior."""
        import shapely
        l, b, r, t = shape.bounds
        center = shapely.Point(0, 0)
        for i in self.search(shapely.box(l-.25, b-.25, r+.25, t+.25)):
            xy = local_ring(self.geod, self.points[i], ring)
            local = shapely.Polygon(xy)
            require(local.is_valid, "invalid projected plume")
            distance = local.distance(center)
            if distance <= max(RADII):
                # Outward rounding preserves every inclusive integer-metre threshold.
                yield i, math.ceil(distance*1000)


def collect(archive, cmr, previews, points):
    scene_rows, plumes, needed = {}, {}, defaultdict(list)
    samples = [dict(scenes=[], near={}) for _ in points]
    locations = Locations(points)
    counts = Counter()
    files = previews["files"]
    flags = Counter()
    for kind, index, row in emit.replay(archive/"cmr", cmr):
        item, shape = observation(kind, index, row)
        counts[kind] += 1
        flags["dateline"] += item["wraps"]
        if kind == "PLM":
            key, name = item["plume"], item["name"]
            require(key not in plumes, "duplicate plume number")
            raw = emit.image(archive/"browse", row["umm"], files[name])
            item["png"] = b64encode(raw).decode("ascii")
            item["preview"] = files[name]
            item["candidates"] = {}
            plumes[key] = item
            for scene in item["scenes"]:
                needed[scene].append((item, shape))
            for i, dist in locations.nearby(shape, item["ring"]):
                samples[i]["near"][key] = dist
        else:
            names = needed.pop(item["name"], [])
            for plume, boundary in names:
                require(plume["orbit"] == item["orbit"] and boundary.intersects(shape)
                        and (plume["scenes"][0] != item["name"] or plume["start"] == item["start"]),
                        "source scene differs in time, orbit or location")
                flags["scene_links"] += 1
                flags["different_cloud"] += item["cloud"] != plume["cloud"]
                flags["different_sun"] += any(plume[f] != item[f] for f in ("solar_azimuth", "solar_zenith"))
            hits = locations.search(shape, "contains")
            if hits or names:
                scene_rows[item["name"]] = item
            for i in hits:
                samples[i]["scenes"].append(item["name"])
    require(not needed and set(files) == {p["name"] for p in plumes.values()}, "unresolved scene or stray preview")
    return samples, scene_rows, plumes, dict(counts), dict(flags)


def opportunities(scene_names, scenes):
    return sorted({scenes[s]["orbit"] for s in scene_names})


def comparison(sample, scenes, plumes, radius):
    require(radius in RADII, "unregistered plume radius")
    if sample is None:
        return None
    near = sorted((k for k, dist in sample["near"].items() if dist <= radius*1000),
                  key=lambda k: (plumes[k]["start"], k))
    passes = opportunities(sample["scenes"], scenes)
    sources = set(sample["scenes"])
    shared = [k for k in near if sources.intersection(plumes[k]["scenes"])]
    return dict(scenes=len(sources), orbits=len(passes), nearby=near, nearby_orbits=len({plumes[k]["orbit"] for k in near}),
                shared_scenes=shared, shared_orbits=len({plumes[k]["orbit"] for k in shared}))


def links(rows, inventory):
    """Keep direct program candidates, including address-only links, without transitive merging."""
    for source in inventory["records"]:
        if source["id"] in rows:
            rows[source["id"]]["links"] = [link for link in source["links"] if link["to"] in rows]
    for key, row in rows.items():
        others = [link["to"] for link in row["links"]]
        require(key not in others and len(set(others)) == len(others), "self or duplicate program link")
        for link in row["links"]:
            require(dict(link, to=key) in rows[link["to"]]["links"], "asymmetric program link")


def location_tests(rows, matches):
    """Compare sets, not just counts. Losing all nearby outlines differs from a changed selection."""
    fields = ("pairs", "located", "differ", "switch", "ghgrp", "ghgrp_differ", "ghgrp_switch")
    totals = dict.fromkeys(fields, 0)
    for key, row in rows.items():
        for link in row["links"]:
            other = link["to"]
            if key >= other:
                continue
            totals["pairs"] += 1
            if key not in matches or other not in matches:
                continue
            a, b = matches[key], matches[other]
            totals["located"] += 1
            totals["differ"] += a != b
            totals["switch"] += bool(a) != bool(b)
            if "ghgrp" in link["via"]:
                totals["ghgrp"] += 1
                totals["ghgrp_differ"] += a != b
                totals["ghgrp_switch"] += bool(a) != bool(b)
    return totals


def sensitivity(rows, samples, plumes):
    totals = {}
    for radius in RADII:
        counts = Counter()
        matches = {}
        for key, row in rows.items():
            if row["grid"] is None:
                continue
            sample = samples[row["grid"]]
            near = [k for k, distance in sample["near"].items() if distance <= radius*1000]
            matches[key] = set(near)
            if near:
                counts["records"] += 1
                counts["links"] += len(near)
                counts["repeat"] += len({plumes[k]["orbit"] for k in near}) > 1
                counts["shared"] += sum(bool(set(sample["scenes"]).intersection(plumes[k]["scenes"])) for k in near)
        counts["points"] = sum(any(d <= radius*1000 for d in s["near"].values()) for s in samples)
        candidates = [sum(v <= radius*1000 for v in p["candidates"].values()) for p in plumes.values()]
        counts["complexes"] = sum(n>0 for n in candidates)
        counts["multiple"] = sum(n>1 for n in candidates)
        require(sum(candidates) == counts["links"], "plume links do not reconcile")
        totals[str(radius)] = {k: counts[k] for k in ("records", "points", "complexes", "links", "multiple", "repeat", "shared")}
        totals[str(radius)]["locations"] = location_tests(rows, matches)
    return totals


def check_capture_times(catalog, files, known):
    pages = [emit.utc(entry["received"]) for entry in catalog["pages"]]
    require(pages and pages == sorted(pages) and pages[-1] <= known, "invalid EMIT catalog time")
    require(all(pages[-1] <= emit.utc(r["received"]) <= known for r in files.values()),
            "EMIT preview outside the catalog and release interval")


def study(national, filings, capture, cut):
    """Each input travels with its own pin, both at build time and on publication."""
    inventory, national_pin = national
    gas, methane_pin = filings
    archive, receipt = capture
    previews = emit.browse_manifest(archive/"browse", receipt, cut)
    catalog = emit.manifest(archive/"cmr", previews["cmr_pin"], cut)
    check_capture_times(catalog, previews["files"], emit.utc(cut))
    methane.available(gas, cut)
    require(compare_digest(gas["national_pin"], national_pin), "gas data use a different national inventory")
    rows, points = relief.records(inventory)
    links(rows, inventory)
    samples, scenes, plumes, counts, flags = collect(archive, catalog, previews, points)
    for key, row in rows.items():
        if row["grid"] is not None:
            for plume, distance in samples[row["grid"]]["near"].items():
                plumes[plume]["candidates"][key] = distance
        if key in gas["records"]:
            row["reports"] = [{f: report.get(f) for f in ("year", "model", "recovered", "emitted", "refs")}
                              for report in gas["records"][key]["reports"]]
    for sample in samples:
        sample["orbits"] = opportunities(sample["scenes"], scenes)
    known = max(inventory["known_from"], gas["known_from"], catalog["pages"][-1]["received"],
                max(p["received"] for p in previews["files"].values()))
    summary = dict(records=len(rows), points=len(points), located=sum(r["grid"] is not None for r in rows.values()),
                   covered=sum(r["grid"] is not None and bool(samples[r["grid"]]["scenes"]) for r in rows.values()),
                   passes=sum(len(samples[r["grid"]]["orbits"]) for r in rows.values() if r["grid"] is not None),
                   retained_scenes=len(scenes), counts=counts, flags=flags,
                   sensitivity=sensitivity(rows, samples, plumes))
    return dict(format=FORMAT, known_from=known, national_pin=national_pin, methane_pin=methane_pin, receipt=receipt,
                cmr_pin=previews["cmr_pin"], catalog=catalog, scenes=scenes, plumes=plumes, samples=samples,
                records=rows, summary=summary, annual_interval=None, rate_kg_h=None, **CLAIMS)


def summary(data, pin):
    template = Path(__file__).with_name("plumes.html").read_bytes()
    return dict(pin=pin, known_from=data["known_from"], national_pin=data["national_pin"], methane_pin=data["methane_pin"],
                receipt=data["receipt"], cmr_pin=data["cmr_pin"], template=digest(template), **data["summary"], **CLAIMS)


def metadata(data, pin, national, filings, capture, cut):
    rebuilt = study(national, filings, capture, cut)
    require(canonical(data) == canonical(rebuilt), "EMIT results differ from the original searches and previews")
    return summary(data, pin)


def backdrop(data, terrain):
    """Only include USGS grids for records in the five-kilometre search. Never rescale a preview as terrain."""
    if terrain is None:
        return {}
    require(compare_digest(terrain["national_pin"], data["national_pin"]), "different terrain inventory")
    patches = {}
    for key, row in data["records"].items():
        index = row["grid"]
        source = terrain["records"][key]
        require(index == source["grid"] and row["point"] == source["point"], "misplaced EMIT terrain context")
        if index is not None and data["samples"][index]["near"]:
            patches[str(index)] = terrain["patches"][index]
    return patches


def render(data, pin, views, terrain=None):
    template = Path(__file__).with_name("plumes.html").read_bytes()
    require(template.count(b"__PLUMES__") == 1, "invalid plume template")
    view = dict(data, pin=pin, views=sorted(views), backdrops=backdrop(data, terrain),
                relief_pin=views.get("relief", {}).get("pin"))
    return template.replace(b"__PLUMES__", canonical(view).replace(b"<", b"\\u003c"))


def available(data, cut):
    known = emit.utc(data["known_from"])
    if known > emit.utc(cut):
        raise payload.Refusal(253, 5, "EMIT study unavailable at cutoff", "Retry at "+data["known_from"]+" or later.")
    require(data["format"] == FORMAT and all(data[k] is False for k in CLAIMS)
            and data["annual_interval"] is None and data["rate_kg_h"] is None
            and compare_digest(digest(canonical(data["catalog"])), data["cmr_pin"]),
            "wrong EMIT metadata, date or claim")
    files = {p["name"]: p["preview"] for p in data["plumes"].values()}
    manifest = dict(format="fwaste-emit-preview-v1", cmr_pin=data["cmr_pin"], files=files)
    require(compare_digest(digest(canonical(manifest)), data["receipt"]), "invalid preview manifest")
    check_capture_times(data["catalog"], files, known)


def original_rows(directory, info, wanted):
    """Reopen only cited response pages and previews by pinned digest."""
    result = {}
    previews = emit.browse_manifest(directory/"browse", info["receipt"], info["known_from"])
    catalog = emit.manifest(directory/"cmr", info["cmr_pin"], info["known_from"])
    for kind in emit.COLLECTIONS:
        pages = [r for r in catalog["pages"] if r["kind"] == kind]
        requests = defaultdict(list)
        for obs in wanted:
            if ("plume" in obs) == (kind == "PLM"):
                page, index = divmod(obs["row"]-1, emit.PAGE_SIZE)
                requests[page].append((index, obs))
        for page, lookups in requests.items():
            raw = emit.read_file(directory/"cmr", f"{kind}-{page:03}.json", pages[page]["sha256"], emit.LIMIT)
            items = src.debris.decode_json(raw, "EMIT response")["items"]
            for index, obs in lookups:
                item = items[index]
                name = obs["name"]
                require(item["umm"]["GranuleUR"] == name and item["meta"]["concept-id"] == obs["concept"]
                        and item["meta"]["revision-id"] == obs["revision"], "citation points to a different granule")
                if kind == "PLM":
                    png = emit.image(directory/"browse", item["umm"], previews["files"][name])
                    require(b64encode(png).decode("ascii") == obs["png"], "embedded preview changed")
                result[name] = dict(page=page, row=index+1, page_sha256=pages[page]["sha256"], original=item)
    return result


def inspect(data, args):
    available(data, args.as_of)
    key = args.id
    if key not in data["records"]:
        raise payload.Refusal(253, 5, "unknown program record", "Choose a US landfill program ID.")
    retry = ["python3", "-I", "-B", "tools/decision_checks/plumes.py", "inspect", "--study", str(args.study),
             "--pin", args.pin, "--as-of", args.as_of, "--id", key, "--radius", str(args.radius)]
    if args.as_annual:
        raise payload.Refusal(908, 3, "plume snapshots cannot be cited as annual emissions",
                              "Review overpasses and conditions. Annualization needs a qualified interval.", argv=retry)
    if args.add_to_model:
        raise payload.Refusal(130, 3, "a plume cannot be added to an annual gas model",
                              "Inspect both records separately with their observation periods.", argv=retry)
    row, scenes, plumes = data["records"][key], data["scenes"], data["plumes"]
    sample = None if row["grid"] is None else data["samples"][row["grid"]]
    screen = comparison(sample, scenes, plumes, args.radius)
    ids = [] if screen is None else screen["nearby"]
    if args.plume is not None:
        if args.plume not in ids:
            raise payload.Refusal(253, 5, "plume outside this selection", "List the nearby plume IDs.", argv=retry)
        ids = [args.plume]
    observations = {k: dict({field: val for field, val in plumes[k].items() if field != "png"},
                            distance_mm=sample["near"][k],
                            within={p: v for p, v in plumes[k]["candidates"].items() if v <= args.radius*1000})
                    for k in ids}
    covering = [] if sample is None else sample["scenes"]
    citations = sorted(set(covering).union(*(plumes[k]["scenes"] for k in ids)))
    result = dict(id=key, record=row, known_from=data["known_from"], radius_m=args.radius, pin=args.pin,
                  cmr_pin=data["cmr_pin"], receipt=data["receipt"], national_pin=data["national_pin"],
                  methane_pin=data["methane_pin"], screen=screen, plumes=observations, covering_scenes=covering,
                  scenes={name: scenes[name] for name in citations}, annual_interval=None, rate_kg_h=None, **CLAIMS)
    if args.original_rows:
        wanted = [plumes[k] for k in ids]+[scenes[name] for name in citations]
        result["citations"] = original_rows(args.original_rows, data, wanted)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    build = commands.add_parser("build")
    for name in ("national", "methane"):
        build.add_argument("--"+name, type=Path, required=True)
        build.add_argument("--"+name+"-pin", required=True)
    build.add_argument("--archive", type=Path, required=True)
    build.add_argument("--receipt", required=True)
    build.add_argument("--out", type=Path, required=True)
    lookup = commands.add_parser("inspect")
    lookup.add_argument("--id", required=True)
    lookup.add_argument("--study", type=Path, required=True)
    lookup.add_argument("--pin", required=True)
    lookup.add_argument("--plume")
    lookup.add_argument("--radius", type=int, choices=RADII, default=PRIMARY)
    lookup.add_argument("--original-rows", type=Path, metavar="ARCHIVE")
    lookup.add_argument("--as-annual", action="store_true")
    lookup.add_argument("--add-to-model", action="store_true")
    for sub in (build, lookup):
        sub.add_argument("--as-of", required=True)
    args = parser.parse_args()
    if args.command == "inspect":
        raw = payload.verified(args.study, args.pin, assets.LIMIT)
        return inspect(src.debris.decode_json(raw, "EMIT study"), args)
    inventory = assets.load(args.national, args.national_pin, args.as_of)
    gas = src.debris.decode_json(payload.verified(args.methane, args.methane_pin, assets.LIMIT), "methane")
    methane.metadata(gas, inventory, args.national_pin, args.methane_pin, args.as_of)
    data = study((inventory, args.national_pin), (gas, args.methane_pin),
                 (args.archive, args.receipt), args.as_of)
    available(data, args.as_of)
    raw = canonical(data)
    require(len(raw) <= assets.LIMIT, "EMIT study exceeds offline read limit")
    info = summary(data, digest(raw))
    private(args.out, raw)
    return info


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
