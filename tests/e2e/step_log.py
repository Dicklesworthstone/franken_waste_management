"""Find and decode ADR-VER-04 records before checking the expected steps of each run."""
from hashlib import sha256
import hmac
import json
import os
from pathlib import Path
import re


def step_candidate(line):
    # A truncated object may have a complete escaped key but no closing
    # brace. Decode markers for detection only. Always verify the raw line.
    if "\\u" in line:
        line = re.sub(r"\\u([0-9a-fA-F]{4})", lambda m: chr(int(m[1], 16)), line)
    return any(key in line for key in ('"run_id"', '"step"', '"bead"', '"envelope_digest"', "ADR-VER-04"))


def distinct(fields):
    row = dict(fields)
    if len(row) != len(fields):
        raise ValueError("duplicate field in step log")
    return row


def worker_outputs(stream, marker, names):
    """Separate original stdout bytes relayed by RCH from the public step lines."""
    lines, outputs = [], {}
    for line in stream:
        if not line.startswith(marker):
            if marker in line or re.match(r"^BD[0-9]+[a-z]*-OUTPUT\b", line):
                raise ValueError("unexpected or misplaced worker output marker")
            lines.append(line)
            continue
        tag, name, encoded = line.rstrip("\n").split(" ", 2)
        if (tag != marker or name in outputs or name not in names
                or len(encoded) % 2 or not re.fullmatch(r"[a-f0-9]+", encoded)):
            raise ValueError("invalid or duplicate worker output")
        outputs[name] = bytes.fromhex(encoded)
    return lines, outputs


def capture_steps(lines, outputs):
    """Match all bytes before writing any runner files. Never reconstruct a missing output."""
    # A relay can supply an iterator. Check its full length and order once
    # before indexing it for both passes, also on Python 3.9 workers.
    lines = list(lines)
    steps = [parse_step(line, "capture") for line in lines]
    if [row.get("step") for row in steps] != list(outputs):
        raise ValueError("expected all original outputs in step order")
    for index, name in enumerate(outputs):
        row = steps[index]
        actual = "sha256:" + sha256(outputs[name]).hexdigest()
        digest = row.get("envelope_digest")
        if not isinstance(digest, str) or not digest.isascii() or not hmac.compare_digest(actual, digest):
            raise ValueError(f"substituted worker output for {name}")
    if "FWASTE_E2E_CAPTURE" in os.environ:
        directory = Path(os.environ["FWASTE_E2E_CAPTURE"])
        if not directory.is_absolute() or directory.is_symlink() or not directory.is_dir():
            raise ValueError("supply a private runner capture directory")
        for index, name in enumerate(outputs):
            line = lines[index]
            path = directory / sha256(name.encode()).hexdigest()
            with os.fdopen(os.open(path, os.O_WRONLY | os.O_EXCL | os.O_CREAT, 0o600), "wb") as f:
                f.write(line.encode() + b"\n" + outputs[name])


def integer(token):
    # serde_json represents -0 as a float. Python int("-0") loses the sign
    # and would let it through both the u64 duration and i64 exit checks.
    if token == "-0":
        raise ValueError("negative zero is not an integer in the Rust verifier")
    return int(token)


def parse_step(raw, name):
    if len(raw.splitlines()) != 1:
        raise ValueError(f"expected one step line for {name}")
    try:
        row = json.loads(raw, object_pairs_hook=distinct, parse_int=integer)
    except json.JSONDecodeError as exc:
        raise ValueError(f"malformed {name} at column {exc.colno}") from exc
    if not isinstance(row, dict):
        raise ValueError(f"expected an object for {name}")
    duration = row.pop("duration_ms", None)
    code = row.get("exit_code")
    if (type(duration) is not int or not 0 <= duration < 2**64
            or type(code) is not int or not -(2**63) <= code < 2**63):
        raise ValueError(f"invalid duration or exit for {name}")
    return row


def parse_evidence_step(raw, name):
    """The W0 and custody tests emit either a report or one complete wire refusal."""
    row = parse_step(raw, name)  # Checks and consumes duration_ms.
    if row.keys() != {"log", "gate", "bead", "run_id", "step", "command", "exit_code",
                      "envelope_digest", "evidence", "refusal_codes", "next_actions"}:
        raise ValueError(f"unexpected or missing step fields for {name}")
    value = row["evidence"]
    if not isinstance(value, dict) or not value:
        raise ValueError(f"missing evidence at {row['step']}")
    if row["exit_code"] and value.keys() != {"code", "exit", "cause", "next", "retry", "evidence"}:
        raise ValueError(f"unexpected or missing refusal fields at {row['step']}")
    return row
