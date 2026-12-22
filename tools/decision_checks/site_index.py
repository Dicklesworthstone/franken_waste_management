"""Prepare a pinned, read-only federal site index for fwaste site search and show."""
import argparse
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import unicodedata

sys.path.insert(0, str(Path(__file__).resolve().parent))
import national
from national import ghgrp, lmop
import admission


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


def check_read(raw, code, row, cut):
    """A successful read without --out verifies the stored bytes inside the native mirror."""
    try:
        env = json.loads(raw)
        admission.require(isinstance(env, dict) and raw == admission.canonical(env) + b"\n",
                          "expected a canonical mirror read")
    except (ValueError, RecursionError) as error:
        raise ghgrp.Refusal(531, 8, "malformed mirror response", "Check the mirror binary.") from error
    admission.check_context(env)
    admission.require(env["verb"] == "mirror read" and type(env["exit"]) is int
                      and env["exit"] == code and env["ok"] is (code == 0), "wrong mirror operation or exit")
    if code:
        items = env["refusals"]
        admission.require(isinstance(items, list) and len(items) == 1 and isinstance(items[0], dict)
                          and env["result"] is None, "missing typed mirror refusal")
        item = items[0]
        action = item.get("next")
        admission.require(re.fullmatch("FWASTE-REF-[0-9]{3}", str(item.get("code")))
                          and code in range(3, 10) and item.get("exit") == code
                          and env["next_actions"] == [action] and isinstance(action, dict)
                          and isinstance(action.get("why"), str) and action["why"].strip(),
                          "unusable mirror refusal")
        remedy = action["why"].replace("<src>", row["source"])
        if cut < row["known_from"]:
            remedy += f' Retry with --as-known-at {row["known_from"]} or later.'
        else:
            remedy += " Check the pinned archive and the mirror cut."
        raise ghgrp.Refusal(int(item["code"][-3:]), code, f'{row["source"]} unavailable at {cut}', remedy)
    expected = dict(as_known_at=cut, byte_len=row["byte_len"], snapshot=row, written_to=None)
    admission.require(row["known_from"] <= cut and row["status"] == "admitted" and row["http_status"] == 200
                      and env["refusals"] == [] and env["next_actions"] == []
                      and admission.canonical(env["result"]) == admission.canonical(expected),
                      f'{row["source"]} does not match the pinned page at this cut')


def check_mirror(store, binary, cut):
    if datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" != cut:
        raise ValueError("expected a UTC --as-known-at to the second")
    db = store / "mirror.db"
    if store.is_symlink() or db.is_symlink() or not db.is_file() or not db.stat().st_size:
        raise ghgrp.Refusal(253, 5, "missing native mirror", "Choose an initialized BD-001 store.")
    # Verify the exact workbook and HH page set, including pages with no RY2023 rows.
    # The last response in the LMOP archive is later than this workbook's retrieval time.
    checked = []
    for name, wanted in (("epa.lmop-fetch", {lmop.URL}), ("epa.ghgrp_hh_tt-rows", set(ghgrp.page_inventory()))):
        source = admission.public_sources()[name]
        selected = [r for r in admission.release(name, source) if r["url"] in wanted]
        admission.require(len(selected) == len(wanted) and {r["url"] for r in selected} == wanted,
                          f"missing or repeated page in {name}")
        for row in selected:
            command = [binary, "read", "--store", store, "--source", source, "--snapshot-id", row["id"],
                       "--as-known-at", cut]
            try:
                result = subprocess.run(command, capture_output=True, check=False, timeout=60)
            except subprocess.TimeoutExpired as error:
                raise ghgrp.Refusal(531, 8, f"{source} read timed out", "Check the store and retry.") from error
            check_read(result.stdout, result.returncode, row, cut)
            checked.append(row)
    return dict(as_known_at=cut, known_from=max(row["known_from"] for row in checked), pages=len(checked),
                inventory_sha256=hashlib.sha256(admission.canonical(checked)).hexdigest())


def build(args):
    mirror = check_mirror(args.check_mirror, args.mirror_binary, args.as_known_at) if args.check_mirror else None
    sites, hh_at = ghgrp.read_release(args.warc, include_parents=True, history=True, stage=args.stage)
    listings, lmop_at = lmop.read_landfills(args.lmop_warc, catalogue=True, stage=args.stage)
    index = compile_index(sites, listings, hh_at, lmop_at, scope="bd-000", hh_sha256=ghgrp.DIGEST,
                          lmop_sha256=lmop.DIGEST, workbook_sha256=lmop.XLSX)
    receipt = publish(index, args.out)
    if mirror:
        receipt["mirror"] = mirror
    return receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--warc", type=Path, default=ghgrp.WARC)
    parser.add_argument("--lmop-warc", type=Path, default=lmop.WARC)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--stage", type=Path, help="also check each selected response against this T1 stage")
    source.add_argument("--check-mirror", type=Path, help="require verified native reads before publishing")
    parser.add_argument("--mirror-binary")
    parser.add_argument("--as-known-at", help="UTC cut for --check-mirror")
    parser.add_argument("--out", type=Path, required=True, help="new file under a private data directory")
    options = parser.parse_args()
    if (options.check_mirror is None) != (options.as_known_at is None):
        parser.error("supply --check-mirror and --as-known-at together")
    if options.mirror_binary is not None and options.check_mirror is None:
        parser.error("--mirror-binary requires --check-mirror")
    if options.mirror_binary is None:
        options.mirror_binary = "fwaste-mirror"
    sys.exit(ghgrp.run(lambda: build(options)))
