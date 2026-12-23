"""Run the real runtime suites once. Print just the observed admission test names, in order.

The runner keeps the digest of these names. xtask can recompute it from the required
cases even after the runner has discarded its private build output. Never accept a
zero-test Cargo success or let the same test satisfy two requirements.
"""
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
CASES = Path(__file__).with_name("cases.txt")
SUITES = ("stack_use", "admit", "supervise", "lab", "effect_forecast_replay_cli")
CARGO = ["cargo", "test", "--locked", "-j", "1", "--workspace",
         *(arg for suite in SUITES for arg in ("--test", suite)),
         "--", "--color", "never", "--format", "pretty", "--test-threads=1"]


def observed(output: bytes) -> bytes:
    required = CASES.read_text("ascii").splitlines()
    if not required or required != sorted(set(required)) or not all(map(str.isidentifier, required)):
        raise ValueError("restore the ordered admission cases")
    passed = []
    totals = []
    for line in output.splitlines():
        case = re.fullmatch(rb"test ([A-Za-z0-9_:]+) \.\.\. ok", line)
        if case:
            passed.append(case[1].decode("ascii"))
        elif line.startswith(b"test result:"):
            summary = re.fullmatch(
                rb"test result: ok\. ([1-9][0-9]*) passed; 0 failed; 0 ignored; 0 measured; "
                rb"0 filtered out; finished in [0-9.]+s", line)
            if not summary:
                raise ValueError("a suite failed, was empty, or skipped tests")
            totals.append(int(summary[1]))
    if len(totals) != len(SUITES) or sum(totals) != len(passed):
        raise ValueError(f"expected {len(SUITES)} complete suites, got totals {totals} and {len(passed)} passes")
    counts = Counter(passed)
    missing = [name for name in required if counts[name] != 1]
    if missing:
        raise ValueError(f"absent or repeated admission tests: {missing}")
    return b"".join(name.encode("ascii") + b"\n" for name in sorted(passed) if name in required)


def main() -> int:
    if len(sys.argv) != 1:
        print("usage: python3 -I tests/e2e/gate-sub-admit-01/admission.py", file=sys.stderr)
        return 2
    # harness.py owns the deadline and the entire command group. Keep the inner timeout
    # as a bound for direct use, with time left to print diagnostics to the harness.
    run = subprocess.run(CARGO, cwd=ROOT, capture_output=True, timeout=3600)
    try:
        if run.returncode:
            raise ValueError(f"Cargo exited {run.returncode}")
        names = observed(run.stdout)
    except ValueError as exc:
        sys.stderr.buffer.write(run.stdout[-2500:] + run.stderr[-2500:])
        print(f"\n{exc}. Rerun {' '.join(CARGO)}", file=sys.stderr)
        return 8
    sys.stdout.buffer.write(names)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
