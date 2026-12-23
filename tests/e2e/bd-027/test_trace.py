"""Replay a real run and challenge its validator. Run from the root with the run.sh log on stdin."""
import json
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import step_candidate


def decode(line):
    try:
        return json.loads(line)
    except json.JSONDecodeError as exc:
        raise ValueError(f"invalid trace input at column {exc.colno}") from exc


def main():
    here = Path(__file__).resolve().parent
    lines = [line.rstrip() for line in sys.stdin if step_candidate(line)]
    independent = lines[0]
    run_id = decode(independent)["run_id"]
    human = next(i for i, line in enumerate(lines) if "FWASTE-REF-400" in line)
    command = next(i for i, line in enumerate(lines) if "FWASTE-REF-124" in line)
    bundle = next(i for i, line in enumerate(lines) if "the_trace_replays_from_the_bundle_alone" in line)

    def replay(name, case, expected=8, *, worker=False):
        args = [sys.executable, "-I", str(here.parent / "harness.py"), "step",
                "--gate", "GATE-VERIFY-03", "--bead", "BD-023", "--step", name,
                "--run-id", run_id, "--expect", str(expected), "--timeout", "10",
                "--", sys.executable, "-I", str(here / "check_trace.py"), run_id, independent]
        if worker:
            args.append("--worker")
        proc = subprocess.run(args, input="\n".join(case) + "\n", text=True, stdout=subprocess.PIPE,
                              timeout=20, check=False)
        print(proc.stdout, end="", flush=True)
        if proc.returncode:
            raise ValueError(f"{name} failed the step runner")
        row = decode(proc.stdout)
        if expected == 8 and (row["refusal_codes"] != ["FWASTE-REF-531"] or row["next_actions"] != [
                {"kind": "cmd", "argv": ["bash", "tests/e2e/bd-027/run.sh"],
                 "why": "Recompute the card and replay all nine steps."}]):
            raise ValueError(f"{name} did not identify the replay mismatch and recovery")

    def change(index, **fields):
        row = decode(lines[index])
        row.update(fields)
        return lines[:index] + [json.dumps(row)] + lines[index + 1:]

    replay("original", lines, 0)
    replay("empty_action", change(human, next_actions=[""]))
    replay("lost_action", change(human, next_actions=[]))
    replay("missing_reason", change(human, next_actions=[{"kind": "human", "argv": []}]))
    action = decode(lines[command])["next_actions"][0]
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
    replay("substituted_bundle_card", change(bundle, envelope_digest="sha256:" + "0" * 64))
    replay("substituted_command", change(bundle, command="true"))
    reason = dict(decode(lines[human])["next_actions"][0], why="unrelated")
    replay("substituted_reason", change(human, next_actions=[reason]))
    replay("overflow_duration", change(human, duration_ms=2**64))
    negative_zero = lines.copy()
    negative_zero[human] = re.sub(r'"duration_ms":\s*\d+', '"duration_ms":-0', lines[human])
    replay("negative_zero_duration", negative_zero)
    replay("escaped_stale_step", lines + [r'{"st\u0065p":"foreign","run\u005fid":"old"}'])
    replay("truncated_before_run_id", lines + ['{"bead":"BD-027","command":'])
    replay("unexpected_result_field", change(human, approved=True))
    replay("missing_private_outputs", lines, worker=True)
    replay("unknown_private_output", lines + ["BD027-OUTPUT unknown 61"], worker=True)
    raw = "BD027-OUTPUT " + decode(lines[bundle])["step"] + " 61"
    replay("duplicate_private_output", lines + [raw, raw], worker=True)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, TypeError, KeyError, IndexError, StopIteration) as exc:
        print(f"bd-023: need the complete bd-027 run.sh transcript ({exc})", file=sys.stderr)
        sys.exit(8)
