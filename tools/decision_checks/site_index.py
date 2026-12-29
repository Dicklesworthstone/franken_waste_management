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
from federal_mirror import read_mirror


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


def write_new(raw, path):
    if len(raw) > 32 << 20:
        raise ValueError("index exceeds the CLI read limit")
    # A partial write cannot replace an earlier index or issue a valid receipt.
    with os.fdopen(os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())


def publish(index, path):
    raw = encode(index)
    write_new(raw, path)
    return dict(pin="sha256:" + hashlib.sha256(raw).hexdigest(), scope=index["scope"],
                known_from=max(index["hh_at"], index["lmop_at"]), hh=len(index["hh"]),
                lmop=len(index["lmop"]), export_authorized=False)


def build(args):
    mirror, records = None, None
    store = args.from_mirror or args.check_mirror
    if store:
        outputs = [args.out] + ([args.pages] if args.pages else [])
        if any(path.resolve().is_relative_to(store.resolve()) for path in outputs):
            raise ValueError("keep the index and recovered pages outside the native store")
        if any(path.exists() or path.is_symlink() for path in outputs):
            raise FileExistsError
        if args.pages and (args.out.resolve().is_relative_to(args.pages.resolve())
                           or args.pages.resolve().is_relative_to(args.out.resolve())):
            raise ValueError("use distinct locations for the index and recovered pages")
        mirror, records = read_mirror(store, args.mirror_binary, args.as_known_at, args.pages)
    if records is None:
        sites, hh_at = ghgrp.read_release(args.warc or ghgrp.WARC, include_parents=True, history=True,
                                         stage=args.stage)
        listings, lmop_at = lmop.read_landfills(args.lmop_warc or lmop.WARC, catalogue=True, stage=args.stage)
    else:
        sites, listings, hh_at, lmop_at = records
    index = compile_index(sites, listings, hh_at, lmop_at, scope="bd-000", hh_sha256=ghgrp.DIGEST,
                          lmop_sha256=lmop.DIGEST, workbook_sha256=lmop.XLSX)
    receipt = publish(index, args.out)
    if mirror:
        receipt["mirror"] = mirror
    return receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--warc", type=Path)
    parser.add_argument("--lmop-warc", type=Path)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--stage", type=Path, help="also check each selected response against this T1 stage")
    source.add_argument("--check-mirror", type=Path, help="require verified native reads before publishing")
    source.add_argument("--from-mirror", type=Path, help="rebuild from the BD-001 mirror alone, without WARCs")
    parser.add_argument("--pages", type=Path, help="new private directory for --from-mirror response bytes")
    parser.add_argument("--mirror-binary")
    parser.add_argument("--as-known-at", help="UTC cut for --check-mirror or --from-mirror")
    parser.add_argument("--out", type=Path, required=True, help="new file under a private data directory")
    options = parser.parse_args()
    store = options.from_mirror or options.check_mirror
    if (options.from_mirror is None) != (options.pages is None):
        parser.error("supply --from-mirror and --pages together")
    if options.from_mirror and (options.warc or options.lmop_warc):
        parser.error("--from-mirror cannot be combined with archive paths")
    if (store is None) != (options.as_known_at is None):
        parser.error("supply --check-mirror or --from-mirror together with --as-known-at")
    if options.mirror_binary is not None and store is None:
        parser.error("--mirror-binary requires --check-mirror or --from-mirror")
    if options.mirror_binary is None:
        options.mirror_binary = "fwaste-mirror"
    sys.exit(ghgrp.run(lambda: build(options)))
