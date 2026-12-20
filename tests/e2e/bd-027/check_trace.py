"""BD-027. Check the actual worker transcript before relaying its nine steps to gaterun."""
import hashlib
import json
from pathlib import Path
import re
import sys
import tomllib

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import parse_step, step_candidate


CARD = "card_recomputed_independently"
GOLDEN = "the_card_matches_the_independently_computed_golden"
REPLAY = "the_trace_replays_from_the_bundle_alone"
EXPECTED = {
    CARD: (0, None),
    GOLDEN: (0, None),
    "the_trace_is_bitwise_deterministic": (0, None),
    REPLAY: (0, None),
    "the_trace_runs_from_ticket_to_a_verified_receipt": (0, None),
    "a_point_decision_inside_the_flip_is_refused": (4, 400),
    "a_reused_ticket_occurrence_reaches_the_caller_unchanged": (6, 532),
    "lambda_per_ton_needs_a_measured_density": (3, 170),
    "lambda_times_airspace_is_never_offered_as_the_opportunity_cost": (3, 124),
}


def check(lines, run_id, independent):
    if not run_id.strip():
        raise ValueError("missing trace run id")
    path = Path("crates/fwaste-verify/tests/golden/thin_trace_card.json")
    golden = path.read_bytes()
    digest = "sha256:" + hashlib.sha256(golden).hexdigest()
    try:
        interval = json.loads(golden)["airspace_cy"]
    except (json.JSONDecodeError, KeyError) as exc:
        raise ValueError("missing or invalid golden airspace interval") from exc
    finite = ["fwaste", "airspace", "value", "--finite", interval["lo"] + ".." + interval["hi"]]
    with Path("registries/refusals.toml").open("rb") as registry:
        reasons = {r["code"]: r["next"]["text"] for r in tomllib.load(registry)["refusal"]}
    steps = {}
    for line in lines:
        # libtest can prefix a record with "test <name> ... ". Decode the whole object,
        # including nested arrays, and reject malformed step lines even after nine good ones.
        if not step_candidate(line):
            continue
        raw = line[line.index("{"):].strip()
        row = parse_step(raw, "thin trace")
        name = row["step"]
        if name not in EXPECTED or name in steps:
            raise ValueError(f"unexpected or repeated step {name}")
        exit_code, code = EXPECTED[name]
        if (row["log"], row["gate"], row["bead"], row["run_id"]) != (
                "ADR-VER-04", "GATE-SCOPE-02", "BD-027", run_id):
            raise ValueError(f"{name} has a foreign identity")
        command = (f"node tests/e2e/bd-027/card_check.js check {path}" if name == CARD
                   else f"cargo test -j 1 --locked -p fwaste-verify --test thin_trace {name}")
        if (row["exit_code"] != exit_code or row["command"] != command
                or not re.fullmatch(r"sha256:[0-9a-f]{64}", row["envelope_digest"])
                or row["refusal_codes"] != ([] if code is None else [f"FWASTE-REF-{code}"])):
            raise ValueError(f"{name} has an invalid result")
        if name in (CARD, GOLDEN, REPLAY) and row["envelope_digest"] != digest:
            raise ValueError(f"{name} did not reproduce the card")
        if name == CARD and raw != independent:
            raise ValueError("the independent record changed in transit")
        actions = row["next_actions"]
        if code is None:
            if actions != []:
                raise ValueError(f"{name} contains a spurious recovery")
        else:
            if not isinstance(actions, list) or len(actions) != 1 or not isinstance(actions[0], dict):
                raise ValueError(f"{name} lost its typed recovery")
            action = actions[0]
            kind, argv = ("cmd", finite) if code == 124 else ("human", [])
            if (set(action) != {"kind", "argv", "why"} or action["kind"] != kind
                    or action["argv"] != argv or not isinstance(action["why"], str)
                    or not action["why"].strip() or action["why"] != reasons[code]):
                raise ValueError(f"{name} has an unresolved recovery")
        steps[name] = raw
    if missing := EXPECTED.keys() - steps.keys():
        raise ValueError(f"missing steps {sorted(missing)}")
    return [steps[name] for name in EXPECTED]


if __name__ == "__main__":
    try:
        print(*check(sys.stdin, sys.argv[1], sys.argv[2]), sep="\n")
    except OSError as error:
        # An unreadable input cannot count as a detected transcript mutation.
        print(f"bd-027: {error}", file=sys.stderr)
        print(json.dumps({"refusals": [{"code": "FWASTE-REF-253", "why": "Missing trace input."}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Check the golden card and refusal registry in the checkout."}]}))
        sys.exit(5)
    except (ValueError, TypeError, KeyError, IndexError) as error:
        print(f"bd-027: {error}", file=sys.stderr)
        print(json.dumps({"refusals": [{"code": "FWASTE-REF-531", "why": "Thin trace replay mismatch."}],
                          "next_actions": [{"kind": "cmd", "argv": ["bash", "tests/e2e/bd-027/run.sh"],
                                            "why": "Recompute the card and replay all nine steps."}]}))
        sys.exit(8)
