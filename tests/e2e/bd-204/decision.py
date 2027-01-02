"""Follow pinned source records through the installed Texas and California readers (BD-204).

Keep the originals, working directory and logs private. The comparisons below use the
source study's exact fractions and assignment enumerator, independently of the Rust reader.
"""
import argparse
from datetime import datetime, timedelta
from fractions import Fraction
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "bd-046")]
import owners
from owners import same, state
from state import ca, require, tx
import site_card
import exports

TX, CA = "1000090", "1000046"
MINIMUM = 5_000_000


def previous(stamp):
    return (datetime.fromisoformat(stamp) - timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")


def source_pairs(sites, editions, observations):
    permits = tx.read_csv(tx.STATE)
    links, _ = tx.join(sites, tx.read_csv(tx.FRS), permits)
    report, balances = tx.reconstruct(sites, links)
    tx.compare_saved(report, balances, tx.read_csv(tx.texas.SOURCE))
    texas = {k: (g, (s, s)) for k, (s, g) in balances.items()}
    headers, records = state.activities(state.swis_refresh.baseline(), None)
    views = []
    for i, (cut, pin, _) in enumerate(editions):
        if i:
            root, receipt = observations[i-1]
            name = state.swis_refresh.NAME
            received, paths = state.refresh.pinned_files(Path(root), state.swis_refresh.SCOPE, receipt, [name])
            require((received, receipt) == (cut, pin), "SWIS admission order")
            _, records = state.activities(paths[name], headers)
        else:
            require(cut == state.FIRST, "wrong first admission")
        views.append((cut, texas | state.comparable(sites, records)))
    return views, links, permits


def comparison(row, pair, minimum):
    federal, band = pair
    study = site_card.compare(federal, band, minimum)
    for side in ("federal_st", "state_st"):
        same(row[side], list(map(str, study[side])), side)
    lo, hi = study["federal_st"]
    left, right = study["state_st"]
    gap = max(0, lo - right, left - hi)
    kind = "capacity_below_cumulative" if hi < 0 else "empty_intersection" if gap else None
    same(row["gap_st"], str(gap), "distance between filings")
    same(row["contradiction"], kind, "contradiction")
    if minimum is None:
        require("threshold" not in row, "unexpected requirement")
        return
    expected = dict(minimum_st=str(minimum), **study.get("threshold", {}))
    if "review" in study:
        expected["review"] = study["review"]
    same(row["threshold"], expected, "decision at the unrounded bounds")


def amount(sample, number, unit):
    places = len(number.partition(".")[2])
    quantum = "0." + "0" * (places - 1) + "1" if places else "1"
    same(sample, dict(amount=number, quantum=quantum, unit=unit, basis="airspace" if unit == "cy" else "as_received"),
         "source amount or unit")


def check_members(detail, filing, card, releases):
    """Partition every row, including excluded activities at otherwise comparable sites."""
    require(not card["excluded_for"] and card["disposed"] and card["grade"] == detail["grade"]
            and detail["known_from"] == card["known_from"], "wrong edition")
    raw = card["records"]
    keep = [r for r in raw if r["excluded_for"] is None]
    same(detail["excluded_records"], [r for r in raw if r["excluded_for"] is not None], "omitted source rows")
    sources = {r["source"] for r in raw + card["roles"]}
    same(detail["sources"], {key: releases[key] for key in sources}, "sources in force")
    design, disposal, *state_inputs = detail["inputs"]
    same(design["source"]["citation"], filing["capacity_source"], "federal citation")
    amount(design["value"], filing["capacity_t"], "t")
    waste = card["disposed"]
    same(disposal["valid_on"], waste["on"], "federal adjustment date")
    same(detail["comparison"]["measured_on"], waste["on"], "comparison date")
    for field, source in (("lo", "lo_t"), ("hi", "hi_t"), ("after_last_report", "extrapolated_t")):
        amount(disposal[field], waste[source], "t")
    for member, original in zip(state_inputs, keep, strict=True):
        source = original["source"]
        same(member["source"], dict(id=source, release=releases[source], record=original["record"], row=original["row"]),
             "state citation")
        same(member["valid_on"], original["measured_on"], "measurement date")
        amount(member["value"], original["amount"], original["unit"])
        if original["limit"] is None:
            same(member["permitted_limit"], None, "unknown limit")
        else:
            amount(member["permitted_limit"], original["limit"], original["unit"])


def check_cases(detail, key, links, permits, minimum):
    rows = {row["permit"]: (i, Fraction(row["rem_tons_st"])) for i, row in enumerate(permits, 2)}
    require(all(n.denominator == 1 for _, n in rows.values()), "different AS-187 units")
    study = site_card.permit_cases(key, links, {p: int(n) for p, (_, n) in rows.items()}, minimum)
    require(study and "shared_permit" in detail["excluded_for"] and "set" not in detail
            and detail["status"] == "not_comparable", "shared permit counted in the benchmark")
    cases = detail["permit_cases"]
    names = sorted({p for k in study["fixed_st"] for p in links[k]["counted"]})
    expected = {"permit " + p: dict(row=rows[p][0], amount_st=str(rows[p][1]),
                                   candidates=sorted(k for k in links if p in links[k]["counted"])) for p in names}
    same(cases["permits"], expected, "type filter, row and recipients")
    same(cases["source"], "tx.as187@fy2024", "permit release")
    same(cases["measured_on"], "2024-08-31", "permit date")
    same(cases["fixed_st"], {k: str(n) for k, n in study["fixed_st"].items()}, "fixed contributions")
    same(cases["attributed_bounds_st"], {k: list(map(str, b)) for k, b in study["attributed_bounds_st"].items()},
         "joint assignment bounds")
    assignments = [dict(assigned_to={"permit " + p: k for p, k in case["assigned_to"].items()},
                        attributed_st={k: str(n) for k, n in case["attributed_st"].items()}, at_least=case["at_least"])
                   for case in study["assignments"]]
    same(cases["assignments"], assignments, "assign each disputed permit once, or withhold it")
    return len(assignments)


def command(actions, words, files, cut):
    expected = ["fwaste", *words.split(), *files, "--as-of", cut]
    matches = [a["argv"] for a in actions if a["argv"][:3] == expected[:3]]
    same(matches, [expected], "handoff must preserve the selected identity, pins and cut")
    return matches[0]


def trace(prefix, key, cut, files, run, read, index, cards, pairs):
    site = "hh:" + key
    screen = ["--threshold-st", str(MINIMUM)]
    result, actions = read(prefix + "-search", "site search --id " + site, cut)
    same([s["id"] for s in result["search"]["hits"]], [site], "exact search")
    show = command(actions, "site show " + site + " --set", files, cut)
    result, paths = run(prefix + "-site", show)
    remaining = result["site"]["remaining"]["state_evidence"]
    require(result["site"]["reporter"]["id"] == site and remaining["set_id"] == "remaining:" + site,
            "wrong site or remaining set")
    detail_cmd = command(paths, "set show remaining:" + site + " --members", files, cut)
    owner_cmd = command(paths, "owner show " + site, files, cut)
    opened, _ = run(prefix + "-members", detail_cmd)
    detail = opened["state_evidence"]
    same({k: detail[k] for k in remaining}, remaining, "site and set")
    card = state.at_cut(cards, cut)[key]
    check_members(detail, index["hh"][key], card, cards["sources"])
    comparison(detail["comparison"], pairs[key], None)
    owner, _ = run(prefix + "-roles", owner_cmd)
    owners.check_site(owner["owner"], index, cards, key, cut)

    screened, _ = run(prefix + "-screen", [*detail_cmd, *screen])
    same(screened["threshold_st"], str(MINIMUM), "requirement")
    observed = screened["state_evidence"]
    for field in ("inputs", "excluded_records", "set", "combined", "status"):
        same(observed[field], detail[field], "screen changed " + field)
    comparison(observed["comparison"], pairs[key], MINIMUM)
    if observed["status"] == "conflict":
        task = screened["task"]
        require(task["priced"] is False and task["set_id"] == "remaining:" + site, "wrong investigation")
        argv = task["next"]["argv"]
        same(argv, ["fwaste", "twin", "conflict", "show", "remaining:" + site, *files, *screen, "--as-of", cut],
             "conflict lost a source or the requirement")
        reopened, _ = run(prefix + "-conflict", argv)
        same(reopened["state_evidence"], observed, "contradiction trace")
    else:
        require(observed["status"] == "overlap" and "task" not in screened, "spurious contradiction")
    return observed


def history(key, observations):
    # As the UTC cut advances the age of old evidence changes. Its original
    # comparison, threshold and admission time must not.
    expected = []
    for view in observations:
        if expected and expected[-1]["known_from"] == view["known_from"]:
            same(view["earlier"], expected[:-1], "history at an unchanged admission")
            same(expected[-1]["comparison"], view["comparison"], "unchanged admission")
            continue
        require(not expected or expected[-1]["known_from"] < view["known_from"], "admissions out of order")
        same(view["earlier"], expected, "comparison history")
        expected.append(dict(known_from=view["known_from"], comparison=view["comparison"]))
    if key == CA:
        require(any(row["comparison"]["threshold"] != expected[0]["comparison"]["threshold"]
                    for row in expected[1:]), "select a retained correction affecting this decision")
    return len(expected)


def replay(args):
    sites, cards, editions, pin = state.inputs(args, args.swis)
    index = json.loads(args.index.read_bytes())
    views, links, permits = source_pairs(sites, editions, args.swis)
    require(len(views) >= 2, "include the first SWIS correction")
    files, run, read = state.reader(args, cards, pin, bead="BD-204", gate="GATE-TWIN-07", timeout=240)
    before, _ = read("before-swis", "set show remaining:hh:" + CA + " --members", previous(views[0][0]))
    same(before["state_evidence"], dict(status="not_yet_known", set_id="remaining:hh:" + CA,
                                       first_known_from=views[0][0]), "an unreleased filing")
    seen = {TX: [], CA: []}
    omitted = 0
    for i, (cut, pairs) in enumerate(views):
        visible = state.at_cut(cards, cut)
        for key in seen:
            label = f"release-{i}-{key}"
            if i:
                prior, _ = read(label + "-before", "set show remaining:hh:" + key + " --members",
                                previous(cut), "--threshold-st", str(MINIMUM))
                prior = prior["state_evidence"]
                for field in ("known_from", "comparison", "sources", "earlier", "excluded_records"):
                    same(prior[field], seen[key][-1][field], "future correction at a prior cut")
            seen[key].append(trace(label, key, cut, files, run, read, index, cards, pairs))
        for key, card in sorted(visible.items()):
            if key not in pairs or not card or not any(r["excluded_for"] for r in card["records"]):
                continue
            result, _ = read(f"omitted-{i}-{key}", "set show remaining:hh:" + key + " --members", cut)
            check_members(result["state_evidence"], index["hh"][key], card, cards["sources"])
            omitted += len(result["state_evidence"]["excluded_records"])
    histories = {key: history(key, readings) for key, readings in seen.items()}
    assignments = {}
    for key, link in sorted(links.items()):
        if link["shared"]:
            result, _ = read("dispute-" + key, "set show remaining:hh:" + key + " --members",
                             views[0][0], "--threshold-st", str(MINIMUM))
            detail = result["state_evidence"]
            same(detail["records"], cards["sites"][key][0]["records"], "disputed and excluded rows")
            assignments[key] = check_cases(detail, key, links, permits, MINIMUM)
    require(omitted and assignments.get("1006899") == 3, "missing original exclusions or dispute")
    written = 0
    if args.exports:
        written = exports.exercise(args.exports, index, cards, files, run, (TX, CA), [cut for cut, _ in views])
    same(state.checked_pin(args.cards, cards), pin, "state input changed")
    same(exports.digest(args.index.read_bytes()), state.INDEX_PIN, "federal input changed")
    print(json.dumps(dict(editions=len(views), admissions=histories, excluded_rows=omitted,
                          disputed_reporters=len(assignments), decision_changed=True, local_exports=written)),
          file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--index", type=Path, required=True)
    parser.add_argument("--cards", type=Path, required=True)
    parser.add_argument("--exports", type=Path, help="exercise the local export using a new directory under data/")
    parser.add_argument("--swis", nargs=2, action="append", required=True, metavar=("DIR", "SHA256"))
    try:
        replay(parser.parse_args())
    except exports.DiagnosticChange as error:
        print(str(error), file=sys.stderr)
        sys.exit(8)
    except (ValueError, TypeError, KeyError, OSError, AttributeError, IndexError, StopIteration, state.ghgrp.Refusal):
        print("Decision replay failed. Check the original index, ordered SWIS captures, card file and binary.",
              file=sys.stderr)
        sys.exit(8)
