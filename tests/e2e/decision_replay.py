"""ADR-VER-04 transcript and negative control for the offline decision references."""
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import uuid

ROOT = Path(__file__).resolve().parents[2]
CASES = {
    "BD-230": ("GATE-TWIN-01", "bootstrap", "5cb78c14eedf571b971cb5c17bea223f1c7a6572384d3e052d8b064866f1fac1"),
    "BD-231": ("GATE-TWIN-06", "texas", "b449ca542a61165d788daf84c3a92d381eb77983e48f14d0dcf7b2fa112bb704"),
}


def distinct(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate field in step log")
    return fields


def command(case, expected):
    return [sys.executable, "-I", "-B", "tools/decision_checks/check.py", case,
            "--expected-sha256", expected]


def check_step(raw, bead, run, step, code):
    gate, case, pin = CASES[bead]
    if not run.strip() or len(raw.splitlines()) != 1:
        raise ValueError("expected one step with a nonblank run ID")
    try:
        event = json.loads(raw, object_pairs_hook=distinct)
    except json.JSONDecodeError as exc:
        raise ValueError(f"malformed {step} log at column {exc.colno}") from exc
    if not isinstance(event, dict):
        raise ValueError("invalid step log")
    duration = event.pop("duration_ms", None)
    if type(duration) is not int or not 0 <= duration < 2**64 or type(event.get("exit_code")) is not int:
        raise ValueError("invalid duration or exit code")
    codes, actions, digest = [], [], pin
    if code == 8:
        codes = ["FWASTE-REF-530"]
        actions = [{"kind": "cmd", "argv": ["fwaste-verify", "bundle"],
                    "why": "Quarantine the run and check the original bundle."}]
        refusal = {"case": case, "observed_sha256": pin,
                   "refusals": [{"code": codes[0]}], "next_actions": actions}
        digest = hashlib.sha256((json.dumps(refusal) + "\n").encode()).hexdigest()
    expected = {"log": "ADR-VER-04", "gate": gate, "bead": bead, "run_id": run, "step": step,
                "command": shlex.join(command(case, pin if code == 0 else "0" * 64)),
                "exit_code": code, "envelope_digest": "sha256:" + digest,
                "refusal_codes": codes, "next_actions": actions}
    if event != expected:
        fields = sorted(k for k in event.keys() | expected.keys()
                        if k not in expected or event.get(k) != expected[k])
        raise ValueError(f"unexpected {step} fields {fields}")


def replay(bead):
    gate, case, pin = CASES[bead]
    run = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    for step, code in [("reproduce", 0), ("wrong-digest", 8), ("recover", 0)]:
        expected = pin if code == 0 else "0" * 64
        args = [sys.executable, "-I", "tests/e2e/harness.py", "step", "--gate", gate, "--bead", bead,
                "--run-id", run, "--step", step, "--expect", str(code), "--timeout", "15", "--",
                *command(case, expected)]
        proc = subprocess.run(args, cwd=ROOT, text=True, stdout=subprocess.PIPE, timeout=25, check=False)
        if proc.returncode:
            print(proc.stdout, end="", file=sys.stderr)
            return proc.returncode
        try:
            check_step(proc.stdout, bead, run, step, code)
        except ValueError as exc:
            print(f"Invalid {bead} transcript at {step}. {exc}", file=sys.stderr)
            return 8
        print(proc.stdout, end="", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(replay(sys.argv[1]))
