"""Replay the real Texas and California records through a fwaste binary and recompute every comparison from the releases.

Needs the private archives, a second SWIS capture and the file state_cards.py made from them. It reads local files only.
The source parsers and site joins are shared with the exporter. The amounts, the order and the refusals are checked
against exact fractions here, not against anything the exporter wrote. State figures stay in the private archives, so
this file names none.
"""
import argparse
from fractions import Fraction
import hashlib
import json
from math import ceil, floor
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tests/e2e"), str(ROOT / "tools/decision_checks"), str(ROOT / "tools/week1_capture")]
import california as ca
import ghgrp
import harness
import io
import payload
import refresh
import state_cards
import swis_refresh
import texas_source as tx

INDEX_PIN = "sha256:76e0bb809901a6643c5e09c970ec6e1e7d66aaf4a0ff4fcf034438acd052a9f7"
FIRST, LATER = "2026-12-01T05:46:55Z", "2026-12-20T20:36:25Z"
DENSITY = Fraction(2, 5), Fraction(9, 10)
ST = tx.TONNES_PER_ST


def require(condition, why):
    if not condition:
        raise ValueError(why)


def activities(paths, headers):
    """The activity rows of one SWIS capture, from its verified bytes."""
    warc, digest, cdx, cdx_pin = paths
    index = payload.entries(payload.verified(cdx, cdx_pin, 128 << 10), swis_refresh.NAME)
    rows = list(payload.record_members(io.BytesIO(payload.verified(warc, digest, 16 << 20)), index, index, digest,
                                       swis_refresh.NAME))
    shapes, _, records = swis_refresh.exports(rows, headers)
    return shapes, records


def comparable(sites, records):
    """Exact remaining short tons on each side, for sites with one dated cubic-yard activity of their own."""
    out = {}
    for key, link in ca.join(sites, records)[0].items():
        try:
            public = ca.compare_site(key, sites[key], link)[0]
        except (ghgrp.Refusal, ValueError):
            continue
        if public["excluded_for"] or "screen_unavailable" in public:
            continue
        when = ca.measurement_date(link["cy"][0]["rem_cap_date"])[1]
        yards = link["cy"][0]["rem_cap"]
        out[key] = ca.balance(key, sites[key], when)[3] / ST, tuple(yards * d for d in DENSITY)
    return out


def expected(sites, pairs, band):
    """The contradictions the binary should list, worst first."""
    rows = []
    for key, (federal, state) in pairs.items():
        slack = Fraction(sites[key]["capacity_t"]) / ST * band / 10000
        low, high = floor(federal - slack), ceil(federal + slack)
        least, most = floor(state[0]), ceil(state[1])
        gap = max(low - most, least - high)
        if gap > 0:
            kind = "capacity_below_cumulative" if high < 0 else "empty_intersection"
            rows.append((high >= 0, -gap, key, kind, [str(low), str(high)], [str(least), str(most)]))
    return [(key, kind, federal, state, str(-gap)) for _, gap, key, kind, federal, state in sorted(rows)]


def ladder(sites, pairs):
    """How many sites would still disagree if the filed design capacity were off by each amount."""
    needed = [max(federal - state[1], state[0] - federal, 0) * 10000 * ST / Fraction(sites[key]["capacity_t"])
              for key, (federal, state) in pairs.items()]
    return {str(bps): sum(n > bps for n in needed) for bps in (500, 1000, 2000, 3000, 5000)}


def quartiles(sites, texas, california, band):
    """Federal room over the state's figure, at both ends of the design band, from exact fractions."""
    out = {}
    for state, pairs, density in (("CA", california, DENSITY[0]), ("TX", texas, 1)):
        ends = [sorted((federal + sign * Fraction(sites[key]["capacity_t"]) / ST * band / 10000) * density / filed[0]
                       for key, (federal, filed) in pairs.items()) for sign in (-1, 1)]
        spread = []
        for quarter in (1, 2, 3):
            at, part = divmod((len(pairs) - 1) * quarter, 4)
            low, high = (e[at] if not part else e[at] + (e[at + 1] - e[at]) * Fraction(part, 4) for e in ends)
            spread.append((Fraction(floor(low * 10000), 10000), Fraction(ceil(high * 10000), 10000)))
        out[state] = len(pairs), sum(v < 0 for v in ends[1]), sum(v < 0 for v in ends[0]), spread
    return out


def replay(options):
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    cards_pin = "sha256:" + hashlib.sha256(options.cards.read_bytes()).hexdigest()
    files = ["--index", str(options.index), "--pin", INDEX_PIN, "--cards", str(options.cards), "--cards-pin", cards_pin]

    def run(step, argv, exit_code=0, refusal=None):
        start = time.monotonic()
        code, stdout, stderr, late = harness.run([options.binary, *argv[1:]], 45)
        env, _ = harness.envelope_of(stdout)
        require(env and not late, f"{step} gave no envelope, exit {code}, stderr {stderr[-300:]!r}")
        codes, actions = harness.evidence(env)
        print(json.dumps(dict(log="ADR-VER-04", gate="GATE-TWIN-02", bead="BD-043", run_id=run_id, step=step,
                              command=shlex.join(argv), exit_code=code,
                              duration_ms=int((time.monotonic() - start) * 1000),
                              envelope_digest="sha256:" + hashlib.sha256(stdout).hexdigest(), refusal_codes=codes,
                              next_actions=actions), separators=(",", ":")), flush=True)
        require(code == env["exit"] == exit_code and codes == (["FWASTE-REF-" + refusal] if refusal else []),
                f"{step} exit {code} {codes}")
        return env["result"], actions

    def read(step, words, cut, *extra, **expect):
        return run(step, ["fwaste", *words.split(), *files, "--as-of", cut, *extra], **expect)

    sites, _ = ghgrp.read_release(ghgrp.WARC, include_parents=True)
    links, _ = tx.join(sites, tx.read_csv(tx.FRS), tx.read_csv(tx.STATE))
    texas = {k: (g, (s, s)) for k, (s, g) in tx.reconstruct(sites, links)[1].items()}
    headers, first = activities(swis_refresh.baseline(), None)
    _, paths = refresh.pinned_files(options.swis, swis_refresh.SCOPE, options.swis_pin, [swis_refresh.NAME])
    _, later = activities(paths[swis_refresh.NAME], headers)
    counts = {}
    for cut, records in ((FIRST, first), (LATER, later)):
        california = comparable(sites, records)
        pairs = texas | california
        for band in (0, 1000):
            extra = ["--capacity-band-bps", str(band)] if band else []
            step = f"contradictions-{cut[:10]}-{band}"
            report, _ = read(step, "twin contradictions", cut, *extra)
            rows = [(r["set_id"].removeprefix("remaining:hh:"), r["comparison"]["contradiction"],
                     r["comparison"]["federal_st"], r["comparison"]["state_st"], r["comparison"]["gap_st"])
                    for r in report["contradictions"]]
            want = expected(sites, pairs, band)
            require(report["population"]["compared"] == len(pairs), f"{step} compared a different population")
            require(report["population"]["apart_if_design_is_off_by_bps"] == ladder(sites, pairs), step + " ladder")
            require(rows == want, f"{step} differs at {next((p for p in zip(rows, want) if p[0] != p[1]), 'length')}")
            counts[cut, band] = len(pairs), len(rows)
            tasks, _ = read("tasks" + step[14:], "twin tasks", cut, *extra)
            require([t["set_id"][13:] for t in tasks["tasks"]] == [r[0] for r in want]
                    and all(t["priced"] is False for t in tasks["tasks"]), step + " tasks")
            bench, _ = read("bench" + step[14:], "twin bench", cut, *extra)
            told = {r["state"]: (r["observed"]["compared"], r["negative"]["certain"], r["negative"]["possible"],
                                 [tuple(Fraction(r[q][end]) for end in ("lo", "hi")) for q in ("p25", "p50", "p75")])
                    for r in bench["bench"]}
            require(told == quartiles(sites, texas, california, band), step + " bench")
            if not band:
                # KA-WST-92: 54 Texas sites, median ratio 1.015, quartiles 0.71 and 1.29, two negative.
                count, certain, _, spread = told["TX"]
                require((count, certain) == (54, 2)
                        and abs(spread[1][0] - Fraction("1.015")) < Fraction(1, 1000)
                        and [round(float(spread[i][0]), 2) for i in (0, 2)] == [0.71, 1.29], "KA-WST-92 differs")

    # P02 saved its own federal remainder and permit for 1000090, rounded to whole short tons.
    report, _ = read("texas", "set show remaining:hh:1000090 --members", LATER)
    found = report["state_evidence"]
    saved = next(r for r in tx.read_csv(tx.texas.SOURCE) if r["facility_id"] == "1000090")
    require(Fraction(saved["g_rem_st_asof"]) in map(int, found["comparison"]["federal_st"])
            and found["comparison"]["state_st"] == [str(int(Fraction(saved["s_rem_st"])))] * 2
            and found["inputs"][2]["source"]["record"] == "permit " + saved["permits"], "1000090 differs from P02")

    # Badlands filed a new measurement between the captures.
    badlands = "remaining:hh:1000046"
    then, _ = read("badlands-then", f"twin conflict show {badlands}", FIRST)
    now, _ = read("badlands-now", f"twin conflict show {badlands}", LATER)
    filed = [r["state_evidence"]["inputs"][2] for r in (then, now)]
    rows = [ca.join(sites, r)[0]["1000046"]["cy"][0] for r in (first, later)]
    require([(Fraction(f["value"]["amount"]), f["valid_on"], f["source"]["row"]) for f in filed]
            == [(r["rem_cap"], ca.measurement_date(r["rem_cap_date"])[0], r["row"]) for r in rows]
            and filed[0]["valid_on"] < filed[1]["valid_on"], "Badlands differs from its captures")
    require(now["state_evidence"]["earlier"][0]["comparison"] == then["state_evidence"]["comparison"],
            "the correction rewrote the earlier reading")
    refused, actions = read("badlands-point", f"set show {badlands} --point", LATER, "--capacity-band-bps", "1000",
                            exit_code=3, refusal="230")
    require(refused["state_evidence"]["status"] == "overlap", "a 10% design band no longer spans the gap")
    again, _ = run("badlands-rerun", actions[0]["argv"])
    require(again["site"]["remaining"]["state_evidence"]["set"] == refused["state_evidence"]["set"], "rerun differs")
    _, actions = read("badlands-conflict-point", f"set show {badlands} --point", FIRST, exit_code=4, refusal="904")
    run("badlands-conflict-rerun", actions[0]["argv"])

    report, _ = read("owner", "owner show 1000046", LATER)
    said = report["owner"]["statements"]
    require({s["source"] for s in said} == {"epa.ghgrp_hh_tt", "epa.lmop", "ca.swis"}, "a source lost its names")
    name = next(s["name"] for s in said if s["source"] == "ca.swis" and s["role"] == "owner")
    report, _ = run("owner-name", ["fwaste", "owner", "show", name, *files, "--as-of", LATER])
    require("hh:1000046" in [s["site"]["id"] for s in report["owner"]["sites"]], "the name does not lead back")
    for (cut, band), (total, clash) in counts.items():
        print(f"{cut[:10]}, design band {band} bps: {clash} of {total} comparable sites disagree", file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--index", type=Path, default=Path("data/federal-v1.json"))
    parser.add_argument("--cards", type=Path, required=True, help="the file state_cards.py wrote")
    parser.add_argument("--swis", type=Path, required=True, help="the later SWIS capture in that file")
    parser.add_argument("--swis-pin", required=True, help="its manifest digest")
    try:
        replay(parser.parse_args())
    except (ValueError, KeyError, TypeError, OSError, IndexError, StopIteration, ghgrp.Refusal) as error:
        print(f"State replay failed at {error!r}", file=sys.stderr)
        sys.exit(8)
