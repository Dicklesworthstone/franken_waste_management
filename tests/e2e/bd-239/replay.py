"""Run the six read-only comparisons and check the full ADR-VER-04 transcript."""
from contextlib import redirect_stdout
import hashlib
import hmac
import io
import json
import os
from pathlib import Path
import re
import shlex
import sys
from types import SimpleNamespace
import uuid

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import harness
from insertion import CASES, DUMP, quote, response
from step_log import parse_step, step_candidate

# The final case restores the minute removed in the preceding case.
CASES_IN_ORDER = ("fit", "detour", "volume", "transfer", "early", "heavy")
CARGO = "cargo test -j 1 --locked -p fwaste-verify --test paid_stop -- --nocapture --test-threads 1"


def digest(raw):
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def command_for(name):
    return ["python3", "-I", "-B", "tests/e2e/bd-239/insertion.py", name, "--require-lift", "--wire"]


def trial(name):
    report, status = quote(CASES[name], require_lift=True)
    if status != (7 if name == "early" else 0):
        raise ValueError(f"{name} changed feasibility")
    raw = (json.dumps(response(report, status), sort_keys=True, separators=(",", ":"), default=str) + "\n").encode()
    return raw


def registration():
    rows = []
    for name in (*CASES_IN_ORDER, "custody"):
        early = name == "early"
        rows.append(dict(bead="BD-239", step=name, exit_code=7 if early else 0,
                         command=CARGO if name == "custody" else shlex.join(command_for(name)),
                         verb=None if name == "custody" else "reference.paid-stop",
                         refusal_codes=["FWASTE-REF-815"] if early else [],
                         next_actions=[dict(kind="human", argv=[],
                                            why="Keep mandatory service and reschedule the lift.")] if early else []))
    return dict(id="e2e:bd-239", gate="GATE-ROUTE-01", milestone="M1", rung="KA",
                **{"class": "exit"}, timeout_secs=1950, argv=["bash", "tests/e2e/bd-239/run.sh"],
                inputs=["tests/e2e/bd-239/insertion.py", "registries/refusals.toml"], steps=rows)


def custody(reports):
    """Predict the *per-route* journal census from the original alternatives, including declines."""
    rows = []
    for case, report in zip(CASES_IN_ORDER, reports, strict=True):
        for index, route in enumerate(json.loads(report)["result"]["routes"]):
            if "code" in route:
                continue
            dumps = route["order"].count(DUMP)
            lifts = route["order"].count("lift")
            loads = [leg["ticket"]["net_ug"] for leg in route["legs"] if leg["stop"] == DUMP]
            rows.append(dict(case=case, route=index, placed_ug=route["disposed_ug"],
                             loads_ug=loads, debits=dumps, services=lifts, entries=1 + 2 * (lifts + dumps)))
    return json.dumps(dict(source=digest(b"".join(reports)), routes=rows),
                      separators=(",", ":"), sort_keys=True).encode()


def check(lines, run_id, native):
    if not run_id.strip():
        raise ValueError("missing paid-stop run ID")
    names = CASES_IN_ORDER + (("custody",) if native else ())
    seen, reports = [], []
    steps = registration()["steps"]
    for line in lines:
        if native and not step_candidate(line):
            continue  # cargo and libtest diagnostics
        if len(seen) == len(names):
            raise ValueError("extra paid-stop step")
        name = names[len(seen)]
        raw = line[line.index("{"):].strip() if native else line.strip()
        row = parse_step(raw, name)
        expected = steps[len(seen)].copy()
        expected.pop("verb")
        if name != "custody":
            reports.append(trial(name))
        expected.update(log="ADR-VER-04", gate="GATE-ROUTE-01", run_id=run_id,
                        envelope_digest=digest(custody(reports) if name == "custody" else reports[-1]))
        if row != expected:
            raise ValueError(f"wrong {name} step, command, outcome or envelope")
        seen.append(raw)
    if len(seen) != len(names):
        raise ValueError(f"missing step {names[len(seen)]}")
    return seen


def worker(stream, run_id):
    # RCH cannot write to the runner's private capture directory. Require the
    # original seven byte strings, in order, alongside the Rust transcript.
    lines, outputs = [], {}
    for line in stream:
        if line.startswith("BD239-OUTPUT"):
            tag, name, encoded = line.rstrip("\n").split(" ", 2)
            if (tag != "BD239-OUTPUT" or name in outputs or name not in (*CASES_IN_ORDER, "custody")
                    or not re.fullmatch(r"(?:[a-f0-9]{2})+", encoded)):
                raise ValueError("invalid or duplicate worker output")
            outputs[name] = bytes.fromhex(encoded)
        else:
            lines.append(line)
    seen = check(lines, run_id, native=True)
    if tuple(outputs) != (*CASES_IN_ORDER, "custody"):
        raise ValueError("expected all seven original worker outputs in order")
    for name, raw in zip(outputs, seen, strict=True):
        if not hmac.compare_digest(digest(outputs[name]), json.loads(raw)["envelope_digest"]):
            raise ValueError(f"substituted worker output for {name}")
    if "FWASTE_E2E_CAPTURE" in os.environ:
        directory = Path(os.environ["FWASTE_E2E_CAPTURE"])
        if not directory.is_absolute() or directory.is_symlink() or not directory.is_dir():
            raise ValueError("supply a private runner capture directory")
        for name, raw in zip(outputs, seen, strict=True):
            path = directory / hashlib.sha256(name.encode()).hexdigest()
            with os.fdopen(os.open(path, os.O_WRONLY | os.O_EXCL | os.O_CREAT, 0o600), "wb") as f:
                f.write(raw.encode() + b"\n" + outputs[name])
    return seen


def exercise(run_id):
    lines, reports = [], []
    for step in registration()["steps"][:-1]:
        name = step["step"]
        spec = SimpleNamespace(command=command_for(name), timeout=30, expect=step["exit_code"], gate="GATE-ROUTE-01",
                               bead="BD-239", step=name)
        capture = io.BytesIO()
        with redirect_stdout(io.StringIO()) as printed:
            status = harness.execute(spec, run_id, capture)
        line, _, report = capture.getvalue().partition(b"\n")
        if status or printed.getvalue() != line.decode() + "\n":
            raise ValueError(f"failed to exercise {name}")
        lines.append(line.decode())
        reports.append(report.decode())
    return check(lines, run_id, native=False), reports


def main():
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
        return
    if sys.argv[1:] == ["--check-native"]:
        lines = worker(sys.stdin, run_id)
    elif sys.argv[1:] in (["--reference-only"], ["--feed"]):
        lines, reports = exercise(run_id)
        if sys.argv[1] == "--feed":
            print(json.dumps(dict(lines=lines, reports=reports, steps=registration()["steps"])))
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
