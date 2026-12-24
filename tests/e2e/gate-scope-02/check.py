"""Check BD-025's original worker bytes against this checkout before forwarding its step.
Retire this transport check when the offline runner performs the same comparison.
"""
import datetime
import json
import os
import re
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import (
    capture_steps,
    distinct,
    integer,
    parse_step,
    step_candidate,
    worker_outputs,
)

ROOT = Path(__file__).resolve().parents[3]
COMMAND = ("cargo test -j 1 --locked -p xtask --test ka_register "
           "the_register_carries_the_k5_ka_to_module_matrix -- --nocapture --test-threads 1")


def expected(root):
    # Read the active revisions from the local register independently of the worker.
    source = root / "registries"
    with (source / "ka.toml").open("rb") as f:
        cases = tomllib.load(f)["ka"]
    with (source / "verbs.toml").open("rb") as f:
        verbs = sorted(v["id"] for v in tomllib.load(f)["verb"])
    plan = (root / "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md").read_text(encoding="utf-8")
    calendar = plan.split("### 55.1 ", 1)[1].split("\n### ", 1)[0]
    targets = {}
    for milestone in ("M1", "M2"):
        dates = [line.split("|")[3].strip() for line in calendar.splitlines()
                 if line.startswith(f"| {milestone} |")]
        if len(dates) != 1:
            raise ValueError("missing or duplicate milestone date")
        targets[milestone] = datetime.date.fromisoformat(dates[0]).isoformat()
    rows = []
    for case in cases:
        active = case["revision"][-1]
        module, milestone = case.get("module"), case.get("milestone")
        runner = active.get("runner")
        rows.append({
            "id": case["id"], "revision": active["revision"], "units": active["units"],
            "module": module, "milestone": milestone, "declared_runner": runner,
            "milestone_target": targets[milestone] if milestone else None,
            "outstanding_provider": module if runner is None else None,
        })
    if len({r["id"] for r in rows}) != len(rows) or len(set(verbs)) != len(verbs):
        raise ValueError("duplicate registration")

    def group(milestone):
        active = [r for r in rows if r["milestone"] == milestone]
        bases = {re.sub(r"[a-z]$", "", r["id"]) for r in active}
        missing = [r["id"] for r in active if r["declared_runner"] is None]
        return {
            "base_numbers": len(bases), "cases": len(active), "milestone_target": targets[milestone],
            "declared": len(active) - len(missing), "without_runner": missing,
            "without_module": [r["id"] for r in active if r["module"] is None],
        }

    return {
        "rows": rows, "M1": group("M1"), "M2": group("M2"),
        "outside_k5": [r["id"] for r in rows if r["milestone"] is None],
        "other_m1_requirements": {
            "accounting": ["KAT-W1", "KAT-W2", "KAT-W3"],
            "exact_oracles": [f"OR-WST-{n:02}" for n in range(1, 6)],
            "verb_refusals": verbs,
        },
        "execution_evidence_checked": False, "signed": False,
    }


def check(stream, run_id, inventory):
    if not run_id.strip() or any(c in run_id for c in "\0\r\n"):
        raise ValueError("missing or invalid run id")
    lines, outputs = worker_outputs(stream, "BD025-OUTPUT", ["k5_matrix"])
    steps = [line.rstrip("\n") for line in lines if step_candidate(line)]
    if len(steps) != 1 or list(outputs) != ["k5_matrix"]:
        raise ValueError("expected exactly one paired K.5 step")
    step = parse_step(steps[0], "k5_matrix")
    step.pop("envelope_digest", None)
    if step != {
        "log": "ADR-VER-04", "gate": "GATE-SCOPE-02", "bead": "BD-025", "step": "k5_matrix",
        "command": COMMAND, "run_id": run_id, "exit_code": 0, "refusal_codes": [], "next_actions": [],
    }:
        raise ValueError("wrong K.5 step or result")
    report = json.loads(outputs["k5_matrix"].decode("utf-8"), object_pairs_hook=distinct, parse_int=integer)
    # JSON true and 1 compare equal in Python. Compare typed encodings, including every row in order.
    if json.dumps(report, sort_keys=True) != json.dumps(inventory, sort_keys=True):
        raise ValueError("worker assignments differ from the active local register")
    capture_steps(steps, outputs)
    return steps[0]


if __name__ == "__main__":
    try:
        local = expected(ROOT)
    except (OSError, ValueError, TypeError, IndexError, KeyError):
        print("FWASTE-REF-541: restore the K.5 calendar, KA and verb registers from one revision", file=sys.stderr)
        sys.exit(8)
    try:
        print(check(sys.stdin, os.environ.get("FWASTE_E2E_RUN_ID", ""), local))
    except (OSError, ValueError, RecursionError):
        print("FWASTE-REF-531: rerun BD-025 with the original worker output and a fresh capture directory",
              file=sys.stderr)
        sys.exit(8)
