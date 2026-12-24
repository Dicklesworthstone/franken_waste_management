"""BD-014. Run one denial per registered verb and every permitted milestone lookup.
Use the real CLI and a private Sim directory. This is the verb arm of GATE-CORE-02.
"""
import argparse
import hashlib
import json
import os
import shlex
import shutil
import sys
import tempfile
import time
import tomllib
import uuid
from pathlib import Path

E2E = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(E2E))
import harness
from step_log import capture_steps

CUT = "2026-01-01T00:00:00Z"
AGENT = "sim-reviewer"
LIST = "robot-docs.verb.list"
CONTEXT = ["--world", "sim", "--principal", AGENT]
CLOSED = "held charter.json"
OPEN = "list only.json"


def require(condition, problem):
    if not condition:
        raise ValueError(problem)


def exercise(binary, work, run_id, last):
    with (E2E.parents[1] / "registries/verbs.toml").open("rb") as f:
        registered = tomllib.load(f)["verb"]
    milestones = {v["id"]: v["milestone"] for v in registered}
    require(len(milestones) == len(registered) and LIST in milestones, "duplicate or missing verb")
    base = {
        "world": "sim", "desk": "special_waste", "principal": AGENT, "exposure_limits": [],
        "granted_by": "charter-owner", "expires_at_secs": 4_102_444_800, "policy_id": "sim.policy",
    }
    for name, grant in [
        (CLOSED, dict(base, id="held", policy_quarantined=True, allowed_verbs=sorted(milestones))),
        (OPEN, dict(base, id="list-only", policy_quarantined=False, allowed_verbs=[LIST])),
    ]:
        with (work / name).open("x", encoding="utf-8") as stream:
            json.dump(grant, stream)
    originals = {p.name: p.read_bytes() for p in work.iterdir()}
    os.chdir(work)
    for key in list(os.environ):
        if key.startswith("FWASTE_") and key != "FWASTE_E2E_CAPTURE":
            del os.environ[key]
    os.environ.update(HOME=str(work), TMPDIR=str(work))

    def call(step, verb, args, exit_code, code, grant):
        argv = [str(binary), *args]
        # Only the verifier owns the capture directory.
        capture = os.environ.pop("FWASTE_E2E_CAPTURE", None)
        start = time.monotonic_ns()
        try:
            rc, out, err, late = harness.run(argv, 20, input_bytes=b"")
        finally:
            if capture is not None:
                os.environ["FWASTE_E2E_CAPTURE"] = capture
        duration = (time.monotonic_ns() - start) // 1_000_000
        env, line = harness.envelope_of(out)
        require(env and not late and out == (line + "\n").encode(),
                f"{step}: expected one envelope, exit {rc}, stderr {err[-160:]!r}")
        last[:] = [line]
        codes, actions = harness.evidence(env)
        record = {
            "log": "ADR-VER-04", "gate": "GATE-CORE-02", "bead": "BD-014", "run_id": run_id,
            "step": step, "command": shlex.join(argv), "exit_code": rc,
            "envelope_digest": "sha256:" + hashlib.sha256(out).hexdigest(),
            "duration_ms": duration, "refusal_codes": codes, "next_actions": actions,
        }
        wire = json.dumps(record, separators=(",", ":"))
        capture_steps([wire], {step: out})
        print(wire, flush=True)
        require(not harness.status_error(env, rc, codes) and env["fmt"] == "FMT-ENV-1"
                and env["verb"] == verb and rc == exit_code and codes == ([code] if code else []),
                f"{step}: expected {verb}, exit {exit_code}, {code}")
        require((env["as_of"], env["world"], env["principal"], env["mandate"]) == (CUT, "sim", AGENT, grant)
                and env["receipts"] == [] and len(env["no_claim"]) == 8
                and all(v is False for v in env["no_claim"].values()), f"{step}: context or claim changed")
        if code:
            require(env["result"] is None and len(env["refusals"]) == 1
                    and env["refusals"][0]["exit"] == rc and actions == [env["refusals"][0]["next"]],
                    f"{step}: refusal and remedy disagree")
        return env

    schema = call("registered", "robot-docs.schema",
                  [*CONTEXT, "--as-of", CUT, "robot-docs", "schema", "--milestone", "M4", "--json"],
                  0, None, None)["result"]
    require(schema["build_milestone"] == "M0", "this exercise checks the M0 projection")
    verbs = schema["verbs"]
    require([v["id"] for v in verbs] == sorted(milestones)
            and all(v["milestone"] == milestones[v["id"]] for v in verbs), "schema/register disagreement")
    available = sorted(k for k, m in milestones.items() if m == "M0")
    for v in verbs:
        key = v["id"]
        example = v["example"]["argv"]
        require(example[0] == "fwaste" and v["built"] is (key in available), f"{key}: unexpected example or stage")
        # Use the published input shape. Authorization or milestone must deny the call
        # before any attached file, example slot or business input is evaluated.
        args = [*CONTEXT, "--mandate", CLOSED, "--as-of", CUT, "--json", "--plan", *example[1:]]
        later = key not in available
        status, code, mandate = (2, "FWASTE-REF-535", None) if later else (7, "FWASTE-REF-306", "held")
        held = call("held-" + key, key, args, status, code, mandate)["next_actions"][0]
        require(held["kind"] == "human" and held["argv"] == [] and "independent rerun" in held["why"],
                f"{key}: a held grant must not become an anonymous command")
        if not later:
            continue
        args[args.index(CLOSED)] = OPEN
        action = call("limited-" + key, key, args, 2, code, None)["next_actions"][0]
        require(action["kind"] == "cmd" and action["argv"] == [
            "fwaste", *CONTEXT, "--mandate", OPEN, "robot-docs", "verb", "list", "--milestone", "M0", "--as-of", CUT,
        ], f"{key}: the listing changed the caller or cut")
        listing = call("follow-" + key, LIST, action["argv"][1:], 0, None, "list-only")["result"]
        require(listing["milestone"] == "M0" and listing["registered"] == len(available)
                and [r["id"] for r in listing["verbs"]] == available
                and all(r["built"] is True for r in listing["verbs"]), f"{key}: unexpected verb list")
    require({p.name: p.read_bytes() for p in work.iterdir()} == originals, "read-only exercise wrote files")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    args = parser.parse_args()
    path = shutil.which(args.binary)
    require(path, "supply the built fwaste with --binary")
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run_id.strip(), "missing run id")
    original = Path.cwd()
    last = []
    with tempfile.TemporaryDirectory(prefix="verb-check-", dir=os.environ.get("CARGO_TARGET_TMPDIR")) as name:
        try:
            exercise(Path(path).resolve(), Path(name).resolve(), run_id, last)
        except (ValueError, OSError, TypeError, KeyError, IndexError):
            if last:
                print(last[0], file=sys.stderr)
            raise
        finally:
            os.chdir(original)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, TypeError, KeyError, IndexError) as exc:
        print(f"FWASTE-REF-531: {exc}. Check the last step and replay with a matching CLI and register.", file=sys.stderr)
        sys.exit(8)
