"""Review Michigan EGLE FY2025 Table 4 from an isolated transcription, without releasing facility rows."""
import argparse
import csv
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
import io
import json
from pathlib import Path
import re
import sys
import unicodedata

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import mirror_wire as wire

# Independent transcription of the noncaptive capacity table, pages 6-8.
# This commits to the sorted cells. It does not authenticate the source PDF.
RELEASE = "mi.rswl:FY2025:table4"
PUBLISHED = "2026-03-11"
ROWS = "71a19e5aefb2ece73b6646b4d2a139cb359f80e6d222cd8cffab68513bec92ad"
COLUMNS = ["facility_name", "remaining_capacity_cy", "capacity_used_cy", "facility_years", "egle_years"]
REMEDY = "Check the fiscal year, both year columns and TOTAL against the original Michigan Table 4. Restore the dated input and replay."


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def count(raw):
    text = raw.strip()
    if not re.fullmatch(r"0|[1-9][0-9]*|[1-9][0-9]{0,2}(?:,[0-9]{3})+", text):
        raise ValueError("expected a whole count in a volume or year column")
    digits = text.replace(",", "")
    if len(digits) > 20 or int(digits) >= 2**64:
        raise ValueError("count exceeds the table range")
    return int(digits)


def read_table(raw):
    if len(raw) > wire.LIMIT:
        raise ValueError("table exceeds the review limit")
    reader = csv.reader(io.StringIO(raw.decode("utf-8"), newline=""), strict=True)
    header = next(reader, None)
    if header != COLUMNS:
        raise ValueError("wrong Table 4 header or units")
    names = set()
    cells = []
    totals = None
    for i, row in enumerate(reader, 2):
        if not row:
            continue
        if len(row) != 5 or totals is not None:
            raise ValueError(f"unexpected row {i} in Table 4")
        name = row[0]
        if name == "TOTAL":
            if row[3:] != ["", ""]:
                raise ValueError("TOTAL cannot include a facility projection")
            totals = [count(cell) for cell in row[1:3]]
            continue
        if (not name or name != name.strip() or name.upper() == "TOTAL" or name in names
                or not unicodedata.is_normalized("NFC", name)
                or any(unicodedata.category(ch) == "Cc" for ch in name)):
            raise ValueError(f"ambiguous facility label at row {i}")
        names.add(name)
        remaining, used, facility, egle = map(count, row[1:])
        if not used or abs(Fraction(remaining, used) - egle) > Fraction(1, 2):
            raise ValueError(f"EGLE projection does not match volume columns at row {i}")
        cells.append([name, remaining, used, facility, egle])
    if not cells or totals != [sum(entry[j] for entry in cells) for j in (1, 2)]:
        raise ValueError("missing or incorrect printed totals")
    cells.sort()
    return dict(records=[dict(zip(COLUMNS, entry)) for entry in cells],
                total_remaining_cy=totals[0], total_used_cy=totals[1],
                differing_projections=sum(c != d for _, _, _, c, d in cells),
                input_sha256=sha256(raw).hexdigest(), rows_sha256=sha256(canonical(cells)).hexdigest())


def expected(table, *, known_from, snapshot, published, year, as_of):
    result = dict(adapter="mi.rswl", source_snapshot=snapshot, valid_from=published,
                  as_of_valid=as_of, as_known_at=known_from, fiscal_year=year, table=table,
                  pin_checked=True, holdout_provenance_verified=False, capacity_disclosure_claim=False)
    env = wire.success("twin-parse-mi", result)
    env["as_of"] = known_from
    return canonical(env) + b"\n"


def review(raw, *, report=None, known_from=None):
    table = read_table(raw)
    if table["rows_sha256"] != ROWS:
        raise ValueError("facility rows differ from the reviewed FY2025 release")
    summary = {key: value for key, value in table.items() if key != "records"}
    summary.update(release=RELEASE, published=PUBLISHED, facility_count=len(table["records"]),
                   state_years=round(Fraction(table["total_remaining_cy"], table["total_used_cy"])),
                   mirror_checked=False, pdf_verified=False, holdout_provenance_verified=False,
                   publication_authorized=False, execution_authorized=False)
    if report is not None:
        if (not known_from or not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z", known_from)
                or datetime.strptime(known_from, "%Y-%m-%dT%H:%M:%SZ").date().isoformat() < PUBLISHED):
            raise ValueError("supply the original knowledge time at or after publication")
        target = expected(table, known_from=known_from, snapshot=RELEASE, published=PUBLISHED,
                          year=2025, as_of=PUBLISHED)
        if report != target:
            raise ValueError("mirror reply differs from the independently reconstructed table or cut")
        summary.update(mirror_checked=True, report_sha256=sha256(report).hexdigest())
    return summary


def read(path):
    if path == Path("-"):
        return sys.stdin.buffer.read(wire.LIMIT + 1)
    with path.open("rb") as source:
        return source.read(wire.LIMIT + 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("table", type=Path, help="isolated CSV transcription including the published totals")
    parser.add_argument("--report", type=Path, help="pinned mirror response, or - for stdin")
    parser.add_argument("--known-from", help="the same UTC knowledge time as the mirror")
    args = parser.parse_args()
    if (args.report is None) != (args.known_from is None) or args.table == args.report == Path("-"):
        parser.error("use --report and --known-from together, with at most one input on stdin")
    result = dict(case="mi-capacity", diagnostic_only=True)
    try:
        data = read(args.table)
        reply = None if args.report is None else read(args.report)
        result["result"] = review(data, report=reply, known_from=args.known_from)
    except OSError:
        result.update(refusals=[dict(code="FWASTE-REF-253", why="missing or unreadable state input")],
                      next_actions=[dict(kind="human", argv=[], why="Supply the isolated table and any requested mirror reply.")])
        print(json.dumps(result, sort_keys=True))
        return 5
    except (ValueError, csv.Error) as exc:
        cause = str(exc) if type(exc) is ValueError else "unable to read the original CSV"
        result.update(refusals=[dict(code="FWASTE-REF-531", why=cause)],
                      next_actions=[dict(kind="human", argv=[], why=REMEDY)])
        print(json.dumps(result, sort_keys=True))
        return 8
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
