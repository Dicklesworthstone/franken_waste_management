"""Replay the real Texas and California records through a fwaste binary and recompute every comparison from the releases.

Needs the private archives, one or more later SWIS captures and the file state_cards.py made from them. It reads local files only.
The source parsers and site joins are shared with the exporter. The amounts, the order and the refusals are checked
against exact fractions here, not against anything the exporter wrote. State figures stay in the private archives, so
this file names none.
"""
import argparse
from collections import Counter
from datetime import datetime, timedelta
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
import california_owners
import ghgrp
import harness
import io
import payload
import refresh
import state_cards
import swis_refresh
import texas_source as tx

INDEX_PIN = "sha256:76e0bb809901a6643c5e09c970ec6e1e7d66aaf4a0ff4fcf034438acd052a9f7"
FIRST = "2026-12-01T05:46:55Z"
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


def checked_pin(cards, compiled):
    """A pin over the supplied file alone would also bless an omitted release."""
    raw = state_cards.site_index.encode(compiled)
    with cards.open("rb") as stream:
        require(stream.read(len(raw) + 1) == raw, "rebuild the state cards from exactly these captures, in order")
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def check_context(env, argv, cards_pin):
    result = env["result"]
    third = argv[1:4] in (["twin", "conflict", "show"], ["twin", "bench", "plan"])
    verb = ".".join(argv[1:4] if third else argv[1:3])
    require(env["fmt"] == "FMT-ENV-1" and env["verb"] == verb and env["world"] == "sim"
            and env["as_of"] == argv[argv.index("--as-of") + 1], "wrong verb, world or cut")
    require(result["index_digest"] == INDEX_PIN and result["scope"] == "bd-000"
            and all(result[k] is False for k in ("export_authorized", "current_control_claim",
                                                 "capacity_disclosure_claim", "decision_grade")),
            "wrong federal pin, scope or authority")
    if verb == "site.search" and "--cards" not in argv:
        require("state_file" not in result, "state data on a federal search")
    else:
        state = dict(digest=cards_pin, tier="T3", states=["CA", "TX"], permitted_use="internal_state_facts")
        require(result["state_file"] == state, "wrong state file or rights")


def disputes(report):
    found = []
    for row in report["contradictions"]:
        key = row["set_id"].removeprefix("remaining:hh:")
        require(row["set_id"] == "remaining:hh:" + key and row["site"]["id"] == "hh:" + key,
                "the contradiction names another site or set")
        pair = row["comparison"]
        found.append((key, pair["contradiction"], pair["federal_st"], pair["state_st"], pair["gap_st"]))
    return found


def check_receipt(step, before, after, eligible_before, eligible_after):
    """A site can stop appearing in conflicts because a measurement became unusable."""
    prior, current = ({r[0] for r in rows} for rows in (before, after))
    require(step["newly_flagged"] == sorted(current - prior)
            and step["no_longer_comparable"] == sorted(eligible_before - eligible_after)
            and step["now_overlapping"] == sorted((prior - current) & eligible_after),
            "the SWIS change report differs from the installed comparison")


def at_cut(compiled, cut):
    return {key: next((v for v in reversed(versions) if v["known_from"] <= cut), None)
            for key, versions in compiled["sites"].items()}


def role_rows(card, sources, cut):
    """Reconstruct the dated role statements from the selected admission."""
    expected = []
    for row in card["roles"]:
        source = sources[row["source"]]
        start = row["started_on"]
        timing = "start_unknown" if start is None else "started" if start <= cut[:10] else "starts_later"
        expected.append(dict(role=row["role"], name=row["name"], source=source["source"], row=row["row"],
                             release=row["source"], grade=card["grade"], started_on=start, timing=timing,
                             known_from=card["known_from"], attribution=source["attribution"],
                             sha256=source["sha256"], captured_at=source["captured_at"]))
    return expected


def check_named_roles(answer, compiled, cut, name):
    """An exact name must lead back to every visible SWIS statement, with its own citation."""
    wanted = california_owners.organization(name)
    require(wanted and answer["name"] == wanted, "different owner name")
    expected = {}
    for key, card in at_cut(compiled, cut).items():
        if card:
            rows = [r for r in role_rows(card, compiled["sources"], cut)
                    if r["source"] == "ca.swis" and california_owners.organization(r["name"]) == wanted]
            if rows:
                expected["hh:" + key] = rows
    require(expected, "no SWIS statement for the name at this cut")
    seen, observed, spelled = set(), {}, Counter()
    for match in answer["sites"]:
        ident, rows = match["site"]["id"], match["statements"]
        require(ident not in seen and rows and all(california_owners.organization(r["name"]) == wanted for r in rows),
                "duplicate site, empty match or another organization")
        seen.add(ident)
        spelled.update(r["name"] for r in rows)
        if state := [r for r in rows if r["source"] == "ca.swis"]:
            observed[ident] = state
    # Keep wire types, even when a boolean would compare equal to a row number.
    actual = [answer["site_count"], answer["spelled"], observed]
    require(json.dumps(actual, sort_keys=True) == json.dumps([len(seen), spelled, expected], sort_keys=True),
            "owner lookup changed the site count, spellings or dated role evidence")


def check_excluded_records(detail, card):
    excluded = [r for r in card["records"] if r["excluded_for"] is not None]
    require(json.dumps(detail["excluded_records"], sort_keys=True) == json.dumps(excluded, sort_keys=True),
            "different excluded state rows")


def check_notices(report, compiled, cut):
    """Even when totals agree, a later notice can reveal a filing that was not available."""
    ids = {r["source"] for v in at_cut(compiled, cut).values() if v
           for r in v["records"] + v["roles"]}
    require(report["sources"] == {key: compiled["sources"][key] for key in ids},
            "wrong source notices at " + cut)


def exclusions(compiled, cut):
    counts = Counter()
    for item in at_cut(compiled, cut).values():
        counts.update(item["excluded_for"] if item else ["not_yet_known"])
    return dict(counts)


def bench_plan(sites, compiled, cut, texas, california):
    """Reconstruct the roster from the two independent joins before expecting any quartile."""
    visible = at_cut(compiled, cut)
    rows = []
    for state, pairs, measure, unit in (
            ("CA", california, "density_that_would_reconcile_the_two", "st/cy"),
            ("TX", texas, "federal_room_over_state_room", "ratio")):
        keys = {k for k, site in sites.items() if site["state"] == state}
        planned = dict(reporters=len(keys), open_2023=sum(sites[k]["is_open"] == "Y" for k in keys))
        compared = {k for k in keys if visible[k] and not visible[k]["excluded_for"]}
        require(compared == set(pairs), f"{state} roster differs at {cut}")
        omitted = Counter(reason for k in keys - compared
                          for reason in (visible[k]["excluded_for"] if visible[k] else ["not_yet_known"]))
        grades = Counter(visible[k]["grade"] or "none" for k in compared)
        observed = dict(compared=len(pairs), by_grade=dict(grades), left_out=dict(omitted),
                        state_figure_is_zero=sum(lo == 0 for _, (lo, _) in pairs.values()))
        rows.append(dict(state=state, measure=measure, unit=unit, planned=planned, observed=observed))
    return rows


def inputs(options, observations):
    """Bind the original index and all editions, even ones that no longer contribute a measurement."""
    sites, hh_at = ghgrp.read_release(ghgrp.WARC, include_parents=True)
    pending = state_cards.observations(observations, None)
    compiled, editions = state_cards.assemble(sites, hh_at, pending, None)
    with options.index.open("rb") as index:
        require("sha256:" + hashlib.file_digest(index, "sha256").hexdigest() == INDEX_PIN,
                "use the federal index from the original capture")
    return sites, compiled, editions, checked_pin(options.cards, compiled)


def reader(options, compiled, cards_pin, *, bead, gate="GATE-TWIN-02", timeout=45):
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    files = ["--index", str(options.index), "--pin", INDEX_PIN, "--cards", str(options.cards), "--cards-pin", cards_pin]

    def run(step, argv, exit_code=0, refusal=None, *, verify=None):
        start = time.monotonic()
        code, stdout, stderr, late = harness.run([options.binary, *argv[1:]], timeout)
        env, line = harness.envelope_of(stdout)
        require(env and not late and not stderr and stdout == (line + "\n").encode(),
                f"{step} expected one complete reply, exit {code}")
        codes, actions = harness.evidence(env)
        # An unexpected suggestion could carry a role name into an otherwise numeric lookup log.
        if argv[1:3] == ["owner", "show"] and argv[3].startswith("hh:"):
            require(not actions, f"{step} unexpected action on a reporter lookup")
        # A private export has its own response schema, including denials without
        # a result. Check it before copying any of its suggested actions to a log.
        if verify is not None:
            verify(env)
        print(json.dumps(dict(log="ADR-VER-04", gate=gate, bead=bead, run_id=run_id, step=step,
                              command=shlex.join(argv), exit_code=code,
                              duration_ms=int((time.monotonic() - start) * 1000),
                              envelope_digest="sha256:" + hashlib.sha256(stdout).hexdigest(), refusal_codes=codes,
                              next_actions=actions), separators=(",", ":")), flush=True)
        require(not harness.status_error(env, code, codes) and code == exit_code
                and codes == (["FWASTE-REF-" + refusal] if refusal else []),
                f"{step} exit {code} {codes}")
        if verify is None:
            check_context(env, argv, cards_pin)
        if env["verb"] in {"twin.contradictions", "twin.tasks", "twin.bench.plan", "twin.bench"}:
            check_notices(env["result"], compiled, env["as_of"])
        return env["result"], actions

    def read(step, words, cut, *extra, **expect):
        return run(step, ["fwaste", *words.split(), *files, "--as-of", cut, *extra], **expect)

    return files, run, read


def replay(options):
    observations = [(options.swis, options.swis_pin), *options.later_swis]
    sites, compiled, editions, cards_pin = inputs(options, observations)
    updates = state_cards.changes(sites, editions)["steps"]
    files, run, read = reader(options, compiled, cards_pin, bead="BD-043")
    links, _ = tx.join(sites, tx.read_csv(tx.FRS), tx.read_csv(tx.STATE))
    texas = {k: (g, (s, s)) for k, (s, g) in tx.reconstruct(sites, links)[1].items()}
    headers, first = activities(swis_refresh.baseline(), None)
    counts, previous, eligible = {}, None, set()
    for i, (cut, pin, _) in enumerate(editions):
        if i:
            root, manifest = observations[i - 1]
            received, paths = refresh.pinned_files(Path(root), swis_refresh.SCOPE, manifest, [swis_refresh.NAME])
            require((received, manifest) == (cut, pin), "wrong SWIS release or receipt time")
            _, records = activities(paths[swis_refresh.NAME], headers)
        else:
            require(cut == FIRST, "wrong baseline cut")
            records = first
        california = comparable(sites, records)
        pairs = texas | california
        day = cut[:10]
        if any(t[:10] == day for t, _, _ in editions[:i]):
            day = cut.replace(":", "")
        if i:
            just_before = (datetime.fromisoformat(cut) - timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
            old, _ = read("before-" + day, "twin contradictions", just_before)
            require(disputes(old) == previous and old["population"]["left_out"] == exclusions(compiled, just_before),
                    "a later admission changed the earlier cut")
        plan, _ = read("bench-plan-" + day, "twin bench plan", cut)
        roster = bench_plan(sites, compiled, cut, texas, california)
        coverage = dict(states=["CA", "TX"], national=False, reporters_in_release=len(sites))
        require(plan["bench"] == roster and plan["coverage"] == coverage and plan["design_band_bps"] == "0",
                "wrong benchmark plan at " + cut)
        for band in (0, 1000):
            extra = ["--capacity-band-bps", str(band)] if band else []
            step = f"contradictions-{day}-{band}"
            report, _ = read(step, "twin contradictions", cut, *extra)
            rows = disputes(report)
            want = expected(sites, pairs, band)
            population = report["population"]
            require(population["compared"] == len(pairs) and population["conflicts"] == len(want)
                    and population["design_band_bps"] == str(band)
                    and population["left_out"] == exclusions(compiled, cut), f"{step} compared a different population")
            require(report["population"]["apart_if_design_is_off_by_bps"] == ladder(sites, pairs), step + " ladder")
            require(rows == want, f"{step} differs at {next((p for p in zip(rows, want) if p[0] != p[1]), 'length')}")
            if not band:
                if i:
                    check_receipt(updates[i - 1], previous, rows, eligible, set(pairs))
                previous, eligible = rows, set(pairs)
            counts[cut, band] = len(pairs), len(rows)
            tasks, _ = read("tasks" + step[14:], "twin tasks", cut, *extra)
            require(tasks["population"] == population, step + " task population")
            require([t["set_id"] for t in tasks["tasks"]] == ["remaining:hh:" + r[0] for r in want]
                    and all(t["priced"] is False for t in tasks["tasks"]), step + " tasks")
            bench, _ = read("bench" + step[14:], "twin bench", cut, *extra)
            require(bench["coverage"] == coverage and bench["design_band_bps"] == str(band)
                    and [{k: row[k] for k in roster[0]} for row in bench["bench"]] == roster,
                    step + " changed the planned cohort")
            told = {r["state"]: (r["observed"]["compared"], r["negative"]["certain"], r["negative"]["possible"],
                                 [tuple(Fraction(r[q][end]) for end in ("lo", "hi")) for q in ("p25", "p50", "p75")])
                    for r in bench["bench"]}
            require(len(bench["bench"]) == 2 and told == quartiles(sites, texas, california, band), step + " bench")
            if not band:
                # KA-WST-92: 54 Texas sites, median ratio 1.015, quartiles 0.71 and 1.29, two negative.
                count, certain, _, spread = told["TX"]
                require((count, certain) == (54, 2)
                        and abs(spread[1][0] - Fraction("1.015")) < Fraction(1, 1000)
                        and [round(float(spread[i][0]), 2) for i in (0, 2)] == [0.71, 1.29], "KA-WST-92 differs")

    # Reconcile the two investigation paths before looking up a recorded name.
    latest = editions[-1][0]
    for key in ("1000090", "1000046"):
        ident = "hh:" + key
        hit, _ = run("search-" + key, ["fwaste", "site", "search", "--id", ident, *files[:4], "--as-of", latest])
        require([h["id"] for h in hit["search"]["hits"]] == [ident], "wrong federal reporter")
        shown, links = read("site-" + key, "site show " + ident + " --members", latest)
        action = ["fwaste", "set", "show", "remaining:" + ident, "--members", *files, "--as-of", latest]
        require([a["argv"] for a in links if a["argv"][:3] == action[:3]] == [action],
                "expected a set lookup with the selected site, pins and cut")
        detail, _ = run("members-" + key, action)
        v = detail["state_evidence"]
        require(shown["site"]["remaining"]["state_evidence"] == v, "site and set disagree")
        versions = compiled["sites"][key]
        require(v["known_from"] == versions[-1]["known_from"] and
                [r["known_from"] for r in v["earlier"]] ==
                [x["known_from"] for x in versions[:-1] if not x["excluded_for"]], "wrong history")
        check_excluded_records(v, versions[-1])
        expected_inputs = [r for r in versions[-1]["records"] if r["excluded_for"] is None]
        require([(r["source"]["id"], r["source"]["row"], r["valid_on"], Fraction(r["value"]["amount"]))
                 for r in v["inputs"][2:]] ==
                [(r["source"], r["row"], r["measured_on"], Fraction(r["amount"])) for r in expected_inputs],
                "state measurement or citation differs")

    later = records
    # P02 saved its own federal remainder and permit for 1000090, rounded to whole short tons.
    report, _ = read("texas", "set show remaining:hh:1000090 --members", latest)
    found = report["state_evidence"]
    saved = next(r for r in tx.read_csv(tx.texas.SOURCE) if r["facility_id"] == "1000090")
    require(Fraction(saved["g_rem_st_asof"]) in map(int, found["comparison"]["federal_st"])
            and found["comparison"]["state_st"] == [str(int(Fraction(saved["s_rem_st"])))] * 2
            and found["inputs"][2]["source"]["record"] == "permit " + saved["permits"], "1000090 differs from P02")

    # Badlands filed a new measurement between the captures.
    badlands = "remaining:hh:1000046"
    then, _ = read("badlands-then", f"twin conflict show {badlands}", FIRST)
    now, _ = read("badlands-now", f"twin conflict show {badlands}", latest)
    filed = [r["state_evidence"]["inputs"][2] for r in (then, now)]
    rows = [ca.join(sites, r)[0]["1000046"]["cy"][0] for r in (first, later)]
    require([(Fraction(f["value"]["amount"]), f["valid_on"], f["source"]["row"]) for f in filed]
            == [(r["rem_cap"], ca.measurement_date(r["rem_cap_date"])[0], r["row"]) for r in rows]
            and filed[0]["valid_on"] < filed[1]["valid_on"], "Badlands differs from its captures")
    require(now["state_evidence"]["earlier"][0]["comparison"] == then["state_evidence"]["comparison"],
            "the correction rewrote the earlier reading")
    refused, actions = read("badlands-point", f"set show {badlands} --point", latest, "--capacity-band-bps", "1000",
                            exit_code=3, refusal="230")
    require(refused["state_evidence"]["status"] == "overlap", "a 10% design band no longer spans the gap")
    again, _ = run("badlands-rerun", actions[0]["argv"])
    require(again["site"]["remaining"]["state_evidence"]["set"] == refused["state_evidence"]["set"], "rerun differs")
    _, actions = read("badlands-conflict-point", f"set show {badlands} --point", FIRST, exit_code=4, refusal="904")
    run("badlands-conflict-rerun", actions[0]["argv"])

    report, _ = read("owner", "owner show 1000046", latest)
    said = report["owner"]["statements"]
    require({s["source"] for s in said} == {"epa.ghgrp_hh_tt", "epa.lmop", "ca.swis"}, "a source lost its names")
    version = compiled["sites"]["1000046"][-1]
    require(sorted((s["release"], s["row"], s["role"], s["name"], s["known_from"]) for s in said
                   if s["source"] == "ca.swis") ==
            sorted((r["source"], r["row"], r["role"], r["name"], version["known_from"])
                   for r in version["roles"]), "the SWIS roles came from a different release")
    name = next(s["name"] for s in said if s["source"] == "ca.swis" and s["role"] == "owner")
    report, _ = run("owner-name", ["fwaste", "owner", "show", name, *files, "--as-of", latest])
    require("hh:1000046" in [s["site"]["id"] for s in report["owner"]["sites"]], "the name does not lead back")
    check_named_roles(report["owner"], compiled, latest, name)
    for (cut, band), (total, clash) in counts.items():
        print(f"{cut[:10]}, design band {band} bps: {clash} of {total} comparable sites disagree", file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--index", type=Path, default=Path("data/federal-v1.json"))
    parser.add_argument("--cards", type=Path, required=True, help="the file state_cards.py wrote")
    parser.add_argument("--swis", type=Path, required=True, help="the later SWIS capture in that file")
    parser.add_argument("--swis-pin", required=True, help="its manifest digest")
    parser.add_argument("--later-swis", nargs=2, action="append", default=[], metavar=("DIR", "SHA256"),
                        help="additional captures in admission order, once per observation")
    try:
        replay(parser.parse_args())
    except (ValueError, KeyError, AttributeError, TypeError, OSError, IndexError, StopIteration, ghgrp.Refusal) as error:
        print(f"State replay failed at {error!r}", file=sys.stderr)
        sys.exit(8)
