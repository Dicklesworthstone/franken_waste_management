"""Prepare a pinned, read-only federal site index for fwaste site search and show."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import unicodedata

sys.path.insert(0, str(Path(__file__).resolve().parent))
import national
from national import ghgrp, lmop


def place(row):
    return {k: row[k] for k in ("name", "state", "county", "location")}


def compile_index(sites, listings, hh_at, lmop_at, *, scope, hh_sha256, lmop_sha256, workbook_sha256):
    facilities = lmop.facilities(sites)
    lmop.reconcile(facilities, listings)  # Reject duplicate IDs before building maps.
    reporters = {}
    for row in facilities:
        key = row["ghgrp_id"]
        site = sites[key]
        disposal = national.disposal(key, site)
        ref = site["quantity_sources"]["capacity_source"]
        page = site["pages"][ref["page"] - 1]
        reporters[key] = dict(place=place(row), frs_id=row["frs_id"], open_2023=site["is_open"] == "Y",
                              reported_parent=site["parent_company"], dimension=site["parent_source"],
                              capacity_source=dict(page, row=ref["row"]), capacity_t=site["capacity_t"],
                              balance=disposal["status"], cumulative_t=disposal["cumulative_t"],
                              annual_t=disposal["annual_2023_t"], missing_years=disposal["missing_years"],
                              repeated_rows=disposal["repeat_rows"])
    program = {row["lmop_id"]: dict(place=place(row), **{k: row[k] for k in (
        "alias", "ghgrp_id", "reported_owner", "reported_operator", "status", "workbook_row")})
        for row in listings}
    return dict(format="fwaste-sites-v1", scope=scope, tier="T1", use="internal_t1_lane",
                hh_at=hh_at, lmop_at=lmop_at, hh_sha256=hh_sha256, lmop_sha256=lmop_sha256,
                workbook_sha256=workbook_sha256, hh=reporters, lmop=program)


def encode(index):
    raw = json.dumps(index, separators=(",", ":"), sort_keys=True, ensure_ascii=False, allow_nan=False)
    return unicodedata.normalize("NFC", raw).encode("utf-8")


def publish(index, path):
    raw = encode(index)
    if len(raw) > 32 << 20:
        raise ValueError("index exceeds the CLI read limit")
    # A partial write cannot replace an earlier index or issue a valid receipt.
    with os.fdopen(os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())
    return dict(pin="sha256:" + hashlib.sha256(raw).hexdigest(), scope=index["scope"],
                known_from=max(index["hh_at"], index["lmop_at"]), hh=len(index["hh"]),
                lmop=len(index["lmop"]), export_authorized=False)


def build(args):
    sites, hh_at = ghgrp.read_release(args.warc, include_parents=True, history=True, stage=args.stage)
    listings, lmop_at = lmop.read_landfills(args.lmop_warc, catalogue=True, stage=args.stage)
    index = compile_index(sites, listings, hh_at, lmop_at, scope="bd-000", hh_sha256=ghgrp.DIGEST,
                          lmop_sha256=lmop.DIGEST, workbook_sha256=lmop.XLSX)
    return publish(index, args.out)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--warc", type=Path, default=ghgrp.WARC)
    parser.add_argument("--lmop-warc", type=Path, default=lmop.WARC)
    parser.add_argument("--stage", type=Path, help="also check each selected response against this T1 stage")
    parser.add_argument("--out", type=Path, required=True, help="new file under a private data directory")
    options = parser.parse_args()
    sys.exit(ghgrp.run(lambda: build(options)))
