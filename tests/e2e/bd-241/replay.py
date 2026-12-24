"""Rebuild both editions, audit the new selection twice, break the pairing and recover."""
import io
import json
import os
import re
import shlex
import sys
import uuid
from contextlib import redirect_stdout
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import harness
import rehearse
from rehearse import REPO, atlas, reader, require
from step_log import parse_step

AUDIT = ("capacity_audit.py", "capacity_browser.py", "capacity_parity.py", "capacity_trucks.py",
         "intake_sources.py", "truck_ledger.py")
BROWSERS = ("CANDIDATE", "CURRENT")
EXPECTED = {
    "reject-confirmation": (530, "Check the promotion receipts and the previous default before confirming this installation."),
    "changed-link": (531, "Find the unmodified CURRENT receipt for this checkout."),
    "changed-input": (530, "Restore the pinned artifact and check its SHA-256 before retrying."),
    "old-on-new": (531, reader.RETRY),
    "new-on-old": (531, reader.RETRY),
}
ORDER = ("rebuild", "CANDIDATE", "switch", "CURRENT", *EXPECTED, "restore")


def command(name):
    if name in BROWSERS:
        return ["uv", "run", "--offline", "--no-project", "--python", "3.11", "--with", "playwright==1.66.1",
                "python", "-I", "-B", "tests/e2e/bd-241/audit.py", name]
    return ["python3", "-I", "-B", "-S", "tests/e2e/bd-241/rehearse.py", name]


def registration():
    """A proposal for independent review. This does not install it or sign any evidence."""
    inputs = ["tests/e2e/bd-241/" + file for file in ("replay.py", "rehearse.py", "audit.py")]
    inputs += ["tests/e2e/bd-231/" + file for file in AUDIT]
    inputs += ["tests/e2e/harness.py", "tests/e2e/step_log.py", "tools/decision_checks/atlas_reader.py",
               "tools/decision_checks/atlas_release.py", "tools/decision_checks/e124.py",
               "tools/week1_capture/payload.py", "registries/refusals.toml"]
    steps = []
    for name in ORDER:
        code, why = EXPECTED.get(name, (None, None))
        steps.append({
            "bead": "BD-241", "step": name, "command": shlex.join(command(name)),
            "verb": None if name in BROWSERS else "atlas.rehearsal", "exit_code": 8 if code else 0,
            "refusal_codes": [f"FWASTE-REF-{code}"] if code else [],
            "next_actions": [{"kind": "human", "argv": [], "why": why}] if why else [],
        })
    return dict(id="e2e:bd-241", gate="GATE-TWIN-06", milestone="M1", rung="KA", **{"class": "exit"},
                timeout_secs=10900, argv=["bash", "tests/e2e/bd-241/run.sh"], inputs=inputs, steps=steps)


def live_state(source):
    """Notice even a switch away and back or replacement of a previously verified file."""
    root = source / "data/atlas"
    release = atlas.current(root)
    receipt = root / "installed.receipt"
    return (release, (root / "current").lstat().st_ino, receipt.lstat().st_ino,
            atlas.read_receipt(root, receipt)[1], atlas.snapshot_state(root, release))


def check(line, run_id, spec):
    row = parse_step(line, spec["step"])
    expected = {k: v for k, v in spec.items() if k != "verb"}
    expected.update(log="ADR-VER-04", run_id=run_id, gate="GATE-TWIN-06")
    digest = row.pop("envelope_digest", None)
    require(row == expected and isinstance(digest, str) and re.fullmatch("sha256:[0-9a-f]{64}", digest),
            "unexpected step, command, digest, outcome or remedy for " + spec["step"])
    return digest


def exercise():
    pins, source = rehearse.approved(), rehearse.sources()
    before = live_state(source)
    require(before[0] == pins["OLD_RELEASE"], "unexpected installed edition")
    parent = REPO / "data"
    require(not parent.is_symlink(), "linked project data directory")
    parent.mkdir(mode=0o700, exist_ok=True)
    work = reader.export_reader(parent, pins["NEW_READER"])
    os.environ.update(FWASTE_ATLAS_TRIAL=str(work), UV_OFFLINE="1")
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    # The gate runner combines stdout and stderr in the signed step stream.
    if run_id.startswith("local-"):
        print(f"Private atlas exercise in {work}", file=sys.stderr, flush=True)
    # Copy the reviewed tests from this checkout. Never load a test from a retained edition.
    for rel in ["bd-241/audit.py", *("bd-231/" + name for name in AUDIT)]:
        out = work / "tests/e2e" / rel
        out.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        atlas.capacity_publish.clone(HERE.parent / rel, out)
    rehearse.captures(source, work)
    if "FWASTE_E2E_CAPTURE" not in os.environ:
        (work / "outputs").mkdir(mode=0o700)
        os.environ["FWASTE_E2E_CAPTURE"] = str(work / "outputs")
    folder = os.environ["FWASTE_E2E_CAPTURE"]
    try:
        for spec in registration()["steps"]:
            name = spec["step"]
            args = SimpleNamespace(gate="GATE-TWIN-06", bead="BD-241", run_id=run_id, step=name,
                                   command=command(name), timeout=2400 if name in BROWSERS else 1500,
                                   expect=spec["exit_code"])
            os.environ["FWASTE_E2E_CAPTURE"] = folder
            os.chdir(work if name in BROWSERS else REPO)
            with redirect_stdout(io.StringIO()) as captured:
                status = harness.step(args)
            line = captured.getvalue()
            print(line, end="", flush=True)
            if status:
                return status
            digest = check(line, run_id, spec)
            if name in BROWSERS:
                report = (work / (name + ".json")).read_bytes()
                require("sha256:" + sha256(report).hexdigest() == digest, "audit output differs from saved report")
                if name == "CANDIDATE":
                    os.environ["FWASTE_ATLAS_TESTED_CANDIDATE"] = digest
    finally:
        os.chdir(REPO)
        require(live_state(source) == before, "installed atlas changed during the exercise")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), sort_keys=True))
    elif len(sys.argv) == 1:
        try:
            sys.exit(exercise())
        except atlas.payload.Refusal as exc:
            print(f"FWASTE-REF-{exc.code:03d} BD-241 stopped. {exc}. {exc.remedy}", file=sys.stderr)
            sys.exit(exc.status)
        except FileNotFoundError:
            print("FWASTE-REF-253 Missing private input.", rehearse.MISSING, file=sys.stderr)
            sys.exit(5)
        except (KeyError, OSError, ValueError) as exc:
            print(f"FWASTE-REF-531 BD-241 stopped. {exc}. {reader.RETRY}", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("use run.sh or run.sh --registration")
