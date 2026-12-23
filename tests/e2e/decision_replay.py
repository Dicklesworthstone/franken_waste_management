"""ADR-VER-04 transcript and negative control for the offline decision references."""
import hashlib
import json
import os
import shlex
import subprocess
import sys
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from step_log import parse_step

ROOT = Path(__file__).resolve().parents[2]
PROFILE = ("--profile", "tests/e2e/gate-decide-01-m0-arm/e124.json")
POINT_REFUSAL = "ffd191cbb571af6ae965b3bd829d033e6f8548bc5bd08bede9ed93adb62eb01f"
CASES = {
    "BD-001": ("GATE-DATA-02", "site", "b46087873d30acd797ccf73b8ccbd5f770c11e15b6fcb5a3b5c1d5e0c2803f5c",
               "--facility-id", "1000046", "--facility-id", "1000090", "--facility-id", "1002475",
               "--facility-id", "1004882", "--facility-id", "1005894", "--facility-id", "1006899",
               "--check-frs", "--threshold-st", "5000000", "--as-of", "2026-12-01T05:48:39Z"),
    "BD-041": ("GATE-TWIN-07", "texas-source", "6dc69c6980c5e0e62e182f77d81d87607240c0f195a722147e61f4e20d00cb73"),
    "BD-043": ("GATE-DATA-03", "california-source", "bb403ebabb0c3c9a5174c3d3194329eec60feb962cf42cd5f12910cb012e224c"),
    "BD-044": ("GATE-TWIN-06", "contradictions", "10f2ff5dc5313f33400e44f99653f359094fbcdfe7984c00b171f8b59ea66c2e"),
    "BD-046": ("GATE-TWIN-02", "california-owners", "8239cd65b4c63d4790d082bd7ff60f151d7ac23eddfc628b6a8f039166cda52c"),
    "BD-204": ("GATE-TWIN-07", "site", "8ae3e3a425ce0ee7ebadcfcfc8496420f712563bd51dce4dd47d382d1ba159a1",
               "--facility-id", "1000090", "--facility-id", "1000046", "--facility-id", "1006899",
               "--threshold-st", "5000000", "--as-of", "2026-12-01T05:46:55Z"),
    "BD-230": ("GATE-TWIN-01", "bootstrap", "5cb78c14eedf571b971cb5c17bea223f1c7a6572384d3e052d8b064866f1fac1"),
    "BD-231": ("GATE-TWIN-06", "texas", "b449ca542a61165d788daf84c3a92d381eb77983e48f14d0dcf7b2fa112bb704"),
    "BD-235": ("GATE-DECIDE-01", "measurement", "a5496d5e50bce39b4384f193e8384e87f51b8dfe1c77f0ce7bb4d874389302bc",
               *PROFILE, "--reading-years", "14", "--error-years", "1"),
    "BD-236": ("GATE-MEASURE-01", "measurement", "be43e8715570d17d9e227d495d6af5cd1d7e28b0442b4d3eddafdad03bed6580",
               *PROFILE, "--measurements", "tests/e2e/bd-236/instruments.json"),
}


# Same 191 state cards as the standalone comparisons. The five-million-ton
# split includes eight federal-only, two state-only and sixteen density-sensitive answers.
PAIR = ("--facility-id", "1000090", "--facility-id", "1000046", "--as-of")
PAIR_DIGEST = "af818f1cb8508cf87d156df967fa10ae5516551fa51f0811f06c34ab8a6efad9"
LOOKUPS = {
    "all-reporters": ("40f42e75f82ae70bc408a796ce2c37100b9052d5637e604acb22992803d995ff", "--all-sites"),
    "grand-prairie-alias": ("f899d6484af869b95d54df20cf8488076822a1d343aa389b8fc81d9006115eb0",
                            "--name", "Meyers Road Landfill"),
    "badlands-near": ("5435dfe6cde2893b9f1c4315c718d6c09444a5485d2e30e828117b04ae050d0b",
                      "--near", "33.9541", "-117.1168", "1000"),
    "shared-permit": ("f0cc31b671a4cfecdcbf924f82ea5aece86b5ae3e01c2f3adf32d89312438bed", "--lmop-id", "1465"),
    "mixed-dates-negative-outside": ("cdc5d0682add82509aae81579f2fc904c9d0de99c8514ff847739678b1a2c29a",
                                     "--facility-id", "1004010", "--facility-id", "1007276",
                                     "--facility-id", "1007615"),
    "before-state-capture": (PAIR_DIGEST, *PAIR, "2026-12-01T05:46:54Z"),
    "at-state-capture": (PAIR_DIGEST, *PAIR, "2026-12-01T05:46:55Z"),
}


def decision_python():
    """Apply the requested macOS scheduling policy to the timed child itself."""
    # A busy Mac can deschedule a nested interpreter for more than the entire
    # 100 ms budget. Keep the deadline and the single attempt. The prefix is
    # part of the logged command, including when checking a saved transcript.
    prefix = []
    if sys.platform == "darwin" and os.environ.get("FWASTE_REPLAY_TASKPOLICY") == "1":
        prefix = ["/usr/sbin/taskpolicy", "-a"]
    return [*prefix, sys.executable, "-I", "-B"]


def command(case, expected, *options):
    return [*decision_python(), "tools/decision_checks/check.py", case, *options,
            "--expected-sha256", expected]


def step_command(bead, code, step):
    if bead == "BD-204" and step in LOOKUPS:
        pin, *options = LOOKUPS[step]
        return command("national", pin, "--compare-states", "--threshold-st", "5000000", *options)
    _, case, pin, *options = CASES[bead]
    if bead == "BD-001" and code == 5:
        return command(case, pin, *options[:-1], "2026-12-01T05:48:38Z")
    if bead == "BD-204" and code == 3:
        return command(case, POINT_REFUSAL, *options, "--point")
    return command(case, pin if code == 0 else "0" * 64, *options)


def check_step(raw, bead, run, step, code):
    gate, case, pin, *_ = CASES[bead]
    if not run.strip():
        raise ValueError("expected a nonblank run ID")
    event = parse_step(raw, step)
    codes, actions, digest = [], [], pin
    if bead == "BD-204" and step in LOOKUPS:
        if step == "before-state-capture":
            if code != 5:
                raise ValueError("expected missing state evidence")
            codes = ["FWASTE-REF-253"]
            actions = [{"kind": "human", "argv": [],
                        "why": "Use a snapshot available at the requested cut or replay the later comparison."}]
            refusal = {"case": "national", "refusals": [{"code": codes[0],
                        "why": "incomplete ownership evidence at this cut"}], "next_actions": actions}
            digest = hashlib.sha256((json.dumps(refusal) + "\n").encode()).hexdigest()
        else:
            if code != 0:
                raise ValueError("expected successful state lookup")
            digest = LOOKUPS[step][0]
    elif bead == "BD-204" and code == 3:
        codes = ["FWASTE-REF-230"]
        actions = [{"kind": "human", "argv": [], "why": "Omit --point and compare the dated source members."}]
        digest = POINT_REFUSAL
    elif bead == "BD-001" and code == 5:
        codes = ["FWASTE-REF-253"]
        actions = [{"kind": "human", "argv": [],
                    "why": "Use --as-of 2026-12-01T05:48:39Z or later, or omit the FRS comparison."}]
        refusal = {"case": case, "refusals": [{"code": codes[0], "why": "ECHO registry evidence was not yet available"}],
                   "next_actions": actions}
        digest = hashlib.sha256((json.dumps(refusal) + "\n").encode()).hexdigest()
    elif code == 8:
        codes = ["FWASTE-REF-530"]
        actions = [{"kind": "cmd", "argv": ["fwaste-verify", "bundle"],
                    "why": "Quarantine the run and check the original bundle."}]
        refusal = {"case": case, "observed_sha256": pin,
                   "refusals": [{"code": codes[0]}], "next_actions": actions}
        digest = hashlib.sha256((json.dumps(refusal) + "\n").encode()).hexdigest()
    expected = {"log": "ADR-VER-04", "gate": gate, "bead": bead, "run_id": run, "step": step,
                "command": shlex.join(step_command(bead, code, step)),
                "exit_code": code, "envelope_digest": "sha256:" + digest,
                "refusal_codes": codes, "next_actions": actions}
    if event != expected:
        fields = sorted(k for k in event.keys() | expected.keys()
                        if k not in expected or event.get(k) != expected[k])
        message = f"unexpected {step} fields {fields}"
        if "refusal_codes" in fields:
            # Two different refusals can share an exit code. Give the operator
            # the observed reason, without copying a command from a bad log.
            observed = json.dumps(event.get("refusal_codes"))[:180]
            message += f". Expected refusals {codes}, received {observed}"
            actions = event.get("next_actions")
            if isinstance(actions, list) and actions and isinstance(actions[0], dict):
                why = actions[0].get("why")
                if isinstance(why, str) and why:
                    message += f". Reported next action {json.dumps(why[:360])}"
        raise ValueError(message)


def replay(bead):
    gate = CASES[bead][0]
    run = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    steps = [("reproduce", 0), ("wrong-digest", 8), ("recover", 0)]
    # The ECHO release includes nearly eight million CSV records.
    deadline = 75 if bead == "BD-001" else 15
    if bead == "BD-001":
        steps.insert(1, ("before-capture", 5))
    if bead == "BD-204":
        steps.insert(1, ("refuse-point", 3))
        steps.extend((name, 5 if name == "before-state-capture" else 0) for name in LOOKUPS)
    for step, code in steps:
        args = [sys.executable, "-I", "tests/e2e/harness.py", "step", "--gate", gate, "--bead", bead,
                "--run-id", run, "--step", step, "--expect", str(code), "--timeout", str(deadline), "--",
                *step_command(bead, code, step)]
        proc = subprocess.run(args, cwd=ROOT, text=True, stdout=subprocess.PIPE, timeout=deadline + 10, check=False)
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
