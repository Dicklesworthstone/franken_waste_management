"""Capture bounded USGS 3DEP GeoTIFF ranges around domestic landfill coordinates."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import datetime
import hashlib
from hmac import compare_digest
from http.client import HTTPSConnection, HTTPException
import math
from pathlib import Path
import re
import struct
import sys
from threading import local
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
import debris
from operations import now
import payload

HOST = "prd-tnm.s3.amazonaws.com"
PREFIX = "/StagedProducts/Elevation/13/TIFF/current/"
HEADER = 32768
THREAD = local()
FORMAT = "fwaste-3dep-windows-v1"


def origin(tile):
    require(re.fullmatch(r"[ns]\d\d[ew]\d{3}", tile), "invalid 3DEP tile")
    return int(tile[4:]) * (1 if tile[3] == "e" else -1), int(tile[1:3]) * (1 if tile[0] == "n" else -1)


def name(west, north):
    return f"{'n' if north >= 0 else 's'}{abs(north):02}{'e' if west >= 0 else 'w'}{abs(west):03}"


def url(tile):
    origin(tile)
    return "https://"+HOST+PREFIX+tile+"/USGS_13_"+tile+".tif"


def windows(points):
    """Pad an 800 m half span, including bilinear neighbours near degree seams."""
    result = defaultdict(list)
    for lon, lat in sorted(set(points)):
        require(-180 < lon < 180 and -80 < lat < 80, "unsupported location")
        dy = .0076
        dx = dy/math.cos(math.radians(abs(lat)+dy))
        south, north = math.ceil(lat-dy), math.ceil(lat+dy)
        west, east = math.floor(lon-dx), math.floor(lon+dx)
        for y in range(south, north+1):
            for x in range(west, east+1):
                result[name(x, y)].append((max(x, lon-dx), max(y-1, lat-dy), min(x+1, lon+dx), min(y, lat+dy)))
    return result


def digest(b):
    return hashlib.sha256(b).hexdigest()


def download(tile, lo, hi, etag=None):
    endpoint = url(tile)
    headers = {"Range": f"bytes={lo}-{hi}", "User-Agent":
               "fwaste-relief/1 (+https://github.com/Dicklesworthstone/franken_waste_management)"}
    if etag is not None:
        headers["If-Match"] = etag
    for attempt in range(4):
        try:
            if getattr(THREAD, "conn", None) is None:
                THREAD.conn = HTTPSConnection(HOST, timeout=35)
            THREAD.conn.request("GET", endpoint.removeprefix("https://"+HOST), headers=headers)
            response = THREAD.conn.getresponse()
            body = response.read(hi-lo+2)
            if response.status == 429 or response.status >= 500:
                raise OSError("temporary remote error")
            require(response.status == 206 or (etag is None and response.status in (403, 404)),
                    "unexpected USGS status "+str(response.status))
            meta = dict(url=endpoint, captured_at=now(), status=response.status,
                        headers=dict(response.getheaders()), sha256=digest(body), first=lo, last=hi)
            check(meta, body, tile, lo, hi, etag)
            return meta, body
        except (OSError, HTTPException):
            if getattr(THREAD, "conn", None):
                THREAD.conn.close()
                THREAD.conn = None
            if attempt == 3:
                raise
            time.sleep(2**attempt)


def check(meta, body, tile, lo, hi, etag=None):
    try:
        captured = datetime.strptime(meta["captured_at"], "%Y-%m-%dT%H:%M:%SZ")
    except ValueError as exc:
        raise payload.Refusal(531, 8, "invalid capture date", "Recheck the original USGS capture.") from exc
    require(meta["url"] == url(tile) and (meta["first"], meta["last"]) == (lo, hi)
            and compare_digest(meta["sha256"], digest(body)) and
            captured.isoformat()+"Z" == meta["captured_at"],
            "wrong tile range or digest")
    if meta["status"] in (403, 404):
        require(etag is None and lo == 0 and len(body) < HEADER, "missing data block")
        return None
    h = {k.lower(): v for k, v in meta["headers"].items()}
    require(meta["status"] == 206 and int(h["content-length"]) == len(body) == hi-lo+1
            and re.fullmatch(fr"bytes {lo}-{hi}/[0-9]+", h["content-range"])
            and re.fullmatch(r'"[a-f0-9]{32}(-\d+)?"', h["etag"])
            and (etag is None or h["etag"] == etag), "changed USGS object or byte span")
    return h["etag"]


def save(stream, meta, body):
    stream.write(canonical(dict(meta, length=len(body)))+b"\n")
    stream.write(body)


def capture_header(folder, tile):
    path = folder/(tile+".header")
    if not path.exists():
        meta, raw = download(tile, 0, HEADER-1)
        require(meta["status"] == 206, "USGS did not supply a header for "+tile)
        with path.open("xb") as stream:
            save(stream, meta, raw)
    return tile


def parallel(items, action, jobs):
    require(1 <= jobs <= 12, "choose 1 to 12 workers")
    failures = []
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = {pool.submit(action, k): k for k in items}
        for i, task in enumerate(as_completed(futures), 1):
            try:
                task.result()
            except (HTTPException, OSError, ValueError, payload.Refusal) as exc:
                failures.append(futures[task])
                print(futures[task], str(exc)[:110], file=sys.stderr, flush=True)
            if i % 50 == 0 or i == len(items):
                print(f"{i}/{len(items)} tiles, {len(failures)} errors", file=sys.stderr, flush=True)
    if failures:
        raise payload.Refusal(253, 5, "unfinished USGS capture", "Retry the capture with the same inputs.")


def read_range(stream, tile, lo, hi, etag=None):
    meta = debris.decode_json(stream.readline(8192), "3DEP range")
    require(type(meta["length"]) is int and 0 < meta["length"] <= hi-lo+1, "invalid range size")
    raw = stream.read(meta["length"])
    require(len(raw) == meta["length"], "truncated 3DEP block")
    check(meta, raw, tile, lo, hi, etag)
    return meta, raw


def single(path, tile, lo, hi, etag=None):
    require(path.is_file() and not path.is_symlink(), "missing 3DEP source range")
    with path.open("rb") as f:
        pair = read_range(f, tile, lo, hi, etag)
        require(not f.read(1), "extra 3DEP range")
        return pair


def tile_index(folder, tile, boxes, *, acquire=False):
    meta, head = single(folder/(tile+".header"), tile, 0, HEADER-1)
    require(meta["status"] == 206 and head[:4] == b"II*\x00", "expected a USGS GeoTIFF tile")
    headers = {k.lower(): v for k, v in meta["headers"].items()}
    etag, size = headers["etag"], int(headers["content-range"].split("/")[-1])
    header = [(meta, head)]
    start = struct.unpack_from("<I", head, 4)[0]
    require(8 <= start <= size-2 and (start <= HEADER-2 or HEADER <= start <= size-2*HEADER),
            "unsupported TIFF directory offset")
    # A classic TIFF can place the full-resolution directory after the pixels.
    if start >= HEADER:
        for step in range(2):
            lo = start + step*HEADER
            path = folder/(tile+(".ifd" if not step else ".tags"))
            if acquire and not path.exists():
                item = download(tile, lo, lo+HEADER-1, etag)
                with path.open("xb") as f:
                    save(f, *item)
            header.append(single(path, tile, lo, lo+HEADER-1, etag))
        raw, base = header[1][1]+header[2][1], start
    else:
        raw, base = head, 0
    pos = start-base
    count, = struct.unpack_from("<H", raw, pos)
    require(1 <= count <= 100 and pos+2+count*12+4 <= len(raw), "invalid TIFF directory")
    tags = {k: (typ, n, off) for k, typ, n, off in
            struct.iter_unpack("<HHII", raw[pos+2:pos+2+count*12])}
    require(len(tags) == count and tags[256][2] == tags[257][2] == 10812
            and tags[258][2] == 32 and tags[277][2] == 1 and tags[339][2] == 3
            and tags[322][2] == tags[323][2] in (128, 256, 512), "unexpected USGS layout")

    def vector(tag, n, fmt):
        typ, length, off = tags[tag]
        require(length == n and 0 < n <= 10000 and typ == {"I": 4, "H": 3, "d": 12}[fmt]
                and base <= off <= base+len(raw)-n*struct.calcsize("<"+fmt), "wrong TIFF tag")
        return struct.unpack_from(f"<{n}{fmt}", raw, off-base)

    west, north = origin(tile)
    dx, dy, _ = vector(33550, 3, "d")
    i, j, _, left, top, _ = vector(33922, 6, "d")
    geo = vector(34735, tags[34735][1], "H")
    keys = {geo[p]: geo[p+3] for p in range(4, len(geo)-3, 4) if geo[p+1] == 0}
    require(keys[2048] == 4269 and keys[1025] in (1, 2), "wrong raster reference")
    if keys[1025] == 2:  # PixelIsPoint tie point is at the centre of the first sample.
        left -= dx/2
        top += dy/2
    require(i == j == 0 and max(abs(dx*10800-1), abs(dy*10800-1),
            abs(left+6*dx-west), abs(top-6*dy-north)) < 1e-6, "shifted 3DEP grid")
    block = tags[322][2]
    across = math.ceil(10812/block)
    offsets = vector(324, across**2, "I")
    sizes = vector(325, across**2, "I")
    indices = set()
    for l, b, r, t in boxes:
        require(west <= l <= r <= west+1 and north-1 <= b <= t <= north, "tile window mismatch")
        for y in range(int((top-t)/dy-1)//block, int((top-b)/dy+1)//block+1):
            for x in range(int((l-left)/dx-1)//block, int((r-left)/dx+1)//block+1):
                indices.add(y*across+x)
    spans = []
    for index in sorted(indices, key=offsets.__getitem__):
        lo, size_b = offsets[index], sizes[index]
        require(HEADER <= lo < lo+size_b <= size and size_b <= 2**21, "invalid tile extent")
        if spans and 0 <= lo-spans[-1][1]-1 <= 16 and lo+size_b-spans[-1][0] <= 4 << 20:
            spans[-1] = (spans[-1][0], lo+size_b-1)
        else:
            spans.append((lo, lo+size_b-1))
    return header, etag, spans


def fetch_tile(folder, tile, boxes):
    capture_header(folder, tile)
    _, etag, spans = tile_index(folder, tile, boxes, acquire=True)
    path = folder/(tile+".blocks")
    if path.exists():
        return
    # No partial bundle is visible if any request fails.
    import io
    buf = io.BytesIO()
    for lo, hi in spans:
        save(buf, *download(tile, lo, hi, etag))
    with path.open("xb") as out:
        out.write(buf.getbuffer())


def read_tile(folder, tile, boxes):
    parts, etag, spans = tile_index(folder, tile, boxes)
    path = folder/(tile+".blocks")
    require(path.is_file() and not path.is_symlink(), "missing tile bundle")
    with path.open("rb") as stream:
        parts.extend(read_range(stream, tile, lo, hi, etag) for lo, hi in spans)
        require(not stream.read(1), "extra USGS bytes")
    headers = [{k.lower(): v for k, v in m["headers"].items()} for m, _ in parts]
    objects = {(h["content-range"].split("/")[-1], h["last-modified"]) for h in headers}
    require(len(objects) == 1, "mixed USGS versions")
    size, modified = objects.pop()
    require(HEADER <= int(size) <= 1 << 30, "unsupported USGS object size")
    summary = dict(sha256=digest(canonical([m for m, _ in parts])), size=int(size),
                   modified=modified, etag=etag, ranges=len(parts), bytes=sum(len(b) for _, b in parts),
                   captured_at=max(m["captured_at"] for m, _ in parts))
    return summary, parts


def seal(folder, windows_by_tile, pin, jobs):
    require(not folder.is_symlink(), "linked capture")
    folder.mkdir(parents=True, mode=0o700, exist_ok=True)
    path = folder/"manifest.json"
    require(not path.exists() and not path.is_symlink(), "use an unsealed 3DEP directory")
    parallel(windows_by_tile, lambda k: fetch_tile(folder, k, windows_by_tile[k]), jobs)
    tiles = {k: read_tile(folder, k, boxes)[0] for k, boxes in windows_by_tile.items()}
    received = now()
    require(all(t["captured_at"] <= received for t in tiles.values()), "future USGS response")
    raw = canonical(dict(format=FORMAT, export_authorized=False, national_pin=pin,
                         known_from=received, tiles=tiles))
    with path.open("xb") as out:
        out.write(raw)
    return dict(receipt=digest(raw), known_from=received, national_pin=pin, tiles=len(tiles),
                ranges=sum(t["ranges"] for t in tiles.values()), bytes=sum(t["bytes"] for t in tiles.values()))
