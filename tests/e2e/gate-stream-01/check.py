"""Extract only an intact stream reconciliation for this run. Refuse partial or mixed logs."""
import hashlib
import json
import os
import re
import sys
import tomllib
from datetime import date, timedelta
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import action_ok
from step_log import parse_evidence_step, step_candidate

COMMAND = "cargo test -j 1 --locked -p fwaste-core --test gate_stream_01 -- --nocapture --test-threads 1"
REPORT_FIELDS = {
    "million": {"seed", "loads", "deliveries_replayed", "lb", "kg", "days", "years", "total_ug",
                "day_year_errors", "replay_day_year_errors", "residuals_ug", "original", "replay"},
    "offsets": {"within_year_day_year_errors", "across_year_day_year_errors", "reports", "days", "total_ug"},
    "receipts": {"deliveries", "distinct", "input", "first_cut", "second_cut", "years"},
    "overflow": {"conversion", "addition", "largest_whole_kg"},
    "boundary": {"incoming", "outgoing", "internal", "incoming_ug", "outgoing_ug", "net_ug"},
}
SUCCESS = set(REPORT_FIELDS)
# These tests have fixed inputs. Match the decision and quantities together.
# Searching for a subject also accepts its negation and a changed equality sign.
UG_PER_KG = 10**9
UG_PER_TENTH_LB = 45_359_237
TARE = 45 * UG_PER_KG
TICKET_NET = 7 * UG_PER_KG
INCOMING = 10 * UG_PER_KG
OUTGOING = 5 * UG_PER_KG // 4
NET = INCOMING - OUTGOING

REFUSED = {
    "invalid-day": (4, 254, "unmapped ticket day index 365 in year 2025"),
    "negative": (8, 146, "negative ticket mass for occurrence 2"),
    "resolution": (3, 126, "0.01 lb is finer than the admitted quantum 0.1 lb "
                   f"(exactly {UG_PER_TENTH_LB}/10 ug)"),
    "load-conflict": (6, 532, "conflicting payloads for occurrence 1"),
    "ticket-conflict": (6, 532, "conflicting payloads for occurrence number-1"),
    "movement-conflict": (6, 532, "conflicting payloads for occurrence in"),
    "observation-conflict": (6, 532, "parcel load-a already has an observation, journal a correction"),
    "identity": (4, 254, "incomplete ticket identity, account, vehicle or material"),
    **dict.fromkeys(("lane", "class", "tare"),
                    (4, 254, "ticket number-3 missing scale_class, tare_source, or lane_id (G-TICKET-1 quarantine)")),
    "profile": (3, 808, "special-waste ticket number-3 has no profile_id on file (ADR-STREAM-06)"),
    "wrong-net": (8, 146, f"ticket number-3 gross ({TICKET_NET + TARE}) - tare ({TARE}) "
                  f"= {TICKET_NET} != declared net ({TICKET_NET + 1})"),
    "dry": (3, 103, "ticket number-3 requires as-received mass, got dry"),
    **dict.fromkeys(("estimated-tare", "uncleared", "volume"),
                    (3, 109, "ticket number-3 lacks a conservation-grade scale or has estimated tare")),
    "estimated-crossing": (3, 109, "estimated movement borrow crosses the boundary without an exact mass"),
    "missing-placement": (3, 118, "cell entry for parcel load-a lacks a mandatory Placement cohort (ADR-STREAM-04)"),
    "unmeasured": (3, 127, "no observed parcel mass at the requested cut"),
    "service": (3, 157, "service measure LooseCy (qty=8) on account account cannot be added to CustodyMass "
                "without a weighed disposition (ADR-STREAM-05, INV-STREAM-5)"),
    "plug": (3, 108, "mass residual written as a plug (INV-STREAM-3, PX-WST-08: "
             "post signed residual account; moisture loss requires a moisture claim)"),
    "unbalanced": (8, 146, f"scaled mass balance mismatch: inflows ({INCOMING} ug) - outflows ({OUTGOING} ug) "
                   f"= {NET} ug != declared residual ({NET - 1} ug)"),
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(value):
    raw = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False)
    return "sha256:" + hashlib.sha256(raw.encode()).hexdigest()


def exact_fields(value):
    # These five reports and the wire refusals carry only strings and
    # integers. In Python true, 1 and 1.0 would otherwise compare equal.
    if isinstance(value, dict):
        return all(exact_fields(v) for v in value.values())
    if isinstance(value, list):
        return all(exact_fields(v) for v in value)
    return type(value) in (str, int)


def remedies():
    with (Path(__file__).resolve().parents[3] / "registries/refusals.toml").open("rb") as stream:
        rules = {row["code"]: row["next"] for row in tomllib.load(stream)["refusal"]}
    # Core gives more precise instructions for these two unit problems.
    rules[126]["text"] += ", recording its RoundingResidual"
    rules[103]["text"] = ("convert to one basis first (KA-WST-03: w_wet = w_dry / (1 + w_dry), "
                          "w_dry = w_wet / (1 - w_wet))")
    return {n: {"kind": r["kind"], "argv": r.get("argv", []), "why": r["text"]} for n, r in rules.items()}


def report(days, tickets, lb=0, kg=0):
    """Encode the report directly from dated microgram amounts. Full receipts have no lb/kg literals."""
    years = {}
    for day, mass in days:
        years[day.year] = years.get(day.year, 0) + mass
    total = str(sum(years.values()))
    return {
        "total_tickets": tickets, "lb_tickets": lb, "kg_tickets": kg,
        "lift_day_count": len(days), "cohort_year_count": len(years),
        "lift_days": [{"support": day.isoformat(), "mass_ug": str(mass)} for day, mass in days],
        "cohort_years": [{"support": year, "mass_ug": str(mass)} for year, mass in sorted(years.items())],
        "load_total_ug": total, "lift_day_total_ug": total, "cohort_year_total_ug": total,
    }


def seeded_report():
    """Replay seed 60 with integer source quanta and one fixed array per calendar year."""
    state = 60
    mask = (1 << 64) - 1
    lb = kg = 0
    days = []
    for year, loads in ((2025, 333_334), (2026, 333_334), (2027, 333_332)):
        weights = [0] * 312
        for _ in range(loads):
            # The input generator is xorshift64. Truncate each left shift to a word.
            state ^= (state << 13) & mask
            state ^= state >> 7
            state ^= (state << 17) & mask
            index = (state >> 8) % 312
            quantity = state >> 20
            if state & 1:
                kg += 1
                weights[index] += (500 + quantity % 21_501) * UG_PER_KG
            else:
                lb += 1
                weights[index] += (10_000 + quantity % 470_010) * UG_PER_TENTH_LB
        start = date(year, 1, 1)
        days.extend((start + timedelta(days=i), mass) for i, mass in enumerate(weights) if mass)
    return report(days, lb + kg, lb, kg)


def check_offsets(offsets):
    days = (date(2024, 2, 29), date(2024, 12, 31), date(2025, 1, 1))

    def allocation(*weights):
        # These three loads have kg literals. Full scale receipts below
        # supply micrograms directly and have no original-unit count.
        return report([(day, kg * UG_PER_KG) for day, kg in zip(days, weights, strict=True)],
                      len(days), kg=len(days))

    baseline = allocation(100, 200, 300)
    within = allocation(101, 199, 300)
    across = allocation(101, 200, 299)
    require(offsets["days"] == baseline["lift_days"] and offsets["total_ug"] == baseline["load_total_ug"]
            and offsets["reports"] == [digest(r) for r in (baseline, within, across)],
            "wrong leap-day or year-boundary allocation")


def check_receipts(receipts):
    # Five deliveries. The duplicate is identical, the other site is out of scope
    # and the new lane is first visible one second after the second cut.
    net = 12_000 * UG_PER_KG

    def ticket(ident, known, weight):
        return {
            "id": ident, "site_id": "north", "lane_id": "in-2", "scale_class": {"kind": "certified_static"},
            "tare_source": "weighed", "basis": "as_received", "gross": str(weight + TARE), "tare": str(TARE),
            "net": str(weight), "account_token": f"fixture-{ident}", "vehicle_id": "truck-4", "material_id": "msw",
            "source_class": "residential", "commercial_treatment": "gate_fee_paid", "price_lines": [],
            "at": "2024-12-31", "known_from": f"2025-01-01T00:00:{known:02}Z",
        }

    first = ticket("number-1", 10, net)
    second = dict(ticket("number-2", 11, net), at="2025-01-01", tare_source="stored_tare",
                  scale_class={"kind": "in_motion", "tol_ppm": 500, "state_cleared": True})
    other = dict(ticket("number-1", 9, 7), site_id="south", scale_class=None)
    later = dict(ticket("number-1", 12, net), lane_id="out-3")
    require(compare_digest(receipts["input"], digest([later, first, second, other, first])),
            "changed receipt input")
    days = [(date.fromisoformat(row["at"]), int(row["net"])) for row in (first, second)]
    early, both = report(days[:1], 1), report(days, 2)
    require(compare_digest(receipts["first_cut"], digest(early)) and compare_digest(receipts["second_cut"], digest(both))
            and receipts["years"] == both["cohort_years"], "wrong receipt date or observation cut")


def check(lines, run_id):
    require(run_id.strip(), "missing run id")
    actions = remedies()
    results = {}
    for line in lines:
        row = parse_evidence_step(line, "BD-060")
        step = row["step"]
        require(step not in results and step in SUCCESS | REFUSED.keys(), "repeated or unknown step")
        require(row["log"] == "ADR-VER-04" and row["bead"] == "BD-060" and row["gate"] == "GATE-STREAM-01"
                and row["run_id"] == run_id and row["command"] == COMMAND, f"wrong run or command at {step}")
        value = row["evidence"]
        require(exact_fields(value), f"expected exact fields at {step}")
        require(compare_digest(row["envelope_digest"], digest(value)), f"damaged evidence at {step}")
        if step in SUCCESS:
            require(value.keys() == REPORT_FIELDS[step], f"missing or unexpected fields at {step}")
            require(row["exit_code"] == 0 and row["refusal_codes"] == [] and row["next_actions"] == [],
                    f"unexpected refusal at {step}")
        else:
            code, number, cause = REFUSED[step]
            require(value["cause"] == cause, f"incorrect refusal cause at {step}")
            action = value["next"]
            require(row["exit_code"] == value["exit"] == code and value["code"] == f"FWASTE-REF-{number:03d}"
                    and row["refusal_codes"] == [value["code"]] and row["next_actions"] == [action]
                    and isinstance(action, dict) and action_ok(action) and action["why"].strip()
                    and action == actions[number]
                    and value["retry"] == "after_input_change" and value["evidence"] == [],
                    f"incorrect refusal or next action at {step}")
        results[step] = value
    missing = (SUCCESS | REFUSED.keys()) - results.keys()
    require(not missing, f"missing {sorted(missing)}")
    big = results["million"]
    require(big["seed"] == 60 and big["loads"] == 1_000_000 and big["deliveries_replayed"] == 1_000_003
            and (big["lb"], big["kg"], big["days"]) == (500663, 499337, 936)
            and [y["support"] for y in big["years"]] == [2025, 2026, 2027]
            and sum(int(y["mass_ug"]) for y in big["years"]) == int(big["total_ug"]) == 11176173619154100757
            and big["day_year_errors"] == big["replay_day_year_errors"] == [0, 0]
            and big["residuals_ug"] == ["0", "0"] and re.fullmatch("sha256:[0-9a-f]{64}", big["original"])
            and compare_digest(big["original"], big["replay"]), "incomplete or inconsistent million-ticket replay")
    offsets = results["offsets"]
    require(offsets["within_year_day_year_errors"] == [2, 0] and offsets["across_year_day_year_errors"] == [2, 2]
            and len(set(offsets["reports"])) == 3, "missed offsetting change")
    check_offsets(offsets)
    receipts = results["receipts"]
    require((receipts["deliveries"], receipts["distinct"]) == (5, 2)
            and receipts["first_cut"] != receipts["second_cut"]
            and [y["mass_ug"] for y in receipts["years"]] == ["12000000000000"] * 2,
            "incorrect receipt support or cut")
    check_receipts(receipts)
    overflow = results["overflow"]
    require(results["boundary"] == {
        "incoming": 1, "outgoing": 1, "internal": 1,
        "incoming_ug": str(INCOMING), "outgoing_ug": str(OUTGOING), "net_ug": str(NET),
    }, "incorrect external custody balance")
    require(overflow["conversion"] == overflow["addition"] == "exact arithmetic overflowed i128"
            and overflow["largest_whole_kg"] == str((2**127 - 1) // 10**9), "unchecked overflow")

    # Matching totals and matching copies of a digest cannot locate a shifted load.
    # Recreate all 936 days after the inexpensive checks, without reading a golden file.
    expected = seeded_report()
    require(big["years"] == expected["cohort_years"], "wrong seeded annual allocation")
    require(big["total_ug"] == expected["load_total_ug"] and compare_digest(big["original"], digest(expected)),
            "report does not match the seeded daily allocation")


if __name__ == "__main__":
    transcript = sys.stdin.read().splitlines()
    records = [line for line in transcript if step_candidate(line)]
    try:
        check(records, os.environ["FWASTE_E2E_RUN_ID"])
    except (KeyError, TypeError, AttributeError, ValueError, OSError, RecursionError) as exc:
        print(*transcript[-30:], sep="\n", file=sys.stderr)
        print(f"BD-060 verification failed. {exc}. Check the run id and rerun the full script.", file=sys.stderr)
        sys.exit(8)
    print(*records, sep="\n")
