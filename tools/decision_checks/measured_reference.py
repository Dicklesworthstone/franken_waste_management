"""Reference answers for the website's measured landfills (web/src/twin.ts `measure`, docs/website-twins.md step 4).

For each landfill named below, on its 6.25 m USGS 3DEP square (web/aerial/<id>.ground) and its traced footprint
(web/src/footprints.json): the base under the footprint is the harmonic surface through the ground just outside it,
solved here directly with SciPy's sparse LU where the page uses conjugate gradients. Writes
web/src/measured.reference.json, which web/src/twin.test.ts holds the extract's figures to.

Usage: python3 -I tools/decision_checks/measured_reference.py [--web web]
"""
import argparse
import json
import math
from pathlib import Path

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.linalg import spsolve

FINE, ACROSS, TRACED = 257, 1600.0, 32
# Ledger landfills inside their square and running past its edge, landfills drawn by their ground alone, the same two
# ways, one in a pit (Mid-Valley), and the landfill the page opens on.
IDS = ["1003695", "1004743", "1007897", "1008030", "1003269", "1007878", "D110309", "D121927", "L21137",
       "ROKD065438376", "1004644", "RTXD069452340", "1003918", "1005488"]


def unpack(raw):
    out, n, unit = [], 0, 1
    for b in raw:
        n += (b & 127) * unit
        if b & 128:
            unit *= 128
        else:
            out.append(-(n + 1) // 2 if n % 2 else n // 2)
            n, unit = 0, 1
    return np.array(out, dtype=np.float64)


def ground(path):
    """Decimetres, each the difference from what its left, upper and upper-left neighbours suggest (twin.ts predict)."""
    d = unpack(path.read_bytes()).reshape(FINE, FINE)
    return np.cumsum(np.cumsum(d, axis=0), axis=1) / 10.0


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


def measure(z, inside):
    pts = np.argwhere(inside)
    ids = -np.ones(z.shape, int)
    ids[inside] = np.arange(len(pts))
    rows, cols, vals, rhs = [], [], [], np.zeros(len(pts))
    for k, (i, j) in enumerate(pts):
        near = [(i + a, j + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)) if 0 <= i + a < FINE and 0 <= j + b < FINE]
        rows.append(k), cols.append(k), vals.append(float(len(near)))
        for a, b in near:
            if inside[a, b]:
                rows.append(k), cols.append(ids[a, b]), vals.append(-1.0)
            else:
                rhs[k] += z[a, b]
    base = spsolve(coo_matrix((vals, (rows, cols)), shape=(len(pts), len(pts))).tocsc(), rhs)
    h = z[inside] - base
    cell = (ACROSS / (FINE - 1)) ** 2
    edge = bool(inside[0].any() or inside[-1].any() or inside[:, 0].any() or inside[:, -1].any())
    # Rounded as the page rounds (JavaScript's Math.round takes a half up), so that the area, a count of samples, matches.
    up = lambda v: math.floor(v + 0.5)
    return {"area": up(len(pts) * cell), "above": up(float(np.clip(h, 0, None).sum()) * cell),
            "below": up(float(np.clip(-h, 0, None).sum()) * cell), "top": up(float(h.max()) * 10) / 10, "edge": edge}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--web", default=str(Path(__file__).resolve().parents[2] / "web"))
    web = Path(ap.parse_args().web)
    traced = json.loads((web / "src/footprints.json").read_text())
    out = []
    for i in IDS:
        z = ground(web / "aerial" / f"{i}.ground")
        out.append({"id": i, **measure(z, footing(traced[i]["rows"]))})
        print(out[-1], flush=True)
    (web / "src/measured.reference.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
