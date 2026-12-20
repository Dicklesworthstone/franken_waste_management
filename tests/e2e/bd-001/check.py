"""Extract only a complete BD-001 run from the two mirror CLI tests."""
import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import parse_step, step_candidate


# The original CLI test also exercises the two BD-004 steps at the end.
STEPS = (
    ("missing_staged_page", 8, 530), ("wrong_pin", 8, 530), ("short_inventory", 8, 531),
    ("unpublished_pages", 0, None), ("import_pages", 0, None), ("replay_pages", 0, None),
    ("latest_page", 0, None), ("foreign_page", 5, 253), ("future_page", 5, 253),
    ("unknown_page", 5, 253), ("stale_page", 4, 231), ("exact_page", 0, None),
    ("existing_output", 2, None), ("damaged_page", 8, 530), ("damaged_replay", 8, 530),
    ("import_warc", 0, None), ("read_byte_identical", 0, None),
    ("put_fetch_failed", 0, None), ("read_fetch_failed_refused", 5, 256),
)


def check(transcript, run_id):
    lines = [line for line in transcript.splitlines() if step_candidate(line)]
    if not run_id.strip() or len(lines) != len(STEPS):
        raise ValueError(f"expected {len(STEPS)} mirror steps for one run, found {len(lines)}")
    for line, (name, code, refusal) in zip(lines, STEPS):
        row = parse_step(line, name)
        bead = "BD-004" if name in ("put_fetch_failed", "read_fetch_failed_refused") else "BD-001"
        command = row.pop("command", None)
        digest = row.pop("envelope_digest", None)
        actions = row.pop("next_actions", None)
        if (row != dict(log="ADR-VER-04", gate=bead, bead=bead, step=name, run_id=run_id,
                        exit_code=code, refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [])
                or not isinstance(command, str) or not command.startswith("fwaste-mirror ")
                or not isinstance(digest, str) or not re.fullmatch("sha256:[0-9a-f]{64}", digest)
                or not isinstance(actions, list) or bool(actions) != bool(code)
                or any(not isinstance(a, dict) or a.get("kind") != "cmd" or not a.get("argv")
                       or not isinstance(a["argv"], list) or not all(isinstance(s, str) for s in a["argv"])
                       or not isinstance(a.get("why"), str) for a in actions)):
            raise ValueError(f"incorrect mirror step {name}")
    return lines[:-2]


if __name__ == "__main__":
    try:
        print(*check(sys.stdin.read(), os.environ.get("FWASTE_E2E_RUN_ID", "")), sep="\n")
    except ValueError as exc:
        sys.exit(str(exc))
