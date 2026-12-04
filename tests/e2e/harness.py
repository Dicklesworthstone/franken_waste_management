#!/usr/bin/env python3
"""The e2e step runner (BD-023; ADR-VER-04, GATE-VERIFY-03). Standard library only.

    python3 -I tests/e2e/harness.py step --gate GATE-… --bead BD-… --step NAME [--expect N] [--timeout SECS] \\
        -- COMMAND ARGS…

Runs COMMAND once and prints one ADR-VER-04 line on stdout: the run id (FWASTE_E2E_RUN_ID, else --run-id), the
step, the command, its exit code, the SHA-256 of its stdout (the envelope it printed), the duration, and the
envelope's refusal codes and next actions as the envelope states them.

The step passes when the command exits with --expect (default 0); a step that expects a refusal says so, e.g.
--expect 3. Otherwise the failure explains itself on stderr: the exit and the expected exit, the last envelope the
command printed, and each next action, a `cmd` one as a runnable shell line. The harness then exits 8.

The command runs in its own process group with a timeout (default 600 s). At the deadline the harness signals that
group only, the one it created, and never anything by name or pattern; the step's exit code is then 124.
"""
import argparse
import hashlib
import json
import os
import shlex
import signal
import subprocess
import sys
import time

TIMED_OUT = 124


def envelope_of(stdout: bytes):
    """The last line of stdout that parses as a JSON object, as (object, the line as printed), or (None, None)."""
    for line in reversed(stdout.decode("utf-8", "replace").splitlines()):
        line = line.strip()
        if line.startswith("{"):
            try:
                v = json.loads(line)
            except json.JSONDecodeError:
                continue
            if isinstance(v, dict):
                return v, line
    return None, None


def run(argv, timeout):
    """Run argv in a new process group; return (exit code, stdout bytes, stderr bytes)."""
    p = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    try:
        out, err = p.communicate(timeout=timeout)
        return p.returncode, out, err
    except subprocess.TimeoutExpired:
        # The child leads the group start_new_session created; signal that group and nothing else.
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        out, err = p.communicate()
        return TIMED_OUT, out, err


def step(a) -> int:
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or a.run_id
    if not run_id:
        print("harness: no run id: set FWASTE_E2E_RUN_ID or pass --run-id", file=sys.stderr)
        return 2
    if not a.command:
        print("harness: no command after --", file=sys.stderr)
        return 2
    started = time.monotonic()
    try:
        code, out, err = run(a.command, a.timeout)
    except OSError as e:
        print(f"harness: step {a.step}: cannot run {a.command[0]!r}: {e}", file=sys.stderr)
        return 5
    duration = int((time.monotonic() - started) * 1000)
    env, printed = envelope_of(out)
    refusals = [r.get("code", "") for r in (env or {}).get("refusals", []) if isinstance(r, dict)]
    nexts = [n for n in (env or {}).get("next_actions", []) if isinstance(n, dict)]
    line = {
        "log": "ADR-VER-04",
        "gate": a.gate,
        "bead": a.bead,
        "run_id": run_id,
        "step": a.step,
        "command": shlex.join(a.command),
        "exit_code": code,
        "envelope_digest": "sha256:" + hashlib.sha256(out).hexdigest(),
        "duration_ms": duration,
        "refusal_codes": refusals,
        "next_actions": [{"kind": n.get("kind"), "argv": n.get("argv", [])} for n in nexts],
    }
    print(json.dumps(line, separators=(",", ":")), flush=True)
    if code == a.expect:
        return 0
    why = "timed out after %ss" % a.timeout if code == TIMED_OUT else "exited %d" % code
    print(f"harness: step {a.step} {why}; expected exit {a.expect}", file=sys.stderr)
    if env is None:
        print("harness: the command printed no envelope; its stderr ends:", file=sys.stderr)
        print(err.decode("utf-8", "replace")[-2000:], file=sys.stderr)
    else:
        print("harness: last envelope: " + printed, file=sys.stderr)
        if not nexts:
            print("harness: the envelope names no next action", file=sys.stderr)
        for n in nexts:
            if n.get("kind") == "cmd" and n.get("argv"):
                print("harness: next action: " + shlex.join(n["argv"]), file=sys.stderr)
            else:
                print("harness: next action (human): " + str(n.get("why", "")), file=sys.stderr)
    return 8


def main() -> int:
    p = argparse.ArgumentParser(prog="harness.py")
    sub = p.add_subparsers(dest="verb", required=True)
    s = sub.add_parser("step", help="run one step and log it (ADR-VER-04)")
    s.add_argument("--gate", required=True)
    s.add_argument("--bead", required=True)
    s.add_argument("--step", required=True)
    s.add_argument("--run-id", default="")
    s.add_argument("--expect", type=int, default=0)
    s.add_argument("--timeout", type=float, default=600.0)
    s.add_argument("command", nargs=argparse.REMAINDER)
    a = p.parse_args()
    if a.command and a.command[0] == "--":
        a.command = a.command[1:]
    return step(a)


if __name__ == "__main__":
    sys.exit(main())
