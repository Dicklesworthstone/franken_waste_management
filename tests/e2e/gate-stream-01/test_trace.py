"""Exercise the BD-060 log checker with an actual bd-060.sh run on stdin."""
import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    lines = sys.stdin.read().splitlines()
    try:
        decoded = [json.loads(line) for line in lines]
    except json.JSONDecodeError as exc:
        raise ValueError("expected a completed BD-060 step log") from exc
    run_id = decoded[0]["run_id"]
    target = next(i for i, row in enumerate(decoded) if row["step"] == "ticket-conflict")
    scale = next(i for i, row in enumerate(decoded) if row["step"] == "million")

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
    replay("missing", lines[:scale] + lines[scale+1:])
    replay("repeated", lines + [lines[scale]])
    replay("stale", change(target, run_id=run_id+"-stale"))
    replay("wrong action", change(target, next_actions=[]))
    replay("wrong exit", change(target, exit_code=0))
    replay("wrong code", change(target, refusal_codes=["FWASTE-REF-146"]))
    replay("wrong command", change(target, command="true"))
    replay("wrong digest", change(target, envelope_digest="sha256:"+"0"*64))
    replay("altered quantity", change(scale, evidence=dict(decoded[scale]["evidence"], total_ug="0")))
    replay("truncated", lines + [lines[scale][:-3]])
    replay("negative duration", change(target, duration_ms=-1))
    replay("duplicate key", lines + ['{"gate":"GATE-STREAM-01",'+lines[scale][1:]])
    replay("escaped stale step", lines + [r'{"st\u0065p":"stale","run\u005fid":"other"}'])


if __name__ == "__main__":
    main()
