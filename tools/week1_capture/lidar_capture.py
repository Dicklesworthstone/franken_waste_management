"""Bounded USGS OPR acquisition. VRTs are parsed as tile lists, never executed by GDAL."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
from http.client import HTTPSConnection, HTTPException
import math
from pathlib import Path
import re
import sys
import time
from xml.etree import ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
from operations import now
import payload

HOST = "prd-tnm.s3.amazonaws.com"
ROOT = "https://"+HOST+"/"
OPR = "StagedProducts/Elevation/OPR/Projects/"
LIMIT = 128*1024**2
SIZE = 100
STEP = 10


def folder(name, unit):
    prefix = ROOT+"index.html?prefix="+OPR
    path = unit["sourcedem_link"].removeprefix(prefix)
    require(re.fullmatch(r"[A-Za-z0-9_-]+(?:/[A-Za-z0-9_-]+)*", path)
            and path.split("/")[-1] == name, "unrecognized OPR work-unit link")
    return ROOT+OPR+path+"/"


def check_url(url):
    require(url.startswith(ROOT+OPR) and re.fullmatch(r"[A-Za-z0-9_/-]+\.(?:vrt|tif)", url[len(ROOT+OPR):]),
            "unrecognized OPR source")


def address(url):
    check_url(url)
    return hashlib.sha256(url.encode()).hexdigest()


def transfer(url):
    check_url(url)
    for attempt in range(3):
        conn = HTTPSConnection(HOST, timeout=45)
        try:
            conn.request("GET", url[len(ROOT)-1:])
            response = conn.getresponse()
            if response.status != 200:
                raise OSError("USGS response "+str(response.status))
            size = int(response.getheader("Content-Length", "0"))
            require(0 < size <= LIMIT, "OPR object outside size limit")
            body = response.read(size+1)
            if len(body) != size:
                raise OSError("short USGS transfer")
            return body, dict(sha256=hashlib.sha256(body).hexdigest(), size=size, captured_at=now(),
                              modified=response.getheader("Last-Modified"), etag=response.getheader("ETag"))
        except (HTTPException, OSError) as exc:
            if attempt == 2:
                raise OSError("failed to retrieve "+url) from exc
            time.sleep(2**attempt)
        finally:
            conn.close()


def fetch(directory, urls):
    def write(url):
        path = directory/address(url)
        body, receipt = transfer(url)
        with path.open("xb") as stream:
            stream.write(body)
        return url, receipt

    with ThreadPoolExecutor(max_workers=5) as pool:
        return dict(pool.map(write, sorted(set(urls))))


def read(directory, url, receipts):
    raw = payload.verified(directory/address(url), receipts[url]["sha256"], LIMIT)
    require(len(raw) == receipts[url]["size"], "OPR object length changed")
    return raw


def bounds(point, epsg):
    import pyproj
    x, y = pyproj.Transformer.from_crs(4326, int(epsg), always_xy=True).transform(*point, errcheck=True)
    require(all(map(math.isfinite, (x, y))), "invalid projected coordinates")
    half = SIZE * STEP // 2
    return round(x/STEP)*STEP-half, round(y/STEP)*STEP+half


def sources(vrt, name, unit, windows):
    """Require a north-up metric grid, and bind every tile to its WESM project directory."""
    import pyproj
    base = folder(name, unit)
    require(b"<!" not in vrt, "unexpected VRT declaration")
    try:
        tree = ET.fromstring(vrt)
    except ET.ParseError as exc:
        raise ValueError("malformed VRT") from exc
    srs = pyproj.CRS.from_wkt(tree.findtext("SRS"))
    expected = [int(unit["horiz_crs"]), 5703]
    if not srs.is_compound or [c.to_epsg() for c in srs.sub_crs_list] != expected:
        return "Project tile list lacks the matching horizontal and vertical CRS"
    if any(a.unit_conversion_factor != 1 for a in srs.axis_info):
        return "Project grid uses different units"
    geoids = re.findall(r"GEOID\s*(\d\d[A-Z]?)\b", srs.name.upper())
    if any("GEOID"+model != unit["geoid"].upper() for model in geoids):
        return "Project geoid conflicts with WESM"
    x, dx, rx, y, ry, dy = map(float, tree.findtext("GeoTransform").split(","))
    if not (rx == ry == 0 and dx == -dy == unit["dem_gsd_meters"] and dx in (1, .5)):
        return "Project grid spacing or orientation conflicts with WESM"
    result = {p: [] for p in windows}
    for source in tree.findall("VRTRasterBand/*"):
        if source.tag not in ("ComplexSource", "SimpleSource"):
            continue
        rect = source.find("DstRect")
        left = x+dx*float(rect.get("xOff"))
        top = y+dy*float(rect.get("yOff"))
        right = left+dx*float(rect.get("xSize"))
        bottom = top+dy*float(rect.get("ySize"))
        for west, north in windows:
            if right > west and left < west+STEP*SIZE and bottom < north and top > north-STEP*SIZE:
                url = source.findtext("SourceFilename").removeprefix("/vsicurl/")
                check_url(url)
                require(url.startswith(base+"TIFF/") and url.endswith(".tif"), "tile outside work unit")
                result[west, north].append(url)
    require(all(1 <= len(v) <= 16 and len(v) == len(set(v)) for v in result.values()),
            "missing, repeated or excessive OPR tiles")
    return {p: sorted(v) for p, v in result.items()}


def paths(units, windows, directory, receipts):
    files = {}
    for name, points in sorted(windows.items()):
        unit = units[name]
        url = folder(name, unit)+name+".vrt"
        files[name] = sources(read(directory, url, receipts), name, unit, points)
    return files


def capture(directory, units, windows, catalog_pin):
    directory.mkdir(mode=0o700)
    manifest = fetch(directory, [folder(k, units[k])+k+".vrt" for k in windows])
    files = paths(units, windows, directory, manifest)
    manifest.update(fetch(directory, [url for w in files.values() if isinstance(w, dict)
                                      for tile in w.values() for url in tile]))
    raw = canonical(dict(catalog_pin=catalog_pin, files=manifest))
    with (directory/"manifest.json").open("xb") as sink:
        sink.write(raw)
    return dict(pin=hashlib.sha256(raw).hexdigest(), objects=len(manifest), work_units=len(windows),
                known_from=max(rec["captured_at"] for rec in manifest.values()), export_authorized=False)


def sample(directory, receipts, tiles, origin, unit):
    """Read the exact native pixels inside the window. One missing pixel masks its whole 10 m cell."""
    import numpy as np
    import pyproj
    import rasterio
    from rasterio.windows import Window
    west, north = origin
    dx = unit["dem_gsd_meters"]
    scale = int(STEP/dx)
    side = SIZE*scale
    grid = np.full((side, side), np.nan, dtype=np.float32)
    for url in tiles:
        raw = read(directory, url, receipts)
        require(raw[:4] in (b"II*\x00", b"MM\x00*"), "expected GeoTIFF")
        with rasterio.io.MemoryFile(raw) as mem, mem.open(driver="GTiff") as ds:
            require(ds.driver == "GTiff" and ds.count == 1 and ds.crs and ds.nodata is not None
                    and ds.units[0] in ("metre", "meter", "m") and ds.scales == (1.0,) and ds.offsets == (0.0,),
                    "unrecognized elevation band or units")
            crs = pyproj.CRS.from_wkt(ds.crs.wkt)
            codes = [c.to_epsg() for c in crs.sub_crs_list] if crs.is_compound else [crs.to_epsg()]
            epsg = int(unit["horiz_crs"])
            # The project VRT must independently specify both axes, even for 2D GeoTIFFs.
            require(codes in ([epsg], [epsg, 5703]) and ds.transform.b == ds.transform.d == 0
                    and ds.transform.a == dx and ds.transform.e == -dx, "OPR tile projection or spacing mismatch")
            col = (ds.bounds.left-west)/dx
            row = (north-ds.bounds.top)/dx
            require(col.is_integer() and row.is_integer(), "OPR tile off common grid")
            x, y = int(col), int(row)
            l, t, r, b = max(0, x), max(0, y), min(side, x+ds.width), min(side, y+ds.height)
            require(l < r and t < b, "tile outside requested window")
            data = ds.read(1, window=Window(l-x, t-y, r-l, b-t), masked=True, out_dtype="float32")
            patch = grid[t:b, l:r]
            valid = ~np.ma.getmaskarray(data)
            require(np.isfinite(data.data[valid]).all() and (np.abs(data.data[valid]) < 10000).all()
                    and not (np.isfinite(patch) & valid).any(), "invalid or overlapping OPR cells")
            patch[valid] = data.data[valid]
    means = grid.reshape(SIZE, scale, SIZE, scale).mean(axis=(1, 3), dtype="float64")
    return [None if np.isnan(z) else round(1000*z) for z in means.flat]
