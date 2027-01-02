"""The e2e step runner (BD-023; ADR-VER-04, GATE-VERIFY-03). Standard library only.

    python3 -I tests/e2e/harness.py step --gate GATE-… --bead BD-… --step NAME [--expect N] [--timeout SECS] \\
        -- COMMAND ARGS…

Runs COMMAND once and prints one ADR-VER-04 line on stdout: the run id (FWASTE_E2E_RUN_ID, else --run-id), the
step, the command, its exit code, the SHA-256 of its stdout (the envelope it printed), the duration, and the
envelope's refusal codes and next actions as the envelope states them.

For a registered run, FWASTE_E2E_CAPTURE points to the runner's private scratch directory. Reserve one
file per step before starting it. The runner checks its original log line and stdout before signing.
Neither the raw stdout nor its path goes in the public log.

The step requires the expected exit (default 0) and intact evidence. For FMT-ENV-1 the process status,
exit and ok must agree, even through a pipeline. An expected refusal, e.g. --expect 3,
must supply its code and next action. A failure explains itself on stderr with the exit, the last envelope the
command printed, and each next action, a `cmd` one as a runnable shell line. The harness then exits 8.

The command runs in its own process group with a timeout (default 600 s). At the deadline the harness signals that
group only, the one it created, and never anything by name or pattern. A deadline logs 124 and fails the step.
"""

import argparse
import hashlib
import json
import os
import re
import selectors
import shlex
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from step_log import distinct, integer

TIMED_OUT = 124
STEP_FIELDS = {"log", "gate", "bead", "run_id", "step", "command", "exit_code", "envelope_digest",
               "duration_ms", "refusal_codes", "next_actions"}


def envelope_of(stdout: bytes):
    """A damaged final object must not fall back to an earlier envelope."""
    # Split bytes first. U+2028 and U+2029 are legal inside a JSON string.
    for raw in reversed(stdout.splitlines()):
        raw = raw.strip()
        if raw.startswith(b"{"):
            line = raw.decode("utf-8")
            try:
                record = json.loads(line, object_pairs_hook=distinct, parse_int=integer)
            except json.JSONDecodeError as exc:
                raise ValueError(f"malformed envelope at column {exc.colno}") from exc
            # A verifier may echo a complete transcript. Its last nested step can
            # carry a remedy of its own. Keep looking for the command's envelope.
            if record.get("log") == "ADR-VER-04" and "fmt" not in record:
                if record.keys() != STEP_FIELDS:
                    raise ValueError("malformed nested step")
                evidence(record)
                continue
            return record, line
    return None, None


def action_ok(action):
    """Accept both ADR-VER-04 forms read by fwaste_verify::e2e::next_action_ok."""
    if isinstance(action, str):
        return bool(action)
    if not isinstance(action, dict) or action.keys() - {"kind", "argv", "why"}:
        return False
    argv = action.get("argv")
    if not isinstance(argv, list) or not all(isinstance(arg, str) for arg in argv):
        return False
    return isinstance(action.get("why", ""), str) and (
        action.get("kind") == "human" or (action.get("kind") == "cmd" and bool(argv)))


def evidence(env):
    refusals = env.get("refusals", [])
    actions = env.get("next_actions", [])
    if not isinstance(refusals, list) or not all(
            isinstance(r, dict) and isinstance(r.get("code"), str)
            and re.fullmatch(r"FWASTE-REF-[0-9]{3}", r["code"]) for r in refusals):
        raise ValueError("invalid refusal code")
    if not isinstance(actions, list) or not all(map(action_ok, actions)):
        raise ValueError("invalid next action")
    codes = [r["code"] for r in refusals]
    # Python's decoder also accepts escaped unpaired surrogates. Rust strings cannot hold them.
    json.dumps([codes, actions], ensure_ascii=False).encode("utf-8")
    return codes, actions


def status_error(env, code, refusals):
    """Check before the step log replaces stdout with its digest. A wrapper may mask a failure."""
    if env.get("fmt") == "FMT-ENV-1":
        reported = env.get("exit")
        if type(reported) is not int or reported not in {0, 2, 3, 4, 5, 6, 7, 8, 9}:
            return f"invalid envelope exit {reported!r}"
        if reported != code:
            return f"envelope exit {reported} disagrees with process exit {code}"
        if env.get("ok") is not (code == 0):
            return f"envelope ok disagrees with exit {code}"
    if code == 0 and refusals:
        return "exit 0 carries a refusal"
    return None


def send_input(p, data, deadline, timeout, out, err):
    """Drain both replies while feeding a pipe. A writable event can still precede a blocking write on macOS."""
    pending = memoryview(data)
    os.set_blocking(p.stdin.fileno(), False)
    with selectors.DefaultSelector() as ready:
        ready.register(p.stdin, selectors.EVENT_WRITE)
        ready.register(p.stdout, selectors.EVENT_READ, out)
        ready.register(p.stderr, selectors.EVENT_READ, err)
        while pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise subprocess.TimeoutExpired(p.args, timeout)
            for key, _ in ready.select(remaining):
                if key.fileobj is p.stdin:
                    try:
                        sent = os.write(key.fd, pending[:65536])
                    except BlockingIOError:
                        continue
                    except BrokenPipeError:
                        return  # The child can refuse a prefix and close its input.
                    pending = pending[sent:]
                else:
                    chunk = os.read(key.fd, 65536)
                    if chunk:
                        key.data.extend(chunk)
                    else:
                        ready.unregister(key.fd)


def run(argv, timeout, *, input_bytes=None):
    """Give stream verifiers the same process-group deadline as other steps. Preserve inherited stdin by default."""
    stdin = subprocess.PIPE if input_bytes is not None else None
    p = subprocess.Popen(argv, stdin=stdin, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    deadline = time.monotonic() + timeout
    out, err = bytearray(), bytearray()
    try:
        if input_bytes:
            send_input(p, input_bytes, deadline, timeout, out, err)
        # communicate closes a supplied stdin (including an explicitly empty
        # stream) and collects only the tails not already read by send_input.
        stdout, stderr = p.communicate(timeout=max(0, deadline - time.monotonic()))
        code, expired = p.returncode, False
    except subprocess.TimeoutExpired:
        # The child leads the group start_new_session created; signal that group and nothing else.
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        except PermissionError:
            # Darwin can report EPERM for a group whose leader just exited.
            if p.poll() is None:
                raise
        # A nested step can own a separate session and still hold these
        # descriptors. Drain the killed group's last bytes, but never wait
        # indefinitely for another session to close its copy of the pipes.
        try:
            stdout, stderr = p.communicate(timeout=1)
        except subprocess.TimeoutExpired as tail:
            stdout, stderr = tail.stdout or b"", tail.stderr or b""
            p.stdout.close()
            p.stderr.close()
            p.wait(timeout=1)
        code, expired = TIMED_OUT, True
    return code, bytes(out) + stdout, bytes(err) + stderr, expired


def step(a) -> int:
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or a.run_id
    if not run_id.strip():
        print("harness: no run id: set FWASTE_E2E_RUN_ID or pass --run-id", file=sys.stderr)
        return 2
    if not a.step.strip() or not a.gate.strip() or not a.bead.strip():
        print("harness: a step needs a nonblank gate, bead and step name", file=sys.stderr)
        return 2
    # poll(2) takes a signed int in milliseconds. Validate before starting a child.
    if not 0 < a.timeout <= (2**31 - 1) / 1000:
        print("harness: expected a positive timeout within the poll range", file=sys.stderr)
        return 2
    if not a.command:
        print("harness: no command after --", file=sys.stderr)
        return 2
    # A nested command cannot accidentally capture another step under the parent's registration.
    folder = os.environ.pop("FWASTE_E2E_CAPTURE", None)
    if folder is None:
        return execute(a, run_id, None)
    directory = Path(folder)
    if not directory.is_absolute() or directory.is_symlink() or not directory.is_dir():
        print("harness: provide a private absolute capture directory from the runner", file=sys.stderr)
        return 5
    try:
        name = hashlib.sha256(a.step.encode("utf-8")).hexdigest()
        fd = os.open(directory / name, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "wb") as capture:
            return execute(a, run_id, capture)
    except OSError:
        print("harness: cannot save step output. Use a fresh run and distinct step names.", file=sys.stderr)
        return 8


def execute(a, run_id, capture, *, input_bytes=None) -> int:
    started = time.monotonic()
    try:
        code, out, err, expired = run(a.command, a.timeout, input_bytes=input_bytes)
    except OSError as e:
        print(f"harness: step {a.step}: cannot run {a.command[0]!r}: {e}", file=sys.stderr)
        return 5
    duration = int((time.monotonic() - started) * 1000)
    env, printed, invalid = None, None, None
    refusals, nexts = [], []
    try:
        env, printed = envelope_of(out)
        refusals, nexts = evidence(env or {})
        invalid = status_error(env or {}, code, refusals)
        if invalid is None and code == a.expect and 3 <= code <= 9 and not (refusals and nexts):
            invalid = "expected refusal lacks a code or next action"
    except (ValueError, RecursionError):
        invalid = "malformed envelope, refusal or next action"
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
        "next_actions": nexts,
    }
    encoded = json.dumps(line, separators=(",", ":"))
    if capture is not None:
        capture.write(encoded.encode("ascii") + b"\n")
        capture.write(out)
        capture.flush()
    print(encoded, flush=True)
    if code == a.expect and not expired and invalid is None:
        return 0
    why = f"timed out after {a.timeout}s" if expired else invalid or f"exited {code}"
    print(f"harness: step {a.step} {why}; expected exit {a.expect}", file=sys.stderr)
    if env is None:
        print("harness: the command printed no envelope; its stderr ends:", file=sys.stderr)
        print(err.decode("utf-8", "replace")[-2000:], file=sys.stderr)
    else:
        print("harness: last envelope: " + printed, file=sys.stderr)
        if not nexts:
            print("harness: the envelope names no next action", file=sys.stderr)
        for n in nexts:
            if isinstance(n, str):
                print("harness: next action: " + n, file=sys.stderr)
            elif n["kind"] == "cmd":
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
