"""Find and decode ADR-VER-04 records before checking the expected steps of each run."""
import json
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
