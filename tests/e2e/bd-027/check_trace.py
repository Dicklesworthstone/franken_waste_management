"""BD-027. Check the actual worker transcript before relaying its nine steps to gaterun."""
import hashlib
import json
from pathlib import Path
import re
import sys


CARD = "card_recomputed_independently"
GOLDEN = "the_card_matches_the_independently_computed_golden"
EXPECTED = {
    CARD: (0, None),
    GOLDEN: (0, None),
    "the_trace_is_bitwise_deterministic": (0, None),
    "the_trace_replays_from_the_bundle_alone": (0, None),
    "the_trace_runs_from_ticket_to_a_verified_receipt": (0, None),
    "a_point_decision_inside_the_flip_is_refused": (4, 400),
    "a_reused_ticket_occurrence_reaches_the_caller_unchanged": (6, 532),
    "lambda_per_ton_needs_a_measured_density": (3, 170),
    "lambda_times_airspace_is_never_offered_as_the_opportunity_cost": (3, 124),
}


def distinct(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate field {key}")
        result[key] = value
    return result


def check(lines, run_id, independent):
    golden = Path("crates/fwaste-verify/tests/golden/thin_trace_card.json").read_bytes()
    digest = "sha256:" + hashlib.sha256(golden).hexdigest()
    interval = json.loads(golden)["airspace_cy"]
    finite = ["fwaste", "airspace", "value", "--finite", interval["lo"] + ".." + interval["hi"]]
    steps = {}
    for line in lines:
        # libtest can prefix a record with "test <name> ... ". Decode the whole object,
        # including nested arrays, and reject malformed step lines even after nine good ones.
        if not any(key in line for key in ('"run_id"', '"step"', 'ADR-VER-04')):
            continue
        raw = line[line.index("{"):].strip()
        row = json.loads(raw, object_pairs_hook=distinct)
        name = row["step"]
        if name not in EXPECTED or name in steps:
            raise ValueError(f"unexpected or repeated step {name}")
        exit_code, code = EXPECTED[name]
        if (row["log"], row["gate"], row["bead"], row["run_id"]) != (
                "ADR-VER-04", "GATE-SCOPE-02", "BD-027", run_id):
            raise ValueError(f"{name} has a foreign identity")
        if (type(row["exit_code"]) is not int or row["exit_code"] != exit_code
                or type(row["duration_ms"]) is not int or row["duration_ms"] < 0
                or not isinstance(row["command"], str) or not row["command"].strip()
                or not re.fullmatch(r"sha256:[0-9a-f]{64}", row["envelope_digest"])
                or row["refusal_codes"] != ([] if code is None else [f"FWASTE-REF-{code}"])):
            raise ValueError(f"{name} has an invalid result")
        if name in (CARD, GOLDEN) and row["envelope_digest"] != digest:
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
                    or not action["why"].strip()):
                raise ValueError(f"{name} has an unresolved recovery")
        steps[name] = raw
    if missing := EXPECTED.keys() - steps.keys():
        raise ValueError(f"missing steps {sorted(missing)}")
    return [steps[name] for name in EXPECTED]


if __name__ == "__main__":
    try:
        print(*check(sys.stdin, sys.argv[1], sys.argv[2]), sep="\n")
    except (ValueError, TypeError, KeyError, IndexError) as error:
        print(f"bd-027: {error}", file=sys.stderr)
        sys.exit(8)
