"""Exercise pinned EIA and MassDEP inventories locally. No restricted rows in the ADR-VER-04 log."""
import argparse
from collections import Counter
from datetime import datetime, timedelta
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
import harness
import step_log

TOOL = Path(__file__).resolve().parents[3] / "tools/decision_checks/us_assets.py"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def reader(scope, index, pin, run):
    with index.open("rb") as stream:
        raw = stream.read((96 << 20)+1)
    require(len(raw) <= 96 << 20 and hashlib.sha256(raw).hexdigest() == pin, scope+" wrong index digest")
    try:
        data = json.loads(raw, object_pairs_hook=step_log.distinct)
    except (ValueError, RecursionError) as exc:
        raise ValueError(scope+" malformed inventory, check the original file") from exc
    require(data["scope"] == scope, "incorrect index scope")
    cut = data["known_from"]
    before = (datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ") - timedelta(seconds=1)).isoformat()+"Z"
    capture = data["capture_pin"]

    def check(step, *args, stamp=cut, digest=pin, code=0):
        name = scope+"-"+step
        argv = [sys.executable, "-I", "-B", str(TOOL), *args, "--index", str(index), "--pin", digest, "--as-of", stamp]
        start = time.monotonic()
        status, out, err, timed_out = harness.run(argv, 45)
        elapsed = int((time.monotonic()-start)*1000)
        env, _ = harness.envelope_of(out)
        require(not timed_out and env and len(out.splitlines()) == 1, f"{name} incomplete envelope {err[-160:]!r}")
        codes, actions = harness.evidence(env)
        line = json.dumps(dict(log="ADR-VER-04", gate="GATE-DATA-02", bead="BD-140", step=name, run_id=run,
                               command=shlex.join(argv), duration_ms=elapsed, exit_code=status, refusal_codes=codes,
                               envelope_digest="sha256:"+hashlib.sha256(out).hexdigest(), next_actions=actions))
        step_log.parse_step(line, name)
        print(line, flush=True)
        expected = {0: [], 5: ["FWASTE-REF-253"], 8: ["FWASTE-REF-530"]}[code]
        require(status == code and codes == expected, f"{name} exit {status}, {codes}, next actions {actions}")
        if code:
            require(actions and set(env) == {"refusals", "next_actions"}, name+" leaked data or lost remedy")
        else:
            require(env["pin"] == pin and env["capture_pin"] == capture and env["known_from"] == cut == env["as_of"]
                    and env["scope"] == scope and env["isolated"] is (scope == "massdep")
                    and env["source_only"] is True and env["physical_asset_count"] is None
                    and all(env[k] is False for k in ("complete_census", "decision_grade", "current_control_claim",
                                                       "waste_acceptance_determination", "export_authorized")),
                    name+" elevated claim, wrong scope or release")
        return env

    check("early", "summary", stamp=before, code=5)
    check("substitution", "summary", digest="0"*64, code=8)
    return data, check


def replay(opts):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-"+uuid.uuid4().hex)
    require(run.strip(), "missing run ID")
    federal, us = reader("eia", opts.federal, opts.federal_pin, run)
    local, ma = reader("massdep", opts.state, opts.state_pin, run)
    require(local["base_pin"] == federal["base_pin"] and not set(local["sources"]) - {
        "states", "counties", "ma-shapes", "ma-master", "ma-mrf"}, "unrelated basemap or mixed sources")
    us("unsupported-status", "search", "--status", "Active", code=5)
    us("state-id", "show", "ma:172356", code=5)
    ma("federal-year", "summary", "--energy-year", "2025", code=5)
    ma("federal-id", "show", "eia:50290", code=5)
    ma("federal-search", "search", "--source", "eia", code=5)
    us("state-search", "search", "--source", "ma", code=5)
    us("mixed-activities", "gaps", "--kind", "landfill", "--energy-year", "2025", code=5)

    inventory = us("summary", "summary")
    msw, gas = (inventory["power_trends"][k] for k in ("MSW", "LFG"))
    require((msw["both"], msw["first_only_quantity"], msw["matched_change"], msw["change"])
            == (58, "648762", "-859638", "-1508400") and len(msw["first_only"]) == 3 and not msw["last_only"]
            and (gas["both"], len(gas["first_only"]), len(gas["last_only"]), gas["change"])
            == (293, 32, 5, "-24437795"), "coverage or same-code fuel changes")
    changed = us("state-change", "show", "eia:60696")["record"]
    require([e["state"] for e in changed["power_history"]] == ["UT", "NM", "NM"]
            and "Reported state changed across EIA years" in changed["issues"], "replaced a historical state")
    rows = federal["records"]
    events = [e for r in rows for e in r.get("power_history", [])]
    require(inventory["us"]["sources"]["eia"] == 545 and len(events) == 1546
            and len({(e["id"], e["year"]) for e in events}) == len(events)
            and sum(len(e["energy"]) for e in events) == 1854 and all(e["id"] != "eia:99999" for e in events)
            and all(len(s["monthly_net_mwh"]) == len(s["monthly_quantity"]) == 12
                    for e in events for s in e["energy"]), "plant, fuel or month coverage")
    links = Counter(sum("ghgrp" in l["via"] and l["to"].startswith("lmop:") for l in r["links"])
                    for r in rows if r["source"] == "hh" and r["year"] == 2023)
    require(links == {1: 1119, 0: 5, 2: 1}, "existing federal identity discrepancy changed")
    for year, plants, fuel_rows, adjustments in (("2023", 535, 641, 11), ("2024", 512, 615, 16), ("2025", 499, 598, 20)):
        annual = us(year, "summary", "--energy-year", year)
        require(annual["plants"] == plants and sum(x["rows"] for x in annual["fuel"].values()) == fuel_rows
                and len(annual["state_fuel_rows"]) == adjustments, year+" EIA accounting")
    municipal = us("municipal", "search", "--energy-year", "2025", "--kind", "msw_power", "--limit", "100")
    quantities = [sum(Decimal(r["fuel"][f]["quantity"]) for f in ("MSB", "MSN")) for r in municipal["hits"]]
    require(municipal["matches"] == len(quantities) == 58 and sum(q > 0 for q in quantities) == 56
            and sum(quantities) == 24038642, "municipal split or zero handling")
    for year, tons in (("2023", "1061845"), ("2025", "1019271")):
        plant = us("semass-"+year, "show", "eia:50290", "--energy-year", year)
        require(plant["record"]["details"]["MSW fuel consumed (short tons)"] == tons
                and set(plant["citations"]) == {"counties", "eia860-"+year, "eia923-"+year}
                and not plant["record"]["links"] and "power_history" not in plant["record"], "year leakage")
    split = us("nonoverlap", "show", "eia:50936", "--energy-year", "2024")["record"]
    require(len(split["energy"]) == 2 and split["fuel"]["LFG"]["quantity"] == "127131"
            and len(split["details"]["Combined heat and power"]) == 2, "lost separate fuel intervals")
    loss = us("negative", "show", "eia:50660", "--energy-year", "2025")["record"]
    require(loss["fuel"]["MSB"]["net_mwh"] == "-1215.483", "negative generation clipped")
    gap = us("missing-location", "show", "eia:50632", "--energy-year", "2025")
    require(gap["record"]["point"] is None and set(gap["citations"]) == {"eia923-2025"}, "borrowed location")

    state = ma("summary", "summary")
    m = state["massdep"]
    require(state["us"]["sources"] == {"ma": 1410, "magis": 298, "mrf": 9} and set(state["jurisdictions"]) == {"MA"}
            and m["status"] == {"Active": 273, "Inactive": 551, "Closed": 586} and m["changed"] == 6
            and (m["mapped_accounts"], m["polygons"], m["possible_default_areas"]) == (661, 672, 30),
            "Massachusetts denominator or time comparison")
    counts = m["landfills_by_county"]
    require(sum(x["accounts"] for x in counts.values()) == state["us"]["landfill_records"] == 666
            and counts["unassigned"]["accounts"] == 72, "missing landfill accounts")
    gaps = us("ma-landfill-gaps", "gaps", "--kind", "landfill", "--state", "MA")
    if federal["debris_pin"] == "fdb5edeae3498d58f7e569d40b4ca66ab31d98f159ccffeeb1bcd64d0d5f8829":
        require({g["geoid"] for g in gaps["gaps"]} == {"25003", "25007", "25011"},
                "December federal gaps changed")
    require(counts["25003"]["active_waste"] == {"SLUDGE": 1}
            and not counts["25007"]["active_waste"] and not counts["25011"]["active_waste"],
            "misstated active disposal classes")
    for county, total in (("25003", 55), ("25007", 10), ("25011", 36)):
        result = ma("county-"+county, "search", "--county", county, "--kind", "landfill", "--limit", "100")
        require(result["matches"] == counts[county]["accounts"] == total
                and Counter(r["status"] for r in result["hits"]) == counts[county]["status"], county+" status totals")
    active = ma("active", "search", "--kind", "landfill", "--status", "Active")
    require(Counter(r["waste_category"] for r in active["hits"]) == {"MSW": 8, "ASH": 7, "SLUDGE": 1},
            "wrong active landfill classes")
    subset = ma("active-msw", "search", "--kind", "landfill", "--status", "Active", "--waste-category", "MSW")
    require(subset["matches"] == 8 and sum(r["map_county"] is None for r in subset["hits"]) == 1,
            "missing unmapped active MSW account")
    site = ma("footprint", "show", "ma:172356")
    part = site["record"]["geometry"][0]
    require(set(site["citations"]) == {"ma-master", "ma-shapes", "counties"} and part["row"] == 648
            and site["record"]["details"]["Reported maximum (tons/day)"] == "700"
            and part["liner"] == "Lined" and all(r[0] == r[-1] for r in part["rings"]), "Bourne footprint")
    multi = ma("multipart", "show", "ma:173072")["record"]
    require(len(multi["geometry"]) == 5 and multi["point"] is None and multi["map_county"] is None, "false centroid")
    possible = ma("fallback", "show", "ma:172715")["record"]
    require(possible["geometry"][0]["possible_default_area"] is True and possible["issues"], "hidden default area")
    reports = [r for r in local["records"] if r["source"] == "mrf"]
    require(len(reports) == 9 and all(r["materials"][-1]["residue"] and r["point"] is None for r in reports)
            and format(sum(Decimal(r["materials"][-1]["tons"]) for r in reports), ".2f")
            == m["residue_tons"] == "122942.97", "residue total or false locations")
    flow = ma("destinations", "show", "mrf:2025:2")["record"]["materials"][-1]
    require(flow["tons"] == "18120.07" and flow["destinations"] == "MA, VT, OH, VA", "split or lost destinations")
    last = ma("outbound", "show", "mrf:2025:3")["record"]["materials"][-1]
    require(last["row"] == 19 and last["tons"] == "37632" and last["residue"], "inbound counted as outbound")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("federal", "state"):
        parser.add_argument("--"+name, required=True, type=Path)
        parser.add_argument("--"+name+"-pin", required=True)
    try:
        replay(parser.parse_args())
    except (ValueError, TypeError, KeyError, IndexError, AttributeError, ArithmeticError, OSError, RecursionError) as error:
        print("Operating register replay failed at", error, file=sys.stderr)
        sys.exit(8)
