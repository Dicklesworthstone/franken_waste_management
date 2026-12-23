"""Prepare a pinned, read-only federal site index for fwaste site search and show."""
import argparse
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import unicodedata

sys.path.insert(0, str(Path(__file__).resolve().parent))
import national
from national import ghgrp, lmop
import admission
import payload

# SHA-256 of the ordered, canonical snapshot rows produced independently by
# --check-mirror from the anchored BD-000 archives. This binds the headers,
# payloads, provenance, rights, parser and both clocks *before* any page export.
MIRROR_INVENTORY = "70f4d4ae30d3dd7248bad5ff0d2f9a010adaf03b7e2577db6a7aa7f825cae9aa"
MIRROR_CUT = "2026-12-01T05:46:24Z"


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


def mirror_result(raw, code, verb, source, cut, known):
    try:
        env = json.loads(raw)
        if not isinstance(env, dict) or raw != admission.canonical(env) + b"\n":
            raise ValueError
    except (ValueError, RecursionError) as error:
        raise ghgrp.Refusal(531, 8, "malformed mirror response", "Check the mirror binary.") from error
    admission.check_context(env)
    admission.require(env["verb"] == "mirror " + verb and type(env["exit"]) is int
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
        remedy = action["why"].replace("<src>", source)
        if cut < known:
            remedy += f" Retry with --as-known-at {known} or later."
        else:
            remedy += " Check the pinned archive and the mirror cut."
        raise ghgrp.Refusal(int(item["code"][-3:]), code, f"{source} unavailable at {cut}", remedy)
    admission.require(env["refusals"] == [] and env["next_actions"] == [] and isinstance(env["result"], dict)
                      and env["result"].get("as_known_at") == cut, "unexpected mirror result or cut")
    return env["result"]


def check_read(raw, code, row, cut, out=None):
    result = mirror_result(raw, code, "read", row["source"], cut, row["known_from"])
    expected = dict(as_known_at=cut, byte_len=row["byte_len"], snapshot=row,
                    written_to=None if out is None else str(out))
    admission.require(row["known_from"] <= cut and row["status"] == "admitted" and row["http_status"] == 200
                      and admission.canonical(result) == admission.canonical(expected),
                      f'{row["source"]} does not match the pinned page at this cut')


def invoke(binary, verb, store, source, cut, *args):
    command = [binary, verb, "--store", store, "--source", source, "--as-known-at", cut, *args]
    try:
        return subprocess.run(command, capture_output=True, check=False, timeout=60)
    except subprocess.TimeoutExpired as error:
        raise ghgrp.Refusal(531, 8, f"{source} {verb} timed out", "Check the store and retry.") from error


def snapshot_rows(result, source, wanted, cut):
    rows = result.get("snapshots")
    admission.require(set(result) == {"as_known_at", "count", "snapshots"} and result["as_known_at"] == cut
                      and isinstance(rows, list) and type(result["count"]) is int and result["count"] == len(rows)
                      and all(isinstance(r, dict) and r.get("source") == source and isinstance(r.get("url"), str)
                              for r in rows), f"invalid {source} inventory")
    selected = [r for r in rows if r["url"] in wanted]
    if {r["url"] for r in selected} != wanted:
        raise ghgrp.Refusal(253, 5, f"incomplete {source} inventory at {cut}",
                            f"Use the full BD-001 store with --as-known-at {MIRROR_CUT} or later.")
    admission.require(len(selected) == len(wanted), f"repeated page for {source}")
    return selected


def mirror_inventory(store, binary, cut, *, from_store):
    if datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" != cut:
        raise ValueError("expected a UTC --as-known-at to the second")
    db = store / "mirror.db"
    if store.is_symlink() or db.is_symlink() or not db.is_file() or not db.stat().st_size:
        raise ghgrp.Refusal(253, 5, "missing native mirror", "Choose an initialized BD-001 store.")
    # Verify the exact workbook and HH page set, including pages with no RY2023 rows.
    # The last response in the LMOP archive is later than this workbook's retrieval time.
    inputs = []
    sources = admission.public_sources()
    for name, wanted in (("epa.lmop-fetch", {lmop.URL}), ("epa.ghgrp_hh_tt-rows", set(ghgrp.page_inventory()))):
        source = sources[name]
        if from_store:
            # Resolve the frozen release only. Later revisions can have the same URL.
            at = min(cut, MIRROR_CUT)
            job = invoke(binary, "snapshots", store, source, at)
            result = mirror_result(job.stdout, job.returncode, "snapshots", source, at, MIRROR_CUT)
            inputs.extend(snapshot_rows(result, source, wanted, at))
        else:
            selected = [r for r in admission.release(name, source) if r["url"] in wanted]
            admission.require(len(selected) == len(wanted) and {r["url"] for r in selected} == wanted,
                              f"missing or repeated page in {name}")
            inputs.extend(selected)
    return inputs, inventory_receipt(inputs, cut)


def inventory_receipt(inputs, cut):
    digest = hashlib.sha256(admission.canonical(inputs)).hexdigest()
    if digest != MIRROR_INVENTORY:
        raise ghgrp.Refusal(530, 8, "federal mirror inventory differs from BD-000",
                            "Reconcile the store with the original archives using --check-mirror.")
    known = max(row["known_from"] for row in inputs)
    admission.require(known == MIRROR_CUT, "native release time changed")
    return dict(as_known_at=cut, known_from=known, pages=len(inputs), inventory_sha256=digest)


def verified_body(path, row):
    """Parse the same bytes we check, never reopen the path or reach into the mirror CAS."""
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(path, flags), "rb") as stream:
        info = os.fstat(stream.fileno())
        size = row["byte_len"]
        admission.require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size == size,
                          "unsafe or incomplete mirror page")
        body = stream.read(size + 1)
    if (len(body) != size or hashlib.sha256(body).hexdigest() != row["payload_sha256"]
            or "sha256:" + payload.cas_hex(body) != row["cas_digest"]):
        raise ghgrp.Refusal(530, 8, f'{row["source"]} page digest mismatch',
                            "Check the restored store and retry in a new private directory.")
    return body


def read_mirror(store, binary, cut, pages=None):
    inputs, receipt = mirror_inventory(store, binary, cut, from_store=pages is not None)
    if pages is not None:
        pages.mkdir(mode=0o700)

    def read(row):
        out = None if pages is None else pages / row["payload_sha256"]
        args = [] if out is None else ["--out", out]
        job = invoke(binary, "read", store, row["source"], cut, "--snapshot-id", row["id"], *args)
        check_read(job.stdout, job.returncode, row, cut, out)
        if out is not None:
            return verified_body(out, row)

    if pages is None:
        for row in inputs:
            read(row)
        return receipt, None
    workbook, *reports = inputs
    listings = lmop.workbook(read(workbook), catalogue=True)
    responses = (dict(url=r["url"], status=r["http_status"], date=r["retrieval_time"],
                      sha256=r["payload_sha256"], body=read(r)) for r in reports)
    sites = ghgrp.compile_sites(ghgrp.pages(responses), include_parents=True, history=True)
    return receipt, (sites, listings, max(r["retrieval_time"] for r in reports), workbook["retrieval_time"])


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
