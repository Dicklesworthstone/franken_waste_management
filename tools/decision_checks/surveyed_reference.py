"""Reference answers for what the website's traced landfills gained between two USGS lidar surveys (web/src/twin.ts
`gain`, web/src/surveyed.ts; docs/website-twins.md step 5).

For each landfill named below and each pair of surveys web/src/surveyed.json records for it, this asks the 3DEP
elevation service's catalog for the surveys' rasters itself, has the service draw each alone over the landfill's
6.25 m square, and levels the two on the ground 50 to 200 m outside the traced footprint (web/src/footprints.json) with
NumPy's least squares, where the page solves the three equations by Cramer's rule. Writes
web/src/surveyed.reference.json, which web/src/twin.test.ts holds src/surveyed.json's figures to. Asks the network.

Usage: python3 -I tools/decision_checks/surveyed_reference.py [--web web]
"""
import argparse
import json
import math
import re
import time
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np

FINE, ACROSS, TRACED = 257, 1600.0, 32
RING = (8, 32)
SERVICE = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer"
# Juniper Ridge ME, the landfill the Lidar twin shows; landfills with a ledger in Louisiana, Florida, Colorado and
# Mississippi; and a landfill from the states' lists flown three times.
IDS = ["1005253", "1004298", "1000010", "1006758", "1013940", "D112099"]


def degrees(lat, metres):
    """Degrees across for a distance at a latitude, as web/src/aerial.ts gives them."""
    a = math.radians(lat)
    f = 1 / 298.257223563
    e2 = f * (2 - f)
    den = 1 - e2 * math.sin(a) ** 2
    east = 6378137 * math.cos(a) / math.sqrt(den)
    north = 6378137 * (1 - e2) / den ** 1.5
    return math.degrees(metres / east), math.degrees(metres / north)


def box(at, half):
    x, y = degrees(at[1], half)
    return [at[0] - x, at[1] - y, at[0] + x, at[1] + y]


def ask(url, params, tries=4):
    q = f"{url}?{urllib.parse.urlencode(params)}"
    for n in range(1, tries + 1):
        try:
            with urllib.request.urlopen(urllib.request.Request(q, headers={"User-Agent": "site-check"}), timeout=120) as r:
                return r.read(), r.headers.get("content-type", "")
        except OSError:
            if n == tries:
                raise
            time.sleep(5 * n)


def project(name):
    """A 1/9 arc-second tile's project, as web/src/surveyed.ts names it: ned19_n35x00_w090x00_tn_shelbyco_2012 is
    ned19_tn_shelbyco_2012."""
    return re.sub(r"^ned19_n\d+x\d+_w\d+x\d+_", "ned19_", name)


def rasters(at, survey):
    """The catalog's primary rasters of one survey over the square: every tile of its project."""
    w, s, e, n = box(at, ACROSS / 2)
    raw, _ = ask(f"{SERVICE}/query", {
        "geometry": json.dumps({"xmin": w, "ymin": s, "xmax": e, "ymax": n, "spatialReference": {"wkid": 4326}}),
        "geometryType": "esriGeometryEnvelope", "spatialRel": "esriSpatialRelIntersects",
        "outFields": "OBJECTID,Name,Category,title", "returnGeometry": "false", "f": "json"})
    ids = [f["attributes"]["OBJECTID"] for f in json.loads(raw)["features"]
           if f["attributes"]["Category"] == 1 and project(f["attributes"]["Name"]) == survey
           and (re.match(r"USGS (1|one) meter\b", f["attributes"]["title"] or "", re.I)
                or "1/9 arc-second" in (f["attributes"]["title"] or "").lower())]
    assert ids, f"the catalog has no {survey} over {at}"
    return ids


def drawn(at, ids):
    step = ACROSS / (FINE - 1)
    raw, kind = ask(f"{SERVICE}/exportImage", {
        "bbox": ",".join(map(str, box(at, ACROSS / 2 + step / 2))), "bboxSR": 4326, "imageSR": 4326,
        "adjustAspectRatio": "false", "size": f"{FINE},{FINE}", "format": "bsq", "pixelType": "F32", "noData": -9999,
        "interpolation": "RSP_BilinearInterpolation", "f": "image",
        "mosaicRule": json.dumps({"mosaicMethod": "esriMosaicLockRaster", "lockRasterIds": ids})})
    assert "json" not in kind and len(raw) >= FINE * FINE * 4, (kind, raw[:200])
    z = np.frombuffer(raw[: FINE * FINE * 4], "<f4").astype(np.float64).reshape(FINE, FINE)
    return np.where((z > -200) & (z < 6500), z, np.nan)


def footing(rows):
    """The samples at least half of whose 50 m cells are marked, as twin.ts footing reads a footprint."""
    m = np.zeros((TRACED, TRACED), bool)
    for part in rows.split(";"):
        row, cols = part.split(":")
        for span in cols.split(","):
            a, _, b = span.partition("-")
            m[int(row) - 1, int(a) - 1: int(b or a)] = True
    per = (FINE - 1) // TRACED

    def touched(k):
        return [k // per] if k % per else [c for c in (k // per - 1, k // per) if 0 <= c < TRACED]

    out = np.zeros((FINE, FINE), bool)
    for j in range(FINE):
        rs = touched(j)
        for i in range(FINE):
            cs = touched(i)
            out[j, i] = 2 * sum(m[r, c] for r in rs for c in cs) >= len(rs) * len(cs)
    return out


def apart(on):
    """Steps of 1 along a row or column and √2 across, from the nearest marked sample: two passes."""
    d = np.where(on, 0.0, np.inf)
    s = math.sqrt(2)
    for j in range(FINE):
        for i in range(FINE):
            for di, dj, w in ((-1, 0, 1), (0, -1, 1), (-1, -1, s), (1, -1, s)):
                x, y = i + di, j + dj
                if 0 <= x < FINE and 0 <= y < FINE:
                    d[j, i] = min(d[j, i], d[y, x] + w)
    for j in range(FINE - 1, -1, -1):
        for i in range(FINE - 1, -1, -1):
            for di, dj, w in ((1, 0, 1), (0, 1, 1), (1, 1, s), (-1, 1, s)):
                x, y = i + di, j + dj
                if 0 <= x < FINE and 0 <= y < FINE:
                    d[j, i] = min(d[j, i], d[y, x] + w)
    return d


def gain(a, b, on, far):
    both = np.isfinite(a) & np.isfinite(b)
    ring = ~on & (far >= RING[0]) & (far <= RING[1]) & both
    change = b - a
    middle = np.sort(change[ring])[ring.sum() // 2]
    kept = ring & (np.abs(change - middle) <= 0.5)
    jj, ii = np.nonzero(kept)
    x, y = ii / (FINE - 1) - 0.5, jj / (FINE - 1) - 0.5
    (p, q, r), *_ = np.linalg.lstsq(np.column_stack([np.ones_like(x), x, y]), change[kept], rcond=None)
    J, I = np.mgrid[0:FINE, 0:FINE]
    plane = p + q * (I / (FINE - 1) - 0.5) + r * (J / (FINE - 1) - 0.5)
    h = (change - plane)[on & both]
    cell = (ACROSS / (FINE - 1)) ** 2
    rise, fall = float(np.clip(h, 0, None).sum()), float(np.clip(-h, 0, None).sum())
    up = lambda v: math.floor(v + 0.5)
    return {"gained": up((rise - fall) * cell), "rise": up(rise * cell), "fall": up(fall * cell),
            "bias": up(float(plane[on & both].mean()) * 1000),
            "rms": up(float(np.sqrt(np.mean((change[kept] - plane[kept]) ** 2))) * 1000), "ring": int(kept.sum())}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--web", default=str(Path(__file__).resolve().parents[2] / "web"))
    ap.add_argument("--ids", nargs="*", default=IDS, help="try these landfills instead; writes nothing")
    args = ap.parse_args()
    web = Path(args.web)
    traced = json.loads((web / "src/footprints.json").read_text())
    surveyed = json.loads((web / "src/surveyed.json").read_text())
    out = []
    for i in args.ids:
        at = surveyed[i]["at"]
        on = footing(traced[i]["rows"])
        far = apart(on)
        grids = {}
        for pair in surveyed[i]["pairs"]:
            for name in (pair["from"], pair["to"]):
                if name not in grids:
                    grids[name] = drawn(at, rasters(at, name))
            out.append({"id": i, "from": pair["from"], "to": pair["to"], **gain(grids[pair["from"]], grids[pair["to"]], on, far)})
            print(out[-1], flush=True)
    if args.ids == IDS:
        (web / "src/surveyed.reference.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
