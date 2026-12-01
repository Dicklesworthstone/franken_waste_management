"""Check the retained BD-152 filing offline before an independent gate run."""

import hashlib
import json
import os
import re
import sys
import time
from datetime import datetime
from pathlib import Path

RECORD = Path(__file__).resolve().parents[3] / "docs/upstream/franken_accounting_UA-FA-WM.md"
COMMAND = "python3 -I tests/e2e/bd-152/check.py"
ISSUE = "https://github.com/Dicklesworthstone/franken_accounting/issues/19"
ASKS = {f"UA-FA-WM-{number:02}" for number in range(1, 19)}
SUITE_REFS = {
    "FD-FA": r"\bFD-FA-[0-9]{2}\b",
    "UA-FA": r"\bUA-FA-[1-9][0-9]*\b",
    "UA-AGG": r"\bUA-AGG-[1-9][0-9]*\b",
}
ISSUE_REF = r"(?<![\w#])#[1-9][0-9]*\b"
# An ask with no sibling overlap says so with its reason, e.g. "none (mining computes AROs in its pack)". The bead
# requires cross-references across the set (every family at least once), never an invented one per ask.
REASONED_NONE = re.compile(r"^none \(\S.*\)$")
HEADER = re.compile(
    rf"<!-- BD-152 filing record \(plan §49\.4\)\nIssue: {re.escape(ISSUE)}\n"
    r"GitHub issue ID: 6713356006\nFiled by: Dicklesworthstone\n"
    r"Filed at: ([0-9-]+T[0-9:]+Z)\nBody SHA-256: ([0-9a-f]{64})\n[^\n]+\n-->"
)


def filing_errors(record: str) -> list[str]:
    header, _, body = record.partition("\n\n")
    metadata = HEADER.fullmatch(header)
    if metadata is None:
        return ["Missing or malformed issue #19 filing metadata"]

    errors = []
    try:
        datetime.strptime(metadata[1], "%Y-%m-%dT%H:%M:%SZ")
    except ValueError:
        errors.append("Invalid UTC filing timestamp")
    if hashlib.sha256(body.encode("utf-8")).hexdigest() != metadata[2]:
        errors.append("Issue body differs from the retained SHA-256")

    seen = set()
    suite_families = set()
    for line in body.splitlines():
        if not re.match(r"^\s*\|\s*UA-FA-WM-", line):
            continue
        cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line.strip())]
        ask = cells[1]
        if ask not in ASKS:
            errors.append(f"Unexpected ask {ask}")
        if ask in seen:
            errors.append(f"Duplicate ask {ask}")
        seen.add(ask)
        if len(cells) != 7 or cells[-1] or not all(cells[1:-1]):
            errors.append(f"Malformed or incomplete ask row {ask}")
            continue
        overlaps = cells[-2]
        families = {family for family, pattern in SUITE_REFS.items() if re.search(pattern, overlaps)}
        suite_families.update(families)
        if not families and not re.search(ISSUE_REF, overlaps) and not REASONED_NONE.match(overlaps):
            errors.append(f"Missing upstream cross-reference (or a reasoned 'none') for {ask}")
    errors.extend(f"Missing ask {ask}" for ask in sorted(ASKS - seen))
    errors.extend(f"Missing {family} references in the suite" for family in sorted(SUITE_REFS.keys() - suite_families))
    return errors


def main() -> int:
    start = time.monotonic_ns()
    record_digest = None
    try:
        record_bytes = RECORD.read_bytes()
        record_digest = "sha256:" + hashlib.sha256(record_bytes).hexdigest()
        errors = filing_errors(record_bytes.decode("utf-8"))
    except (OSError, UnicodeError) as error:
        errors = [f"Cannot read the filing record: {error}"]
    envelope = json.dumps({"issue": ISSUE, "record_digest": record_digest, "errors": errors}, sort_keys=True)
    next_action = f"Reconcile the retained filing with {ISSUE}, then run {COMMAND}"
    exit_code = 8 if errors else 0
    print(json.dumps({
        "log": "ADR-VER-04",
        "gate": "BD-152",
        "bead": "BD-152",
        "run_id": os.environ.get("FWASTE_E2E_RUN_ID", "local"),
        "step": "filing-record",
        "command": COMMAND,
        "exit_code": exit_code,
        "envelope_digest": "sha256:" + hashlib.sha256(envelope.encode("utf-8")).hexdigest(),
        "duration_ms": (time.monotonic_ns() - start) // 1_000_000,
        "refusal_codes": ["FWASTE-REF-536"] if errors else [],
        "next_actions": [next_action] if errors else [],
    }))
    if errors:
        print(envelope, file=sys.stderr)
        print(next_action, file=sys.stderr)
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
