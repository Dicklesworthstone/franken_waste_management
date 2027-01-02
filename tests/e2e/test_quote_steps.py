"""Challenge a real BD-033 or BD-084a transcript. Pass the suite and run id, then pipe its log on stdin."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from quote_steps import checked


def challenge(lines, bead, run):
    original = checked(lines, bead, run)
    n = {"BD-033": 33, "BD-084a": 35}[bead]
    if len(original) != n:
        raise AssertionError(f"expected {n} steps")
    trials = 0

    def reject(bad, defect):
        nonlocal trials
        if bad == original:
            raise AssertionError(f"ineffective control: {defect}")
        try:
            checked(bad, bead, run)
        except ValueError:
            trials += 1
        else:
            raise AssertionError(f"accepted {defect}")

    for i, line in enumerate(original):
        row = json.loads(line)
        before, after = original[:i], original[i+1:]
        step = row["step"]
        reject(before + after, f"missing {step}")
        reject(before + [line, line] + after, f"repeated {step}")
        reject(before + [line[:-1]] + after, f"truncated {step}")
        reject(before + ['{"step":"other",' + line[1:]] + after, f"duplicate key on {step}")
        changes = dict(command="fwaste robot-docs", bead="BD-027", log="incorrect",
                       run_id=run + "-other", gate="GATE-CORE-01", exit_code=True,
                       refusal_codes=["FWASTE-REF-530"], envelope_digest="sha256:12", duration_ms=-1)
        if (row["refusal_codes"] or step in ("quote-direct", "quote-plan-preview")
                or (step.startswith("annual-") and row["exit_code"] == 0)):
            changes["next_actions"] = [dict(kind="cmd", argv=["fwaste", "robot-docs"], why="wrong recovery")]
        for field, value in changes.items():
            altered = json.dumps({**row, field: value})
            reject(before + [altered] + after, f"altered {field} on {step}")
    reject(list(reversed(original)), "reversed commands")
    return trials


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("expected a suite and its run id")
    print(f"{sys.argv[1]} refused {challenge(sys.stdin, *sys.argv[1:])} damaged transcripts")
