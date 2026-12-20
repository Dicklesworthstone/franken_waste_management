"""Validate a complete mirror CLI run before extracting the requested bead."""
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


RESTORE = (
    ("check_dialects", "check-gate-data-03", 0, None),
    ("check_sentinels", "check-gate-data-04", 0, None),
    ("put_snapshot", "put", 0, None),
    ("backup_store", "backup", 0, None),
    ("wrong_prefix_leaves_target_absent", "restore-drill", 8, 530),
    ("wrong_manifest_leaves_target_absent", "restore-drill", 8, 530),
    ("restore_drill", "restore-drill", 0, None),
    ("read_restored_snapshot", "read", 0, None),
    ("expire_payload", "expire", 0, None),
    ("read_expired_ref_511", "read", 5, 511),
    ("register_lease", "lease-register", 0, None),
    ("check_expired_lease", "lease-check", 5, 511),
    ("backup_at_lease_expiry", "backup", 5, 511),
    ("check_circular_ref_251", "check-circular", 3, 251),
    ("check_bd000_capture_report", "check-capture-report", 0, None),
)


def valid_action(action, refusal):
    if (not isinstance(action, dict) or set(action) != {"kind", "argv", "why"}
            or not isinstance(action["why"], str) or not action["why"].strip()):
        return False
    argv = action["argv"]
    if refusal == 511:
        return action["kind"] == "human" and argv == []
    return (action["kind"] == "cmd" and isinstance(argv, list) and bool(argv)
            and all(isinstance(s, str) and s.strip() for s in argv))


def check(transcript, run_id, *, restore=False):
    lines = [line for line in transcript.splitlines() if step_candidate(line)]
    steps = RESTORE if restore else [(name, None, code, ref) for name, code, ref in STEPS]
    if not run_id.strip() or len(lines) != len(steps):
        raise ValueError(f"expected {len(steps)} mirror steps for one run, found {len(lines)}")
    for line, (name, verb, code, refusal) in zip(lines, steps):
        row = parse_step(line, name)
        if restore:
            gate, bead = {"check_dialects": ("GATE-DATA-03", "BD-005"),
                          "check_sentinels": ("GATE-DATA-04", "BD-006b")}.get(name, ("GATE-DATA-05", "BD-006"))
        else:
            gate = bead = "BD-004" if name in ("put_fetch_failed", "read_fetch_failed_refused") else "BD-001"
        command = row.pop("command", None)
        digest = row.pop("envelope_digest", None)
        actions = row.pop("next_actions", None)
        if (row != dict(log="ADR-VER-04", gate=gate, bead=bead, step=name, run_id=run_id,
                        exit_code=code, refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [])
                or not isinstance(command, str) or not command.startswith("fwaste-mirror ")
                or (verb and command.split()[:2] != ["fwaste-mirror", verb])
                or not isinstance(digest, str) or not re.fullmatch("sha256:[0-9a-f]{64}", digest)
                or not isinstance(actions, list) or len(actions) != int(bool(code))
                or any(not valid_action(a, refusal) for a in actions)):
            raise ValueError(f"incorrect mirror step {name}")
    return lines[2:] if restore else lines[:-2]


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["--restore"]):
        sys.exit("expected no arguments or --restore")
    try:
        print(*check(sys.stdin.read(), os.environ.get("FWASTE_E2E_RUN_ID", ""),
                     restore=bool(sys.argv[1:])), sep="\n")
    except ValueError as exc:
        sys.exit(str(exc))
