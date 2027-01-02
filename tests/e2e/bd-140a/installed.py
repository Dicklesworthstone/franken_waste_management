"""BD-140a. Review the approved FY2025 table locally. Never log the facility rows."""
import csv
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent), str(HERE.parents[2] / "tools/decision_checks")]
import check
import harness
from step_log import capture_steps
import mi_capacity as mi

COMMAND = "python3 -I -B tests/e2e/bd-140a/installed.py"
GATE = "GATE-TWIN-01"
INPUTS = [
    "tests/e2e/bd-140a/run.sh", "tests/e2e/bd-140a/installed.py",
    "tests/e2e/bd-140a/check.py",
    "tests/e2e/harness.py", "tests/e2e/step_log.py",
    "tools/decision_checks/mi_capacity.py", "tools/decision_checks/mirror_wire.py",
    "registries/refusals.toml", "bin/fwaste-mirror",
    "retained/mi.rswl/rights.json", "retained/mi.rswl/known-from.txt", "retained/mi.rswl/table4.csv",
]
EARLY = "2026-03-10T23:59:59Z"


def steps(known):
    def row(name, code=None, remedy=None):
        return dict(bead="BD-140a", step=name, verb="mirror.twin-parse-mi" if code else None,
                    command=f"{COMMAND} {name} --known-from {known}",
                    exit_code={None: 0, 208: 3, 257: 4, 231: 4}[code],
                    refusal_codes=[] if code is None else [f"FWASTE-REF-{code}"],
                    next_actions=[] if remedy is None else [remedy])

    yield row("table")
    yield row("reordered")
    yield row("backdated", 208, dict(kind="human", argv=[], why="replay as known at the cut"))
    yield row("changed", 257, check.REPAIR)
    yield row("stale", 231, dict(kind="cmd", argv=["fwaste", "source", "status", "mi.rswl"],
                                 why="`fwaste source status <src>`"))
    yield row("recover")


def registration():
    return dict(id="e2e:bd-140a", gate=GATE, milestone="M1", rung="ST", **{"class": "cap"},
                argv=["bash", INPUTS[0], "--registered"], inputs=INPUTS,
                timeout_secs=420, steps=list(steps("<known-from>")))


def control(original, name):
    # The state pin covers every cell including each facility's own
    # projection. Change that column without changing either volume total.
    rows = list(csv.reader(io.StringIO(original.decode(), newline=""), strict=True))
    rows = [row for row in rows if row]
    if name == "changed":
        rows[1][3] = str(int(rows[1][3].replace(",", "")) + 1)
    elif name == "reordered":
        rows[1:-1] = reversed(rows[1:-1])
    else:
        return original
    out = io.StringIO(newline="")
    csv.writer(out, lineterminator="\n").writerows(rows)
    modified = out.getvalue().encode()
    same = mi.read_table(modified)["rows_sha256"] == mi.ROWS
    if modified == original or same != (name == "reordered"):
        raise ValueError("ineffective table control")
    return modified


def source():
    data = sys.stdin.buffer.read(mi.wire.LIMIT + 1)
    if sha256(data).hexdigest() != os.environ["FWASTE_MI_SHA256"]:
        raise ValueError("changed table input")
    mi.review(data)
    return data


def check_refusal(selected, raw, stamp):
    # Compare the entire denial, including its diagnostic text. No arbitrary
    # evidence string from a child can reach a retained capture.
    name = selected["step"]
    verb = selected["verb"]
    if name == "stale":
        expected = check.stale(verb, "mi.rswl", mi.PUBLISHED, "2026-03-13", 1, stamp)
    elif name == "backdated":
        expected = check.refusal(verb, 208, "mi.rswl cannot be known before its 2026-03-11 release",
                                 status=3, action=selected["next_actions"][0], clock=EARLY)
    elif name == "changed":
        expected = check.refusal(verb, 257, "Michigan Table 4 differs from the reviewed facility rows", clock=stamp)
    else:
        raise ValueError("unexpected state refusal")
    if (raw != mi.canonical(expected) + b"\n" or expected["exit"] != selected["exit_code"]
            or expected["next_actions"] != selected["next_actions"]
            or [r["code"] for r in expected["refusals"]] != selected["refusal_codes"]):
        raise ValueError("unexpected denial")


def probe(name, known):
    selected = next(row for row in steps(known) if row["step"] == name)
    binary = Path(os.environ["FWASTE_MIRROR"])
    if not binary.is_absolute() or binary.is_symlink() or not binary.is_file():
        raise ValueError("missing installed mirror")
    data = control(source(), name)
    stamp = EARLY if name == "backdated" else known
    args = [str(binary), "twin-parse-mi", "--mi-table", "/dev/stdin", "--fiscal-year", "2025",
            "--rows-sha256", mi.ROWS, "--source-snapshot", mi.RELEASE,
            "--valid-from", mi.PUBLISHED, "--known-from", stamp]
    if name == "stale":
        args.extend(["--as-of", "2026-03-13", "--max-age-days", "1"])
    result = subprocess.run(args, input=data, capture_output=True, timeout=45)
    if result.returncode != selected["exit_code"] or result.stderr:
        raise ValueError("unexpected mirror status")
    if result.returncode:
        check_refusal(selected, result.stdout, stamp)
        sys.stdout.buffer.write(result.stdout)
    else:
        # The entire stdout including the original input digest, both clocks,
        # sorted rows and no-claim flags must match before projecting it.
        summary = mi.review(data, report=result.stdout, known_from=known)
        for field in ("input_sha256", "report_sha256"):
            summary.pop(field)
        sys.stdout.buffer.write(mi.canonical(summary) + b"\n")
    return result.returncode


def registered():
    known = os.environ["FWASTE_MI_KNOWN_FROM"]
    run = os.environ["FWASTE_E2E_RUN_ID"]
    data = source()
    outputs, lines = {}, []
    for row in steps(known):
        name = row["step"]
        row.pop("verb")
        start = time.monotonic_ns()
        code, raw, err, expired = harness.run(shlex.split(row["command"]), 60, input_bytes=data)
        elapsed = (time.monotonic_ns() - start) // 1_000_000
        if expired or err or code != row["exit_code"]:
            raise ValueError("state control failed")
        row.update(log="ADR-VER-04", gate=GATE, run_id=run, duration_ms=elapsed,
                   envelope_digest="sha256:" + sha256(raw).hexdigest())
        lines.append(mi.canonical(row).decode())
        outputs[name] = raw
    if outputs["table"] != outputs["reordered"] or outputs["recover"] != outputs["table"]:
        raise ValueError("table recovery differs")
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--registration"]:
            print(json.dumps(registration(), indent=2))
        elif sys.argv[1:] == ["--registered"]:
            registered()
        elif len(sys.argv) == 4 and sys.argv[2] == "--known-from" and sys.argv[3] == os.environ["FWASTE_MI_KNOWN_FROM"]:
            sys.exit(probe(sys.argv[1], sys.argv[3]))
        else:
            sys.exit(2)
    except (ValueError, KeyError, TypeError, OSError, IndexError, StopIteration, csv.Error,
            RecursionError, subprocess.SubprocessError):
        print("BD-140a failed. Restore the approved release, observation time and installed mirror.",
              file=sys.stderr)
        sys.exit(8)
