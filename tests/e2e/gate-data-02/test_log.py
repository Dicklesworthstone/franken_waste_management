"""Challenge check.py with an actual successful bd-018.sh transcript on stdin."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check


def challenge(lines, run):
    original = check.check(lines, run)
    rows = [json.loads(line) for line in original]
    trials = 0

    def reject(bad):
        nonlocal trials
        try:
            check.check(bad, run)
        except ValueError:
            trials += 1
        else:
            raise AssertionError(f"accepted change {trials + 1}")

    for i, row in enumerate(rows):
        front, rest = original[:i], original[i+1:]
        reject(front + rest)
        reject(front + [original[i]] + original[i:])
        reject(front + [original[i][:-1]] + rest)
        reject(front + [original[i].replace("{", '{"log":"ADR-VER-04",', 1)] + rest)
        changes = dict(run_id=run + "-stale", bead="BD-000", gate="other",
                       step="substitute", exit_code=False, command="fwaste doctor",
                       envelope_digest="sha256:1234", duration_ms=-1,
                       refusal_codes=["FWASTE-REF-999"], next_actions=[{}])
        if row["exit_code"]:
            changes["next_actions"] = []
        for key, value in changes.items():
            reject(front + [json.dumps({**row, key: value})] + rest)
        if row["step"].endswith("-follow-next"):
            # A valid but different as-known-at cut must not replace the one
            # named by this exact triage response.
            command = row["command"].rsplit(" ", 1)[0] + " 2030-01-01T00:00:00Z"
            reject(front + [json.dumps({**row, "command": command})] + rest)
        if row["step"].startswith("calibration-"):
            reject(front + [json.dumps({**row, "command": row["command"].replace(
                "ticket ledger", "another ledger")})] + rest)
    for start in ("ref-207-overlap-window", "calibration-original", "triage-cut-before-all"):
        i = next(n for n, row in enumerate(rows) if row["step"] == start)
        reject(original[:i] + original[i:i+2][::-1] + original[i+2:])
    if check.check(original, run) != original:
        raise AssertionError("could not recover the original run")
    return trials


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("pass a run id and the original BD-018 log on stdin")
    print(f"BD-018 rejected {challenge(sys.stdin, sys.argv[1])} changes and replayed the original")
