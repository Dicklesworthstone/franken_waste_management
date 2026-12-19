"""Replay a real run and challenge its validator. Run from the root with the run.sh log on stdin."""
import json
from pathlib import Path
import subprocess
import sys


def main():
    here = Path(__file__).resolve().parent
    lines = [line.rstrip() for line in sys.stdin if line.startswith("{")]
    independent = lines[0]
    run_id = json.loads(independent)["run_id"]
    human = next(i for i, line in enumerate(lines) if "FWASTE-REF-400" in line)
    command = next(i for i, line in enumerate(lines) if "FWASTE-REF-124" in line)

    def replay(name, case, expected=8):
        args = [sys.executable, "-I", str(here.parent / "harness.py"), "step",
                "--gate", "GATE-VERIFY-03", "--bead", "BD-023", "--step", name,
                "--run-id", run_id, "--expect", str(expected), "--timeout", "10",
                "--", sys.executable, "-I", str(here / "check_trace.py"), run_id, independent]
        subprocess.run(args, input="\n".join(case) + "\n", text=True, timeout=20, check=True)

    def change(index, **fields):
        row = json.loads(lines[index])
        row.update(fields)
        return lines[:index] + [json.dumps(row)] + lines[index + 1:]

    replay("original", lines, 0)
    replay("empty_action", change(human, next_actions=[""]))
    replay("lost_action", change(human, next_actions=[]))
    replay("missing_reason", change(human, next_actions=[{"kind": "human", "argv": []}]))
    action = json.loads(lines[command])["next_actions"][0]
    action["argv"][-1] = "<dk>"
    replay("unbound_argument", change(command, next_actions=[action]))
    replay("wrong_exit", change(human, exit_code=0))
    replay("wrong_refusal", change(command, refusal_codes=["FWASTE-REF-400"]))
    replay("stale_run", change(command, run_id=run_id + "-old"))
    replay("wrong_gate", change(command, gate="GATE-VERIFY-03"))
    replay("missing_card", lines[1:])
    replay("repeated_step", lines[:-1] + [lines[1]])
    replay("truncated_nested_action", lines + [lines[human][:-3]])
    replay("duplicate_field", lines[:human] + ['{"exit_code":4,' + lines[human][1:]] + lines[human + 1:])
    replay("substituted_digest", change(1, envelope_digest="sha256:" + "0" * 64))


if __name__ == "__main__":
    main()
