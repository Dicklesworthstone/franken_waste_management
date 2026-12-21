"""Capture, sample and inspect USGS relief at the domestic landfill program coordinates."""
import argparse
import array
import base64
from collections import defaultdict
from datetime import datetime
from hmac import compare_digest
import math
import mmap
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landfill
import us_assets as assets
from us_assets import canonical, payload, require, src
import relief_tiles as rt

FORMAT = "fwaste-landfill-relief-v1"
N = 65
STEP = 25
VOID = -32768


def records(inventory):
    require(inventory["scope"] == "rcra" and inventory["isolated"] is False, "expected national inventory")
    rows = [r for r in inventory["records"] if r["state"] in src.STATES and assets.has_kind(r, "landfill")]
    result = {r["id"]: {k: r[k] for k in ("name", "state", "city", "point", "source")} for r in rows}
    require(len(result) == len(rows) > 0, "empty or duplicate landfill records")
    points = sorted({tuple(r["point"]) for r in rows if r["point"]})
    index = {p: i for i, p in enumerate(points)}
    for r in result.values():
        r["grid"] = index[tuple(r["point"])] if r["point"] else None
    return result, points


def check_time(known, cut):
    for stamp in (known, cut):
        require(datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == stamp, "invalid UTC cutoff")
    if known > cut:
        raise payload.Refusal(253, 5, "elevation unavailable at cutoff", "Retry at "+known+" or later.")


class SparseTile:
    """Anonymous, zero-copy address space for GDAL. Only read validated tile windows."""

    def __init__(self, tile, size, parts):
        self.name, self.size, self.parts = tile+".tif", size, parts

    def __call__(self, path, mode="rb"):
        if Path(path).name != self.name or mode not in ("r", "rb"):
            raise FileNotFoundError(path)
        result = mmap.mmap(-1, self.size)
        for meta, raw in self.parts:
            result[meta["first"]:meta["last"]+1] = raw
        return result


def radii(lat):
    """Local radii of curvature along the parallel and meridian at the report."""
    angle = math.radians(lat)
    a, f = 6378137, 1/298.257223563
    e2 = f*(2-f)
    den = 1-e2*math.sin(angle)**2
    east = a*math.cos(angle)/math.sqrt(den)
    north = a*(1-e2)/den**1.5
    return east, north


def intersected(point):
    lon, lat = point
    east, north = radii(lat)
    half = STEP*(N//2)
    return sorted({rt.name(math.floor(lon+math.degrees(x/east)), math.ceil(lat+math.degrees(y/north)))
                   for x in (-half, half) for y in (-half, half)})


def coordinates(point):
    import numpy as np
    lon, lat = point
    east, north = radii(lat)
    offsets = STEP*(np.arange(N)-N//2)
    return np.meshgrid(lon+np.degrees(offsets/east), lat-np.degrees(offsets/north))


def sample(ds, tile, point, heights):
    import numpy as np
    from rasterio.windows import Window
    west, north = rt.origin(tile)
    lon, lat = coordinates(point)
    mask = (lon >= west) & (lon < west+1) & (lat > north-1) & (lat <= north)
    if not mask.any():
        return False
    lon, lat = lon[mask], lat[mask]
    # Check that GDAL cannot address any unretained pixel block.
    (l, b, r, t), = rt.windows([point])[tile]
    require(l <= lon.min() <= lon.max() <= r and b <= lat.min() <= lat.max() <= t,
            "unretained elevation window")
    x, y = (~ds.transform)*(lon, lat)
    i, j = math.floor(x.min()-.5), math.floor(y.min()-.5)
    subset = Window(i, j, math.floor(x.max()-.5)+2-i, math.floor(y.max()-.5)+2-j)
    values = ds.read(1, window=subset)
    heights[mask] = landfill.interpolate(values, ds.window_transform(subset), ds.nodata, lon, lat)
    return True


def grids(folder, manifest, wins, points):
    try:
        import numpy as np
        import rasterio
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing raster reader", "Use the Rasterio environment in the guide.") from exc
    by_tile = defaultdict(list)
    heights = np.full((len(points), N, N), np.nan)
    used = [[] for p in points]
    for i, p in enumerate(points):
        for k in rt.windows([p]):
            by_tile[k].append(i)
    for tile, indices in sorted(by_tile.items()):
        summary, parts = rt.read_tile(folder, tile, wins[tile])
        require(summary == manifest["tiles"][tile], "changed 3DEP content for "+tile)
        opener = SparseTile(tile, summary["size"], parts)
        with rasterio.open(opener.name, opener=opener) as ds:
            west, north = rt.origin(tile)
            tr = ds.transform
            require(ds.crs.to_epsg() == 4269 and ds.nodata is not None and ds.count == 1
                    and ds.width == ds.height == 10812 and tr.b == tr.d == 0
                    and max(abs(tr.a*10800-1), abs(tr.e*10800+1), abs(tr.c+6*tr.a-west),
                            abs(tr.f+6*tr.e-north)) < 1e-6, "inconsistent raster transform")
            for i in indices:
                if sample(ds, tile, points[i], heights[i]):
                    used[i].append(tile)
    return [encode(h, tiles) for h, tiles in zip(heights, used, strict=True)]


def describe(values, base):
    valid = [v for v in values if v != VOID]
    require(len(values) == N*N and type(base) is int and -5000 <= base <= 90000
            and (min(valid) == 0 if valid else base == 0), "wrong elevation grid")
    center = values[len(values)//2]
    return dict(valid=len(valid), low_dm=base if valid else None, high_dm=base+max(valid) if valid else None,
                center_dm=base+center if center != VOID else None)


def encode(heights, tiles):
    import numpy as np
    ok = np.isfinite(heights)
    dm = np.rint(heights[ok]*10)
    base = int(min(dm)) if dm.size else 0
    require(not dm.size or dm.max()-base < 32768, "excessive elevation span")
    values = np.full(heights.shape, VOID, dtype="<i2")
    values[ok] = dm-base
    return dict(tiles=tiles, heights=base64.b64encode(values.tobytes()).decode(),
                **describe(values.ravel().tolist(), base))


def process(args, inv, rows, points, wins):
    require(not args.capture.is_symlink(), "linked capture")
    raw = payload.verified(args.capture/"manifest.json", args.receipt, 1 << 20)
    manifest = src.debris.decode_json(raw, "elevation manifest")
    known = manifest["known_from"]
    check_time(known, args.as_of)
    require(manifest["format"] == rt.FORMAT and manifest["national_pin"] == args.national_pin
            and manifest["export_authorized"] is False and canonical(manifest) == raw
            and set(manifest["tiles"]) == set(wins) and inv["known_from"] <= known,
            "wrong 3DEP capture or national inventory")
    if args.action == "compare":
        return compare_archive(args.whole, args.whole_pin, args.capture, manifest["tiles"], wins)
    if args.action == "inspect":
        content = payload.verified(args.study, args.pin, assets.LIMIT)
        data = src.debris.decode_json(content, "relief")
        require(data["receipt"] == args.receipt and data["records"] == rows and data["sources"] == manifest["tiles"]
                and data["known_from"] == known and data["national_pin"] == args.national_pin
                and data["format"] == FORMAT and data["grid"] == N and data["step_m"] == STEP
                and data["decision_grade"] is data["export_authorized"] is False, "different study")
        if args.id not in rows or rows[args.id]["grid"] is None:
            raise payload.Refusal(253, 5, "no reported point", "Select a domestic landfill ID with coordinates.")
        row = rows[args.id]
        patch, = grids(args.capture, manifest, wins, [tuple(row["point"])])
        require(patch == data["patches"][row["grid"]], "local grid does not replay")
        return dict(id=args.id, point=row["point"], known_from=known, pin=args.pin, decision_grade=False,
                    export_authorized=False, **{k: v for k, v in patch.items() if k != "heights"})
    patches = grids(args.capture, manifest, wins, points)
    data = dict(format=FORMAT, known_from=known, records=rows, sources=manifest["tiles"],
                receipt=args.receipt, national_pin=args.national_pin, grid=N, step_m=STEP, patches=patches,
                decision_grade=False, export_authorized=False)
    content = canonical(data)
    require(len(content) <= assets.LIMIT, "oversized relief study")
    info = metadata(data, inv, args.national_pin, rt.digest(content), args.as_of)
    assets.private(args.out, content)
    return info


def metadata(data, inventory, national_pin, pin, cut):
    rows, points = records(inventory)
    known, sources = data["known_from"], data["sources"]
    check_time(known, cut)
    require(data["format"] == FORMAT and data["grid"] == N and data["step_m"] == STEP
            and data["national_pin"] == national_pin and data["records"] == rows
            and data["export_authorized"] is data["decision_grade"] is False
            and inventory["known_from"] <= known and set(sources) == set(rt.windows(points))
            and len(points) == len(data["patches"]), "incompatible terrain release")
    manifest = dict(format=rt.FORMAT, export_authorized=False, known_from=known,
                    national_pin=national_pin, tiles=sources)
    require(compare_digest(rt.digest(canonical(manifest)), data["receipt"]) and
            all(t["captured_at"] <= known and re.fullmatch("[a-f0-9]{64}", t["sha256"])
                and t["ranges"] >= 2 and t["bytes"] > rt.HEADER for t in sources.values()),
            "wrong terrain receipt")
    for p, patch in zip(points, data["patches"], strict=True):
        require(patch["tiles"] == intersected(p), "wrong grid source")
        values = array.array("h")
        raw = base64.b64decode(patch["heights"], validate=True)
        require(len(raw) == 2*N*N, "truncated terrain grid")
        values.frombytes(raw)
        if sys.byteorder != "little":
            values.byteswap()
        stats = describe(values, patch["low_dm"] if patch["low_dm"] is not None else 0)
        require(all(patch[k] == v for k, v in stats.items()), "inconsistent grid statistics")
    located = [data["patches"][r["grid"]] for r in rows.values() if r["grid"] is not None]
    return dict(pin=pin, national_pin=national_pin, known_from=known, receipt=data["receipt"],
                records=len(rows), grids=len(points), located=len(located), tiles=len(sources),
                complete=sum(g["valid"] == N*N for g in located), centers=sum(g["center_dm"] is not None for g in located),
                crossed=sum(len(g["tiles"]) > 1 for g in data["patches"]))


def render(data, info, scenarios, root, weather, methane):
    template = Path(__file__).with_name("relief.html").read_bytes()
    require(template.count(b"__RELIEF__") == 1, "invalid relief template")
    view = dict(data, info=info, runtime=landfill.runtime_bytes(root), scenarios=scenarios,
                weather=weather, methane=methane)
    return template.replace(b"__RELIEF__", canonical(view).replace(b"<", b"\\u003c"))


def compare_archive(directory, pin, capture, tiles, wins):
    """Check every shared range against the earlier, independently retained full GeoTIFF."""
    import terrain
    known, files = terrain.read(directory, pin)
    total = size = 0
    for tile, page in terrain.pages(directory, files, known):
        require(tile in wins, "no matching terrain tile")
        summary, parts = rt.read_tile(capture, tile, wins[tile])
        require(summary == tiles[tile], "changed terrain capture")
        for m, body in parts:
            require(page["body"][m["first"]:m["last"]+1] == body, "different full raster bytes for "+tile)
            size += len(body)
            total += 1
        del page
    return dict(whole_pin=pin, whole_known_from=known, tiles=len(terrain.SHA), ranges=total, bytes=size)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    capture = commands.add_parser("capture")
    build = commands.add_parser("build")
    inspect = commands.add_parser("inspect")
    compare = commands.add_parser("compare")
    compare.add_argument("--whole", type=Path, required=True)
    compare.add_argument("--whole-pin", required=True)
    for cmd in (capture, build, inspect, compare):
        cmd.add_argument("--as-of", required=True)
        cmd.add_argument("--national", type=Path, required=True)
        cmd.add_argument("--national-pin", required=True)
        cmd.add_argument("--capture", type=Path, required=True)
    for cmd in (build, inspect, compare):
        cmd.add_argument("--receipt", required=True)
    capture.add_argument("--jobs", type=int, default=4)
    build.add_argument("--out", required=True, type=Path)
    inspect.add_argument("--study", required=True, type=Path)
    inspect.add_argument("--pin", required=True)
    inspect.add_argument("--id", required=True)
    args = parser.parse_args()
    inv = assets.load(args.national, args.national_pin, args.as_of)
    rows, points = records(inv)
    wins = rt.windows(points)
    if args.action == "capture":
        return rt.seal(args.capture, wins, args.national_pin, args.jobs)
    return process(args, inv, rows, points, wins)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
