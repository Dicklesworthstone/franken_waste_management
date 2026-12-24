"""Run the real builds and browser checks. No deployment or access to a sibling repository."""
import io
import json
import os
import shlex
import sys
import tempfile
import uuid
from contextlib import redirect_stdout
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import harness
from rebuild import CUT, NEGATIVE, REPO, require
from step_log import parse_step

GATE = "GATE-TWIN-08"
ORDER = ("inputs", *NEGATIVE, "recover", "native", "level-build", "level-proof", "level-smoke",
         "pictures", "illustrated-build", "illustrated-proof", "illustrated-smoke", "tests")
INPUTS = [
    "tests/e2e/bd-240/replay.py", "tests/e2e/bd-240/kit.py", "tests/e2e/bd-240/rebuild.py",
    "tests/e2e/harness.py", "tests/e2e/step_log.py", "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py", "tests/e2e/gate-decide-01-m0-arm/e124.json",
    "web/package.json", "web/bun.lock", "web/src/build.ts", "web/src/check.ts", "web/src/release.ts",
    "web/src/machine.ts", "web/src/models/gull-flight.json", "web/src/engines.ts", "web/src/site-proof.ts",
    "web/src/smoke.ts", "web/src/data.ts", "registries/refusals.toml",
]
ADVICE = (
    "Check remaining life against T* = 13.18 yr. The displayed threshold is rounded. Requote with the supported bounds.",
    "Counter at $61.78/st or more for positive net value across every stated life and density.",
)


def command(name):
    if name == "native":
        return ["fwaste", "quote", "special", "--profile", "fwaste:example/e124", "--plan", "--as-of", CUT]
    if "-" in name:
        action = name.split("-")[1]
        return ["bun", "src/site-proof.ts"] if action == "proof" else ["bun", "run", action]
    return ["python3", "-I", "-B", "-S", "tests/e2e/bd-240/rebuild.py", name]


def registration():
    steps = []
    for name in ORDER:
        code, _, remedy = NEGATIVE.get(name, (None, None, None))
        advice = ADVICE if name == "native" else [remedy] if remedy else []
        steps.append({
            "bead": "BD-240", "step": name, "command": shlex.join(command(name)),
            "verb": "site.rebuild" if code else "quote.special" if name == "native" else None,
            "exit_code": 5 if code == 253 else 8 if code else 0,
            "refusal_codes": [f"FWASTE-REF-{code}"] if code else [],
            "next_actions": [{"kind": "human", "argv": [], "why": text} for text in advice],
        })
    return dict(id="e2e:bd-240", gate=GATE, milestone="M1", rung="FI", **{"class": "exit"}, timeout_secs=21100,
                argv=["bash", "tests/e2e/bd-240/run.sh"], inputs=INPUTS, steps=steps)


def exercise():
    work = Path(tempfile.mkdtemp(prefix="site-check.")).resolve(strict=True)
    require(not work.is_relative_to(REPO), "Set TMPDIR outside the source checkout.")
    run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    # The gate runner combines stdout and stderr in the signed step stream.
    if run_id.startswith("local-"):
        print(f"Public site checks in {work}", file=sys.stderr, flush=True)
    if "FWASTE_E2E_CAPTURE" not in os.environ:
        (work / "outputs").mkdir(mode=0o700)
        os.environ["FWASTE_E2E_CAPTURE"] = str(work / "outputs")
    folder = Path(os.environ["FWASTE_E2E_CAPTURE"])
    for var in ("FRANKENSIM", "FWASTE_MACHINE_PIN", "OUT_DIR"):
        os.environ.pop(var, None)
    os.environ.update(FWASTE_SITE_WORK=str(work), FWASTE_RELEASE="1", LANES="1")
    aerial = os.environ.get("FWASTE_AERIAL_SHA256")
    for spec in registration()["steps"]:
        name = spec["step"]
        if name == "level-build":
            os.environ.pop("FWASTE_AERIAL_SHA256", None)
            os.environ["OUT_DIR"] = str(work / "level")
        if name == "pictures":
            if aerial:
                os.environ["FWASTE_AERIAL_SHA256"] = aerial
            os.environ["OUT_DIR"] = str(work / "illustrated")
        limit = 5400 if name == "tests" else 3600 if name.endswith("-smoke") else 2100 if name.endswith("-build") else 950
        step = SimpleNamespace(gate=GATE, bead="BD-240", run_id=run_id, step=name, command=command(name),
                               timeout=limit, expect=spec["exit_code"])
        os.environ["FWASTE_E2E_CAPTURE"] = str(folder)
        root = REPO if name == "inputs" else work / "source"
        os.chdir(root / "web" if "-" in name else root)
        with redirect_stdout(io.StringIO()) as captured:
            status = harness.step(step)
        line = captured.getvalue()
        print(line, end="", flush=True)
        if status:
            return status
        row = parse_step(line, name)
        digest = row.pop("envelope_digest")
        expected = {k: v for k, v in spec.items() if k != "verb"}
        expected.update(log="ADR-VER-04", run_id=run_id, gate=GATE)
        require(row == expected, f"Wrong command, outcome or recovery for {name}.")
        path = folder / sha256(name.encode()).hexdigest()
        body = path.read_bytes()
        prefix = line.encode()
        require(body.startswith(prefix) and "sha256:" + sha256(body[len(prefix):]).hexdigest() == digest,
                f"Output changed for {name}.")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), sort_keys=True))
    elif len(sys.argv) == 1:
        try:
            sys.exit(exercise())
        except (OSError, ValueError, KeyError):
            print("FWASTE-REF-531 Check the clean builder, original outputs and recorded steps. "
                  "Rerun in a fresh checkout.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("use run.sh or run.sh --registration")
