"""Replay the BD-000 release through an installed fwaste binary, entirely offline."""
import argparse
from decimal import Decimal
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import decision_replay
import harness

CUT = "2026-12-01T05:46:21Z"
PIN = "sha256:76e0bb809901a6643c5e09c970ec6e1e7d66aaf4a0ff4fcf034438acd052a9f7"


def require(condition, why):
    if not condition:
        raise ValueError(why)


def replay(binary, index, compare_states):
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run_id.strip(), "missing run id")
    bead, gate = ("BD-204", decision_replay.CASES["BD-204"][0]) if compare_states else ("BD-043", "GATE-TWIN-02")

    def invoke(step, argv):
        start = time.monotonic()
        code, stdout, stderr, timeout = harness.run(argv, 45)
        duration = int((time.monotonic() - start) * 1000)
        env, _ = harness.envelope_of(stdout)
        require(env and len(stdout.splitlines()) == 1 and not timeout,
                f"{step} expected one complete envelope, exit {code}, stderr {stderr[-300:]!r}")
        codes, actions = harness.evidence(env)
        record = dict(log="ADR-VER-04", gate=gate, bead=bead, run_id=run_id, step=step,
                      command=shlex.join(argv), exit_code=code, duration_ms=duration,
                      envelope_digest="sha256:" + hashlib.sha256(stdout).hexdigest(),
                      refusal_codes=codes, next_actions=actions)
        line = json.dumps(record, separators=(",", ":"))
        print(line, flush=True)
        return env, record, line

    def check(step, args, *, cut=CUT, pin=PIN, exit_code=0, refusal=None):
        if isinstance(args, str):
            argv = [binary, "site", *shlex.split(args), "--index", index, "--pin", pin, "--as-of", cut]
        else:
            # Only replay the verified site command with the operator's executable.
            argv = [binary, *args[1:]]
        env, record, _ = invoke(step, argv)
        code, codes, actions = record["exit_code"], record["refusal_codes"], record["next_actions"]
        require(type(env["exit"]) is int and code == env["exit"] == exit_code and env["ok"] is (code == 0)
                and env["as_of"] == cut and env["verb"] == "site." + argv[2],
                f"{step} envelope disagrees with invocation, actions {actions!r}")
        require(codes == (["FWASTE-REF-" + refusal] if refusal else []) and (not refusal or actions),
                f"{step} wrong refusal or no next action")
        report = env["result"]
        if exit_code in (5, 8):
            require(report is None, f"{step} returned data")
        else:
            require(report["index_digest"] == PIN and report["known_from"] == CUT
                    and report["scope"] == "bd-000" and report["decision_grade"] is False
                    and report["export_authorized"] is False and report["current_control_claim"] is False
                    and report["capacity_disclosure_claim"] is False,
                    f"{step} wrong release or elevated claim")
        if refusal == "230":
            expected = ["fwaste", "site", "show", "hh:1002655", "--set", "--index", index,
                        "--pin", PIN, "--as-of", CUT, "--capacity-band-bps", "500"]
            require(len(actions) == 1 and isinstance(actions[0], dict) and actions[0]["kind"] == "cmd"
                    and actions[0]["argv"] == expected, "point refusal lost the original cut, pin or band")
            return report, actions[0]["argv"]
        return report

    check("early", "show 1000090", cut="2026-12-01T05:46:20Z", exit_code=5, refusal="253")
    check("wrong-pin", "show 1000090", pin="sha256:" + "0" * 64, exit_code=8, refusal="530")

    # A radius greater than half the Earth's circumference includes every located record.
    # This verifies the retained discrepancy. GATE-TWIN-02 still requires 1,120 unique links.
    population = check("population", "search --near 0,0,21000000")["search"]
    hits = population["hits"]
    reporters = [h for h in hits if h["id"].startswith("hh:")]
    require(population["records_in_scope"] == 3766 and population["skipped_missing_points"] == 318
            and len(hits) == len({h["id"] for h in hits}) == 3448 and len(reporters) == 1125,
            "lost or duplicated a located record")
    require({h["id"] for h in reporters if not h["lmop_candidates"]}
            == {"hh:1014843", "hh:1014901", "hh:1007103", "hh:1014911", "hh:1010830"}
            and [h["id"] for h in reporters if h["ambiguous"]] == ["hh:1007615"]
            and sum(len(h["lmop_candidates"]) == 1 for h in reporters) == 1119, "program links changed")
    alias = check("alias", 'search --name "Meyers Road Landfill" --state TX')["search"]["hits"]
    require([(h["id"], h["reporter"]) for h in alias] == [("lmop:1475", "hh:1000090")], "alias mismatch")

    # The restricted state reader stays outside the CLI. Match its pinned two-site
    # comparison at the same cut, including its refusal one second before capture.
    comparison = None
    if compare_states:
        for step, code in (("before-state-capture", 5), ("at-state-capture", 0)):
            envelope, _, raw = invoke(step, decision_replay.step_command(bead, code, step))
            decision_replay.check_step(raw, bead, run_id, step, code)
        comparison = envelope["result"]
        pilot = comparison["state_comparison"]
        require(comparison["as_of"] == comparison["known_from"] == "2026-12-01T05:46:55Z"
                and pilot["threshold_st"] == 5000000 and pilot["comparison_unit"] == "short_tons"
                and pilot["outcomes"] == {"federal_only": 2} and pilot["export_authorized"] is False,
                "changed comparison date, unit, threshold, outcome or rights")

    # Original RY2023 design capacity, deduplicated history plus annual, 2023 annual, page row.
    for key, listing, state, capacity, used, annual, row in (
        ("1000090", "1475", "TX", "10768174", "5259537", "222687", 447),
        ("1000046", "55", "CA", "60000000", "17045875.16", "793511.6", 3237),
        ("1003198", "274", "CA", "30209251", "32288754", "326229", 8124),
    ):
        cut = comparison["as_of"] if compare_states else CUT
        hits = check("find-" + key, "search --id " + key, cut=cut)["search"]["hits"]
        require(len(hits) == 1 and hits[0]["id"] == "hh:" + key
                and hits[0]["lmop_candidates"] == ["lmop:" + listing], key + " program IDs")
        report = check("read-" + key, "show " + key + " --set --capacity-band-bps 1000", cut=cut)
        card = report["site"]
        member = card["remaining"]["members"][0]
        require(card["reporter"]["id"] == "hh:" + key and card["reporter"]["place"]["state"] == state
                and member["capacity_source"]["row"] == row and card["remaining"]["physical_capacity"] is None
                and member["design_capacity"]["amount"] == capacity and member["cumulative"]["amount"] == used
                and member["annual_2023"]["amount"] == annual, key + " filing values")
        if compare_states and key in ("1000090", "1000046"):
            source = comparison["sites"][key]
            require(report["hh"]["warc_sha256"] == comparison["ghgrp_warc_sha256"]
                    and report["lmop"]["warc_sha256"] == comparison["lmop_warc_sha256"]
                    and card["reporter"]["dimension"] == source["parent_source"]
                    and card["reporter"]["reported_parent"] == source["reported_parent"]
                    and source["capacity_t"] == capacity and source["disposal"]["cumulative_t"] == used
                    and source["disposal"]["annual_2023_t"] == annual
                    and pilot["sites"][key]["outcome"] == "federal_only", key + " state handoff")
        for endpoint, factor in (("lo", "0.9"), ("hi", "1.1")):
            value = member["signed_balance"][endpoint]
            require(value["unit"] == "t" and Decimal(value["amount"]) == Decimal(capacity) * Decimal(factor)
                    - Decimal(used), key + " signed " + endpoint)

    area = check("radius", "search --near 40.151865,-74.758443,1000")["search"]
    require(area["records_in_scope"] == 3766 and area["skipped_missing_points"] == 318
            and [h["id"] for h in area["hits"]] == ["lmop:21203"], "radius population")
    card = check("ambiguity", "show lmop:21203 --members")["site"]
    require(card["program_match"] == "ambiguous" and [x["id"] for x in card["lmop"]]
            == ["lmop:1249", "lmop:21203"], "radius broke a tie")
    gap = check("gap", "show 1010693 --set")["site"]["remaining"]
    require(gap["status"] == "incomplete_history" and gap["members"][0]["cumulative"] is None, "filled a gap")
    require(check("outside", "show lmop:2295 --members")["site"]["reporter"] is None, "invented a reporter")
    refused, next_command = check("point", "show 1002655 --capacity-band-bps 500 --point",
                                  exit_code=3, refusal="230")
    recovered = check("recover", next_command)
    signed = recovered["site"]["remaining"]["members"][0]["signed_balance"]
    require(refused == recovered and signed["entirely_negative"] is True, "point refusal changed the evidence")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--index", default="data/federal-v1.json")
    parser.add_argument("--compare-states", action="store_true",
                        help="also check the local BD-204 TX/CA comparison (requires the restricted SWIS archive)")
    options = parser.parse_args()
    try:
        replay(options.binary, options.index, options.compare_states)
    except (ValueError, KeyError, TypeError, OSError, IndexError, ArithmeticError, AttributeError) as error:
        print(f"Federal site replay failed at {error}", file=sys.stderr)
        sys.exit(8)
