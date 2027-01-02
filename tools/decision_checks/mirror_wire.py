"""Bounded reader for the mirror's task and F3 diagnostic inputs and reports."""

import json
import re
from fractions import Fraction

from e124 import FLAGS

LIMIT = 2 << 20
MIRROR_DATE = "2026-12-02"


def unique(fields):
    result = dict(fields)
    if len(result) != len(fields):
        raise ValueError("duplicate mirror field")
    return result


def parse(raw):
    def integer(token):
        if token == "-0" or len(token) > 20:
            raise ValueError("invalid mirror integer")
        return int(token)

    def reject(_):
        raise ValueError("mirror quantities must be decimal strings")

    def check_depth(obj, depth):
        # The deepest response path is result.tasks[].item.task.value.
        # Python's JSON recursion limit differs between interpreter versions.
        if isinstance(obj, (list, dict)):
            if depth >= 8:
                raise ValueError("unexpected nesting in mirror input")
            for child in obj.values() if isinstance(obj, dict) else obj:
                check_depth(child, depth + 1)

    if len(raw) > LIMIT:
        raise ValueError("mirror input exceeds 2 MiB")
    try:
        obj = json.loads(
            raw.decode("utf-8"),
            object_pairs_hook=unique,
            parse_int=integer,
            parse_float=reject,
            parse_constant=reject,
        )
    except (json.JSONDecodeError, UnicodeDecodeError, RecursionError) as exc:
        raise ValueError("invalid mirror JSON") from exc
    check_depth(obj, 0)
    return obj


def decimal(value):
    if not isinstance(value, str) or not re.fullmatch(r"-?(0|[1-9][0-9]{0,38})(\.[0-9]{1,18})?", value):
        raise ValueError("invalid mirror decimal")
    n = int(value.replace(".", ""))
    if not -(2**127) <= n < 2**127 or (not n and value.startswith("-")):
        raise ValueError("mirror decimal outside the wire range")
    return Fraction(value)


def success(verb, result):
    """Exact simulation context and no-claim fields for a successful mirror response."""
    return {
        "fmt": "FMT-ENV-1",
        "ok": True,
        "exit": 0,
        "verb": f"mirror.{verb}",
        "world": "sim",
        "mandate": None,
        "principal": None,
        "plan_digest": None,
        "as_of": MIRROR_DATE + "T00:00:00Z",
        "determinism": "bitwise",
        "result": dict(result, kind="report"),
        "refusals": [],
        "next_actions": [],
        "receipts": [],
        "no_claim": dict.fromkeys(FLAGS, False),
    }
