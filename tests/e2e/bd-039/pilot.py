"""Calculate the fixed pilot inventory without invoking fwaste. Relay only verified live responses."""
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import re
import shlex
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
from answers import DEFINITIONS, airspace, digest, encode, travel
from recount import bind, random_network, random_survey
from step_log import capture_steps, parse_step, step_candidate, worker_outputs

ROOT = "tests/e2e/bd-039/"
NETWORK = ROOT + "network.json"
SURVEY = ROOT + "survey.json"
CASE = "case.json"
CUT = "2026-07-01T00:00:00Z"
EARLY = "2026-06-29T23:59:59Z"
ROADS = "2026-06-30T23:59:59Z"
NODES = ("north-landfill", "south-landfill")
GATE = "GATE-SURF-01"
INPUTS = [ROOT + name for name in ("network.json", "survey.json", "answers.py", "answers.sha256",
                                   "recount.py", "pilot.py")] + [
    "tests/e2e/harness.py", "tests/e2e/step_log.py", "tests/e2e/bd-027/cargo_wait.sh",
    "crates/fwaste-core/src/geo.rs", "crates/fwaste-core/src/airspace.rs",
    "crates/fwaste-cli/src/geo_cmd.rs", "crates/fwaste-cli/src/airspace_cmd.rs",
    "crates/fwaste-cli/tests/installed_diagnostics.rs", "crates/fwaste-cli/tests/support/capture.rs",
    "registries/verbs.toml", "registries/refusals.toml",
]
COMMANDS = {"list": "geo snapshot list", "show": "geo snapshot show roads-2026-06",
            "paths": "market paths --origin cell-17", "time": "geo time --from cell-17 --to",
            "catchment": "market catchment show", "status": "airspace status --zones --def net_apparent"}
LIST = "its places and every leg between them"
PRICES = "the recorded paths from here, and what each costs"
TIME = "how long the loaded drive takes"
CATCH = "which origins this landfill holds, and why"
CLAIMS = ("billing_entitlement_determination", "capacity_disclosure_claim", "competition_law_clearance_claim",
          "emissions_report_claim", "engineering_signoff", "execution_authorized",
          "regulatory_compliance_claim", "waste_acceptance_determination")


def action(why, argv=()):
    return dict(kind="cmd" if argv else "human", argv=list(argv), why=why)


def step(name, data, operation, path=CASE, node=None, cut=CUT, preview=False):
    f = json.loads(data)
    pin = digest(data)
    option = "--survey" if operation in DEFINITIONS or operation == "status" else "--network"
    words = COMMANDS.get(operation, "airspace auf --def " + operation).split()
    if node:
        words.extend([node, "--paths"] if operation == "catchment" else [node])
    verb = ".".join(words[:3] if operation in ("list", "show", "catchment") else words[:2])
    flags = [option, path, "--pin", pin, "--as-of", cut]
    argv = ["fwaste", *words, *flags]
    if preview and name not in ("before-pricing-preview", "pricing-preview"):
        argv.insert(1 + len(words), "--plan")
    elif preview:
        argv.append("--plan")
    planned = ["fwaste", "market", "paths", "--network", path, "--origin", "cell-17", *flags[2:]]
    if name == "read-as-planned":
        argv = planned

    def command(text, why):
        return action(why, ["fwaste", *text.split(), *flags])

    code, reason, result, evidence = 0, None, None, []
    if name == "before-roads":
        code, ref = 5, 253
        reason = "No travel snapshot is available at the requested cut."
        actions = [action("Obtain a reviewed travel snapshot available by the requested cut and its original pin.")]
    elif name.startswith("before-pricing"):
        code, ref = 5, 253
        reason = "The requested cut needs both a travel snapshot and paths priced on it by that date."
        actions = [command(COMMANDS["list"], "Inspect the road snapshots available at this cut before obtaining a matching path set.")]
    elif name == "pricing-preview":
        actions = [action("Recheck this pinned network and read the result at the same cut.", planned)]
        result = dict(kind="report", scope="synthetic", decision_grade=False, plan=dict(verbs=[verb],
                      network=path, pin=pin, ready=True, effects=[], admissions=[], commit_supported=False,
                      expected_exit=0, expected_refusals=[]))
    elif name == "two-datums":
        code, ref = 3, 114
        reason = ('survey s-2025 is on "EPSG:6420+5703/base-A" and survey s-2026 on "EPSG:6420+5703/base-B", '
                  'so the difference between them is not a volume')
        actions = [action("Inspect the same survey and its visible load links. A blocked plan keeps the original "
                          "refusal and identifies the evidence to correct.",
                          ["fwaste", *words, "--pin", pin, option, path, "--as-of", cut, "--plan"])]
    elif name == "older-paths":
        code, ref = 4, 231
        reason = ("path set pilot-1 was worked on another roads-2026-06 than the one in the file, "
                  "dated 2026-07-01: work its paths again")
        evidence = ["worked on " + f["path_set"]["snapshot_digest"], "in the file " + digest(encode(f["snapshots"][0]))]
        actions = [command(COMMANDS["show"], "Inspect the snapshot on which the paths must be recomputed.")]
    elif name.startswith("mixed"):
        code, ref = 3, 210
        reason = 'The priced paths from "cell-17" lack a common service basis.'
        actions = [action("Inspect market paths for this origin. Compare only paths for the same service in a newly pinned export.")]
    elif name.startswith("bad-distance"):
        code, ref = 4, 254
        reason = "The cell-17 to junction-4 leg needs nonnegative miles and an ordered, nonnegative range of minutes."
        actions = [action("Correct the recorded travel inputs, recompute the paths on that snapshot and verify a new export pin.")]
    elif option == "--survey":
        result = airspace(f, pin, operation)
        if operation == "status":
            actions = [command("airspace auf --def " + key, DEFINITIONS[key][1]) for key in sorted(DEFINITIONS)]
        else:
            actions = [command(f"airspace status --def {operation} --zones", "the room left, zone by zone, and the tons it takes")]
    else:
        result = travel(f, pin, operation, node)
        if operation == "list":
            actions = [command(COMMANDS["show"], LIST)]
        elif operation in ("show", "catchment"):
            actions = [command(COMMANDS["paths"], PRICES)]
        elif operation == "paths":
            actions = [command(COMMANDS["time"] + " " + dest, TIME) for dest in NODES]
        elif operation == "time":
            actions = [command(COMMANDS["catchment"] + " " + dest + " --paths", CATCH) for dest in NODES]
        else:
            raise ValueError("unknown command " + name)
    refusals = [] if not code else [dict(code=f"FWASTE-REF-{ref}", cause=reason, exit=code,
                                         evidence=evidence, retry="after_input_change", next=actions[0])]
    spec = dict(bead="BD-039", step=name, command=shlex.join(argv), verb=verb, exit_code=code,
                refusal_codes=[r["code"] for r in refusals], next_actions=actions)
    expected = dict(as_of=cut, determinism="bitwise", exit=code, fmt="FMT-ENV-1", mandate=None, next_actions=actions,
                    no_claim=dict.fromkeys(CLAIMS, False), ok=not code, plan_digest=None, principal=None, receipts=[],
                    refusals=refusals, result=result, verb=verb, world="sim")
    return spec, pin, encode(expected) + b"\n"


def enumerate_cases():
    network = (HERE / "network.json").read_bytes()
    survey = (HERE / "survey.json").read_bytes()

    def file(x):
        return json.dumps(x).encode()

    def volumes(name, data, path=CASE):
        for operation in (*DEFINITIONS, "status"):
            yield step(f"{name}-{operation}", data, operation, path)

    def roads(name, data, path=CASE):
        for operation in ("list", "show", "paths"):
            yield step(f"{name}-{operation}", data, operation, path)
        for node in NODES:
            for operation in ("time", "catchment"):
                yield step(f"{name}-{operation}-{node}", data, operation, path, node)

    yield step("before-roads", network, "list", NETWORK, cut=EARLY)
    yield step("before-pricing", network, "paths", NETWORK, cut=ROADS)
    yield step("before-pricing-preview", network, "paths", NETWORK, cut=ROADS, preview=True)
    yield step("roads-without-prices", network, "list", NETWORK, cut=ROADS)
    yield step("pricing-preview", network, "paths", NETWORK, preview=True)
    yield step("read-as-planned", network, "paths", NETWORK)
    yield from volumes("survey", survey, SURVEY)
    yield from roads("network", network, NETWORK)

    file_copy = json.loads(survey)
    file_copy["surveys"][1]["datum"] = "EPSG:6420+5703/base-B"
    yield step("two-datums", file(file_copy), "gross")
    current = json.loads(network)
    current["snapshots"][0]["as_of"] = "2026-07-01"
    yield step("older-paths", file(current), "paths")
    bind(current)
    yield from roads("worked-again", file(current))

    closed = json.loads(network)
    paths = closed["path_set"]["paths"]
    paths[0]["st_per_day"] = "0.000"
    yield step("closed-direct", file(closed), "paths")
    yield step("closed-north", file(closed), "catchment", node=NODES[0])
    yield step("closed-south", file(closed), "catchment", node=NODES[1])
    paths[1]["law"][0]["allows"] = True
    yield from roads("alternative", file(closed))
    paths[2]["service"] = "clean fill only"
    yield step("separate-services", file(closed), "paths")
    yield step("mixed", file(closed), "catchment", node=NODES[0])
    yield step("mixed-preview", file(closed), "catchment", node=NODES[0], preview=True)
    returned = json.loads(network)
    legs = returned["snapshots"][0]["legs"]
    legs.pop(1)
    bind(returned)
    yield step("return-only", file(returned), "paths")
    yield step("loaded-drive", file(returned), "time", node=NODES[0])
    legs[0]["miles"] = "-70"
    bind(returned)
    yield step("bad-distance", file(returned), "time", node=NODES[0])
    yield step("bad-distance-preview", file(returned), "time", node=NODES[0], preview=True)

    rng = random.Random(39)
    for i in range(20):
        yield from volumes(f"random-{i}", file(random_survey(rng)))
        yield from roads(f"random-{i}", file(random_network(rng)))


def require(condition, why):
    if not condition:
        raise ValueError(why)


def commitments(cases):
    # The offline reader includes these input and output pins. Derive them
    # from the filed facts and exact fractions only, never from CLI output.
    previous = None
    for spec, pin, body in cases:
        if pin != previous:
            yield "input " + pin[7:]
            previous = pin
        yield spec["step"] + " " + digest(body)[7:]


def inventory():
    cases = list(enumerate_cases())
    require(len(cases) == len({r["step"] for r, _, _ in cases}) == 263, "incomplete diagnostic inventory")
    pins = (HERE / "answers.sha256").read_bytes().splitlines()
    expected = list(commitments(cases))
    require(len(pins) == len(expected), "incomplete diagnostic pins")
    for index, (actual, row) in enumerate(zip(pins, expected), 1):
        require(actual == row.encode(), f"independent calculation differs on line {index} ({row.split()[0]})")
    return cases


def registration(cases):
    return dict(id="e2e:bd-039", gate=GATE, milestone="M0", rung="SC", **{"class": "exit"},
                argv=["bash", ROOT + "run.sh", "--registered"], timeout_secs=2400,
                inputs=INPUTS, steps=[spec for spec, _, _ in cases])


def validate(cases, run_id, lines, outputs):
    require(run_id.strip(), "supply a run id")
    require(len(lines) == len(cases) and list(outputs) == [spec["step"] for spec, _, _ in cases],
            "missing, duplicate or reordered response")
    for (spec, _, body), line in zip(cases, lines):
        name = spec["step"]
        require(outputs[name] == body, f"response disagrees with the independent calculation at {name}")
        want = dict(log="ADR-VER-04", gate=GATE, run_id=run_id, envelope_digest=digest(body), **spec)
        del want["verb"]
        require(encode(parse_step(line, name)) == encode(want), f"changed command, time, result or remedy at {name}")


def packet(binary, run_id, cases):
    """Read the real step runner's private files in a clean worker directory."""
    with tempfile.TemporaryDirectory(prefix="bd-039-") as directory:
        args = [sys.executable, "-I", "-B", str(HERE / "recount.py"), "--binary", str(binary.resolve(strict=True))]
        child = subprocess.run(args, capture_output=True, timeout=600,
                               env=dict(os.environ, FWASTE_E2E_RUN_ID=run_id, FWASTE_E2E_CAPTURE=directory))
        if child.returncode:
            sys.stderr.buffer.write(child.stderr[-4096:])
            raise ValueError(f"installed recount failed with exit {child.returncode}")
        lines = child.stdout.decode().splitlines()
        files = Path(directory)
        require(len(list(files.iterdir())) == len(lines) == len(cases), "incomplete installed run")
        outputs = {}
        for (spec, _, _), line in zip(cases, lines):
            name = spec["step"]
            path = files / sha256(name.encode()).hexdigest()
            require(path.is_file() and not path.is_symlink(), "missing response for " + name)
            header, sep, raw = path.read_bytes().partition(b"\n")
            require(sep and header == line.encode(), "different private step header at " + name)
            outputs[name] = raw
        validate(cases, run_id, lines, outputs)
        return dict(registration=registration(cases), lines=lines, outputs={k: v.decode() for k, v in outputs.items()})


def relay(stream, run_id, cases):
    transcript = stream.splitlines()
    events = [s for s in transcript if s.startswith("test ") or re.match(r"running \d+ tests?\b", s)]
    require(len(events) == 3 and events[:2] == ["running 1 test", "test seven_installed_diagnostics ... ok"]
            and re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                             r"0 filtered out; finished in [0-9]+(?:\.[0-9]+)?s", events[2]),
            "expected one successful installed diagnostic test")
    lines, outputs = worker_outputs([s for s in transcript if "-OUTPUT" in s or step_candidate(s)],
                                    "BD039-OUTPUT", [spec["step"] for spec, _, _ in cases])
    validate(cases, run_id, lines, outputs)
    capture_steps(lines, outputs)
    return "\n".join(lines)


if __name__ == "__main__":
    try:
        cases = inventory()
        run_id = os.environ.get("FWASTE_E2E_RUN_ID", "")
        if sys.argv[1:] == ["--registration"]:
            print(encode(registration(cases)).decode())
        elif len(sys.argv) == 3 and sys.argv[1] == "--packet":
            print(encode(packet(Path(sys.argv[2]), run_id, cases)).decode())
        elif sys.argv[1:] == ["--relay"]:
            print(relay(sys.stdin.read(), run_id, cases))
        else:
            sys.exit("supply --registration, --packet BINARY or --relay")
    except (ValueError, KeyError, TypeError, OSError, IndexError, subprocess.SubprocessError) as exc:
        print(f"bd-039: {exc}. Check the filed inputs and rerun the complete diagnostic set.", file=sys.stderr)
        sys.exit(8)
