"""Run the six read-only comparisons and check the full ADR-VER-04 transcript."""
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import harness
from insertion import CASES, quote
from step_log import parse_step, step_candidate

# The final case restores the minute removed in the preceding case.
CASES_IN_ORDER = ("fit", "detour", "volume", "transfer", "early", "heavy")
CARGO = "cargo test -j 1 --locked -p fwaste-verify --test paid_stop -- --nocapture --test-threads 1"


def digest(raw):
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def trial(name):
    cmd = ["python3", "-I", "-B", "tests/e2e/bd-239/insertion.py", name, "--require-lift"]
    report, status = quote(CASES[name], require_lift=True)
    if status != (7 if name == "early" else 0):
        raise ValueError(f"{name} changed feasibility")
    raw = (json.dumps(report, sort_keys=True, separators=(",", ":"), default=str) + "\n").encode()
    return cmd, status, raw


def check(lines, run_id, native):
    names = CASES_IN_ORDER + (("custody",) if native else ())
    seen = []
    for line in lines:
        if native and not step_candidate(line):
            continue  # cargo and libtest diagnostics
        if len(seen) == len(names):
            raise ValueError("extra paid-stop step")
        name = names[len(seen)]
        raw = line[line.index("{"):].strip() if native else line.strip()
        row = parse_step(raw, name)
        if name == "custody":
            command, status = CARGO, 0
            # Commit to the ordered source reports that reached the real ledger.
            fingerprint = digest(b"".join(trial(case)[2] for case in CASES_IN_ORDER))
        else:
            argv, status, envelope = trial(name)
            command = shlex.join(argv)
            fingerprint = digest(envelope)
        expected = dict(log="ADR-VER-04", gate="GATE-ROUTE-01", bead="BD-239",
                        run_id=run_id, step=name, command=command, exit_code=status,
                        envelope_digest=fingerprint, refusal_codes=[], next_actions=[])
        if name == "early":
            expected.update(refusal_codes=["FWASTE-REF-815"], next_actions=[{
                "kind": "human", "argv": [], "why": "Keep mandatory service and reschedule the lift.",
            }])
        if row != expected:
            raise ValueError(f"wrong {name} step, command, outcome or envelope")
        seen.append(raw)
    if len(seen) != len(names):
        raise ValueError(f"missing step {names[len(seen)]}")
    return seen


def exercise(run_id):
    lines, reports = [], []
    for name in CASES_IN_ORDER:
        command, expected, report = trial(name)
        argv = ["python3", "-I", "-B", "tests/e2e/harness.py", "step", "--gate", "GATE-ROUTE-01",
                "--bead", "BD-239", "--step", name, "--run-id", run_id, "--timeout", "30",
                "--expect", str(expected), "--", *command]
        status, out, err, expired = harness.run(argv, 45)
        if status or expired:
            sys.stderr.buffer.write(err)
            raise ValueError(f"failed to exercise {name}")
        lines.append(out.decode())
        reports.append(report.decode())
    return check(lines, run_id, native=False), reports


def main():
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    if sys.argv[1:] == ["--check-native"]:
        lines = check(sys.stdin, run_id, native=True)
    elif sys.argv[1:] in (["--reference-only"], ["--feed"]):
        lines, reports = exercise(run_id)
        if sys.argv[1] == "--feed":
            print(json.dumps(dict(lines=lines, reports=reports)))
            return
    else:
        raise ValueError("use run.sh or run.sh --reference-only")
    print(*lines, sep="\n")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, TypeError, OSError) as error:
        print(f"bd-239: {error}", file=sys.stderr)
        print(json.dumps({"refusals": [{"code": "FWASTE-REF-531", "why": "Paid-stop replay differs."}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Check the first differing step and rerun both schedules."}]}))
        sys.exit(8)
