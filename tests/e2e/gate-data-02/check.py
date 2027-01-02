"""Check the ledger, replay and triage portions of the BD-018 M0 fixture."""
import os
from pathlib import Path
import re
import shlex
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import parse_step, step_candidate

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


if __name__ == "__main__":
    try:
        verified = check(sys.stdin, os.environ.get("FWASTE_E2E_RUN_ID", ""))
    except (ValueError, RecursionError) as exc:
        print(f"BD-018: {exc}", file=sys.stderr)
        sys.exit(8)
    print(*verified, sep="\n")
    print(f"BD-018 M0 fixture checked {len(verified)} steps, including BD-031 triage.", file=sys.stderr)
