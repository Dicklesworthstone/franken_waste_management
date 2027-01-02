"""Propose or run the fixed BD-230 controls. The verifier checks the original replies."""
from contextlib import redirect_stdout
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import shlex
import sys
from types import SimpleNamespace
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness
from decision_replay import CASES
from step_log import capture_steps, parse_step

GATE, CASE, PIN = CASES["BD-230"]
INPUTS = ["tools/decision_checks/bootstrap.py", "tools/decision_checks/bootstrap_reference.py",
          "tools/decision_checks/diagnostic.py", "tools/decision_checks/e124.py",
          "tools/decision_checks/measurement.py", "registries/refusals.toml",
          "tests/e2e/decision_replay.py", "tests/e2e/harness.py", "tests/e2e/step_log.py",
          "tests/e2e/bd-230/replay.py", "tests/e2e/bd-230/run.sh"]


def command(step):
    return ["python3", "-I", "-B", "tools/decision_checks/diagnostic.py", CASE, "--wire",
            "--expected-sha256", "0" * 64 if step == "wrong-digest" else PIN]


def registration():
    steps = []
    for name in ("reproduce", "wrong-digest", "recover"):
        wrong = name == "wrong-digest"
        steps.append(dict(bead="BD-230", step=name, command=shlex.join(command(name)),
                          verb="reference.bootstrap", exit_code=8 if wrong else 0,
                          refusal_codes=["FWASTE-REF-530"] if wrong else [],
                          next_actions=[dict(kind="cmd", argv=["fwaste-verify", "bundle"],
                                             why="Quarantine the run and check the original bundle.")] if wrong else []))
    return dict(id="e2e:bd-230", gate=GATE, milestone="M1", rung="ST", **{"class": "cap"},
                timeout_secs=95, argv=["bash", "tests/e2e/bd-230/run.sh", "--registered"],
                inputs=INPUTS, steps=steps)


def replay():
    run = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    lines, outputs = [], {}
    for row in registration()["steps"]:
        step = row["step"]
        spec = SimpleNamespace(command=command(step), gate=GATE, bead=row["bead"], step=step,
                               expect=row["exit_code"], timeout=15)
        captured = io.BytesIO()
        with redirect_stdout(io.StringIO()) as printed:
            status = harness.execute(spec, run, captured)
        line, _, reply = captured.getvalue().partition(b"\n")
        if status or printed.getvalue().encode() != line + b"\n":
            raise ValueError(f"failed {step}")
        observed = parse_step(line, step)
        verb = row.pop("verb")
        expected = dict(row, gate=GATE, run_id=run, log="ADR-VER-04",
                        envelope_digest="sha256:" + sha256(reply).hexdigest())
        env = json.loads(reply)
        if observed != expected or env["verb"] != verb or env["result"]["observed_sha256"] != PIN:
            raise ValueError(f"unexpected {step} outcome")
        if row["exit_code"] == 0:
            raw = dict(case=CASE, diagnostic_only=True, result=env["result"]["result"])
            if sha256((json.dumps(raw, sort_keys=True) + "\n").encode()).hexdigest() != PIN:
                raise ValueError(f"changed {step} calculation")
        lines.append(line.decode())
        outputs[step] = reply
    if outputs["reproduce"] != outputs["recover"]:
        raise ValueError("restored calculation differs")
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            replay()
        except (OSError, ValueError, KeyError, TypeError) as error:
            print(f"BD-230: {error}. Keep the 200 draws. Recheck the inputs and repeat the full comparison.",
                  file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("use run.sh --registration or run.sh --registered")
