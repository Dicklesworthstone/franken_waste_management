"""Prepare a private, pinned MassGIS + USGS terrain and external FrankenSim study."""
import argparse
import base64
from datetime import datetime
import hashlib
from hmac import compare_digest
import math
from pathlib import Path
import struct
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from us_assets import canonical, load, payload, private, require, src

FORMAT = "fwaste-disposal-terrain-v1"
GRID = 81
SIM = "aa4637433697e71dfd5b0493a48e0caf41adfd06cbe4eb8f796ac1236175fdda"
RUNTIME = {
    "out/browser-probe/f3d_runtime.js": "d2934289ed111094b52ee03bb8ba7dcfe915994972685f9a331574a0b6597659",
    "out/browser-probe/f3d_runtime_bg.wasm": "9ac90d21ae86273bbde9f8878c0b7abb2cb88d781d0c1bb7b8964209420defed",
    "upstream/three.js/build/three.core.js": "9edde002b066a9a05676a6127f67735b62baf399bdea529f2f7e31657da769e6",
    "upstream/three.js/build/three.module.js": "9052042d676cb0fdc1ddfefe193053f34b7ac0513a616fdac4535d49987812ea",
    "upstream/three.js/examples/jsm/controls/OrbitControls.js": "3d79d07ecb686b4e5d93232eedab255331c1beef711e13164eaa1f68655a5f2b",
    "upstream/three.js/LICENSE": "8b378ebe60e2fe500158cb0ac71cb5e8b7d92953c2abcc63a0eb90499653b5bc",
}

HOURS, STEP, STORM = 48, 300, 6
TAU = {"surface": 2, "slow": 36}
DEPTHS = (25, 50, 100)
SHARES = (20, 55, 85)


def scene(depth, share):
    """Two one-square-metre equivalent linear stores, driven by a uniform pulse."""
    elements, connections = [], []
    cap = 1 / (1000 * 9.80665)
    for name, hours in TAU.items():
        fraction = (share if name == "surface" else 100 - share) / 100
        q = depth * fraction / (1000 * STORM * 3600)
        supply, drain = name + "_input", name + "_out"
        elements.extend([
            dict(id=supply, kind="flow_source",
                 flow={"held_table": [["0 s", f"{-q:.18f} m^3/s"], [f"{STORM*3600} s", "0 m^3/s"]]}),
            dict(id=name, kind="accumulator", capacitance=f"{cap:.18f} m^3/Pa", volume="0 m^3"),
            dict(id=drain, kind="hydraulic_resistor", resistance=f"{hours*3600/cap:.8f} Pa*s/m^3")])
        connections.extend([dict(common_effort=[name+".p", supply+".p", drain+".a"]),
                            dict(prescribe=drain+".b", pressure="0 Pa"),
                            dict(prescribe=drain+".heat", temperature="293 K")])
    return dict(schema="frankensim.system.v1", duration=f"{HOURS*3600} s", step=f"{STEP} s",
                sample_every=f"{STEP} s", elements=elements, connections=connections)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def verify_trace(result, depth, share):
    """Check both branches independently before converting solver m³/m² to mm."""
    samples = result["samples"]
    count = HOURS * 3600 // STEP
    require(result["steps"] == result["ledger_steps"] == count == len(samples)-1
            and result["time_s"] == HOURS*3600 and abs(result["totals"]["energy_residual_j"]) < 1e-9,
            "incomplete or unbalanced FrankenSim run")
    stored = dict.fromkeys(TAU, 0.)
    drained = stored.copy()
    rows, worst = [], 0.
    for i, sample in enumerate(samples):
        t = STEP*i
        require(sample["time_s"] == t, "wrong solver clock")
        values = sample["values"]
        for name, hours in TAU.items():
            tau = hours * 3600
            rate = depth * (share if name == "surface" else 100-share) / (100 * STORM * 3600)
            wet = min(t, STORM*3600)
            exact = rate * tau * (-math.expm1(-wet/tau)) * math.exp((wet-t)/tau)
            v = values[name+".volume_m3"] * 1000
            flow = values[name+"_out.flow_m3_s"]
            discharge = 0 if i == 0 and flow is None else flow * STEP * 1000
            incoming = rate*STEP if 0 < t <= STORM*3600 else 0
            require(v >= 0 and discharge >= 0 and abs(stored[name]+incoming-discharge-v) < 1e-8
                    and abs(v-exact) < 0.00004*depth, "invalid water balance or storage at "+str(t))
            drained[name] += discharge
            stored[name] = v
            worst = max(worst, abs(v-exact))
        if t % 1800 == 0:
            rows.append([round(x, 8) for x in (*stored.values(), *drained.values())])
    return dict(mm=depth, surface_pct=share, max_error_mm=worst, rows=rows, scene=result["scene_digest"])


def simulate(binary, folder):
    binary = binary.resolve()
    with binary.open("rb") as stream:
        require(compare_digest(hashlib.file_digest(stream, "sha256").hexdigest(), SIM), "unexpected FrankenSim build")
    folder.mkdir(mode=0o700)
    cases = []
    for depth in DEPTHS:
        for share in SHARES:
            path = folder / f"{depth}-{share}.json"
            private(path, canonical(scene(depth, share)))
            command = [str(binary), "--json", "system", str(path)]

            def run(*args):
                try:
                    proc = subprocess.run([*command, *args], capture_output=True, timeout=35, check=False)
                except subprocess.TimeoutExpired as exc:
                    raise payload.Refusal(253, 5, "solver timeout", "Retry the pinned solver.") from exc
                require(proc.returncode == 0, "FrankenSim failed on " + path.name)
                return proc.stdout

            valid = src.debris.decode_json(run("--validate"), "FrankenSim validation")
            raw = run()
            require(raw == run(), "non-repeatable simulation")
            result = src.debris.decode_json(raw, "FrankenSim result")
            require(valid["schema"] == "frankensim.system.validation.v1" and valid["valid"] is True
                    and result["schema"] == "frankensim.system.result.v1"
                    and valid["scene_schema"] == result["scene_schema"] == "frankensim.system.v1"
                    and valid["scene_digest"] == result["scene_digest"], "solver returned the wrong scene")
            cases.append(verify_trace(result, depth, share))
            private(path.with_suffix(".result.json"), raw)
    return cases


def footprints(inventory):
    for record in inventory["records"]:
        for shape in record.get("geometry", []):
            if "rings" in shape:
                yield record, shape


def grid(record, shape, project, inverse):
    import numpy as np
    import shapely
    rings = [np.column_stack(project.transform(*zip(*ring))) for ring in shape["rings"]]
    xy = np.concatenate(rings)
    require(np.isfinite(xy).all() and len(xy) >= 4, "unprojectable boundary")
    center = (xy.max(axis=0)+xy.min(axis=0))/2
    span = max(640, math.ceil(np.ptp(xy, axis=0).max()*1.4))
    x, z = np.meshgrid(*[np.linspace(-span/2, span/2, GRID)]*2)
    lon, lat = inverse.transform(center[0]+x, center[1]-z)
    require(np.isfinite(lon).all() and np.isfinite(lat).all(), "invalid grid extent")
    flags = []
    if shape["possible_default_area"]:
        flags.append("Possible default footprint")
    polygons = [shapely.Polygon(ring) for ring in rings]
    area = None
    if all(p.is_valid and p.area > 0 for p in polygons):
        surface = polygons[0]
        for p in polygons[1:]:
            surface = surface.symmetric_difference(p)
        area = round(surface.area, 2)
        if not area or abs(area - float(shape["acres"])*4046.8564224) > area*.02:
            flags.append("Mapped acreage disagreement over 2%")
    else:
        flags.append("Invalid ring topology")
    info = {k: v for k, v in shape.items() if k not in ("rings", "point")}
    info.update(id=record["id"], name=record["name"], city=record["city"], flags=flags,
                register_acres=record.get("details", {}).get("Master area (acres)"),
                origin_m=center.round(2).tolist(), span=span, polygon_m2=area,
                rings=[((r-center)*[1, -1]).round(2).tolist() for r in rings], tiles=[])
    return info, lon, lat, np.full(x.shape, np.nan)


def interpolate(array, transform, nodata, lon, lat):
    """GeoTIFF transform addresses pixel corners. Sample at centres with all four neighbours."""
    import numpy as np
    x, y = (~transform) * (lon, lat)
    x, y = x-.5, y-.5
    i, j = np.floor(x).astype(int), np.floor(y).astype(int)
    require(((i >= 0) & (j >= 0) & (i+1 < array.shape[1]) & (j+1 < array.shape[0])).all(),
            "boundary beyond USGS overlap")
    dx, dy = x-i, y-j
    values = np.array([array[j, i], array[j, i+1], array[j+1, i], array[j+1, i+1]])
    valid = (np.isfinite(values) & (values != nodata)).all(axis=0)
    top = values[0]*(1-dx) + values[1]*dx
    bottom = values[2]*(1-dx) + values[3]*dx
    return np.where(valid, top*(1-dy) + bottom*dy, np.nan)


def sample(tile, raw, grids):
    import rasterio
    north, west = int(tile[1:3]), -int(tile[4:])
    with rasterio.io.MemoryFile(raw) as file, file.open() as ds:
        require(ds.crs.to_epsg() == 4269 and ds.width == ds.height == 10812 and ds.count == 1
                and ds.nodata is not None and ds.transform.a > 0 > ds.transform.e
                and ds.transform.b == ds.transform.d == 0, "wrong USGS raster")
        values = ds.read(1)
        for info, lon, lat, height in grids:
            mask = (lon >= west) & (lon < west+1) & (lat > north-1) & (lat <= north)
            if mask.any():
                info["tiles"].append(tile)
                height[mask] = interpolate(values, ds.transform, ds.nodata, lon[mask], lat[mask])


def encode(info, height):
    import numpy as np
    if not np.isfinite(height).all():
        info["flags"].append("Missing elevation samples")
        info["heights"] = None
    else:
        dm = np.rint(height*10)
        require(dm.min() >= -32768 and dm.max() <= 32767, "elevation overflow")
        info.update(heights=base64.b64encode(dm.astype("<i2").tobytes()).decode(),
                    low_m=dm.min()/10, high_m=dm.max()/10)
    return info


def inside_nodes(rings, n, span):
    """Even/odd scan conversion at sample centres. Preserve holes and disjoint rings."""
    step = span/(n-1)
    coords = [i*step-span/2 for i in range(n)]
    crossings = [[] for _ in coords]
    for ring in rings:
        require(ring and ring[0] == ring[-1], "open disposal boundary")
        for (x, y), (u, v) in zip(ring, ring[1:]):
            first = math.floor((min(y, v)+span/2)/step)
            last = math.ceil((max(y, v)+span/2)/step)
            for i in range(max(0, first), min(n, last+1)):
                if (y > coords[i]) != (v > coords[i]):
                    crossings[i].append(x+(u-x)*(coords[i]-y)/(v-y))
    nodes = set()
    for i, xs in enumerate(crossings):
        xs.sort()
        require(len(xs) % 2 == 0, "unpaired boundary intersection")
        for left, right in zip(xs[::2], xs[1::2]):
            nodes.update(i*n+j for j, x in enumerate(coords) if left <= x < right)
    return nodes


def route(heights, nodes, n):
    """Count uniform contributing samples up to the first exit or strictly local stop."""
    mass = dict.fromkeys(nodes, 1)
    exits, stops = {}, {}
    for i in sorted(nodes, key=lambda k: (-heights[k], k)):
        x, y = i % n, i // n
        require(0 < x < n-1 and 0 < y < n-1, "study has no margin")
        best, to = 0, None
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                if dx or dy:
                    j = i+dx+dy*n
                    slope = (heights[i]-heights[j])/math.hypot(dx, dy)
                    if slope > best:
                        best, to = slope, j
        if to is None:
            stops[i] = mass[i]
        elif to not in nodes:
            exits[i] = mass[i]
        else:
            mass[to] += mass[i]
    require(sum(exits.values())+sum(stops.values()) == len(nodes), "water lost in routing")
    return exits, stops


def drainage(site, stride):
    if site["flags"]:
        return None
    n = (GRID-1)//stride+1
    inside = inside_nodes(site["rings"], n, site["span"])
    ratio = len(inside)*(site["span"]/(n-1))**2/site["polygon_m2"]
    if len(inside) < 25 or abs(ratio-1) > .05:
        return None
    heights = struct.unpack("<"+"h"*(GRID*GRID), base64.b64decode(site["heights"], validate=True))
    samples = [heights[(i//n*GRID+i%n)*stride] for i in range(n*n)]
    exits, stops = route(samples, inside, n)
    result = dict(samples=len(inside), to_edge=sum(exits.values()), area_ratio=ratio)
    if stride == 1:
        result["endpoints"] = sorted([[i, count, kind] for group, kind in ((exits, "edge"), (stops, "stop"))
                                      for i, count in group.items()], key=lambda p: (-p[1], p[0]))
    return result


def prepare(args):
    try:
        import pyproj
        import rasterio
        import shapely
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing geospatial tools",
                              "Use the preparation environment in docs/landfill-physics.md.") from exc
    import terrain
    inventory = load(args.index, args.pin, args.as_of)
    require(inventory["scope"] == "massdep", "need the isolated state inventory")
    cut, files = terrain.read(args.capture, args.receipt)
    if cut > args.as_of:
        raise payload.Refusal(253, 5, "terrain unavailable at cutoff", "Retry at "+cut+" or later.")
    forward = pyproj.Transformer.from_crs(4269, 26986, always_xy=True)
    inverse = pyproj.Transformer.from_crs(26986, 4269, always_xy=True)
    try:
        grids = [grid(record, shape, forward, inverse) for record, shape in footprints(inventory)]
    except (shapely.errors.GEOSException, pyproj.exceptions.ProjError) as exc:
        raise payload.Refusal(531, 8, "cannot project disposal area", "Check the boundary and CRS.") from exc
    sources = {}
    try:
        for key, page in terrain.pages(args.capture, files, cut):
            sample(key, page["body"], grids)
            sources[key] = dict(url=page["url"], captured_at=page["date"], sha256=page["sha256"])
            del page
    except rasterio.errors.RasterioError as exc:
        raise payload.Refusal(531, 8, "cannot decode elevation tile", "Check GDAL and the tile pin.") from exc
    sites = [encode(info, height) for info, _, _, height in grids]
    for site in sites:
        site.update(drainage=drainage(site, 1), coarse=drainage(site, 2))
    cases = simulate(args.binary, args.scenes)
    study = dict(format=FORMAT, export_authorized=False, calibrated=False, decision_grade=False,
                 grid=GRID, epsg=26986, known_from=max(cut, inventory["known_from"]), state_pin=args.pin,
                 capture_pin=args.receipt, sources=sources, solver=SIM, scenarios=cases, sites=sites)
    raw = canonical(study)
    pin = digest(raw)
    metadata(study, inventory, args.pin, pin, args.as_of)
    private(args.out, raw)
    return dict(pin=pin, known_from=study["known_from"], polygons=len(sites),
                routed=sum(bool(s["drainage"]) for s in sites),
                scaled=sum(not s["flags"] for s in sites), export_authorized=False)


def check_case(case):
    depth, share = case["mm"], case["surface_pct"]
    require(len(case["rows"]) == 2*HOURS+1 and len(bytes.fromhex(case["scene"])) == 32
            and 0 <= case["max_error_mm"] < .00004*depth, "invalid solver trace")
    previous = [0, 0]
    for i, (surface, slow, quick_out, slow_out) in enumerate(case["rows"]):
        t = i/2
        for j, (store, out, fraction, tau) in enumerate(((surface, quick_out, share, TAU["surface"]),
                                                       (slow, slow_out, 100-share, TAU["slow"]))):
            rate = depth*fraction/(100*STORM)
            exact = rate*tau*(-math.expm1(-min(t, STORM)/tau))*math.exp(-max(t-STORM, 0)/tau)
            require(store >= 0 and out >= previous[j] and abs(store-exact) < .00004*depth
                    and abs(store+out-min(t, STORM)*rate) < 2e-8, "inconsistent storm series")
            previous[j] = out


def metadata(study, inventory, state_pin, pin, cut):
    import terrain
    known = study["known_from"]
    if known > cut:
        raise payload.Refusal(253, 5, "unavailable terrain", "Retry at "+known+" or later.")
    require(study["format"] == FORMAT and study["export_authorized"] is study["decision_grade"]
            is study["calibrated"] is False and study["solver"] == SIM and study["grid"] == GRID
            and study["epsg"] == 26986 and study["state_pin"] == state_pin and inventory["scope"] == "massdep"
            and inventory["known_from"] <= known == datetime.strptime(known, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z"
            and len(bytes.fromhex(study["capture_pin"])) == 32, "wrong terrain study, provenance or claim")
    require(set(study["sources"]) == set(terrain.SHA) and all(
        s["sha256"] == terrain.SHA[k] and s["url"] == terrain.url(k) and s["captured_at"] <= known
        for k, s in study["sources"].items()), "unrecognized elevation source")
    cases = study["scenarios"]
    require([(c["mm"], c["surface_pct"]) for c in cases] == [(d, s) for d in DEPTHS for s in SHARES],
            "wrong scenarios")
    for case in cases:
        check_case(case)
    sites = study["sites"]
    require(sites and len({s["row"] for s in sites}) == len(sites), "empty or duplicated disposal boundaries")
    for site, (record, shape) in zip(sites, footprints(inventory), strict=True):
        require(site["id"] == record["id"] and site["name"] == record["name"] and site["city"] == record["city"]
                and site["register_acres"] == record.get("details", {}).get("Master area (acres)")
                and all(site[k] == v for k, v in shape.items() if k not in {"rings", "point"})
                and list(map(len, site["rings"])) == list(map(len, shape["rings"]))
                and site["tiles"] and set(site["tiles"]) <= set(terrain.SHA) and site["span"] >= 640,
                "unmatched disposal boundary")
        if site["heights"] is not None:
            heights = base64.b64decode(site["heights"], validate=True)
            require(len(heights) == GRID*GRID*2, "incomplete elevation grid")
            dm = struct.unpack("<"+"h"*(GRID*GRID), heights)
            require(min(dm)/10 == site["low_m"] and max(dm)/10 == site["high_m"], "wrong elevation range")
        if not site["flags"]:
            area = site["polygon_m2"]
            require(site["heights"] and not site["possible_default_area"] and area > 0
                    and abs(area-float(site["acres"])*4046.8564224) <= .02*area, "unsafe scenario scaling")
        require(site["drainage"] == drainage(site, 1) and site["coarse"] == drainage(site, 2),
                "downhill accounting disagrees with grid")
    return dict(pin=pin, state_pin=state_pin, known_from=known, capture_pin=study["capture_pin"],
                polygons=len(sites), scaled=sum(not s["flags"] for s in sites),
                routed=sum(bool(s["drainage"]) for s in sites),
                accounts=len({s["id"] for s in sites}), solver=SIM, runtime=RUNTIME,
                template=digest(Path(__file__).with_name("terrain.html").read_bytes()))


def runtime_bytes(root):
    runtime = {}
    for name, sha in RUNTIME.items():
        raw = payload.verified(root / name, sha, 8 << 20)
        runtime[Path(name).name] = base64.b64encode(raw).decode()
    return runtime


def render(study, pin, root):
    runtime = runtime_bytes(root)
    template = Path(__file__).with_name("terrain.html").read_bytes()
    require(template.count(b"__STUDY__") == 1, "invalid terrain template")
    content = canonical(dict(study, pin=pin, runtime=runtime)).replace(b"<", b"\\u003c")
    return template.replace(b"__STUDY__", content)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("index", "capture", "binary", "scenes", "out"):
        parser.add_argument("--"+key, type=Path, required=True)
    for key in ("pin", "receipt", "as-of"):
        parser.add_argument("--"+key, required=True)
    args = parser.parse_args()
    sys.exit(payload.run(lambda: src.debris.checked(lambda: prepare(args))))
