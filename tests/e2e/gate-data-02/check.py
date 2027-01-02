"""Check the ledger, replay and triage portions of the BD-018 M0 fixture."""
import json
import os
from pathlib import Path
import re
import shlex
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs

EARLY = "2027-04-15T00:00:00Z"
LATE = "2027-06-15T00:00:00Z"
LEDGER = {
    "ref-207-overlap-window":
        ("bitemporal::calibrate_as_known_at (overlapping windows)", 207),
    "ref-207-val-obs-inside-cal-window":
        ("bitemporal::calibrate_observations (validation observation inside calibration window)", 207),
    "ref-208-backdated-calibration":
        ("bitemporal::calibrate_observations (planted known_from > cut)", 208),
    "ref-206-boundary-propagation":
        ("bitemporal::register_prospective_at_cut (after horizon_start)", 206),
    "fault-torn-tail-and-tamper-ref-530":
        ("bitemporal::RevisionStore::open (torn tail recovery + tampered commit REF-530)", 530),
    "gate-data-02-m0-fixture":
        ("bitemporal::calibrate_as_known_at (cut1 unchanged after May revision; cut2 reflects revision)", 0),
}
# Each tuple is (name, cut, exit, refusal). The first replay is repeated
# after the revision and at the end after every damaged input.
CALIBRATION = [
    ("original", EARLY, 0, 0),
    ("earlier-after-revision", EARLY, 0, 0),
    ("later", LATE, 0, 0),
    ("before-retrieval", "2027-05-20T00:00:59Z", 0, 0),
    ("at-retrieval", "2027-05-20T00:01:00Z", 0, 0),
    ("window", LATE, 3, 207),
    ("straddle", LATE, 3, 207),
    ("backdate", LATE, 3, 208),
    ("basis", LATE, 3, 100),
    ("no-cut", None, 2, 0),
    ("numeric", EARLY, 2, 0),
    ("duplicate", EARLY, 2, 0),
    ("mandate", EARLY, 7, 301),
    ("plain-replay", EARLY, 0, 0),
    ("recovered", EARLY, 0, 0),
]
TRIAGE = [
    ("triage-cut-before-all", "2027-01-09T00:00:00Z", False),
    ("triage-cut-after-f1", "2027-01-10T00:30:00Z", True),
    ("triage-cut-after-both-reg", "2027-02-01T00:00:00Z", True),
    ("triage-cut-after-res1", "2027-03-10T00:00:00Z", True),
    ("triage-cut-after-res2", "2027-05-01T00:00:00Z", False),
    ("triage-before-target", "2027-10-02T00:00:59Z", True),
    ("triage-target-retrieved", "2027-10-02T00:01:00Z", True),
    ("deadline-day", "2027-08-01T23:59:59Z", False),
    ("deadline-passed", "2027-08-02T00:00:00Z", False),
    ("deadline-head", None, False),
]
ACTIONS = {206: "re-register with a future horizon", 207: "split windows",
           208: "replay as known at the cut"}


def actions_ok(actions, status, refusal):
    if not isinstance(actions, list) or (status and not actions):
        return False
    for a in actions:
        if (not isinstance(a, dict) or set(a) != {"kind", "why", "argv"}
                or not isinstance(a["why"], str) or not a["why"].strip()
                or not isinstance(a["argv"], list) or not all(isinstance(x, str) for x in a["argv"])):
            return False
        if a["kind"] == "cmd":
            if not a["argv"] or a["argv"][0] not in ("fwaste", "fwaste-verify", "fwaste-gaterun"):
                return False
        elif a["kind"] != "human" or a["argv"]:
            return False
    if refusal in ACTIONS:
        return actions == [{"kind": "human", "why": ACTIONS[refusal], "argv": []}]
    if refusal == 530:
        return len(actions) == 1 and actions[0]["argv"] == ["fwaste-verify", "bundle"]
    return True


def check(lines, run):
    if not run.strip():
        raise ValueError("empty run id")
    rows, raw = {}, []
    for line in lines:
        if not step_candidate(line):
            continue
        row = parse_step(line, "BD-018 or BD-031")
        name = row.get("step")
        if not isinstance(name, str) or name in rows:
            raise ValueError(f"missing or duplicated step {name!r}")
        rows[name] = row
        raw.append(line.rstrip("\n"))

    def consume(name, status=0, refusal=0, *, triage=False):
        if name not in rows:
            raise ValueError(f"missing {name}")
        row = rows.pop(name)
        cmd = row.pop("command", None)
        actions = row.pop("next_actions", None)
        digest = row.pop("envelope_digest", None)
        if (row != dict(log="ADR-VER-04", run_id=run, step=name,
                        gate="GATE-SURF-01" if triage else "GATE-DATA-02",
                        bead="BD-031" if triage else "BD-018", exit_code=status,
                        refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [])
                or not actions_ok(actions, status, refusal) or not isinstance(cmd, str)
                or not isinstance(digest, str) or not re.fullmatch("sha256:[a-f0-9]{64}", digest)):
            raise ValueError(f"bad result, identity, digest or remedy for {name}")
        return cmd, actions

    def ordered(names):
        # The three libtest binaries can run in either order. Steps of a
        # single test have a real chronology and may not be interleaved.
        keys = list(rows)
        if names[0] not in rows or keys[keys.index(names[0]):][:len(names)] != names:
            raise ValueError(f"missing or reordered block {names[0]}")

    ordered(list(LEDGER)[:4])
    ordered(["calibration-" + key for key, *_ in CALIBRATION])
    ordered([name + suffix for name, _, follow in TRIAGE
             for suffix in (("", "-follow-next") if follow else ("",))])
    for name, (label, refusal) in LEDGER.items():
        cmd, _ = consume(name, 8 if refusal == 530 else 3 if refusal else 0, refusal)
        if cmd != label:
            raise ValueError(f"wrong ledger operation for {name}")

    root = None
    for key, cut, status, refusal in CALIBRATION:
        name = "calibration-" + key
        cmd, _ = consume(name, status, refusal)
        args = shlex.split(cmd)
        if root is None:
            if len(args) != 7:
                raise ValueError("missing calibration arguments")
            root = Path(args[2]).parent
        expected = ["fwaste"]
        if key in ("mandate", "plain-replay"):
            expected.extend(["--principal", "reader", "--mandate", str(root / "reader.json")])
        expected.extend(["replay", str(root / "ticket ledger")])
        if cut:
            expected.extend(["--as-known-at", cut])
        if key != "plain-replay":
            expected.extend(["--calibrate", str(root / "monthly observations.json")])
        if args != expected:
            raise ValueError(f"wrong command for {name}")

    ledger = None
    for step, cut, follow in TRIAGE:
        cmd, actions = consume(step, triage=True)
        if shlex.split(cmd) != (["fwaste", "--as-of", cut] if cut else ["fwaste"]):
            raise ValueError(f"wrong triage cut for {step}")
        if follow:
            next_cmd, _ = consume(step + "-follow-next", triage=True)
            args = shlex.split(next_cmd)
            if len(args) != 6 or not actions or not args[3]:
                raise ValueError(f"missing recovery for {step}")
            ledger = ledger or args[3]
            if (args != ["fwaste", "forecast", "show", ledger, "--as-known-at", cut]
                    or args != actions[0]["argv"]):
                raise ValueError(f"wrong recovery for {step}")
    if rows:
        raise ValueError(f"unexpected steps: {sorted(rows)}")
    return raw


def registration():
    """Only the responses on DATA-02 are signed here. Check SURF-01 separately."""
    steps = []
    # libtest in single-thread mode runs persistence, refusals, then the harness.
    order = ["fault-torn-tail-and-tamper-ref-530", *list(LEDGER)[:4], "gate-data-02-m0-fixture"]
    remedies = {
        **{code: ("human", [], why) for code, why in ACTIONS.items()},
        530: ("cmd", ["fwaste-verify", "bundle"], "quarantine the run; `fwaste-verify bundle`"),
        301: ("cmd", ["fwaste", "mandate", "show"], "`fwaste mandate show`"),
        100: ("human", [], "Name the basis, st or t for mass, HHV or LHV for energy. "
              "For kt, confirm the basis and multiply the quantity by 1000 before entering st or t."),
    }
    usage = {"calibration-no-cut": "--calibrate requires an explicit --as-known-at <t>",
             "calibration-numeric": "Write each calibration value as a decimal string.",
             "calibration-duplicate": "Use each JSON key once in the calibration request."}

    def add(name, command, verb, status, code):
        row = dict(step=name, bead="BD-018", command=command, verb=verb, exit_code=status,
                   refusal_codes=[], next_actions=[])
        if status == 2:
            row.update(usage_error=True, next_actions=[dict(kind="human", argv=[], why=usage[name])])
        elif code:
            kind, argv, why = remedies[code]
            row.update(refusal_codes=[f"FWASTE-REF-{code}"], next_actions=[dict(kind=kind, argv=argv, why=why)])
        steps.append(row)

    for name in order:
        command, code = LEDGER[name]
        verb = "forecast.register" if code == 206 else "replay" if code else None
        add(name, command, verb, 8 if code == 530 else 3 if code else 0, code)
    for key, cut, status, refusal in CALIBRATION:
        argv = ["fwaste"]
        if key in ("mandate", "plain-replay"):
            argv.extend(["--principal", "reader", "--mandate", "reader.json"])
        argv.extend(["replay", "ticket ledger"])
        if cut:
            argv.extend(["--as-known-at", cut])
        if key != "plain-replay":
            argv.extend(["--calibrate", "monthly observations.json"])
        add("calibration-" + key, shlex.join(argv), "replay", status, refusal)
    return {"id": "e2e:bd-018", "gate": "GATE-DATA-02", "class": "exit", "rung": "FI",
            "milestone": "M0", "argv": ["bash", "tests/e2e/gate-data-02/bd-018.sh", "--registered"],
            "inputs": ["registries/verbs.toml", "registries/refusals.toml", "tests/e2e/gate-data-02/monthly.json",
                       "tests/e2e/gate-data-02/check.py", "tests/e2e/step_log.py", "tests/e2e/bd-027/cargo_wait.sh"],
            "steps": steps}


def registered(stream, run):
    spec = registration()
    names = [step["step"] for step in spec["steps"]]
    noise, outputs = worker_outputs(stream, "BD018-OUTPUT", names)
    # Require the whole 36-step exercise before writing any private captures.
    lines = [line for line in check(noise, run) if parse_step(line, "fixture")["bead"] == "BD-018"]
    if len(lines) != len(names) or list(outputs) != names:
        raise ValueError("missing or reordered original BD-018 responses")
    for index, expected in enumerate(spec["steps"]):
        line = lines[index]
        name = expected["step"]
        verb = expected.pop("verb")
        expected.pop("usage_error", None)
        row = parse_step(line, name)
        row.pop("envelope_digest")
        if row != dict(expected, log="ADR-VER-04", gate=spec["gate"], run_id=run):
            raise ValueError(f"different registered action, status or command at {name}")
        result = json.loads(outputs[name], object_pairs_hook=distinct)
        if not isinstance(result, dict):
            raise ValueError(f"invalid response at {name}")
        if verb is not None:
            if (result["verb"] != verb or result["world"] != "sim"
                    or result["exit"] != row["exit_code"] or result["next_actions"] != row["next_actions"]
                    or [r["code"] for r in result["refusals"]] != row["refusal_codes"]):
                raise ValueError(f"wrong original response at {name}")
        elif (result.get("cut") != EARLY or result.get("total", {}).get("amount") != "3300"
              or result.get("exact_mean", {}).get("amount") != "1100"):
            raise ValueError("wrong original M0 calibration")
    capture_steps(lines, outputs)
    return lines


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
        sys.exit(0)
    if sys.argv[1:] not in ([], ["--registered"]):
        sys.exit("usage: check.py [--registration|--registered]")
    try:
        run = os.environ.get("FWASTE_E2E_RUN_ID", "")
        verified = registered(sys.stdin, run) if sys.argv[1:] else check(sys.stdin, run)
    except (ValueError, KeyError, TypeError, AttributeError, RecursionError) as exc:
        print(f"BD-018: {exc}", file=sys.stderr)
        sys.exit(8)
    print(*verified, sep="\n")
    if not sys.argv[1:]:
        print(f"BD-018 M0 fixture checked {len(verified)} steps, including BD-031 triage.", file=sys.stderr)
