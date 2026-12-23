"""BD-027. Check the actual worker transcript before relaying its nine steps to gaterun."""
import hashlib
import hmac
import json
import os
import re
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import distinct, integer, parse_step, step_candidate


CARD = "card_recomputed_independently"
GOLDEN = "the_card_matches_the_independently_computed_golden"
REPLAY = "the_trace_replays_from_the_bundle_alone"
ROOT = "the_trace_is_bitwise_deterministic"
VERIFY = "the_trace_runs_from_ticket_to_a_verified_receipt"
PATH = Path("crates/fwaste-verify/tests/golden/thin_trace_card.json")
EXPECTED = {
    CARD: (0, None),
    GOLDEN: (0, None),
    ROOT: (0, None),
    REPLAY: (0, None),
    VERIFY: (0, None),
    "a_point_decision_inside_the_flip_is_refused": (4, 400),
    "a_reused_ticket_occurrence_reaches_the_caller_unchanged": (6, 532),
    "lambda_per_ton_needs_a_measured_density": (3, 170),
    "lambda_times_airspace_is_never_offered_as_the_opportunity_cost": (3, 124),
}


def registration(golden):
    """The operator can select these commands before seeing any worker results."""
    try:
        interval = json.loads(golden)["airspace_cy"]
    except (json.JSONDecodeError, KeyError) as exc:
        raise ValueError("missing or invalid golden airspace interval") from exc
    finite = ["fwaste", "airspace", "value", "--finite", interval["lo"] + ".." + interval["hi"]]
    with Path("registries/refusals.toml").open("rb") as registry:
        reasons = {r["code"]: r["next"]["text"] for r in tomllib.load(registry)["refusal"]}
    if not re.fullmatch(r"[0-9]+\.[0-9]{2}\.\.[0-9]+\.[0-9]{2}", finite[-1]):
        raise ValueError("unbound or malformed finite adjustment in golden card")
    rows = []
    for name, (status, code) in EXPECTED.items():
        command = (f"node tests/e2e/bd-027/card_check.js check {PATH}" if name == CARD
                   else f"cargo test -j 1 --locked -p fwaste-verify --test thin_trace {name}")
        action = []
        if code is not None:
            if not isinstance(reasons[code], str) or not reasons[code].strip():
                raise ValueError(f"missing registered recovery for {code}")
            action = [{"kind": "cmd" if code == 124 else "human",
                       "argv": finite if code == 124 else [], "why": reasons[code]}]
        rows.append(dict(bead="BD-027", step=name, command=command, exit_code=status,
                         verb="trace.card" if code else "verify.bundle" if name == VERIFY else None,
                         refusal_codes=[f"FWASTE-REF-{code}"] if code else [], next_actions=action))
    return dict(id="e2e:bd-027", gate="GATE-SCOPE-02", milestone="M0", rung="SC",
                **{"class": "exit"}, timeout_secs=1950, argv=["bash", "tests/e2e/bd-027/run.sh"],
                inputs=[str(PATH), "registries/refusals.toml"], steps=rows)


def authenticate(steps, records, outputs, golden):
    """The worker supplies the eight original byte strings. Never reconstruct an envelope from a log."""
    if outputs.keys() != EXPECTED.keys() - {CARD}:
        raise ValueError("need the eight original Rust step outputs")
    # Node compared its entire result with these exact public bytes.
    outputs[CARD] = golden
    if not re.fullmatch(rb"sha256:[0-9a-f]{64}", outputs[ROOT]):
        raise ValueError("invalid state root")
    for name, payload in outputs.items():
        ref = records[name]
        sha = "sha256:" + hashlib.sha256(payload).hexdigest()
        if not hmac.compare_digest(sha, json.loads(steps[name])["envelope_digest"]):
            raise ValueError(f"substituted output for {name}")
        if ref["verb"] is None:
            if name != ROOT and payload != golden:
                raise ValueError(f"{name} differs from the golden card")
            continue
        env = json.loads(payload, object_pairs_hook=distinct, parse_int=integer)
        if (env["fmt"] != "FMT-ENV-1" or env["verb"] != ref["verb"]
                or type(env["exit"]) is not int or env["exit"] != ref["exit_code"]
                or env["ok"] is not (env["exit"] == 0)
                or [r["code"] for r in env["refusals"]] != ref["refusal_codes"]
                or [r["next"] for r in env["refusals"]] != ref["next_actions"]
                or env["next_actions"] != ref["next_actions"]):
            raise ValueError(f"changed envelope for {name}")
        if name == VERIFY:
            result = env["result"]
            counts = [result[k] for k in (
                "journal_entries", "receipts", "payloads_verified", "payloads_expired")]
            if (result["head"].encode() != outputs[ROOT] or not all(type(n) is int for n in counts)
                    or counts != [3, 3, 3, 0]):
                raise ValueError("the offline receipt and deterministic trace disagree")
    if "FWASTE_E2E_CAPTURE" in os.environ:
        folder = Path(os.environ["FWASTE_E2E_CAPTURE"])
        if not folder.is_absolute() or folder.is_symlink() or not folder.is_dir():
            raise ValueError("missing runner capture directory")
        for name, payload in outputs.items():
            path = folder / hashlib.sha256(name.encode()).hexdigest()
            with os.fdopen(os.open(path, os.O_WRONLY | os.O_EXCL | os.O_CREAT, 0o600), "wb") as f:
                f.write(steps[name].encode() + b"\n" + payload)


def check(lines, run_id, independent, *, worker=False):
    if not run_id.strip():
        raise ValueError("missing trace run id")
    golden = PATH.read_bytes()
    digest = "sha256:" + hashlib.sha256(golden).hexdigest()
    records = {r["step"]: r for r in registration(golden)["steps"]}
    steps = {}
    outputs = {}
    for line in lines:
        if line.startswith("BD027-OUTPUT"):
            tag, name, encoded = line.split()
            if (not worker or tag != "BD027-OUTPUT" or name in outputs or name not in records
                    or name == CARD or not re.fullmatch(r"(?:[0-9a-f]{2})+", encoded)):
                raise ValueError("unexpected or duplicate trace output")
            outputs[name] = bytes.fromhex(encoded)
            continue
        # libtest can prefix a record with "test <name> ... ". Decode the whole object,
        # including nested arrays, and reject malformed step lines even after nine good ones.
        if not step_candidate(line):
            continue
        raw = line[line.index("{"):].strip()
        row = parse_step(raw, "thin trace")
        name = row["step"]
        if name not in EXPECTED or name in steps:
            raise ValueError(f"unexpected or repeated step {name}")
        got = row.pop("envelope_digest")
        fixed = {k: v for k, v in records[name].items() if k != "verb"}
        fixed.update(log="ADR-VER-04", gate="GATE-SCOPE-02", run_id=run_id)
        if row != fixed or not re.fullmatch(r"sha256:[0-9a-f]{64}", got):
            raise ValueError(f"{name} has an invalid result")
        if name in (CARD, GOLDEN, REPLAY) and not hmac.compare_digest(got, digest):
            raise ValueError(f"{name} did not reproduce the card")
        if name == CARD and raw != independent:
            raise ValueError("the independent record changed in transit")
        steps[name] = raw
    if missing := EXPECTED.keys() - steps.keys():
        raise ValueError(f"missing steps {sorted(missing)}")
    if worker:
        authenticate(steps, records, outputs, golden)
    return [steps[name] for name in EXPECTED]


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--registration"]:
            print(json.dumps(registration(PATH.read_bytes()), indent=2))
        elif len(sys.argv) == 3 or (len(sys.argv) == 4 and sys.argv[3] == "--worker"):
            print(*check(sys.stdin, sys.argv[1], sys.argv[2], worker=len(sys.argv) == 4), sep="\n")
        else:
            raise ValueError("expected run id and independent card step, or --registration")
    except OSError as error:
        # An unreadable input cannot count as a detected transcript mutation.
        print(f"bd-027: {error}", file=sys.stderr)
        print(json.dumps({"refusals": [{"code": "FWASTE-REF-253", "why": "Missing trace input."}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Check the golden card and refusal registry in the checkout."}]}))
        sys.exit(5)
    except (ValueError, TypeError, KeyError, IndexError, AttributeError) as error:
        print(f"bd-027: {error}", file=sys.stderr)
        print(json.dumps({"refusals": [{"code": "FWASTE-REF-531", "why": "Thin trace replay mismatch."}],
                          "next_actions": [{"kind": "cmd", "argv": ["bash", "tests/e2e/bd-027/run.sh"],
                                            "why": "Recompute the card and replay all nine steps."}]}))
        sys.exit(8)
