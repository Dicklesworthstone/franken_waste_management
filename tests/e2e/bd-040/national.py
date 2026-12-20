"""Offline ADR-VER-04 replay of the national research inventory, including the unchanged identity shortfall."""
import argparse
from collections import Counter
from datetime import datetime, timedelta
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
import step_log

TOOL = Path(__file__).resolve().parents[3] / "tools/decision_checks/us_assets.py"
DECEMBER = "fdb5edeae3498d58f7e569d40b4ca66ab31d98f159ccffeeb1bcd64d0d5f8829"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def replay(index, pin):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run ID")
    with index.open("rb") as stream:
        raw = stream.read((96 << 20) + 1)
    require(len(raw) <= 96 << 20 and hashlib.sha256(raw).hexdigest() == pin, "supply the original inventory digest")
    try:
        db = json.loads(raw, object_pairs_hook=step_log.distinct)
    except (ValueError, RecursionError) as exc:
        raise ValueError("malformed national inventory, check the original release") from exc
    cut = db["known_from"]
    before = (datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ") - timedelta(seconds=1)).isoformat()+"Z"
    frozen = db["debris_pin"] == DECEMBER

    def check(name, *args, digest=pin, stamp=cut, expected=0, refusal=None):
        argv = [sys.executable, "-I", "-B", str(TOOL), *args, "--pin", digest, "--index", str(index), "--as-of", stamp]
        start = time.monotonic()
        code, out, err, timeout = harness.run(argv, 45)
        duration = int((time.monotonic()-start)*1000)
        env, _ = harness.envelope_of(out)
        require(not timeout and env and len(out.splitlines()) == 1, f"{name} invalid response {err[-200:]!r}")
        codes, actions = harness.evidence(env)
        line = json.dumps(dict(log="ADR-VER-04", gate="GATE-TWIN-02", bead="BD-040", step=name, run_id=run,
                               command=shlex.join(argv), duration_ms=duration, exit_code=code, refusal_codes=codes,
                               envelope_digest="sha256:"+hashlib.sha256(out).hexdigest(), next_actions=actions))
        step_log.parse_step(line, name)
        print(line, flush=True)
        require(code == expected and codes == ([f"FWASTE-REF-{refusal}"] if refusal else []),
                f"{name} unexpected exit {code}, codes {codes}, next actions {actions}")
        if refusal:
            require(actions and set(env) == {"refusals", "next_actions"}, name+" returned data or omitted remedy")
        else:
            require(env["pin"] == pin and env["known_from"] == cut == env["as_of"] and env["source_only"] is True
                    and env["physical_asset_count"] is None and all(env[k] is False for k in
                    ("complete_census", "current_control_claim", "decision_grade", "export_authorized",
                     "waste_acceptance_determination")), name+" wrong release or claims")
        return env

    check("wrong-pin", "summary", digest="0"*64, expected=8, refusal=530)
    check("early", "show", "hh:1000090", stamp=before, expected=5, refusal=253)
    check("absent-year", "show", "hh:1000331", "--year", "2023", expected=5, refusal=253)
    check("unsupported-county", "search", "--county", "00000", expected=5, refusal=253)
    summary = check("national", "summary")
    us, states, counties = summary["us"], summary["jurisdictions"], summary["county_coverage"]
    require(len(states) == 56 and all(s["landfill_records"] for s in states.values())
            and sum(s["records"] for s in states.values()) == us["records"]
            and sum(summary["excluded"].values()) + us["records"] == summary["all_records"] == len(db["records"])
            and counties["boundaries"] == len(db["counties"]) == 3222, "US scope or exclusions changed")
    if frozen:
        require((us["records"], us["landfill_records"], us["located"], us["kinds"]["transfer"],
                 counties["mapped_records"], counties["with_records"], counties["with_landfill_records"],
                 summary["candidate_pairs"]) == (33235, 7564, 32360, 5225, 32220, 2788, 1986, 5931),
                "December geographic coverage changed")

    rows = {r["id"]: r for r in db["records"]}
    events = [e for r in rows.values() for e in r.get("history", [])]
    require(len(rows) == len(db["records"]) and len(events) == len({(e["id"], e["year"]) for e in events}) == 18670
            and Counter(e["source"] for e in events) == {"hh": 16444, "tt": 2226}
            and sum(len(e["citations"]) for e in events if e["source"] == "tt") == 3082
            and sum(e.get("annual_t") is not None for e in events) == 13195
            and sum(len(r.get("projects", [])) for r in rows.values()) == 3399, "filing or energy coverage")
    candidates = Counter(sum(l["to"].startswith("lmop:") and "ghgrp" in l["via"] for l in r["links"])
                         for r in rows.values() if r["source"] == "hh" and r["year"] == 2023)
    require(candidates == {1: 1119, 0: 5, 2: 1}, "identity shortfall changed, investigate the gate separately")
    for r in rows.values():
        for link in r["links"]:
            other = rows[link["to"]]
            require(r["source"] != other["source"] and dict(link, to=r["id"]) in other["links"],
                    "one-sided or same-source link")
    year = check("reporting", "summary", "--year", "2023")
    require(year["hh"] == 1125 and year["tt"] == 162 and year["hh_annual_status"] == {"reported": 926, "no_row": 199}
            and year["hh_reported_t"] == "330415302.042668988", "2023 reported subset")
    small = check("program-id", "search", "--query", "1000090")
    require([r["id"] for r in small["hits"]] == ["hh:1000090", "lmop:1475"], "partial registry key")
    nearby = check("radius", "search", "--near", "32.771292,-96.96002,1")
    require(nearby["hits"][0]["meters"] == 0 and nearby["skipped_missing_points"] == us["records"]-us["located"]
            and (not frozen or nearby["matches"] == 4), "radius coverage")
    county = check("dallas", "search", "--county", "48113")
    require(county["matches"] == db["counties"]["48113"]["records"] and all(
        h["map_county"] == "48113" for h in county["hits"]), "county mismatch")
    review = check("landfill-gaps", "gaps", "--kind", "landfill")
    require({c["geoid"] for c in review["gaps"]} == {k for k, c in db["counties"].items()
                                                    if not c["landfill_records"]}, "gap register drift")
    if frozen:
        require(review["without_matching_points"] == 1236 and review["gaps_with_name_leads"] == 102
                and sum(c["transfer_records"] > 0 for c in review["gaps"]) == 472,
                "December landfill review changed")
    site = check("grand-prairie", "show", "hh:1000090")["record"]
    require(site["map_county"] == "48113" and site["annual_t"] == "222687"
            and site["details"]["Cumulative through 2023 (t)"] == "5259537"
            and site["details"]["Design minus disposal (t)"] == "5508637", "Grand Prairie quantities")
    early = check("historical", "show", "hh:1000090", "--year", "2010")
    e = early["record"]
    require(e["annual_t"] == "149781" and len(e["annual_citations"]) == 3 and not e["links"]
            and not {"history", "disposal_ry2023"} & e.keys()
            and all(k in early["citations"] for k, _ in e["annual_citations"]), "2010 method rows or leakage")
    diff = check("different-vintages", "show", "hh:1000215")["record"]
    require(diff["history"][0]["annual_t"] == "95578"
            and next(e for e in diff["disposal_ry2023"] if e["year"] == 2010)["t"] == "25385.7508"
            and 2010 in diff["details"]["Years differing from 2023 submission"], "changed annual total suppressed")
    gap = check("gap", "show", "hh:1010693")["record"]
    require(gap["details"]["History check"] == "gap" and "Design minus disposal (t)" not in gap["details"],
            "filled missing disposal")
    negative = check("negative", "show", "hh:1002655")["record"]
    require(negative["details"]["Design minus disposal (t)"] == "-7827613.9668", "negative balance was clipped")
    tt = check("industrial", "show", "tt:1000593", "--year", "2023")["record"]
    require(len(tt["citations"]) == 3 and tt["design"] is None and "annual_t" not in tt, "TT cover rows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--index", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    args = parser.parse_args()
    try:
        replay(args.index, args.pin)
    except (ValueError, OSError, KeyError, TypeError, IndexError, StopIteration, AttributeError) as error:
        print(f"National inventory replay failed at {error}", file=sys.stderr)
        sys.exit(8)
