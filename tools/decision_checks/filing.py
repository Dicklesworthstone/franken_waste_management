"""Reopen the EPA rows cited for one quantity in a national history, from a restored mirror."""
import argparse
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "week1_capture")]
import admission
import federal_mirror
import ghgrp
import payload


def read_report(stream):
    def unique(pairs):
        obj = dict(pairs)
        if len(obj) != len(pairs):
            raise ValueError("duplicate field")
        return obj

    # The entire national history is about 20 MiB. Never echo the input on an error.
    limit = 64 << 20
    raw = stream.read(limit + 1)
    try:
        if len(raw) > limit:
            raise ValueError("oversized history")
        return json.loads(raw, object_pairs_hook=unique)
    except (ValueError, RecursionError) as exc:
        raise ValueError("expected one national history of at most 64 MiB") from exc


def missing(what):
    return payload.Refusal(253, 5, what, "Run check.py national --history for this reporter and inspect the cited years and empty tables.")


def select(report, facility, year, empty):
    """Use the report only to locate evidence. Do not endorse an aggregate or a claimed absence."""
    result = report["result"]
    admission.require(report["case"] == "national" and report["diagnostic_only"] is True
                      and type(result["reporting_year"]) is int and result["reporting_year"] == 2023
                      and result["ghgrp_warc_sha256"] == ghgrp.DIGEST
                      and result["unit"] == "metric_tons", "expected the RY2023 national history in metric tons")
    if facility not in result["sites"]:
        raise missing("no such reporter in this selection")
    site = result["sites"][facility]
    if "history" not in site["disposal"]:
        raise missing("the report does not include row citations")
    history = site["disposal"]["history"]
    if year is not None:
        entries = [entry for entry in history["years"] if entry["year"] == year]
        admission.require(len(entries) <= 1 and all(type(entry["year"]) is int for entry in entries),
                          "invalid or repeated history year")
        refs = entries[0]["rows"] if entries else []
    elif empty is not None:
        refs = [ref for ref in history["empty_tables"] if ref["table"] == empty]
    else:
        refs = [history["capacity_source"]]
    if not refs:
        raise missing("no cited filing rows for this selection")
    return site, refs


def resolve(site, refs, inputs, year, empty):
    pages = site["pages"]
    admission.require(isinstance(pages, list) and isinstance(refs, list), "expected numbered pages and rows")
    inventory = ghgrp.page_inventory()
    urls = [p["url"] for p in pages]
    admission.require(all(url in inventory for url in urls) and urls == sorted(set(urls)),
                      "expected distinct, ordered HH pages")
    groups = {}
    seen = set()
    for ref in refs:
        number, row = ref["page"], ref["row"]
        admission.require(type(number) is int and 1 <= number <= len(pages), "invalid citation page")
        page = pages[number - 1]
        snapshot = admission.locate(inputs, page)
        table, count = inventory[snapshot["url"]]
        admission.require(type(row) is int and 1 <= row <= count, "invalid source row")
        if year is not None or empty is not None:
            admission.require(table in ghgrp.FIELDS and ghgrp.FIELDS[table][0] == ref["table"],
                              "wrong disposal table")
        else:
            admission.require(table == ghgrp.INFO, "wrong capacity table")
        key = snapshot["id"], row
        admission.require(key not in seen, "repeated citation")
        seen.add(key)
        groups.setdefault(number, (snapshot, []))[1].append(ref)
    return groups


def evidence(table, row, facility, ref, capacity, year, empty):
    admission.require(row["facility_id"] == facility and row["reporting_year"] == "2023",
                      "cited row belongs to a different reporter or filing year")
    if table == ghgrp.INFO:
        field = "landfill_capacity"
        amount = ghgrp.decimal(row[field])
        admission.require(amount == capacity, "capacity differs from the cited row")
        name, method = "capacity", None
    else:
        name, _, field, _ = ghgrp.FIELDS[table]
        value = ghgrp.disposal(table, row)
        if empty is not None:
            admission.require(value is None and empty == name, "the row is not an empty table marker")
            amount, method = None, None
        else:
            admission.require(value is not None and value["year"] == year and value["tons"] == ref["reported_t"]
                              and value["method"] == ref["method"], "disposal citation disagrees with the source row")
            amount, method = value["tons"], value["method"]
    return dict(page=ref["page"], row=ref["row"], table=name, source_field=field, source_value=row[field],
                reported_t=amount, method=method, disposal_year=year, empty_table=empty is not None)


def trace(report, facility, year, empty, *, store, binary, cut, pages, recover):
    try:
        site, refs = select(report, facility, year, empty)
        federal_mirror.check_pages_location(store, pages)
        inputs, receipt = federal_mirror.mirror_inventory(store, binary, cut, from_store=True)
        groups = resolve(site, refs, inputs, year, empty)
        read = federal_mirror.page_reader(store, binary, cut, pages, inputs, reuse=False, existing_only=not recover)
        rows = []
        for snapshot, citations in groups.values():
            table, records = ghgrp.page_rows(snapshot["url"], read(snapshot))
            for ref in citations:
                item = evidence(table, records[ref["row"] - 1], facility, ref, site["capacity_t"], year, empty)
                rows.append(dict(item, url=snapshot["url"], captured_at=snapshot["retrieval_time"],
                                 sha256=snapshot["payload_sha256"], cas_digest=snapshot["cas_digest"],
                                 snapshot_id=snapshot["id"], record_id=snapshot["provenance"].partition("#")[2]))
    except (KeyError, TypeError, IndexError, AttributeError) as exc:
        raise ValueError("invalid national history or row reference") from exc
    return dict(facility_id=facility, reporting_year=2023, unit="metric_tons", rows=rows,
                pages_read=len(groups), federal_mirror=receipt, cited_rows_only=True, source_only=True,
                decision_grade=False, capacity_disclosure_claim=False, export_authorized=False)


def run(args):
    if args.report == Path("-"):
        report = read_report(sys.stdin.buffer)
    else:
        with args.report.open("rb") as stream:
            report = read_report(stream)
    return trace(report, args.facility_id, args.year, args.empty_table, store=args.from_mirror,
                 binary=args.mirror_binary, cut=args.as_of, pages=args.pages or args.recover_to,
                 recover=args.recover_to is not None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, default=Path("-"), help="check.py national --history output, default stdin")
    parser.add_argument("--facility-id", required=True)
    field = parser.add_mutually_exclusive_group(required=True)
    field.add_argument("--year", type=int, help="disposal year, including every cited method")
    field.add_argument("--capacity", action="store_true", help="reported 2023 design capacity")
    field.add_argument("--empty-table", choices=("annual", "historic"), help="verify an explicit empty table marker")
    parser.add_argument("--from-mirror", type=Path, required=True)
    parser.add_argument("--mirror-binary", default="fwaste-mirror")
    parser.add_argument("--as-of", required=True, help="native read cut, YYYY-MM-DDTHH:MM:SSZ")
    output = parser.add_mutually_exclusive_group(required=True)
    output.add_argument("--pages", type=Path, help="read only from a complete private national page set")
    output.add_argument("--recover-to", type=Path, help="export just the cited pages to a new private directory")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9]{7}", args.facility_id) or args.year is not None and not 1900 <= args.year <= 2023:
        parser.error("expected a seven-digit reporter ID and a disposal year between 1900 and 2023")
    sys.exit(payload.run(lambda: run(args)))
