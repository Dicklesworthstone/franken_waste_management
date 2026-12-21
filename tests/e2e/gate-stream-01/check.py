"""Extract only an intact stream reconciliation for this run. Refuse partial or mixed logs."""
import hashlib
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness import action_ok
from step_log import parse_step, step_candidate

COMMAND = "cargo test -j 1 --locked -p fwaste-core --test gate_stream_01 -- --nocapture --test-threads 1"
SUCCESS = {"million", "offsets", "receipts", "overflow", "boundary"}
REFUSED = {
    "invalid-day": (4, 254), "negative": (8, 146), "resolution": (3, 126),
    "load-conflict": (6, 532), "ticket-conflict": (6, 532), "wrong-net": (8, 146),
    "identity": (4, 254), "lane": (4, 254), "class": (4, 254), "tare": (4, 254), "profile": (3, 808),
    "dry": (3, 103), "estimated-tare": (3, 109), "uncleared": (3, 109), "volume": (3, 109),
    "estimated-crossing": (3, 109), "movement-conflict": (6, 532), "observation-conflict": (6, 532),
    "missing-placement": (3, 118), "unmeasured": (3, 127), "service": (3, 157),
    "plug": (3, 108), "unbalanced": (8, 146),
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def check(lines, run_id):
    require(run_id.strip(), "missing run id")
    results = {}
    for line in lines:
        row = parse_step(line, "BD-060")
        step = row["step"]
        require(step not in results and step in SUCCESS | REFUSED.keys(), "repeated or unknown step")
        require(row["log"] == "ADR-VER-04" and row["bead"] == "BD-060" and row["gate"] == "GATE-STREAM-01"
                and row["run_id"] == run_id and row["command"] == COMMAND, f"wrong run or command at {step}")
        value = row["evidence"]
        require(isinstance(value, dict) and value, f"missing evidence at {step}")
        raw = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False)
        digest = "sha256:" + hashlib.sha256(raw.encode()).hexdigest()
        require(compare_digest(row["envelope_digest"], digest), f"damaged evidence at {step}")
        if step in SUCCESS:
            require(row["exit_code"] == 0 and row["refusal_codes"] == [] and row["next_actions"] == [],
                    f"unexpected refusal at {step}")
        else:
            code, number = REFUSED[step]
            action = value["next"]
            require(row["exit_code"] == value["exit"] == code and value["code"] == f"FWASTE-REF-{number:03d}"
                    and row["refusal_codes"] == [value["code"]] and row["next_actions"] == [action]
                    and isinstance(action, dict) and action_ok(action) and action["why"].strip()
                    and value["cause"].strip(), f"incorrect refusal or next action at {step}")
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
    receipts = results["receipts"]
    require((receipts["deliveries"], receipts["distinct"]) == (5, 2)
            and receipts["first_cut"] != receipts["second_cut"]
            and [y["mass_ug"] for y in receipts["years"]] == ["12000000000000"] * 2,
            "incorrect receipt support or cut")
    overflow = results["overflow"]
    require(results["boundary"] == dict(incoming=1, outgoing=1, internal=1, incoming_ug="10000000000",
                                         outgoing_ug="1250000000", net_ug="8750000000"),
            "incorrect external custody balance")
    require(overflow["conversion"] == overflow["addition"] == "exact arithmetic overflowed i128"
            and int(overflow["largest_whole_kg"]) == (2**127 - 1) // 10**9, "unchecked overflow")


if __name__ == "__main__":
    transcript = sys.stdin.read().splitlines()
    records = [line for line in transcript if step_candidate(line)]
    try:
        check(records, os.environ["FWASTE_E2E_RUN_ID"])
    except (KeyError, TypeError, AttributeError, ValueError) as exc:
        print(*transcript[-30:], sep="\n", file=sys.stderr)
        print(f"BD-060 verification failed. {exc}. Check the run id and rerun the full script.", file=sys.stderr)
        sys.exit(8)
    print(*records, sep="\n")
