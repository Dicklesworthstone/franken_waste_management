"""Run the frozen Texas comparison and challenge it with the independent reader."""
from contextlib import redirect_stderr, redirect_stdout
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
from step_log import capture_steps, distinct, parse_step

GATE, CASE, PIN = CASES["BD-231"]
SUMMARY = "bcb2e57d26bb4f721abf9cd6a978cddc1537d0d0192ab2045af88ac428e89385"
INPUTS = [".mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/tx_joined.csv",
          "tools/decision_checks/texas.py", "tools/decision_checks/texas_review.py",
          "tools/decision_checks/diagnostic.py", "tools/decision_checks/e124.py",
          "tools/decision_checks/measurement.py", "registries/refusals.toml",
          "tests/e2e/decision_replay.py", "tests/e2e/harness.py", "tests/e2e/step_log.py",
          "tests/e2e/bd-231/replay.py"]
QUARANTINE = dict(kind="cmd", argv=["fwaste-verify", "bundle"],
                  why="Quarantine the run and check the original bundle.")
REVIEW = dict(kind="human", argv=[], why="Keep the mandatory reviews. Check the original comparison and repeat the full 100 ms search.")


def command(produce, step):
    args = ["python3", "-I", "-B", "tools/decision_checks/diagnostic.py",
            CASE if produce else "texas-review", "--wire", "--expected-sha256",
            "0" * 64 if step == "wrong-digest" else PIN if produce else SUMMARY]
    if not produce:
        args += ["--report", "-"]
    if step == "no-time":
        args += ["--review-ms", "0"]
    return args


def plan(bead, changes):
    yield "comparison", True, None
    if bead == "BD-231":
        yield "wrong-digest", True, 530
    yield "no-time", bead == "BD-231", 531
    yield "review", False, None
    for name in changes:
        yield name, False, 531
    yield "recover", False, None


def registration(bead, changes):
    steps = []
    for name, produce, refusal in plan(bead, changes):
        steps.append(dict(bead=bead, step=name, command=shlex.join(command(produce, name)),
                          verb="reference." + (CASE if produce else "texas-review"),
                          exit_code=8 if refusal else 0,
                          refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [],
                          next_actions=[QUARANTINE if refusal == 530 else REVIEW] if refusal else []))
    script = f"tests/e2e/{bead.lower()}/run.sh"
    extra = ["tests/e2e/bd-232/cover.py"] if bead == "BD-232" else []
    return dict(id="e2e:" + bead.lower(), gate=GATE, milestone="M1", rung="KA", **{"class": "exit"},
                timeout_secs=120, argv=["bash", script, "--registered"], inputs=[*INPUTS, *extra, script],
                steps=steps)


def original(doc):
    return (json.dumps(doc, sort_keys=True) + "\n").encode()


def replay(bead, changes):
    run = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    lines, outputs = [], {}
    saved = None
    for row in registration(bead, changes)["steps"]:
        name = row["step"]
        produce = row["verb"] == "reference.texas"
        data = None if produce else saved
        if name in changes:
            altered = json.loads(saved)
            changes[name](altered["result"])
            data = original(altered)
            if data == saved:
                raise ValueError(f"unchanged control at {name}")
        args = SimpleNamespace(command=command(produce, name), gate=GATE, bead=bead, step=name,
                               expect=row["exit_code"], timeout=15)
        captured = io.BytesIO()
        with redirect_stdout(io.StringIO()) as printed, redirect_stderr(io.StringIO()):
            status = harness.execute(args, run, captured, input_bytes=data)
        line, _, reply = captured.getvalue().partition(b"\n")
        if reply:
            checked, _ = harness.envelope_of(reply)
            refusals = (checked or {}).get("refusals", [])
            if name != "no-time" and isinstance(refusals, list) and any(
                    isinstance(item, dict) and item.get("cause") in ("search timed out", "Texas replay search timed out")
                    for item in refusals):
                raise ValueError(f"{name} reached the 100 ms search limit")
        if status or printed.getvalue().encode() != line + b"\n":
            raise ValueError(f"failed {name}")
        verb = row.pop("verb")
        expected = dict(row, gate=GATE, run_id=run, log="ADR-VER-04",
                        envelope_digest="sha256:" + sha256(reply).hexdigest())
        env = json.loads(reply, object_pairs_hook=distinct)
        report = env["result"]
        if (parse_step(line, name) != expected or env["verb"] != verb or env["fmt"] != "FMT-ENV-1"
                or report["mandatory"] != ["1007276", "1007894"]
                or (not produce and report["report_sha256"] != sha256(data).hexdigest())):
            raise ValueError(f"unexpected {name} evidence")
        if args.expect:
            reason = {
                "wrong-digest": "Texas digest mismatch",
                "no-time": "search timed out" if produce else "Texas replay search timed out",
            }.get(name, "Texas replay did not verify")
            if "result" in report or env["refusals"][0]["cause"] != reason:
                raise ValueError(f"wrong withdrawal at {name}")
        else:
            raw = original(dict(case=report["case"], diagnostic_only=True, result=report["result"]))
            pin = PIN if produce else SUMMARY
            if report["observed_sha256"] != pin or sha256(raw).hexdigest() != pin:
                raise ValueError(f"wrong {name} report")
            if produce:
                saved = raw
        lines.append(line.decode())
        outputs[name] = reply
    if outputs["review"] != outputs["recover"]:
        raise ValueError("restored review differs")
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


def main(bead, changes):
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(bead, changes), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            replay(bead, changes)
        except (OSError, ValueError, KeyError, TypeError, IndexError) as exc:
            print(f"{bead}: {exc}. Restore the pinned join and check the complete review.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("use run.sh --registration or run.sh --registered")


def nominal(doc):
    return doc["cohorts"][0]["alternatives"][2]


if __name__ == "__main__":
    main("BD-231", {
        "short-count": lambda doc: nominal(doc).update(subsets=22099),
        "lost-negative": lambda doc: doc["cohorts"][0]["mandatory"].pop(),
        "false-tie": lambda doc: nominal(doc).update(co_optimal=2),
        "overlap": lambda doc: nominal(doc)["gap"].update(reached=27),
    })
