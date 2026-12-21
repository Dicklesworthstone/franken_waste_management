"""Reconcile the public EMIT pages against an installed atlas without using the study's spatial join."""
import argparse
from base64 import b64decode
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
from hashlib import sha512
from hmac import compare_digest
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import assets, payload, require
import emit_capture as emit


def distance(ring, x=0., y=0.):
    """Ray crossings and clamped orthogonal projections in a point-centred plane."""
    inside, minimum = False, float("inf")
    for (a, b), (c, d) in zip(ring, ring[1:]):
        u, v = c-a, d-b
        if (b > y) != (d > y) and a+(y-b)*u/v > x:
            inside = not inside
        if u or v:
            t = max(0., min(1., ((x-a)*u+(y-b)*v)/(u*u+v*v)))
            minimum = min(minimum, hypot(x-(a+t*u), y-(b+t*v)))
    return 0. if inside else minimum


def hits(points, shape, plume):
    from pyproj import Proj
    xs, ys = zip(*shape)
    wrap = max(xs)-min(xs) > 180
    if wrap:
        xs = [v % 360 for v in xs]
    # The scene footprints here are quadrilaterals. Test strict interiors by signed edge sides.
    margin = .4 if plume else 0.
    start = bisect_left(points, (min(ys)-margin,))
    end = bisect_right(points, (max(ys)+margin, float("inf")))
    west, east = min(xs)-margin, max(xs)+margin
    for lat, lon in points[start:end]:
        x = lon % 360 if wrap else lon
        if not west <= x <= east:
            continue
        if plume:
            project = Proj(proj="aeqd", lat_0=lat, lon_0=lon, ellps="WGS84", units="m")
            metric = list(zip(*project(xs, ys, errcheck=True)))
            metres = distance(metric)
            if metres <= 5000:
                yield (lon, lat), metres
        else:
            require(len(xs) == 5, "expected four scene corners")
            sides = [(xs[i+1]-xs[i])*(lat-ys[i])-(ys[i+1]-ys[i])*(x-xs[i]) for i in range(4)]
            if min(sides) > 0 or max(sides) < 0:
                yield (lon, lat), 0.


def audit(data, inventory, archive):
    expected = {r["id"]: r for r in inventory["records"]
                if r["state"] in assets.src.STATES and assets.has_kind(r, "landfill")}
    require(data["records"].keys() == expected.keys(), "omitted landfill records")
    xy = {tuple(r["point"]) for r in expected.values() if r["point"]}
    points = sorted((y, x) for x, y in xy)
    near, cover, by_point = defaultdict(dict), defaultdict(set), defaultdict(list)
    for key, r in expected.items():
        if r["point"]:
            by_point[tuple(r["point"])].append(key)
    catalog = emit.manifest(archive/"cmr", data["cmr_pin"], data["known_from"])
    count, orbits, joins = Counter(), {}, {}
    for kind, pos, item in emit.replay(archive/"cmr", catalog):
        g = item["umm"]
        name = g["GranuleUR"]
        attrs = {r["Name"]: r["Values"] for r in g["AdditionalAttributes"]}
        poly, = g["SpatialExtent"]["HorizontalSpatialDomain"]["Geometry"]["GPolygons"]
        ring = [[v["Longitude"], v["Latitude"]] for v in poly["Boundary"]["Points"]]
        require(ring[0] == ring[-1], "unclosed NASA footprint")
        count[kind] += 1
        if kind == "ENH":
            orbits[name] = attrs["ORBIT"][0]
            for point, _ in hits(points, ring, False):
                cover[point].add(name)
            if name not in data["scenes"]:
                continue
            obs = data["scenes"][name]
        else:
            label, = attrs["PLUME_ID"]
            obs = data["plumes"][label]
            previews = [a for a in g["DataGranule"]["ArchiveAndDistributionInformation"] if a["Name"] == name+".png"]
            entry, = previews
            png = b64decode(obs["png"], validate=True)
            saved = emit.read_file(archive/"browse", entry["Name"], obs["preview"]["sha256"], emit.BROWSE_LIMIT)
            require(png == saved
                    and compare_digest(sha512(png).hexdigest(), entry["Checksum"]["Value"]),
                    "preview differs from catalog or capture")
            names = [v.strip("[] '").replace("_V002_", "_002_") for v in attrs["SOURCE_SCENES"]]
            require(obs["scenes"] == names, "incorrect source scene list")
            joins[label] = names
            matches = {}
            for point, metres in hits(points, ring, True):
                near[point][label] = metres
                for key in by_point[point]:
                    matches[key] = metres
                    mm = obs["candidates"][key]
                    require(-1e-4 <= mm-metres*1000 < 1.0001, "segment distance disagrees at "+key)
            require(set(matches) == set(obs["candidates"]), "missing or extra proximity link")
        require(obs["row"] == pos and obs["ring"] == ring and obs["name"] == name
                and obs["orbit"] == attrs["ORBIT"][0] and obs["cloud"] == g["CloudCover"]
                and obs["solar_zenith"] == attrs["SOLAR_ZENITH"][0]
                and obs["solar_azimuth"] == attrs["SOLAR_AZIMUTH"][0], "observation or source fields changed")
    require(count == {"ENH": 39005, "PLM": 663} and len(joins) == len(data["plumes"]) == count["PLM"],
            "changed EMIT snapshot population")
    used = set().union(*cover.values(), *joins.values())
    require(set(data["scenes"]) == used <= orbits.keys(), "unresolved or extraneous scene")
    passes, covered, links = 0, 0, Counter()
    for key, record in data["records"].items():
        loc = expected[key]["point"]
        require(record["point"] == loc and (record["grid"] is None) == (loc is None), "point changed")
        if loc is None:
            continue
        point = tuple(loc)
        sample = data["samples"][record["grid"]]
        unique = sorted({orbits[k] for k in cover[point]})
        require(len(sample["scenes"]) == len(cover[point]) and set(sample["scenes"]) == cover[point]
                and sample["orbits"] == unique and sample["near"].keys() == near[point].keys(),
                "scene visit, plume or orbit changed at "+key)
        passes += len(unique)
        covered += bool(unique)
        for radius in (250, 500, 1000, 2000, 5000):
            exact = {label for label, d in near[point].items() if d <= radius}
            require(exact == {label for label, mm in sample["near"].items() if mm <= radius*1000},
                    "radius disagrees with source geometry")
            links[radius] += len(exact)
    require((len(expected), len(points), covered, passes) == (7595, 7010, 7031, 129884)
            and links == {250: 214, 500: 243, 1000: 312, 2000: 370, 5000: 446}, "changed coverage or spatial links")
    return dict(granules=count, covered=covered, records=len(expected), points=len(points), record_orbits=passes,
                links=links, source_links=sum(map(len, joins.values())), export_authorized=False)


def run(args):
    receipt = atlas_release.verify(args.root, args.expect)

    def read(view):
        raw = payload.verified(args.root/"current"/(view+".json"), receipt["views"][view]["pin"], assets.LIMIT)
        return assets.src.debris.decode_json(raw, view)

    report = audit(read("plumes"), read("national"), args.archive)
    require(receipt == atlas_release.verify(args.root, args.expect), "atlas changed during audit")
    return dict(report, release=args.expect)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--archive", required=True, type=Path)
    sys.exit(payload.run(lambda: assets.src.debris.checked(lambda: run(parser.parse_args()))))
