"""Replay a real run and challenge its validator. Run from the root with the run.sh log on stdin."""
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_trace


def decode(line):
    try:
        return json.loads(line)
    except json.JSONDecodeError as exc:
        raise ValueError(f"invalid trace input at column {exc.colno}") from exc


def transcript(lines, run_id):
    """A worker can print progress. The local driver may add only its own final summary."""
    if lines and lines[-1] == f"bd-027: all nine steps verified under {run_id}":
        lines = lines[:-1]
    if len(lines) != len(check_trace.EXPECTED):
        raise ValueError("expected all nine trace steps")
    if lines != check_trace.check(lines, run_id, lines[0]):
        raise ValueError("trace differs from the registered order")
    return lines


def main():
    if sys.argv[1:] and (len(sys.argv) != 3 or sys.argv[1] != "--include-trace"):
        raise ValueError("expected no arguments or --include-trace and the initiating run id")
    here = Path(__file__).resolve().parent
    lines = sys.stdin.read().splitlines()
    run_id = decode(lines[0])["run_id"]
    if (not isinstance(run_id, str) or not run_id.strip() or any(c in run_id for c in "\0\r\n")
            or (sys.argv[1:] and sys.argv[2] != run_id)):
        raise ValueError("expected the initiating run id on the independent card")
    lines = transcript(lines, run_id)
    independent = lines[0]
    if sys.argv[1:]:
        print(*lines, sep="\n", flush=True)
    human = next(i for i, line in enumerate(lines) if "FWASTE-REF-400" in line)
    command = next(i for i, line in enumerate(lines) if "FWASTE-REF-124" in line)
    bundle = next(i for i, line in enumerate(lines) if "the_trace_replays_from_the_bundle_alone" in line)

    def replay(name, case, expected=8, *, worker=False):
        args = ["-I", "-B", str(here.parent / "harness.py"), "step",
                "--gate", "GATE-VERIFY-03", "--bead", "BD-023", "--step", name,
                "--run-id=" + run_id, "--expect", str(expected), "--timeout", "10",
                "--", sys.executable, "-I", "-B", str(here / "check_trace.py"), run_id, independent]
        if worker:
            args.append("--worker")
        # The checker can reject the first lines without reading the rest. The
        # harness still holds stdin while it writes its result. Finish the input
        # before starting either process so the two writes cannot block each other.
        with tempfile.TemporaryFile() as request:
            request.write(("\n".join(case) + "\n").encode())
            request.seek(0)
            proc = subprocess.run([sys.executable, *args], stdin=request, text=True, stdout=subprocess.PIPE,
                                  timeout=20, check=False)
        print(proc.stdout, end="", flush=True)
        if proc.returncode:
            raise ValueError(f"{name} failed the step runner")
        row = decode(proc.stdout)
        if row["step"] != name or row["run_id"] != run_id or row["exit_code"] != expected:
            raise ValueError(f"{name} logged a different step, run or outcome")
        if expected == 0:
            digest = hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest()
            if row["envelope_digest"] != "sha256:" + digest or row["refusal_codes"] or row["next_actions"]:
                raise ValueError("the accepted transcript changed during replay")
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
    # The second card must fail even with more than a pipe's worth of unread steps.
    replay("early_duplicate_with_unread_tail", [independent] + lines * 64)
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
    except (ValueError, TypeError, KeyError, IndexError, StopIteration, RecursionError, OSError,
            subprocess.SubprocessError) as exc:
        print(f"bd-023: need the complete bd-027 run.sh transcript ({exc})", file=sys.stderr)
        sys.exit(8)
