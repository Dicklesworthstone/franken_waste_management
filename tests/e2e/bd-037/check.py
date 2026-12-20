"""Accept only a complete, ordered BD-037 handoff under the runner's identity."""
import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import parse_step, step_candidate


STEPS = {
    "mirror": [
        *((f"put-{day}", "put", 0, None) for day in range(2, 8)),
        ("publish", "export-catalog", 0, None),
        ("refuse-overwrite", "export-catalog", 2, None),
    ],
    "agent": [
        ("before", "status", 5, 253),
        ("at", "status", 0, None),
        ("after", "status", 0, None),
        ("outage", "status", 5, 256),
        ("quarantine", "drift", 4, 254),
        ("recovered", "drift", 0, None),
        ("history", "snapshots", 0, None),
        ("sentinels", "sentinel", 0, None),
        ("isolated", "rights", 7, 252),
        ("redistribution", "rights", 7, 250),
        ("local", "rights", 0, None),
        ("replaced", "status", 7, 250),
        ("reopened", "rights", 0, None),
    ],
}


def check(lane, transcript, run_id):
    lines = [line.strip() for line in transcript.splitlines()]
    events = [line for line in lines if line.startswith("test ") or re.match(r"running \d+ tests?\b", line)]
    if (len(events) != 3 or events[:2] != ["running 1 test", "test source_catalog_handoff ... ok"]
            or not re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                                r"\d+ filtered out; finished in [0-9]+(?:\.[0-9]+)?s", events[2])):
        raise ValueError(f"{lane} must run exactly the handoff test")
    steps = [line for line in lines if step_candidate(line)]
    check_steps(lane, steps, run_id)
    return steps


def check_steps(lane, steps, run_id):
    expected = STEPS[lane]
    if not run_id.strip() or len(steps) != len(expected):
        raise ValueError(f"{lane} expected {len(expected)} steps under one run, found {len(steps)}")
    catalog = local_digest = None
    for line, (name, verb, code, refusal) in zip(steps, expected):
        row = parse_step(line, name)
        actions = row.pop("next_actions", None)
        command = row.pop("command", None)
        digest = row.pop("envelope_digest", None)
        if (row != dict(log="ADR-VER-04", gate="GATE-SURF-01", bead="BD-037", run_id=run_id,
                        step=name, exit_code=code, refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [])
                or not isinstance(command, str)
                or not isinstance(digest, str) or not re.fullmatch("sha256:[0-9a-f]{64}", digest)
                or not isinstance(actions, list) or bool(actions) != bool(code)):
            raise ValueError(f"invalid step {name}")
        argv = command.split()
        if lane == "mirror":
            if argv[:2] != ["fwaste-mirror", verb]:
                raise ValueError(f"wrong mirror operation at {name}")
        else:
            cut = {"before": "02T11:59:59", "at": "02T12:00:00", "after": "02T12:00:01",
                   "outage": "03T12:00:00", "quarantine": "04T12:00:00",
                   "recovered": "05T12:00:00"}.get(name, "08T12:00:00")
            args = ["fwaste", "--world", "replay", "--as-of", f"2026-01-{cut}Z", "source", verb]
            if verb != "sentinel":
                args.append("eip.ghgrp_ry2024" if verb == "rights" else "epa.ghgrp_hh_tt")
            if name in ("isolated", "redistribution"):
                args.extend(["--use", "internal_t1_lane" if name == "isolated" else "redistribute_derived_database"])
            if catalog is None:
                if (argv[-4:-3] != ["--catalog"] or argv[-2:-1] != ["--pin"]
                        or not re.fullmatch("sha256:[0-9a-f]{64}", argv[-1])):
                    raise ValueError("missing agent catalog or pin")
                catalog = argv[-4:]
            if argv != args + catalog:
                raise ValueError(f"wrong agent operation, cut or catalog at {name}")
            if name == "local":
                local_digest = digest
            if name == "reopened" and digest != local_digest:
                raise ValueError("restoring the rights file changed the local response")
        for action in actions:
            if (not isinstance(action, dict) or set(action) != {"kind", "argv", "why"}
                    or not isinstance(action["why"], str) or not action["why"].strip()
                    or not isinstance(action["argv"], list)
                    or not all(isinstance(s, str) and s.strip() for s in action["argv"])
                    or action["kind"] != ("cmd" if action["argv"] else "human")):
                raise ValueError(f"invalid next action at {name}")


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in STEPS:
        sys.exit("choose mirror or agent")
    try:
        print(*check(sys.argv[1], sys.stdin.read(), os.environ.get("FWASTE_E2E_RUN_ID", "")), sep="\n")
    except ValueError as exc:
        sys.exit(str(exc))
