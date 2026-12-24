"""BD-022. Run the built verifier and relay only complete, checked captures."""
from contextlib import redirect_stdout
import hashlib
import hmac
import io
import json
import os
from pathlib import Path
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


def checked(packet, run):
    steps = registration()["steps"]
    names = [step["step"] for step in steps]
    lines = packet["log"].splitlines()
    captures = packet["captures"]
    if (not run.strip() or packet["steps"] != steps or len(lines) != len(names)
            or set(captures) != set(names)):
        raise ValueError("expected the full registered audit")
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
        if not env["exit"] and (env["result"]["plans_checked"] is not True
                                or env["result"]["unsupported"] != []
                                or env["result"]["standing"] != 1):
            raise ValueError(f"unselected closure in {name}")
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
            run_id = os.environ["FWASTE_E2E_RUN_ID"]
            result = exercise(run_id)
            checked(result, run_id)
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
