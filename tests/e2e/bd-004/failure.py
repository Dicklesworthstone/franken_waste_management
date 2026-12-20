"""Replay one failed GHGRP response offline. Never publish a partial batch."""
import argparse
from datetime import datetime, timedelta, timezone
import os
from pathlib import Path
import re
import sys
import uuid
import zlib

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
import admission
from admission import canonical, require
from mirror_steps import run_step
import payload
import refresh


def classify(part, row):
    """Recognize only failures we can establish from this response alone."""
    item = refresh.family("ghgrp")
    if part == "counts":
        require(row["url"] in refresh.count_urls(item), "unknown count endpoint")
    else:
        prefix, _, page = row["url"].partition("/ROWS/")
        require(part == "rows" and prefix in {item["base"] + "/" + t for t in item["tables"]},
                "unknown row endpoint")
        match = re.fullmatch(r"([0-9]+):([0-9]+)/JSON", page)
        size = item["page_rows"]
        require(match and int(match[1]) % size == 0 and int(match[2]) == int(match[1]) + size - 1,
                "unexpected pagination")
    if 400 <= row["status"] <= 599:
        return "fetch_failed", f'HTTP {row["status"]}'
    require(row["status"] == 200, "expected HTTP 200 or an HTTP error")
    if not row["body"]:
        return "incomplete_export", "empty HTTP response"
    if part == "counts":
        try:
            refresh.count_value(row["body"])
        except payload.Refusal as exc:
            if exc.code != 254:
                raise
            return "parser_incompatible", str(exc)
    raise payload.Refusal(531, 8, "no supported failure on this record",
                          "Inspect the whole capture with the release checker.")


def replay(part, capture, pins, record_id, work, binary):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    source = refresh.SOURCES["ghgrp"]
    name = source + "-" + part
    warc, cdx = (capture / (name + suffix) for suffix in (".warc.gz", ".cdx"))
    require(not capture.is_symlink() and all(p.is_file() and not p.is_symlink() for p in (warc, cdx)),
            "missing or linked diagnostic input")
    index = payload.entries(payload.verified(cdx, pins[1], 128 << 10), name)
    with warc.open("rb") as stream:
        row, = payload.record_members(stream, index, [record_id], pins[0], name)
    require(row["body"] is not None, "unavailable response body")
    status, detail = classify(part, row)
    # The new task becomes visible at diagnosis. The original WARC retains all
    # HTTP headers. The put command logs no cookies, response headers or body.
    now = datetime.now(timezone.utc)
    cut = now.strftime("%Y-%m-%dT%H:%M:%SZ")
    before = (now - timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
    snap = admission.snapshot(name, source, dict(row, headers={}), cut, refresh_pin=pins[0], failure=status)
    work.mkdir(mode=0o700)
    body = work / "failed-response"
    with body.open("xb") as out:
        out.write(row["body"])

    def call(step, *args, **options):
        return run_step(run, step, [binary, *args, "--store", work / "store"], bead="BD-004", **options)

    put = ["put", "--source", source, "--url", row["url"], "--file", body, "--tier", "T1",
           "--rights-ref", snap["rights_ref"], "--parser", snap["parser_version"],
           "--retrieval-time", row["date"], "--valid-from", snap["valid_from"], "--known-from", cut,
           "--status", status, "--http-status", row["status"], "--provenance", snap["provenance"],
           "--quarantine-detail", detail]
    for step in ("record", "repeat"):
        require(canonical(call(step, *put)) == canonical(dict(snapshot=snap, prefix_digest=admission.prefix([snap]))),
                "diagnostic snapshot or prefix changed")
    task = dict(task_id="qtask:" + snap["id"][5:], snapshot_id=snap["id"], source=source, status=status,
                detail=detail, opened_at=cut, opened_at_secs=snap["known_from_secs"])
    for when, label, tasks in ((before, "before", []), (cut, "at", [task])):
        actual = call(label + "-tasks", "quarantine", "--as-known-at", when)
        require(canonical(actual) == canonical(dict(as_known_at=when, count=len(tasks), tasks=tasks)),
                "wrong diagnostic task, time or count")
        admission.verify(call(label + "-rows", "snapshots", "--as-known-at", when), [snap] if tasks else [], when)
    result = call("status", "status", "--source", source, "--as-known-at", cut)
    require(canonical(result) == canonical(dict(source=source, as_known_at=cut, latest_snapshot=snap, expired=None)),
            "source status disagrees with failed record")
    code, refusal = (4, 254) if status == "parser_incompatible" else (5, 256)
    for step, selector in (("latest", []), ("by-id", ["--snapshot-id", snap["id"]])):
        target = work / step
        call(step, "read", "--source", source, "--as-known-at", cut, *selector, "--out", target,
             expected=code, refusal=refusal, source=source, cause=status)
        require(not target.exists(), "refused read wrote a payload")
    with (work / "receipt.json").open("xb") as stream:
        stream.write(canonical(dict(run_id=run, task=task, warc_sha256=pins[0], cdx_sha256=pins[1],
                                    record_id=record_id, export_authorized=False, diagnostic_only=True)) + b"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", choices=("counts", "rows"))
    parser.add_argument("capture", type=Path)
    parser.add_argument("work", type=Path, help="new private diagnostic directory")
    parser.add_argument("--pins", nargs=2, metavar=("WARC_SHA256", "CDX_SHA256"), required=True)
    parser.add_argument("--record-id", required=True, help="last CDX column, including angle brackets")
    parser.add_argument("--binary", default="fwaste-mirror")
    args = parser.parse_args()
    try:
        replay(args.part, args.capture, args.pins, args.record_id, args.work, args.binary)
    except payload.Refusal as exc:
        print(f"FWASTE-REF-{exc.code} {exc}. {exc.remedy}", file=sys.stderr)
        sys.exit(exc.status)
    except FileExistsError:
        print("Choose a new diagnostic directory.", file=sys.stderr)
        sys.exit(2)
    except (ValueError, KeyError, OSError, IndexError, TypeError, EOFError, zlib.error) as exc:
        print(f"FWASTE-REF-531 {exc}. Verify the WARC, CDX and record ID.", file=sys.stderr)
        sys.exit(8)
