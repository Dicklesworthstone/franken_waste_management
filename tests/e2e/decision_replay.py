"""ADR-VER-04 transcript and negative control for the offline decision references."""
import json
import os
from pathlib import Path
import subprocess
import sys
import uuid

ROOT = Path(__file__).resolve().parents[2]
CASES = {
    "BD-230": ("GATE-TWIN-01", "bootstrap", "5cb78c14eedf571b971cb5c17bea223f1c7a6572384d3e052d8b064866f1fac1"),
    "BD-231": ("GATE-TWIN-06", "texas", "b449ca542a61165d788daf84c3a92d381eb77983e48f14d0dcf7b2fa112bb704"),
}


def replay(bead):
    gate, case, pin = CASES[bead]
    run = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    for step, code in [("reproduce", 0), ("wrong-digest", 8), ("recover", 0)]:
        expected = pin if code == 0 else "0" * 64
        args = [sys.executable, "-I", "tests/e2e/harness.py", "step", "--gate", gate, "--bead", bead,
                "--run-id", run, "--step", step, "--expect", str(code), "--timeout", "15", "--",
                sys.executable, "-I", "-B", "tools/decision_checks/check.py", case,
                "--expected-sha256", expected]
        proc = subprocess.run(args, cwd=ROOT, text=True, stdout=subprocess.PIPE, timeout=25, check=False)
        print(proc.stdout, end="", flush=True)
        if proc.returncode:
            return proc.returncode
        try:
            event = json.loads(proc.stdout)
        except json.JSONDecodeError as exc:
            raise ValueError(f"{step} produced no single ADR-VER-04 record") from exc
        if (event["log"], event["gate"], event["bead"], event["run_id"], event["step"],
                event["exit_code"]) != ("ADR-VER-04", gate, bead, run, step, code):
            raise ValueError(f"unexpected step identity at {step}")
        if code == 0:
            if event["envelope_digest"] != "sha256:" + pin or event["refusal_codes"] or event["next_actions"]:
                raise ValueError(f"unsuccessful replay at {step}")
        elif (event["refusal_codes"] != ["FWASTE-REF-530"] or len(event["next_actions"]) != 1
              or event["next_actions"][0].get("kind") != "cmd"
              or event["next_actions"][0].get("argv") != ["fwaste-verify", "bundle"]):
            raise ValueError("missing digest refusal or recovery action")
    return 0


if __name__ == "__main__":
    sys.exit(replay(sys.argv[1]))
