"""Import the anchored public capture into a new native store and prove replay and recovery."""
import argparse
import contextlib
from datetime import datetime, timedelta, timezone
import hashlib
import json
import os
from pathlib import Path
import sys
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
import admission
from admission import COUNTS, LAST_CAPTURE, canonical, require
from mirror_steps import import_args, run_step
import payload


def faults(work, call, row, count):
    path, digest, cdx, pin = payload.archive(COUNTS)
    raw = payload.verified(path, digest, 1 << 20)
    index = payload.entries(payload.verified(cdx, pin, 128 << 10), COUNTS)
    # The second cut leaves valid gzip members but omits an actual response.
    for case, end in (("truncated", -1), ("missing-response", list(index.values())[-1].offset)):
        damaged = work / case / path.name
        damaged.parent.mkdir(mode=0o700)
        with damaged.open("xb") as output:
            output.write(raw[:end])
        cause = "unexpected EOF in gzip" if case == "truncated" else f"expected {count} responses, found {count-1}"
        call(case, *import_args(row, damaged, digest, count), expected=8, refusal=531,
             source=row["source"], cause=cause)
        admission.verify(call("empty-" + case, "snapshots", "--as-known-at", LAST_CAPTURE), [])
    other = ("1" if digest[0] == "0" else "0") + digest[1:]
    call("changed-pin", *import_args(row, path, other, count), expected=8, refusal=530,
         source=row["source"], cause="archive digest differs")
    admission.verify(call("nothing-published", "snapshots", "--as-known-at", LAST_CAPTURE), [])


def read_page(call, work, step, row, *, store=None, cut=None):
    target = work / (step + ".bin")
    cut = cut or row["known_from"]
    result = call(step, "read", "--source", row["source"], "--snapshot-id", row["id"],
                  "--as-known-at", cut, "--out", target, store=store)
    require(result["as_known_at"] == cut and result["written_to"] == str(target)
            and result["byte_len"] == row["byte_len"] and canonical(result["snapshot"]) == canonical(row),
            f"{step} wrong snapshot")
    name, record = row["provenance"].removeprefix("warc:").split("#")
    page = dict(record_id=record, url=row["url"], captured_at=row["retrieval_time"], sha256=row["payload_sha256"])
    match = payload.recover(name.removesuffix(".warc.gz"), page, against=target)
    require(match["expected_cas_digest"] == row["cas_digest"], f"{step} wrong CAS object")
    return target


def check_filing(call, work, rows):
    import ghgrp

    # Resolve the same original row as the pinned site CLI, before any vintage filtering.
    sites, _ = ghgrp.read_release(history=True)
    site = sites["1000090"]
    ref = site["quantity_sources"]["capacity_source"]
    page = site["pages"][ref["page"] - 1]
    snapshot = admission.locate(rows, page)
    target = read_page(call, work, "grand-prairie-filing", snapshot)
    with target.open("rb") as stream:
        filing = json.load(stream, parse_int=str, parse_float=str)[ref["row"] - 1]
    require(ref["row"] == 447 and filing["facility_id"] == "1000090" and filing["reporting_year"] == "2023"
            and ghgrp.decimal(filing["landfill_capacity"]) == site["capacity_t"] == "10768174",
            "Grand Prairie filing changed")


def check_site_index(run, work, binary, rows):
    """Rebuild from actual native reads and compare with the independent archive route."""
    import ghgrp
    import lmop

    pages, index = work / "federal-pages", work / "federal.json"
    source = work / "archive-index.json"
    builder = [sys.executable, "-I", "-B", ROOT / "tools/decision_checks/site_index.py"]
    cut = "2026-12-01T05:46:24Z"
    for name, store, at in (("counts", work / "restored", cut),
                            ("early", work / "store", "2026-12-01T05:46:23Z"),
                            ("complete", work / "store", cut)):
        args = [*builder, "--from-mirror", store, "--mirror-binary", binary, "--as-known-at", at,
                "--pages", pages, "--out", index]
        if name != "complete":
            refusal = run_step(run, "index-" + name, args, mirror=False, bead="BD-001", expected=5, refusal=253)
            require(not pages.exists() and not index.exists() and cut in refusal["next_actions"][0]["why"],
                    f"{name} published a partial index or omitted the recovery cut")
            continue
        restored = run_step(run, "index-complete", args, mirror=False, bead="BD-001")
    archive = run_step(run, "index-archive", [*builder, "--out", source], mirror=False, bead="BD-001")
    inputs = [r for r in rows if r["url"] == lmop.URL]
    wanted = set(ghgrp.page_inventory())
    inputs.extend(r for r in rows if r["url"] in wanted)
    require(len(inputs) == 98 and {p.name for p in pages.iterdir()} == {r["payload_sha256"] for r in inputs},
            "wrong federal response set")
    for row in inputs:
        payload.verified(pages / row["payload_sha256"], row["payload_sha256"], row["byte_len"])
    mirror = dict(as_known_at=cut, known_from=cut, pages=len(inputs),
                  inventory_sha256=hashlib.sha256(canonical(inputs)).hexdigest())
    raw = source.read_bytes()
    require(index.read_bytes() == raw and archive["pin"] == "sha256:" + hashlib.sha256(raw).hexdigest()
            and archive["known_from"] == "2026-12-01T05:46:21Z" and archive["export_authorized"] is False
            and (archive["hh"], archive["lmop"]) == (1125, 2641)
            and canonical(restored) == canonical(archive | {"mirror": mirror}),
            "the federal index or receipt changed between archive and native reads")
    history = check_national(run, work / "store", binary, pages, mirror)
    check_twin_inputs(run, work, work / "store", binary, pages, mirror)
    check_state_inputs(run, work / "store", binary, pages, inputs)
    check_citations(run, work, binary, pages, mirror, inputs, history)
    check_registry(run, work, binary, pages, mirror, rows)


def check_state_inputs(run, store, binary, pages, inputs):
    """Check the original permits and signed balances before the later workbook was admitted."""
    import lmop

    command = [sys.executable, "-I", "-B", ROOT / "tools/decision_checks/check.py", "texas-source"]
    read = [*command, "--hh-store", store, "--mirror-binary", binary, "--pages", pages, "--as-of"]
    before = {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}
    cut = "2026-12-01T05:44:05Z"
    early = run_step(run, "permits-early", [*read, "2026-12-01T05:44:04Z"], mirror=False,
                     bead="BD-001", expected=5, refusal=253)
    require("result" not in early and cut in early["next_actions"][0]["why"], "missing HH recovery cut")
    archive = run_step(run, "permits-release", command, mirror=False, bead="BD-001")
    restored = run_step(run, "permits-restored", [*read, cut], mirror=False, bead="BD-001")
    filings = [r for r in inputs if r["url"] != lmop.URL]
    require(len(filings) == 97 and {r["known_from"] for r in filings} == {cut}, "wrong HH release")
    mirror = dict(as_known_at=cut, known_from=cut, pages=len(filings),
                  inventory_sha256=hashlib.sha256(canonical(filings)).hexdigest())
    result = archive["result"]
    require(result["matched"] == 76 and result["union"]["count"] == 54 and result["as_of"] == "2024-08-31"
            and result["mandatory"] == ["1007276", "1007894"], "Texas cohort or reporting period changed")
    expected = result | {"federal_mirror": mirror, "export_authorized": False}
    require(canonical(restored) == canonical(archive | {"result": expected})
            and before == {p.name: p.stat().st_mtime_ns for p in pages.iterdir()},
            "restored HH disagrees on a permit, signed balance, source or saved page")


def check_twin_inputs(run, work, store, binary, pages, mirror):
    """Compare both native input pairs to a separately decoded WARC release."""
    before = {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}
    for tool, flags, names in (("ghgrp", ["--facility-id", "1005392"], ("historic", "annual")),
                               ("lmop", [], ("ghgrp", "lmop"))):
        cmd = [sys.executable, "-I", "-B", ROOT / f"tools/week1_capture/{tool}.py", *flags]
        restored, original = work / f"mirror-{tool}", work / f"archive-{tool}"
        recover = [*cmd, "--from-mirror", store, "--mirror-binary", binary,
                   "--pages", pages, "--out", restored, "--as-known-at"]
        early = run_step(run, f"{tool}-before-admission", [*recover, "2026-12-01T05:46:23Z"],
                         bead="BD-001", mirror=False, expected=5, refusal=253)
        cut = mirror["known_from"]
        require(not restored.exists() and cut in early["next_actions"][0]["why"],
                "saved pages bypassed admission or did not name the recovery cut")
        archive = run_step(run, f"{tool}-archives", [*cmd, "--out", original], bead="BD-001", mirror=False)
        read = run_step(run, f"{tool}-mirror", [*recover, cut], bead="BD-001", mirror=False)
        argv = archive["mirror_argv"].copy()
        argv[0] = str(binary)
        for name in names:
            a, b = (base / f"{name}.json" for base in (original, restored))
            require(a.read_bytes() == b.read_bytes(), f"{tool} {name} arrays disagree")
            argv[argv.index(str(a))] = str(b)
        if tool == "lmop":
            require(argv[-2:] == ["--known-from", "2026-12-01T05:46:21Z"], "wrong WARC cut")
            argv[-1] = cut
        require(canonical(read) == canonical(dict(archive, mirror=mirror, export_authorized=False, mirror_argv=argv)),
                f"{tool} changed source evidence, output command or release")
    require(before == {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}, "twin inputs changed saved pages")


def check_national(run, store, binary, pages, mirror):
    """Recover the cited years, including repeated methods and a gap, from the same private pages."""
    query = [sys.executable, "-I", "-B", ROOT / "tools/decision_checks/check.py", "national",
             "--history", "--facility-id", "1002655", "--facility-id", "1010693",
             "--facility-id", "1000090", "--facility-id", "1000370", "--facility-id", "1000176"]
    native = [*query, "--from-mirror", store, "--mirror-binary", binary, "--pages", pages]
    cut = mirror["known_from"]
    before = {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}
    early = run_step(run, "history-before-admission", [*native, "--as-of", "2026-12-01T05:46:23Z"],
                     mirror=False, bead="BD-001", expected=5, refusal=253)
    require("result" not in early and "--as-of " + cut in early["next_actions"][0]["why"],
            "saved pages bypassed admission or the recovery cut was lost")
    archive = run_step(run, "history-archive", [*query, "--as-of", cut], mirror=False, bead="BD-001")
    restored = run_step(run, "history-mirror", [*native, "--as-of", cut], mirror=False, bead="BD-001")
    require(before == {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}, "saved pages were rewritten")
    result = archive["result"]
    reported = result["sites"]["1002655"]["disposal"]
    require(result["known_from"] == "2026-12-01T05:46:21Z" and result["as_of"] == cut
            and result["export_authorized"] is False and result["decision_grade"] is False
            and reported["repeat_rows"] == 36 and reported["history"]["first_above_2023_capacity"] == 2000
            and result["sites"]["1010693"]["disposal"]["status"] == "gap",
            "original history lost its sources, release time or limitations")
    expected = result | {"federal_mirror": mirror, "known_from": cut}
    require(canonical(restored) == canonical(archive | {"result": expected}),
            "the archive and mirror disagree on the histories or release receipt")
    return restored


def check_citations(run, work, binary, pages, mirror, inputs, history):
    """Reopen two methods from different pages, a zero, a blank, a missing year and a capacity."""
    report, folder = work / "history.json", work / "cited"
    with report.open("xb") as stream:
        stream.write(canonical(history))
    command = [sys.executable, "-I", "-B", ROOT / "tools/decision_checks/filing.py",
               "--report", report, "--from-mirror", work / "store", "--mirror-binary", binary]
    before = {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}
    earlier = [*command, "--as-of", "2026-12-01T05:46:23Z", "--pages", pages]
    year = ["--facility-id", "1002655", "--year", "1968"]
    run_step(run, "filing-early", [*earlier, *year], bead="BD-001", mirror=False, expected=5, refusal=253)
    command.extend(["--as-of", mirror["as_known_at"]])
    new = [*command, "--recover-to", folder]
    missing = run_step(run, "filing-gap", [*new, "--facility-id", "1010693", "--year", "2010"],
                       bead="BD-001", mirror=False, expected=5, refusal=253)
    require("rows" not in missing and not folder.exists(), "a gap produced a row or export")
    fresh = run_step(run, "filing-new", [*new, *year], bead="BD-001", mirror=False)
    saved = [*command, "--pages", pages]
    again = run_step(run, "filing-reused", [*saved, *year], bead="BD-001", mirror=False)
    require(canonical(fresh) == canonical(again) and fresh["federal_mirror"] == mirror
            and fresh["pages_read"] == len(fresh["rows"]) == 2 and fresh["cited_rows_only"] is True
            and fresh["export_authorized"] is fresh["decision_grade"] is False,
            "reopening the two 1968 methods changed the evidence or its scope")
    expected = set()
    for item, ordinal in zip(fresh["rows"], (7708, 6859)):
        site = history["result"]["sites"]["1002655"]
        snap = admission.locate(inputs, site["pages"][item["page"] - 1])
        expected.add(snap["payload_sha256"])
        body = payload.verified(folder / snap["payload_sha256"], snap["payload_sha256"], snap["byte_len"])
        raw = json.loads(body, parse_int=str, parse_float=str)[ordinal - 1]
        require(raw["facility_id"] == "1002655" and raw["hist_waste_disposal_year"] == "1968"
                and raw["histyr_ann_wste_disposal_qty"] == item["reported_t"] == "316700.0102"
                and raw["histyr_ann_wste_qty_mthd_used"] == item["method"] and item["row"] == ordinal
                and snap["id"] == item["snapshot_id"] and snap["cas_digest"] == item["cas_digest"],
                "a disposal amount, method or page differs from the pinned source row")
    require(len(expected) == 2 and {p.name for p in folder.iterdir()} == expected, "unexpected page export")
    for name, key, selector, number, value in (
            ("zero", "1000176", ["--year", "2017"], 408, "0"),
            ("empty", "1000370", ["--empty-table", "annual"], 3398, None),
            ("capacity", "1000090", ["--capacity"], 447, "10768174")):
        answer = run_step(run, "filing-" + name, [*saved, "--facility-id", key, *selector], bead="BD-001", mirror=False)
        row, = answer["rows"]
        require(row["row"] == number and row["reported_t"] == value and row["empty_table"] is (value is None),
                f"{name} changed the reported quantity or its source")
    require(before == {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}, "a citation changed the saved pages")


def check_registry(run, work, binary, pages, mirror, rows):
    """An unselected reporter still shares an ID. Neither a disagreement nor a missing ID may disappear."""
    import frs

    extra = work / "registry"
    query = [sys.executable, "-I", "-B", ROOT / "tools/decision_checks/check.py", "national",
             "--facility-id", "1001766", "--facility-id", "1000046", "--facility-id", "1004093"]
    native = [*query, "--from-mirror", work / "store", "--mirror-binary", binary,
              "--pages", pages, "--frs-pages", extra]
    cut = frs.CAPTURED
    early = run_step(run, "frs-before-admission", [*native, "--as-of", "2026-12-01T05:48:38Z"],
                     mirror=False, bead="BD-001", expected=5, refusal=253)
    require("result" not in early and not extra.exists() and "--as-of " + cut in early["next_actions"][0]["why"],
            "an early registry check returned a result, published bytes or missed the next cut")
    archive = run_step(run, "frs-archive", [*query, "--check-frs", "--as-of", cut], mirror=False, bead="BD-001")
    before = {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}
    restored = run_step(run, "frs-mirror", [*native, "--as-of", cut], mirror=False, bead="BD-001")
    require(before == {p.name: p.stat().st_mtime_ns for p in pages.iterdir()}, "registry changed federal pages")
    inputs = [r for r in rows if r["url"] == frs.URL]
    require(len(inputs) == 1 and [p.name for p in extra.iterdir()] == [frs.ZIP_SHA], "wrong registry response set")
    payload.verified(extra / frs.ZIP_SHA, frs.ZIP_SHA, inputs[0]["byte_len"])
    result = archive["result"]
    by_site = {key: row["registry"] for key, row in result["sites"].items()}
    require(result["known_from"] == cut and result["export_authorized"] is False
            and result["registry"]["comparisons"] == dict(same=902, different=213, missing_hh_id=10)
            and result["registry"]["shared_ids"] == 6 and len(by_site) == 3
            and by_site["1001766"]["other_hh_reporters"] == ["1001949"]
            and by_site["1000046"]["comparison"] == "different"
            and by_site["1004093"]["comparison"] == "missing_hh_id", "registry comparison lost evidence")
    receipt = dict(as_known_at=cut, known_from=cut, pages=1,
                   inventory_sha256=hashlib.sha256(canonical(inputs)).hexdigest())
    expected = result | {"federal_mirror": mirror | {"as_known_at": cut},
                         "registry": result["registry"] | {"mirror": receipt}}
    require(canonical(restored) == canonical(archive | {"result": expected}),
            "the mirror changed the crosswalk or the registry receipt")


def recover_counts(call, work, rows):
    backup, target = work / "backup", work / "restored"
    receipt = call("backup", "backup", "--dest", backup)
    digest = admission.prefix(rows)
    require(receipt["prefix_digest"] == digest, "backup covers the wrong snapshots")
    restore = ["restore-drill", "--backup", backup, "--target", target, "--expected-prefix", digest]
    call("wrong-manifest", *restore, "--expected-manifest", "sha256:" + "0" * 64, expected=8, refusal=530)
    require(not target.exists(), "bad restore created a target")
    report = call("restore", *restore, "--expected-manifest", receipt["manifest_digest"])
    require(report["prefix_matches"] is True and report["backup_prefix_digest"] == digest
            and report["restored_prefix_digest"] == digest and report["payloads_expired"] == 0
            and report["payloads_verified"] == report["snapshots_replayed"] == len(rows),
            "incomplete counts restore")
    admission.verify(call("restored-rows", "snapshots", "--as-known-at", LAST_CAPTURE, store=target), rows)
    read_page(call, work, "restored-page", rows[0], store=target)
    return receipt["manifest_digest"]


def replay(work, binary, counts_only, drill, *, transport=False, observation=None):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    work.mkdir(mode=0o700)
    root = work / "store"
    stage = [sys.executable, "-I", "-B", ROOT / "tools/week1_capture/stage.py", root]
    if counts_only:
        stage += ["--archive", COUNTS]
    bead = "BD-200" if drill else "BD-001"
    inventory = run_step(run, "stage", stage, mirror=False, bead=bead)
    archives = admission.archives(counts_only)
    require(inventory["tier"] == "T1" and inventory["source_only"] is True
            and set(inventory["archives"]) == archives.keys(), "unexpected staged archive set")
    stamps = [admission.last_stamp(name) for name in archives]
    require(next(iter(archives)) == COUNTS and stamps == sorted(stamps), "incorrect capture order")

    def call(step, verb, *args, store=None, **options):
        if options.get("mirror") is False:
            return run_step(run, step, [verb, *args], bead=bead, **options)
        location = [] if verb == "restore-drill" else ["--store", store or root]
        return run_step(run, step, [binary, verb, *location, *args], bead=bead, **options)

    expected = []
    for name, source in archives.items():
        rows = admission.release(name, source)
        first = rows[0]
        path, digest, _, _ = payload.archive(name)
        pin = inventory["archives"][name]
        size = sum(r["byte_len"] for r in rows)
        require(pin["warc_sha256"] == digest and pin["responses"] == len(rows) and pin["bytes"] == size,
                f"{name} staging discrepancy")
        if name == COUNTS:
            faults(work, call, first, len(rows))
        expected.extend(rows)
        prefix = admission.prefix(expected)
        report = dict(source=source, warc_path=str(path), warc_sha256=digest, snapshots_imported=len(rows),
                      total_bytes=size, snapshot_ids=[r["id"] for r in rows])
        for mode in ("import", "repeat"):
            result = call(f"{mode}-{name}", *import_args(first, path, digest, len(rows)), inventory=pin)
            require(canonical(result) == canonical(dict(imported_count=len(rows), report=report, prefix_digest=prefix)),
                    f"{mode} changed {name} membership, order, metadata or committed prefix")
        before = (datetime.fromtimestamp(first["known_from_secs"], timezone.utc)
                  - timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
        call("early-" + name, "read", "--source", source, "--snapshot-id", first["id"],
             "--as-known-at", before, expected=5, refusal=253, source=source)
        snapshots = call("reopen-" + name, "snapshots", "--as-known-at", first["known_from"])
        admission.verify(snapshots, expected, first["known_from"])
        if name == COUNTS:
            read_page(call, work, "original-page", first)
            manifest = recover_counts(call, work, rows)
        for row in rows:
            if row["status"] == "fetch_failed":
                call("redirect-" + name, "read", "--source", source, "--snapshot-id", row["id"],
                     "--as-known-at", LAST_CAPTURE, expected=5, refusal=256, source=source)

    final = call("all-records", "snapshots", "--as-known-at", LAST_CAPTURE)
    receipt = admission.verify(final, expected)
    require(receipt["snapshots"] == inventory["responses"], "inventory count differs")
    denied = work / "catalog"
    call("no-release-grant", "export-catalog", "--out", denied, "--as-known-at", LAST_CAPTURE,
         expected=7, refusal=250)
    require(not denied.exists(), "unauthorized catalog published")
    read_page(call, work, "original-after-replay", expected[0])
    if not counts_only and not transport:
        check_filing(call, work, expected)
        check_site_index(run, work, binary, expected)
    if drill:
        sys.path.insert(0, str(ROOT / "tests/e2e/bd-200"))
        import outage
        restored = outage.exercise(call, work, expected, manifest, read_page, observation)
        if restored is not None:
            receipt["restored_series"] = restored
        receipt["faults_in_separate_store"] = True
    receipt.update(run_id=run, counts_backup_manifest=manifest, archives=inventory["archives"])
    with (work / "receipt.json").open("xb") as output:
        output.write(canonical(receipt) + b"\n")
    return receipt


def transport_proof(work, binary):
    """Prove §57.7 from the original transport alone, before derived consumers."""
    work.mkdir(mode=0o700)
    # Keep the detailed native ADR-VER-04 lines local. Pathnames, HTTP
    # headers and snapshots never enter the published record.
    with (work / "steps.jsonl").open("x", encoding="utf-8") as log, contextlib.redirect_stdout(log):
        receipt = replay(work / "import", binary, False, False, transport=True)
    for key in ("run_id", "counts_backup_manifest"):
        receipt.pop(key)
    return receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new private output directory")
    parser.add_argument("--binary", default="fwaste-mirror")
    parser.add_argument("--observation", nargs=2, metavar=("DIR", "SHA256"),
                        help="also restore a later complete GHGRP count capture during --recovery-drill")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--counts-only", action="store_true", help="small trial with the GHGRP count archive")
    mode.add_argument("--recovery-drill", action="store_true", help="run BD-200 on the GHGRP count archive")
    mode.add_argument("--transport-only", action="store_true",
                      help="reconcile all public BD-000 archives without running later site analyses")
    options = parser.parse_args()
    if options.observation and not options.recovery_drill:
        parser.error("--observation requires --recovery-drill")
    try:
        if options.transport_only:
            binary = os.environ.get("FWASTE_MIRROR", options.binary)
            sys.exit(payload.run(lambda: transport_proof(options.work, binary)))
        replay(options.work, options.binary, options.counts_only or options.recovery_drill, options.recovery_drill,
               observation=options.observation)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError) as error:
        task = "BD-200" if options.recovery_drill else "BD-001"
        print(f"{task} admission failed: {error}. Check the capture and use a new directory.", file=sys.stderr)
        sys.exit(8)
