"""BD-022. Run the built verifier and relay only complete, checked captures."""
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

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness
from step_log import distinct, integer, parse_step, step_candidate

GATE = "GATE-VERIFY-02"
PREFIX = "BD022-CAPTURE "
CASES = (
    ("planted", ".beads/issues", None, 8),
    ("partial", "partial", "approved", 8),
    ("unapproved", "unapproved", "approved", 8),
    ("split", "split", "split", 8),
    ("missing-plan", "complete", "partial", 8),
    ("complete", "complete", "approved", 0),
    ("reversed", "reversed", "approved", 0),
)


def registration():
    steps = []
    next_action = dict(kind="cmd", argv=["fwaste-verify", "beads", "audit"], why="`fwaste-verify beads audit`")
    for name, tracker, plans, code in CASES:
        argv = ["fwaste-verify", "beads", "audit", tracker + ".jsonl", "--root", ".",
                "--records", "records", "--trust", "trust.json"]
        if plans:
            argv.extend(["--plans", plans + ".json"])
        steps.append(dict(bead="BD-022", step=name, command=shlex.join(argv), verb="verify.beads.audit",
                          exit_code=code, refusal_codes=["FWASTE-REF-537"] if code else [],
                          next_actions=[next_action] if code else []))
    return dict(id="e2e:bd-022", gate=GATE, milestone="M0", rung="FI", **{"class": "exit"},
                timeout_secs=1950, argv=["bash", "tests/e2e/gate-verify-02/bd-022.sh"],
                inputs=["registries/gates.toml", "registries/refusals.toml", "registries/ka.toml"],
                steps=steps)


def exercise(run):
    steps = registration()["steps"]
    captures = {}
    output = io.StringIO()
    with redirect_stdout(output):
        for row in steps:
            name = row["step"]
            spec = SimpleNamespace(command=shlex.split(row["command"]), timeout=30, expect=row["exit_code"],
                                   gate=GATE, bead=row["bead"], step=name)
            saved = io.BytesIO()
            if harness.execute(spec, run, saved):
                raise ValueError(f"failed {name} audit")
            captures[name] = saved.getvalue().decode()
    return dict(steps=steps, log=output.getvalue(), captures=captures)


QUAL = "GATE-SUB-QUAL-01"
SAFE = "GATE-SUB-SAFE-01"
DIGEST = re.compile(r"sha256:[0-9a-f]{64}")


def selected(report):
    """The test export has exactly one closed task and two distinct approved checks."""
    if (report["kind"] != "report" or report["report"] != "beads_audit"
            or report["plans_checked"] is not True or report["unsupported"] != []
            or report["awaiting_gate_record"] != [] or len(report["closures"]) != 1
            or any(type(report[k]) is not int or report[k] != 1 for k in ("beads", "closed", "standing"))):
        raise ValueError("expected one selected closure with no pending checks")
    task = report["closures"][0]
    if (task["id"] != "task" or task["plan_id"] != "BD-009" or task["standing"] != "record"
            or not re.fullmatch(r"[0-9a-f]{40}(?:[0-9a-f]{24})?", task["checkout"])
            or not DIGEST.fullmatch(task["closure"]) or not task["toolchain"].strip()):
        raise ValueError("expected the selected BD-009 build")
    records = task["records"]
    if ([r["check"] for r in records] != [QUAL, SAFE]
            or not all(DIGEST.fullmatch(r["record"]) for r in records)
            or records[0]["record"] == records[1]["record"]):
        raise ValueError("expected both distinct substrate gate records")


def refusal(name, env):
    # Each negative test must fail for the planted reason. The exit and
    # refusal code alone are the same for all five cases.
    error = env["refusals"][0]
    evidence = error["evidence"]
    if (env["result"] is not None or type(error["exit"]) is not int or error["exit"] != 8
            or not isinstance(evidence, list) or not evidence
            or not all(isinstance(s, str) and s.strip() for s in evidence)):
        raise ValueError(f"missing or conflicting refusal evidence for {name}")
    reason = "\n".join(evidence)
    if name != "planted" and (len(evidence) != 1 or not reason.startswith("task BD-009:")):
        raise ValueError(f"wrong task for {name}")
    required = {
        "planted": ["pass_self_verified", "cites no gate_record", "e2e.jsonl does not match"],
        "partial": [f"no passing record is cited for {SAFE}"],
        "unapproved": [SAFE, "differs from the approved plan"],
        "split": [f"no passing record is cited for {gate}" for gate in (QUAL, SAFE)],
        "missing-plan": ["approved plans do not match", "Missing", SAFE],
    }
    if any(phrase not in reason for phrase in required[name]):
        raise ValueError(f"wrong diagnosis for {name}")
    if name == "split" and len(set(re.findall(r"closure (sha256:[0-9a-f]{64})", reason))) != 2:
        raise ValueError("expected two different dependency locks")


def checked(packet, run):
    steps = registration()["steps"]
    names = [step["step"] for step in steps]
    lines = packet["log"].splitlines()
    captures = packet["captures"]
    if (not run.strip() or packet["steps"] != steps or len(lines) != len(names)
            or set(captures) != set(names)):
        raise ValueError("expected the full registered audit")
    complete = None
    for line, row in zip(lines, steps, strict=True):
        name = row["step"]
        saved, _, raw = captures[name].partition("\n")
        if line != saved or not raw:
            raise ValueError(f"wrong capture for {name}")
        expected = dict(row, log="ADR-VER-04", gate=GATE, run_id=run)
        verb = expected.pop("verb")
        step = parse_step(line, name)
        digest = "sha256:" + hashlib.sha256(raw.encode()).hexdigest()
        if not hmac.compare_digest(step.pop("envelope_digest"), digest) or step != expected:
            raise ValueError(f"wrong {name} log or digest")
        env = json.loads(raw, object_pairs_hook=distinct, parse_int=integer)
        if (env["fmt"] != "FMT-ENV-1" or env["verb"] != verb or type(env["exit"]) is not int
                or env["exit"] != row["exit_code"] or env["ok"] is not (env["exit"] == 0)
                or [r["code"] for r in env["refusals"]] != row["refusal_codes"]
                or [r["next"] for r in env["refusals"]] != row["next_actions"]
                or env["next_actions"] != row["next_actions"]):
            raise ValueError(f"unexpected response for {name}")
        if env["exit"]:
            refusal(name, env)
        else:
            selected(env["result"])
            if complete is not None and env["result"] != complete:
                raise ValueError("reordered citations changed the selected build or records")
            complete = env["result"]
    return lines


def relay(stream, run):
    packet = None
    for line in stream:
        if line.startswith(PREFIX) and packet is None:
            packet = json.loads(line[len(PREFIX):], object_pairs_hook=distinct, parse_int=integer)
        elif "BD022-CAPTURE" in line or step_candidate(line):
            raise ValueError("unexpected output outside the audit capture")
    if packet is None:
        raise ValueError("missing worker capture")
    lines = checked(packet, run)
    if "FWASTE_E2E_CAPTURE" in os.environ:
        folder = Path(os.environ["FWASTE_E2E_CAPTURE"])
        if not folder.is_absolute() or folder.is_symlink() or not folder.is_dir():
            raise ValueError("missing runner capture directory")
        for name, raw in packet["captures"].items():
            dest = folder / hashlib.sha256(name.encode()).hexdigest()
            with os.fdopen(os.open(dest, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as saved:
                saved.write(raw.encode())
    return lines


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--registration"]:
            print(json.dumps(registration(), indent=2))
        elif sys.argv[1:] == ["--exercise"]:
            sys.path.insert(0, str(Path(__file__).resolve().parent))
            from test_audit import challenge

            run_id = os.environ["FWASTE_E2E_RUN_ID"]
            result = exercise(run_id)
            challenge(result, run_id, checked)
            print(json.dumps(result, separators=(",", ":")))
        elif sys.argv[1:] == ["--check-native"]:
            print(*relay(sys.stdin, os.environ["FWASTE_E2E_RUN_ID"]), sep="\n")
        else:
            raise ValueError("run bd-022.sh [--registration]")
    except (ValueError, OSError, TypeError, KeyError, AttributeError) as error:
        print(f"bd-022: {error}", file=sys.stderr)
        print(json.dumps({"refusals": [{"code": "FWASTE-REF-531", "why": "Incomplete closure audit."}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Rerun all seven checks with a fresh capture directory."}]}))
        sys.exit(8)
