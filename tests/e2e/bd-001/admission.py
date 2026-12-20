"""Import the anchored public capture into a new native store and prove replay and recovery."""
import argparse
from datetime import datetime, timedelta, timezone
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
import admission
from admission import COUNTS, LAST_CAPTURE, canonical, require
import harness
import payload


def run_step(run, step, command, *, expected=0, refusal=None, source=None, mirror=True):
    argv = list(map(str, command))
    start = time.monotonic()
    code, out, _, expired = harness.run(argv, 900)
    elapsed = int((time.monotonic() - start) * 1000)
    env, _ = harness.envelope_of(out)
    require(env and not expired and len(out.splitlines()) == 1, f"{step} incomplete output (exit {code})")
    codes, actions = harness.evidence(env)
    # Neither the snapshots envelope nor any HTTP metadata belongs in the transcript.
    line = dict(log="ADR-VER-04", gate="GATE-DATA-02", bead="BD-001", run_id=run, step=step,
                command=shlex.join(argv), exit_code=code, duration_ms=elapsed,
                envelope_digest="sha256:" + hashlib.sha256(out).hexdigest(),
                refusal_codes=codes, next_actions=actions)
    print(json.dumps(line, separators=(",", ":")), flush=True)
    require(code == expected and codes == ([f"FWASTE-REF-{refusal}"] if refusal else []),
            f"{step} unexpected exit {code} or refusals {codes}")
    if not mirror:
        return env
    verb = "mirror.export-catalog" if argv[1] == "export-catalog" else "mirror " + argv[1]
    require(env["fmt"] == "FMT-ENV-1" and env["verb"] == verb and env["ok"] is (code == 0)
            and type(env["exit"]) is int and env["exit"] == code and out == canonical(env) + b"\n",
            f"{step} envelope disagrees with command")
    if refusal:
        item = env["refusals"][0]
        require(env["result"] is None and item["exit"] == code and actions == [item["next"]]
                and actions[0]["why"].strip() and actions[0]["argv"],
                f"{step} refusal lacks recovery details")
        if source:
            require(source in item["cause"] or any(source in s for s in item["evidence"]),
                    f"{step} refusal does not identify {source}")
    return env["result"]


def import_args(row, path, digest, count):
    return ["import-warc", "--source", row["source"], "--warc", path, "--tier", row["tier"],
            "--rights-ref", row["rights_ref"], "--parser", row["parser_version"],
            "--valid-from", row["valid_from"], "--known-from", row["known_from"],
            "--baseline-immutable", "--staged-sha256", digest, "--expected-responses", str(count)]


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
        call(case, *import_args(row, damaged, digest, count), expected=8, refusal=531, source=row["source"])
    other = ("1" if digest[0] == "0" else "0") + digest[1:]
    call("changed-pin", *import_args(row, path, other, count), expected=8, refusal=530, source=row["source"])
    admission.verify(call("nothing-published", "snapshots", "--as-known-at", LAST_CAPTURE), [])


def read_page(call, work, step, row, *, store=None):
    target = work / (step + ".bin")
    result = call(step, "read", "--source", row["source"], "--snapshot-id", row["id"],
                  "--as-known-at", row["known_from"], "--out", target, store=store)
    require(result["as_known_at"] == row["known_from"] and result["written_to"] == str(target)
            and result["byte_len"] == row["byte_len"] and canonical(result["snapshot"]) == canonical(row),
            f"{step} wrong snapshot")
    name, record = row["provenance"].removeprefix("warc:").split("#")
    page = dict(record_id=record, url=row["url"], captured_at=row["retrieval_time"], sha256=row["payload_sha256"])
    match = payload.recover(name.removesuffix(".warc.gz"), page, against=target)
    require(match["expected_cas_digest"] == row["cas_digest"], f"{step} wrong CAS object")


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


def replay(work, binary, counts_only):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    work.mkdir(mode=0o700)
    root = work / "store"
    stage = [sys.executable, "-I", "-B", ROOT / "tools/week1_capture/stage.py", root]
    if counts_only:
        stage += ["--archive", COUNTS]
    inventory = run_step(run, "stage", stage, mirror=False)
    archives = admission.archives(counts_only)
    require(inventory["tier"] == "T1" and inventory["source_only"] is True
            and set(inventory["archives"]) == archives.keys(), "unexpected staged archive set")

    def call(step, verb, *args, store=None, **options):
        location = [] if verb == "restore-drill" else ["--store", store or root]
        return run_step(run, step, [binary, verb, *location, *args], **options)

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
            result = call(f"{mode}-{name}", *import_args(first, path, digest, len(rows)))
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
    receipt.update(run_id=run, counts_backup_manifest=manifest, archives=inventory["archives"])
    with (work / "receipt.json").open("xb") as output:
        output.write(canonical(receipt) + b"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new private output directory")
    parser.add_argument("--binary", default="fwaste-mirror")
    parser.add_argument("--counts-only", action="store_true", help="small trial with the GHGRP count archive")
    options = parser.parse_args()
    try:
        replay(options.work, options.binary, options.counts_only)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError) as error:
        print(f"BD-001 admission failed: {error}. Check the capture and use a new directory.", file=sys.stderr)
        sys.exit(8)
