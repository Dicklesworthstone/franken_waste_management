"""Exercise the BD-060 log checker with an actual bd-060.sh run on stdin."""
import hashlib
import json
import os
import subprocess
import sys
from copy import deepcopy
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check import seeded_report


def digest(value):
    text = json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"), sort_keys=True)
    return "sha256:" + hashlib.sha256(text.encode()).hexdigest()


def move_microgram(buckets):
    changed = deepcopy(buckets)
    for row, delta in zip(changed, (1, -1)):
        row["mass_ug"] = str(int(row["mass_ug"]) + delta)
    return changed


def main():
    lines = sys.stdin.read().splitlines()
    try:
        decoded = [json.loads(line) for line in lines]
    except json.JSONDecodeError as exc:
        raise ValueError("expected a completed BD-060 step log") from exc
    if not decoded or not isinstance(decoded[0], dict) or not isinstance(decoded[0].get("run_id"), str):
        raise ValueError("missing BD-060 run id")
    run_id = decoded[0]["run_id"]

    def change(i, **changes):
        modified = lines.copy()
        modified[i] = json.dumps(dict(decoded[i], **changes))
        return modified

    def replay(case, rows, expected=8):
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(Path(__file__).with_name("check.py"))],
            env=dict(os.environ, FWASTE_E2E_RUN_ID=run_id), input="\n".join(rows) + "\n",
            text=True, capture_output=True, timeout=10, check=False)
        if (result.returncode != expected or (expected and result.stdout)
                or (not expected and result.stdout.splitlines() != lines)):
            raise ValueError(f"bad checker outcome at {case} ({result.returncode}): {result.stderr[-300:]}")
        print(f"{case} exit {result.returncode}")

    replay("original", lines, 0)
    target = next(i for i, row in enumerate(decoded) if row["step"] == "ticket-conflict")
    scale = next(i for i, row in enumerate(decoded) if row["step"] == "million")
    replay("missing", lines[:scale] + lines[scale+1:])
    replay("repeated", lines + [lines[scale]])
    replay("stale", change(target, run_id=run_id+"-stale"))
    replay("wrong action", change(target, next_actions=[]))
    replay("wrong exit", change(target, exit_code=0))
    replay("contradictory success flag", change(target, ok=True))
    replay("wrong code", change(target, refusal_codes=["FWASTE-REF-146"]))
    replay("wrong command", change(target, command="true"))
    replay("wrong digest", change(target, envelope_digest="sha256:"+"0"*64))
    replay("altered quantity", change(scale, evidence=dict(decoded[scale]["evidence"], total_ug="0")))
    replay("truncated", lines + [lines[scale][:-3]])
    replay("negative duration", change(target, duration_ms=-1))
    replay("duplicate key", lines + ['{"gate":"GATE-STREAM-01",'+lines[scale][1:]])
    replay("escaped stale step", lines + [r'{"st\u0065p":"stale","run\u005fid":"other"}'])

    # Recompute each outer digest to exercise reconciliation, not just the checksum.
    index = {row["step"]: i for i, row in enumerate(decoded)}

    def rehashed(case, step, **changes):
        i = index[step]
        updated = dict(decoded[i]["evidence"], **changes)
        if compare_digest(digest(updated), digest(decoded[i]["evidence"])):
            raise ValueError(f"ineffective control at {case}")
        replay(case, change(i, evidence=updated, envelope_digest=digest(updated)))

    big = decoded[scale]["evidence"]
    rehashed("contradictory replay status", "million", reconciled="no")
    rehashed("unexpected overflow field", "overflow", unchecked=1)
    rehashed("contradictory refusal", "ticket-conflict", accepted="true")
    rehashed("same date, wrong decision", "invalid-day", cause="ticket day index 365 in year 2025 is valid")
    rehashed("ticket without a reason", "estimated-tare", cause="ticket number-3")
    for step, before, after in [
        ("wrong-net", " != declared net", " = declared net"),
        ("unbalanced", " != declared residual", " = declared residual"),
        ("resolution", "45359237/10 ug", "45359237/100 ug"),
        ("invalid-day", "unmapped ticket", "not an unmapped ticket"),
        ("ticket-conflict", "number-1", "number-1-old"),
    ]:
        cause = decoded[index[step]]["evidence"]["cause"]
        rehashed(f"contradicted {step}", step, cause=cause.replace(before, after))
    rehashed("same total, wrong year", "million", years=move_microgram(big["years"]))
    report = seeded_report()
    if not compare_digest(digest(report), big["original"]):
        raise ValueError("cannot reproduce the original daily report")
    report["lift_days"] = move_microgram(report["lift_days"])
    shifted = digest(report)
    rehashed("same years, wrong day on both passes", "million", original=shifted, replay=shifted)

    offsets = decoded[index["offsets"]]["evidence"]
    wrong_date = deepcopy(offsets["days"])
    wrong_date[0]["support"] = "2024-02-28"
    rehashed("wrong leap day", "offsets", days=wrong_date)
    rehashed("same year, wrong day", "offsets", days=move_microgram(offsets["days"]))
    rehashed("wrong calendar total", "offsets", total_ug=str(int(offsets["total_ug"]) + 1))
    baseline, within, across = offsets["reports"]
    rehashed("swapped offset reports", "offsets", reports=[baseline, across, within])

    receipts = decoded[index["receipts"]]["evidence"]
    rehashed("different receipt input", "receipts", input=receipts["first_cut"])
    rehashed("reversed cuts", "receipts", first_cut=receipts["second_cut"], second_cut=receipts["first_cut"])
    wrong_year = deepcopy(receipts["years"])
    wrong_year[-1]["support"] += 1
    rehashed("shifted receipt year", "receipts", years=wrong_year)

    rehashed("boolean count", "boundary", incoming=True)
    rehashed("floating day count", "million", days=float(big["days"]))
    rehashed("signed zero", "million", day_year_errors=[0.0, -0.0])
    rehashed("floating exit", "ticket-conflict", exit=6.0)
    limit = decoded[index["overflow"]]["evidence"]["largest_whole_kg"]
    rehashed("noncanonical integer", "overflow", largest_whole_kg="0" + limit)
    wrong = decoded[index["profile"]]["evidence"]["next"]
    substituted = dict(decoded[target]["evidence"], next=wrong)
    replay("unrelated remedy", change(target, evidence=substituted, next_actions=[wrong],
                                      envelope_digest=digest(substituted)))
    for step, other in (("ticket-conflict", "load-conflict"), ("movement-conflict", "observation-conflict"),
                        ("wrong-net", "negative"), ("estimated-crossing", "volume"), ("identity", "tare")):
        rehashed(f"{step} replaced by {other}", step, cause=decoded[index[other]]["evidence"]["cause"])
    for step, declared, actual in (("wrong-net", "7000000001", "7000000000"),
                                   ("unbalanced", "8749999999", "8750000000")):
        cause = decoded[index[step]]["evidence"]["cause"]
        rehashed(f"{step} with balanced quantities", step, cause=cause.replace(declared, actual))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, RecursionError, OSError, subprocess.TimeoutExpired) as exc:
        print(f"Ticket trace check failed. {exc}. Rerun bd-060.sh and use its complete output.", file=sys.stderr)
        sys.exit(8)
