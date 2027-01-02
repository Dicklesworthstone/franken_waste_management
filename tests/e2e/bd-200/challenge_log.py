"""Challenge an actual 93-step private log without reading or changing the mirror."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from proof import check_log
from step_log import parse_step


def challenge(lines):
    run = parse_step(lines[0], "stage")["run_id"]
    check_log(lines, run)
    attempts = 0

    def reject(changed):
        nonlocal attempts
        try:
            check_log(changed, run)
        except ValueError:
            attempts += 1
        else:
            raise AssertionError(f"accepted altered log {attempts + 1}")

    reject(lines[::-1])
    reject(lines + [lines[-1]])
    reject([lines[0][:-1], *lines[1:]])
    reject(['{"step":"stage",' + lines[0][1:], *lines[1:]])
    reject([lines[0] + "\n" + lines[0], *lines[1:]])
    for i in range(len(lines)):
        reject(lines[:i] + lines[i + 1:])
        changed = lines.copy()
        changed[i] = lines[i - 1]
        reject(changed)
    for i in (0, 1, 7, 8, -1):
        row = json.loads(lines[i])
        if "staged" in row:
            for field in row["staged"]:
                changed = lines.copy()
                changed[i] = json.dumps({**row, "staged": {**row["staged"], field: 0}})
                reject(changed)
        else:
            changed = lines.copy()
            changed[i] = json.dumps({**row, "staged": json.loads(lines[7])["staged"]})
            reject(changed)
        for field, value in [
            ("log", "ADR-VER-05"), ("gate", "GATE-DATA-01"), ("bead", "BD-001"), ("run_id", run + "-other"),
            ("command", " "), ("refusal_codes", None), ("next_actions", {}), ("next_actions", [None]),
            ("duration_ms", False), ("duration_ms", 2**64), ("exit_code", True), ("exit_code", 9),
            ("envelope_digest", "sha256:" + "D" * 64), ("envelope_digest", "sha256:" + "0" * 63),
            ("original", True)
        ]:
            changed = lines.copy()
            changed[i] = json.dumps({**row, field: value})
            reject(changed)
        for field in row:
            changed = lines.copy()
            changed[i] = json.dumps({k: v for k, v in row.items() if k != field})
            reject(changed)
    return attempts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("steps", type=Path)
    checked = challenge(parser.parse_args().steps.read_text(encoding="utf-8").splitlines())
    print(f"Verified the original log and rejected {checked} damaged variants.")
