"""Check both retained Texas runs and challenge the step reader in memory."""

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from texas_replay import certificate, check_log, check_queue, decode, installed, require


def challenges(lines):
    yield "missing", lines[1:]
    yield "truncated", [*lines[:-1], lines[-1][:-3]]
    yield "extra", [*lines, lines[0]]
    yield "repeated", [lines[0], lines[0], *lines[2:]]
    yield "reordered", [lines[1], lines[0], *lines[2:]]
    yield "duplicate field", [b'{"step":"other",' + lines[0][1:], *lines[1:]]
    for key, value in (
        ("run_id", "foreign"),
        ("command", "different"),
        ("bead", "BD-001"),
        ("step", "wrong"),
        ("gate", "GATE-TWIN-07"),
        ("duration_ms", False),
        ("exit_code", True),
        ("envelope_digest", "sha256:" + "0" * 64),
    ):
        doc = decode(lines[0])
        doc[key] = value
        yield key, [json.dumps(doc).encode() + b"\n", *lines[1:]]
    for key, value in (("refusal_codes", []), ("next_actions", []), ("exit_code", 0)):
        doc = decode(lines[2])
        doc[key] = value
        yield "refusal " + key, [*lines[:2], json.dumps(doc).encode() + b"\n", *lines[3:]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bead", choices=("BD-232", "BD-234"))
    parser.add_argument("run_id")
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    mirror = installed("FWASTE_MIRROR", "fwaste-mirror") if args.bead == "BD-234" else None

    def verify(raw):
        return check_log(raw, args.bead, args.run_id, args.work, mirror)

    original = (args.work / "steps.jsonl").read_bytes()
    expected = 4 if args.bead == "BD-232" else 22
    require(verify(original) == expected, "unexpected step inventory")
    certificate(args.work)
    if args.bead == "BD-234":
        check_queue(args.work)
    cases = list(challenges(original.splitlines(keepends=True)))
    for name, lines in cases:
        try:
            verify(b"".join(lines))
        except ValueError:
            continue
        raise AssertionError(f"accepted changed transcript at {name}")
    require(verify(original) == expected, "recovery failed")
    print(f"{args.bead} verified {expected} steps, rejected {len(cases)} mutations and reopened the original.")


if __name__ == "__main__":
    main()
