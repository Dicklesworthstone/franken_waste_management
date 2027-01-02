"""Run the installed F3 consumer and keep its original responses in order."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import native
import f3
import harness
from step_log import capture_steps

GATE = "GATE-TWIN-01"
MIRROR = "fwaste-mirror twin-f3-eval --markets /dev/stdin"
MARKETS = "tests/e2e/bd-227/markets.json"
# SHA-256 of the independent plain comparison, including the optional exact tail and final LF.
PIN = "b4e0f454ca71b6fbc1b4125548c1bf89309fb2f5cd37e5613079caaf1263a6d0"
CHECK = ["python3", "-I", "-B", "tools/decision_checks/diagnostic.py", "f3", "--markets", MARKETS,
         "--report", "-", "--exact-tail", "--wire", "--expected-sha256", PIN]
INPUTS = [
    "tests/e2e/bd-227/run.sh", "tests/e2e/bd-227/registered.py", "tests/e2e/bd-227/native.py",
    MARKETS, "tests/e2e/bd-227/mirror.json", "tests/e2e/harness.py", "tests/e2e/step_log.py",
    "registries/refusals.toml", "tools/decision_checks/diagnostic.py", "tools/decision_checks/f3.py",
    "tools/decision_checks/mirror_wire.py", "tools/decision_checks/bootstrap.py",
    "tools/decision_checks/bootstrap_reference.py", "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py", "tools/week1_capture/ghgrp.py",
    "tools/week1_capture/payload.py", "tools/week1_capture/warcread.py", "bin/fwaste-mirror",
]


def expected(name, *, compare=False, usage=False):
    fault = name == "altered-bound"
    row = dict(bead="BD-227", step=name, exit_code=8 if fault else 2 if usage else 0,
               command=shlex.join(CHECK) if compare else MIRROR,
               verb="reference.f3" if compare else "mirror.twin-f3-eval",
               refusal_codes=["FWASTE-REF-531"] if fault else [], next_actions=[])
    if usage or fault:
        remedy = ("Run fwaste-mirror twin-f3-eval on the original markets and compare the complete output."
                  if fault else "Run fwaste-mirror help to check flags and subcommands.")
        row["next_actions"] = [dict(kind="human", argv=[], why=remedy)]
    if usage:
        row["usage_error"] = True
    return row


def registration():
    source = f3.wire.parse((HERE / "markets.json").read_bytes())
    steps = [expected(f"order-{n:03}") for n in range(1, 227)]
    for name, _ in native.boundaries(source):
        steps.extend([expected(name), expected(name + "-reverse")])
    steps.extend(expected(f"invalid-{n}", usage=True) for n in range(1, 8))
    steps.append(expected("restore-roster"))
    steps.extend(expected(name, compare=True) for name in ("compare", "altered-bound", "recover"))
    return dict(id="e2e:bd-227", gate=GATE, milestone="M1", rung="ST", **{"class": "cap"},
                timeout_secs=780, argv=["bash", "tests/e2e/bd-227/run.sh", "--registered"],
                inputs=INPUTS, steps=steps)


def collect(steps, exercise):
    """Record responses from one installed F3 exercise in its declared order."""
    mirror = Path(os.environ["FWASTE_MIRROR"])
    if not mirror.is_absolute() or mirror.is_symlink() or not mirror.is_file() or not os.access(mirror, os.X_OK):
        raise ValueError("select the installed mirror by its absolute path")
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    lines, outputs = [], {}

    def record(name, raw, duration):
        if name in outputs or len(lines) >= len(steps) or steps[len(lines)]["step"] != name:
            raise ValueError(f"unexpected step {len(lines) + 1} ({name})")
        row = steps[len(lines)].copy()
        verb = row.pop("verb")
        row.pop("usage_error", None)
        env = f3.wire.parse(raw)
        codes, actions = harness.evidence(env)
        if (env["verb"] != verb or harness.status_error(env, row["exit_code"], codes)
                or row["refusal_codes"] != codes or row["next_actions"] != actions):
            raise ValueError(f"unexpected response at {name}")
        row.update(log="ADR-VER-04", gate=GATE, run_id=run_id, duration_ms=duration,
                   envelope_digest="sha256:" + sha256(raw).hexdigest())
        lines.append(f3.canonical(row).decode())
        outputs[name] = raw

    exercise(str(mirror), record, outputs)
    if len(lines) != len(steps) or outputs["compare"] != outputs["recover"]:
        raise ValueError("incomplete replay or changed diagnostic after recovery")
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


def verify(command, original, altered, fault, record):
    if original == altered:
        raise ValueError(f"missing the change for {fault}")
    for name, raw, status in (("compare", original, 0), (fault, altered, 8), ("recover", original, 0)):
        start = time.monotonic_ns()
        code, out, _, timeout = harness.run(command, 35, input_bytes=raw)
        duration = (time.monotonic_ns() - start) // 1_000_000
        if timeout or code != status:
            raise ValueError(f"{name} returned {code}, expected {status}")
        record(name, out, duration)


def run():
    def exercise(mirror, record, outputs):
        native.run(mirror, observe=record)
        original = outputs["restore-roster"]
        altered = original.replace(b'"wrong_robust_ub95":"0.0517"', b'"wrong_robust_ub95":"0.0500"')
        verify(CHECK, original, altered, "altered-bound", record)

    collect(registration()["steps"], exercise)


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            run()
        except (ValueError, OSError, KeyError, TypeError, AttributeError, IndexError, RecursionError) as error:
            print(f"BD-227: {error}. Check the approved roster and installed mirror and retry.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --registration or --registered")
