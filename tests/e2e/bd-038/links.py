"""Recount every LMOP to GHGRP link in the pinned federal index and hold a fwaste binary to it.

Local files only. Distances here come from the chord in 50-digit decimals, not the binary's haversine in floats.
"""
import argparse
from decimal import Decimal, getcontext
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness

getcontext().prec = 50
CUT = "2026-12-01T05:46:55Z"
RADIUS = Decimal("6371008.8")
PI = Decimal("3.14159265358979323846264338327950288419716939937510")


def series(x, term, start):
    """Sum the Taylor series whose next term multiplies by -x^2 / (n+1)(n+2)."""
    total, n = term, start
    while abs(term) > Decimal(10) ** -45:
        term *= -x * x / ((n + 1) * (n + 2))
        total, n = total + term, n + 2
    return total


def sin(x):
    return series(x, x, 1)


def cos(x):
    return series(x, Decimal(1), 0)


def meters(a, b):
    """Great-circle distance from the chord, so a few metres keep their digits."""
    lat1, lon1, lat2, lon2 = (Decimal(n) * PI / 180_000_000 for n in (a["lat_e6"], a["lon_e6"], b["lat_e6"], b["lon_e6"]))
    p, q = ((cos(u) * cos(v), cos(u) * sin(v), sin(u)) for u, v in ((lat1, lon1), (lat2, lon2)))
    half = sum((m - n) ** 2 for m, n in zip(p, q)).sqrt() / 2
    # arcsin of the half chord: Newton's method on sin.
    angle = half
    for _ in range(8):
        angle -= (sin(angle) - half) / cos(angle)
    return 2 * RADIUS * angle


def recount(index, state=None):
    hh, lmop = index["hh"], index["lmop"]
    here = lambda row: state is None or row["place"]["state"] == state
    claims = {}
    for key, row in lmop.items():
        if row["ghgrp_id"] in hh:
            claims.setdefault(row["ghgrp_id"], []).append(key)
    rows, spread = {}, dict(within_1_km=0, over_1_to_10_km=0, over_10_km=0, no_point=0)
    for reporter, keys in claims.items():
        for key in keys:
            if not here(hh[reporter]) and not here(lmop[key]):
                continue
            a, b = lmop[key]["place"]["location"], hh[reporter]["place"]["location"]
            far = meters(a, b) if a and b else None
            band = ("no_point" if far is None else "within_1_km" if round(far) <= 1000
                    else "over_1_to_10_km" if round(far) <= 10000 else "over_10_km")
            spread[band] += 1
            why = [reason for hit, reason in (
                (band == "over_10_km", "more_than_10_km_apart"),
                (lmop[key]["place"]["state"] != hh[reporter]["place"]["state"], "state_differs"),
                (len(keys) > 1, "several_listings_share_the_reporter"),
                (far is None, "no_point_to_compare")) if hit]
            rows[f"lmop:{key}/hh:{reporter}"] = far, why, len(keys) == 1
    listed = [row for row in lmop.values() if here(row)]
    known = [key for key, row in hh.items() if here(row)]
    return rows, dict(
        listings=dict(total=len(listed), without_a_reporter_id=sum(r["ghgrp_id"] is None for r in listed),
                      id_absent_from_this_release=sum(r["ghgrp_id"] is not None and r["ghgrp_id"] not in hh for r in listed)),
        reporters=dict(total=len(known), without_a_listing=sum(k not in claims for k in known)), distance=spread)


def reported_mass(index, rows, state):
    """Sum the annual filings once. An unresolved reporter can match one listing or none."""
    selected = {key: v for key, v in index["hh"].items() if state is None or v["place"]["state"] == state}
    pending = {}
    linked = set()
    for edge, (_, reasons, _) in rows.items():
        key = edge.split("/hh:")[1]
        if key in selected:
            linked.add(key)
            if reasons:
                pending.setdefault(key, []).append(edge)
    filed = {k: Decimal(v["annual_t"]) for k, v in selected.items() if v["annual_t"] is not None}
    missing = sorted("hh:" + k for k in selected.keys() - filed.keys())

    def tons(value):
        if value is None:
            return None
        places = -value.as_tuple().exponent
        return dict(amount=format(value, "f"), quantum=format(Decimal(1).scaleb(-places), "f"),
                    unit="t", basis="as_disposed")

    bounds, total, held, unmatched = None, None, None, None
    if filed:
        scale = min(x.as_tuple().exponent for x in filed.values())
        zero = Decimal(0).scaleb(scale)
        everything = sum(filed.values(), zero)
        outside = sum((filed[k] for k in filed.keys() - linked), zero)
        disputed = sum((filed[k] for k in filed.keys() & pending.keys()), zero)
        assert 0 <= outside + disputed <= everything
        total, held, unmatched = map(tons, (everything, disputed, outside))
        bounds = dict(lo=tons(everything - outside - disputed), hi=tons(everything - outside))
    return dict(
        basis=dict(mass="as_disposed", year="RY2023", geography="reporter_state",
                   assignment="at_most_one_listing_per_reporter"),
        evidence=dict(**{"class": "derived"}, hh_release=index["hh_sha256"], lmop_release=index["lmop_sha256"]),
        knowledge=dict(availability="incomplete" if missing or not filed else "reported_inputs",
                       freshness="historical", consistency="needs_review" if pending else "no_link_conflict",
                       visibility="internal_t1_lane", estimation="conditional"),
        with_annual=len(filed), missing_annual=missing, reported=total, without_listing=unmatched,
        awaiting_review=held, linked=bounds,
        pending=[dict(reporter="hh:" + k, annual_2023=tons(filed.get(k)), edges=sorted(pending[k]))
                 for k in sorted(pending)])


def check_mass(index, rows, state, got):
    expected = reported_mass(index, rows, state)
    # bool is an int in Python. Compare JSON to keep counts and flags distinct.
    if json.dumps(got, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError(f"wrong annual disposal by reporter for {state or 'all'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--index", type=Path, required=True)
    options = parser.parse_args()
    raw = options.index.read_bytes()
    index, pin = json.loads(raw), "sha256:" + hashlib.sha256(raw).hexdigest()
    files = ["--index", str(options.index), "--pin", pin, "--as-of", CUT]
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)

    def run(step, words, exit_code=0, refusal=None):
        argv, start = ["fwaste", "twin", "link", *words, *files], time.monotonic()
        code, stdout, stderr, late = harness.run([options.binary, *argv[1:]], 45)
        env, _ = harness.envelope_of(stdout)
        assert env and not late, f"{step} gave no envelope, exit {code}, stderr {stderr[-300:]!r}"
        codes, actions = harness.evidence(env)
        print(json.dumps(dict(log="ADR-VER-04", gate="GATE-TWIN-04", bead="BD-038", run_id=run_id, step=step,
                              command=shlex.join(argv), exit_code=code,
                              duration_ms=int((time.monotonic() - start) * 1000),
                              envelope_digest="sha256:" + hashlib.sha256(stdout).hexdigest(), refusal_codes=codes,
                              next_actions=actions), separators=(",", ":")), flush=True)
        assert code == env["exit"] == exit_code and codes == ([refusal] if refusal else []), (step, code, codes)
        return env["result"]

    for state in (None, "TX", "CA"):
        rows, want = recount(index, state)
        got = run(f"stats-{state or 'all'}", ["stats", *(["--state", state] if state else [])])["link_stats"]
        for field, value in want.items():
            assert got[field] == value, (state, field, got[field], value)
        check_mass(index, rows, state, got.get("annual_disposal"))
        alone = sum(single for _, _, single in rows.values())
        assert (got["links"]["total"], got["links"]["one_to_one"]) == (len(rows), alone)
        review = {r["edge"]: r for r in got["needs_review"]}
        assert set(review) == {edge for edge, (_, why, _) in rows.items() if why}
        for edge, row in review.items():
            far, why, _ = rows[edge]
            assert row["reasons"] == why and (far is None) == (row["meters"] is None), edge
            assert far is None or abs(far - row["meters"]) <= Decimal("0.51"), (edge, far, row["meters"])
        order = [(r["meters"] is None, -(r["meters"] or 0), r["edge"]) for r in got["needs_review"]]
        assert order == sorted(order), "the farthest pair comes first"
        if state is None:
            whole = got
    far = whole["needs_review"][0]["edge"]
    link = run("review-far", ["review", far, "--relation"], 4, "FWASTE-REF-903")["link"]
    assert {r["relation"]: r["supported"] for r in link["relations"]}["same_physical_complex"] is None
    clean = next(e for e, (_, why, _) in recount(index)[0].items() if not why)
    link = run("review-clean", ["review", clean, "--relation"])["link"]
    told = {r["relation"]: r["supported"] for r in link["relations"]}
    assert (told["same_physical_complex"], told["covers_unit"], told["same_legal_entity"]) == (True, False, False)
    print(json.dumps(dict(result="pass", index=pin, links=whole["links"], listings=whole["listings"],
                          reporters=whole["reporters"], distance=whole["distance"],
                          needs_review=len(whole["needs_review"]))))


if __name__ == "__main__":
    main()
