"""Read the same pinned federal release for the site index and national diagnostics."""
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "week1_capture"))
import admission
import frs
import ghgrp
import lmop
import payload

# SHA-256 of the ordered, canonical snapshot rows produced independently by
# --check-mirror from the anchored BD-000 archives. This binds the headers,
# payloads, provenance, rights, parser and both clocks *before* any page export.
MIRROR_INVENTORY = "70f4d4ae30d3dd7248bad5ff0d2f9a010adaf03b7e2577db6a7aa7f825cae9aa"
MIRROR_CUT = "2026-12-01T05:46:24Z"
# The 97 HH pages are a separate admission, before the LMOP workbook.
# Reproduce this commitment from the anchored HH inventory alone.
HH_INVENTORY = "bb1d53435576e85adb108aba58bbf7c1f44549c034eecd0274b0d893eb49d29c"
HH_CUT = "2026-12-01T05:44:05Z"
# One ECHO response. Independently reproducible from admission.release("epa.echo-fetch", "epa.echo")
# filtered to frs.URL. The ECHO capture completes after the federal site index.
FRS_INVENTORY = "2a7f61213cd86f77e921575592c09d998fa92506d365e72dfd2e8213058c05f6"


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
    except FileNotFoundError as error:
        raise ghgrp.Refusal(253, 5, "missing mirror executable",
                            "Pass --mirror-binary with the path to fwaste-mirror.") from error
    except subprocess.TimeoutExpired as error:
        raise ghgrp.Refusal(531, 8, f"{source} {verb} timed out", "Check the store and retry.") from error


def snapshot_rows(result, source, wanted, cut, *, known=MIRROR_CUT):
    rows = result.get("snapshots")
    admission.require(set(result) == {"as_known_at", "count", "snapshots"} and result["as_known_at"] == cut
                      and isinstance(rows, list) and type(result["count"]) is int and result["count"] == len(rows)
                      and all(isinstance(r, dict) and r.get("source") == source and isinstance(r.get("url"), str)
                              for r in rows), f"invalid {source} inventory")
    selected = [r for r in rows if r["url"] in wanted]
    if {r["url"] for r in selected} != wanted:
        raise ghgrp.Refusal(253, 5, f"incomplete {source} inventory at {cut}",
                            f"Use the full BD-001 store with --as-known-at {known} or later.")
    admission.require(len(selected) == len(wanted), f"repeated page for {source}")
    return selected


def check_store(store, cut):
    if datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" != cut:
        raise ValueError("expected a UTC --as-known-at to the second")
    db = store / "mirror.db"
    if store.is_symlink() or db.is_symlink() or not db.is_file() or not db.stat().st_size:
        raise ghgrp.Refusal(253, 5, "missing native mirror", "Choose an initialized BD-001 store.")


def mirror_inventory(store, binary, cut, *, from_store):
    check_store(store, cut)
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
    if cut < known:
        raise ghgrp.Refusal(253, 5, "incomplete federal mirror at this cut",
                            f"Retry with --as-known-at {known} or later.")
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


def check_saved_pages(pages, inputs, *, flag="--pages", filings_only=False):
    """A previous export is read-only. Never fill holes in it or mix releases."""
    info = pages.lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise ghgrp.Refusal(531, 8, "unsafe federal page directory",
                            f"Use a private {flag} directory you own, without symlinks or group or public access.")
    wanted = {r["payload_sha256"] for r in inputs}
    with os.scandir(pages) as files:
        for entry in files:
            # A national directory can serve an earlier filing-only read.
            # Do not open or count its later workbook as evidence.
            if filings_only and entry.name == lmop.XLSX and entry.is_file(follow_symlinks=False):
                continue
            if entry.name not in wanted or not entry.is_file(follow_symlinks=False):
                raise ghgrp.Refusal(531, 8, "unexpected entry in federal pages",
                                    f"Supply only the complete response set or choose a new {flag} directory.")
            wanted.remove(entry.name)
    if wanted:
        raise ghgrp.Refusal(253, 5, "missing federal pages",
                            f"Supply the complete export or use a new {flag} directory to recover it.")


def check_destination(store, pages, output, *, reuse=False):
    """Keep derived files out of the store and the independently verified response set."""
    if output.exists() or output.is_symlink():
        raise FileExistsError
    dest = output.resolve()
    if dest.is_relative_to(store.resolve()):
        raise ValueError("choose a new output outside the native store")
    if pages is not None:
        if not reuse and (pages.exists() or pages.is_symlink()):
            raise FileExistsError
        folder = pages.resolve()
        if dest.is_relative_to(folder) or folder.is_relative_to(dest):
            raise ValueError("use distinct locations for the output and recovered pages")


def check_pages_location(store, pages, *, flag="--pages"):
    if pages is not None and pages.resolve().is_relative_to(store.resolve()):
        raise ghgrp.Refusal(531, 8, "pages inside the native store",
                            f"Choose a private {flag} directory outside the store.")


def page_reader(store, binary, cut, pages, inputs, *, reuse, flag="--pages", existing_only=False,
                filings_only=False):
    """Verify every native read, including the ones whose HTTP bytes are already on disk."""
    saved = pages is not None and (reuse or existing_only) and (pages.is_symlink() or pages.exists())
    if pages is not None:
        if saved:
            check_saved_pages(pages, inputs, flag=flag, filings_only=filings_only)
        elif existing_only:
            raise ghgrp.Refusal(253, 5, "missing saved pages",
                                f"Choose the existing national {flag} directory or recover the cited pages separately.")
        else:
            pages.mkdir(mode=0o700)

    def read(row):
        path = None if pages is None else pages / row["payload_sha256"]
        # Even a matching page cannot authorize a read at a different cut or after expiry.
        out = None if saved else path
        args = [] if out is None else ["--out", out]
        job = invoke(binary, "read", store, row["source"], cut, "--snapshot-id", row["id"], *args)
        check_read(job.stdout, job.returncode, row, cut, out)
        if path is not None:
            return verified_body(path, row)

    return read


def compile_hh(inputs, read, *, parents, history):
    responses = (dict(url=r["url"], status=r["http_status"], date=r["retrieval_time"],
                      sha256=r["payload_sha256"], body=read(r)) for r in inputs)
    return ghgrp.compile_sites(ghgrp.pages(responses), include_parents=parents, history=history)


def read_mirror(store, binary, cut, pages=None, *, history=True, reuse=False, catalogue=True):
    check_pages_location(store, pages)
    inputs, receipt = mirror_inventory(store, binary, cut, from_store=pages is not None)
    read = page_reader(store, binary, cut, pages, inputs, reuse=reuse)
    if pages is None:
        for row in inputs:
            read(row)
        return receipt, None
    workbook, *reports = inputs
    listings = lmop.workbook(read(workbook), catalogue=catalogue)
    sites = compile_hh(reports, read, parents=catalogue, history=history)
    return receipt, (sites, listings, max(r["retrieval_time"] for r in reports), workbook["retrieval_time"])


class FilingStore(NamedTuple):
    store: Path
    pages: Path
    binary: str
    cut: str


def filing_sites(source, *, include_parents=False):
    """Read all reporters before resolving any shared permits or ranking tasks."""
    if not isinstance(source, FilingStore):
        return ghgrp.read_sites(source, include_parents=include_parents), None
    store, pages, binary, cut = source
    try:
        check_pages_location(store, pages)
        check_store(store, cut)
        name = admission.public_sources()["epa.ghgrp_hh_tt-rows"]
        # Discover the frozen rows at admission, recheck each at the user's cut.
        at = min(HH_CUT, cut)
        job = invoke(binary, "snapshots", store, name, at)
        result = mirror_result(job.stdout, job.returncode, "snapshots", name, at, HH_CUT)
        rows = snapshot_rows(result, name, set(ghgrp.page_inventory()), at, known=HH_CUT)
        digest = hashlib.sha256(admission.canonical(rows)).hexdigest()
        if digest != HH_INVENTORY:
            raise ghgrp.Refusal(530, 8, "HH inventory differs from the pinned release",
                                "Reconcile the 97 HH pages with the anchored EPA rows archive.")
        admission.require(all(row["known_from"] == HH_CUT for row in rows), "wrong HH admission time")
        if cut < HH_CUT:
            raise ghgrp.Refusal(253, 5, "incomplete HH release", f"Retry with --as-of {HH_CUT} or later.")
        read = page_reader(store, binary, cut, pages, rows, reuse=True, filings_only=True)
        sites = compile_hh(rows, read, parents=include_parents, history=False)
        return sites, dict(as_known_at=cut, known_from=HH_CUT, pages=len(rows), inventory_sha256=digest)
    except ghgrp.Refusal as exc:
        remedy = exc.remedy.replace("--as-known-at", "--as-of").replace("--from-mirror", "--hh-store")
        raise ghgrp.Refusal(exc.code, exc.status, str(exc), remedy) from exc
    except FileNotFoundError as exc:
        raise ghgrp.Refusal(253, 5, "missing mirror input or page directory parent",
                            "Check the BD-001 store, executable and parent of --pages.") from exc


def with_filing_source(report, receipt):
    if receipt is not None:
        report.update(federal_mirror=receipt, export_authorized=False)
        if "known_from" in report:
            report["known_from"] = max(report["known_from"], receipt["known_from"])
    return report


def registry_reader(store, binary, cut, pages, frs_pages):
    """Check the frozen ECHO inventory before exporting anything. Read the ZIP only when needed."""
    check_pages_location(store, pages)
    check_pages_location(store, frs_pages, flag="--frs-pages")
    base, extra = pages.resolve(), frs_pages.resolve()
    if base.is_relative_to(extra) or extra.is_relative_to(base):
        raise ghgrp.Refusal(531, 8, "overlapping response directories",
                            "Choose separate, non-nested --pages and --frs-pages directories.")
    if cut < frs.CAPTURED:
        raise ghgrp.Refusal(253, 5, "ECHO registry evidence was not yet available",
                            f"Omit --frs-pages or select --as-of {frs.CAPTURED} or later.")
    check_store(store, cut)
    source = admission.public_sources()["epa.echo-fetch"]
    at = frs.CAPTURED
    job = invoke(binary, "snapshots", store, source, at)
    result = mirror_result(job.stdout, job.returncode, "snapshots", source, at, at)
    rows = snapshot_rows(result, source, {frs.URL}, at, known=at)
    digest = hashlib.sha256(admission.canonical(rows)).hexdigest()
    if digest != FRS_INVENTORY:
        raise ghgrp.Refusal(530, 8, "ECHO registry inventory differs from BD-000",
                            "Reconcile the mirror with the original EPA ECHO capture.")
    receipt = dict(as_known_at=cut, known_from=at, pages=1, inventory_sha256=digest)

    def recover():
        try:
            read = page_reader(store, binary, cut, frs_pages, rows, reuse=True, flag="--frs-pages")
            return receipt, read(rows[0])
        except FileNotFoundError as exc:
            raise ghgrp.Refusal(253, 5, "missing registry page or parent directory",
                                "Restore the full response or choose a new --frs-pages in an existing directory.") from exc

    return recover
