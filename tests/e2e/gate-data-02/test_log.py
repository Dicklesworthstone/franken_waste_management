"""Challenge check.py with an actual successful bd-018.sh transcript on stdin."""
import json
import os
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


def challenge_registered(stream, run):
    """Require the original responses as well as the 15 separate triage controls."""
    raw = list(stream)
    lines, outputs = check.worker_outputs(raw, "BD018-OUTPUT", [
        s["step"] for s in check.registration()["steps"]])
    expected = check.registered(raw, run)
    if len(expected) != 21:
        raise AssertionError("incomplete registration")
    tries = challenge(lines, run)
    packets = [line for line in raw if line.startswith("BD018-OUTPUT ")]

    def reject(bad):
        nonlocal tries
        try:
            check.registered(bad, run)
        except ValueError:
            tries += 1
        else:
            raise AssertionError(f"accepted modified capture {tries + 1}")

    controls = [line for line in lines if check.step_candidate(line)]
    for index in range(len(controls)):
        reject(packets + controls[:index] + controls[index+1:])
    for index, (name, payload) in enumerate(outputs.items()):
        before, after = packets[:index], packets[index+1:]
        packet = packets[index]
        reject(controls + before + after)
        reject(controls + before + [packet, packet] + after)
        reject(controls + before + [packet.rstrip()[:-1]] + after)
        reject(controls + before + ["prefix " + packet] + after)
        # Whitespace preserves the JSON, but these are not the bytes emitted.
        changed = f"BD018-OUTPUT {name} {payload.hex()}20\n"
        reject(controls + before + [changed] + after)
    reject(controls + packets[::-1])
    if check.registered(raw, run) != expected:
        raise AssertionError("could not recover the registered run")
    return tries


if __name__ == "__main__":
    if len(sys.argv) == 2:
        reader = challenge
    elif sys.argv[1:2] == ["--registered"] and len(sys.argv) == 3:
        if "FWASTE_E2E_CAPTURE" in os.environ:
            sys.exit("challenge a copy outside the runner capture directory")
        reader = challenge_registered
    else:
        sys.exit("pass [--registered] and a run id with the original BD-018 stream on stdin")
    print(f"BD-018 rejected {reader(sys.stdin, sys.argv[-1])} changes and replayed the original")
