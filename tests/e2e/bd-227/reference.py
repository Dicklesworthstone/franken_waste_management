"""Compute the expected BD-227 response digests without a mirror or a saved step log."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import native
import registered
import f3
from step_log import capture_steps, parse_step, worker_outputs

# In order, the invalid rosters exercise duplicate, non-NFC, duplicate
# non-NFC, blank, no holdout, mixed publishing flags and the wrong unit.
ERRORS = (
    "duplicate market_id \"01\" in F3 predeclared markets",
    "F3 market IDs and states require NFC text and states cannot have surrounding whitespace",
    "duplicate market_id \"e\\u{301}\" in F3 predeclared markets",
    "F3Market market_id and state must not be empty",
    "GATE-TWIN-01 requires all and only the markets of one holdout state (MI or NC) to be flagged",
    "inconsistent F3 publishing flags for state \"TX\"",
    "F3 market \"01\" requires life in yr on basis regional_life",
)


def encode(value):
    return f3.canonical(value) + b"\n"


def expected(rows):
    report, _ = f3.evaluate(f3.roster(encode(rows)))
    return encode(f3.wire.success("twin-f3-eval", report))


def responses():
    rows = f3.wire.parse((HERE / "markets.json").read_bytes())
    original = expected(rows)
    normalized = f3.roster(encode(rows))
    for n, order in enumerate(native.reorderings(rows), 1):
        if f3.roster(encode(order)) != normalized:
            raise ValueError(f"changed roster at permutation {n}")
        yield f"order-{n:03}", original
    for name, case in native.boundaries(rows):
        yield name, expected(case)
        yield name + "-reverse", expected(case[::-1])
    for n, (error, case) in enumerate(zip(ERRORS, native.invalid(rows), strict=True), 1):
        try:
            f3.roster(encode(case))
        except ValueError:
            pass
        else:
            raise ValueError(f"accepted invalid roster {n}")
        body = f3.wire.success("twin-f3-eval", dict(error=error))
        recovery = dict(kind="human", argv=[], why="Run fwaste-mirror help to check flags and subcommands.")
        body.update(ok=False, exit=2, next_actions=[recovery])
        yield f"invalid-{n}", encode(body)
    yield "restore-roster", original
    changed = original.replace(b'"wrong_robust_ub95":"0.0517"', b'"wrong_robust_ub95":"0.0500"')
    for name, raw, code in (("compare", original, 0), ("altered-bound", changed, 8), ("recover", original, 0)):
        # Check the independent answer via the general public command, not
        # the registered entry point. No synthetic response is passed to the runner.
        command = [sys.executable, "-I", "-B", "tools/decision_checks/check.py", *registered.CHECK[4:]]
        out = subprocess.run(command, input=raw, capture_output=True, timeout=35, cwd=HERE.parents[2])
        if out.returncode != code:
            raise ValueError(f"unexpected comparison exit at {name}: {out.returncode}")
        yield name, out.stdout


def digests():
    return {name: "sha256:" + sha256(raw).hexdigest() for name, raw in responses()}


def check_frames(stream, run_id, test, marker, pins, steps):
    """Read the mirror test's --show-output section. Never reconstruct a missing reply."""
    start = f"---- {test} stdout ----\n"
    if stream.count(start) != 1 or not run_id:
        raise ValueError("expected one registered F3 test and its original run ID")
    section = stream.split(start, 1)[1].split("\n---- ", 1)[0].split("\nsuccesses:", 1)[0]
    if not section.endswith("\n"):
        raise ValueError("truncated F3 output")
    lines, outputs = worker_outputs(section.rstrip("\n").split("\n"), marker, pins)
    if len(lines) != len(steps) or len(pins) != len(steps) or list(outputs) != list(pins):
        raise ValueError("missing, repeated or reordered F3 response")
    for line, row in zip(lines, steps):
        name = row["step"]
        row.pop("verb")
        row.pop("usage_error", None)
        row.update(log="ADR-VER-04", gate=registered.GATE, run_id=run_id, envelope_digest=pins[name])
        if parse_step(line, name) != row:
            raise ValueError(f"changed F3 step or response at {name}")
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


def check(stream, run_id):
    check_frames(stream, run_id, "cli_end_to_end_bd_227_registered_roster", "BD227-OUTPUT",
                 digests(), registered.registration()["steps"])


if __name__ == "__main__":
    if len(sys.argv) == 1:
        print(json.dumps(digests()))
    elif len(sys.argv) == 3 and sys.argv[1] == "--check":
        try:
            check(sys.stdin.read(), sys.argv[2])
        except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError) as error:
            print(f"BD-227: {error}. Use the complete --show-output transcript and a fresh directory.",
                  file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --check RUN_ID and the original test output, or omit both to compute expected digests")
