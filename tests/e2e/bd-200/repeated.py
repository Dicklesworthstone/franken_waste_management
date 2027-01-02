"""Keep two actual count releases distinct even if all their response bytes are identical."""
from collections import Counter
from datetime import datetime, timedelta
import hashlib
from pathlib import Path
import sys

import admission
from admission import COUNTS, canonical, require
from mirror_steps import import_args
import payload
import refresh
import stage


def imported(call, store, step, release, history):
    files, batches, _ = release
    rows = batches[COUNTS]
    path, digest, _, _ = files[COUNTS]
    first = rows[0]
    args = import_args(first, path, digest, len(rows))
    if any(r["valid_from"] != first["valid_from"] for r in rows):
        args.append("--retrieval-days")
    result = call(step, *args, store=store)
    report = dict(source=first["source"], warc_path=str(path), warc_sha256=digest,
                  snapshots_imported=len(rows), total_bytes=sum(r["byte_len"] for r in rows),
                  snapshot_ids=[r["id"] for r in rows])
    expected = dict(imported_count=len(rows), prefix_digest=admission.prefix(history + rows), report=report)
    require(canonical(result) == canonical(expected), f"{step} changed the selected release")


def interrupt(call, work, baseline, observation):
    """Stop just before the last response. The previous complete release must remain visible."""
    directory, pin = observation
    releases = refresh.series("counts", [(Path(directory), pin)])
    first, later = releases
    require(canonical(first[1][COUNTS]) == canonical(baseline), "wrong original release")
    store = work / "series"
    files = {f"{i}/{COUNTS}": paths[COUNTS] for i, (paths, _, _) in enumerate(releases)}
    staged = stage.materialize(store, files)
    require(staged["source_only"] is True and staged["tier"] == "T1"
            and staged["responses"] == 2 * len(baseline), "incomplete count stage")
    imported(call, store, "series-original", first, [])

    path, digest, cdx, index_pin = later[0][COUNTS]
    rows = later[1][COUNTS]
    last = rows[-1]
    cut = last["known_from"]
    index = payload.entries(payload.verified(cdx, index_pin, 128 << 10), COUNTS)
    partial = work / "partial" / path.name
    partial.parent.mkdir(mode=0o700)
    with partial.open("xb") as output:
        output.write(payload.verified(path, digest, 1 << 20)[:list(index.values())[-1].offset])
    args = import_args(rows[0], partial, digest, len(rows))
    if any(r["valid_from"] != rows[0]["valid_from"] for r in rows):
        args.append("--retrieval-days")
    call("series-interrupted", *args, store=store, expected=8, refusal=531, source=last["source"],
         cause=f"expected {len(rows)} responses, found {len(rows)-1}")
    only_first = call("series-withheld", "snapshots", "--as-known-at", cut, store=store)
    admission.verify(only_first, baseline, cut)
    refused = work / "withheld.bin"
    call("series-missing", "read", "--source", last["source"], "--snapshot-id", rows[0]["id"],
         "--as-known-at", cut, "--out", refused, store=store, expected=5, refusal=253, source=last["source"])
    require(not refused.exists(), "a partial release supplied a response")
    return releases


def keyed(records):
    """A body belongs to its own URL, WARC ID and retrieval time. Preserve multiplicity."""
    return Counter((r["url"], r["record_id"], r["date"], hashlib.sha256(r["body"]).hexdigest()) for r in records)


def compare_release(call, work, store, index, release, cut):
    paths, batches, _ = release
    original = list(stage.responses(COUNTS, paths[COUNTS]))
    actual = []
    example = None
    for number, row in enumerate(batches[COUNTS]):
        label = f"series-{index}-read-{number + 1}"
        path = work / (label + ".bin")
        raw = {}
        report = call(label, "read", "--source", row["source"], "--snapshot-id", row["id"],
                      "--as-known-at", cut, "--out", path, store=store, originals=raw)
        admission.verify_read(report, row, cut, path)
        snap = report["snapshot"]
        body = path.read_bytes()
        record = snap["provenance"].split("#", 1)[1]
        actual.append(dict(url=snap["url"], date=snap["retrieval_time"], status=snap["http_status"],
                           record_id=record, body=body))
        if snap["url"].endswith("/hh_landfill_info/COUNT/JSON"):
            page = work / f"series-{index}.page"
            receipt = work / f"series-{index}.read"
            with page.open("xb") as dest:
                dest.write(canonical(dict(url=snap["url"], record_id=record, captured_at=snap["retrieval_time"],
                                          sha256=snap["payload_sha256"])))
            with receipt.open("xb") as dest:
                dest.write(raw[label])
            example = (page, receipt, path, row)
    inventory = keyed(original)
    require(keyed(actual) == inventory, f"release {index} changed a response, key or multiplicity")
    family = refresh.family("counts")
    require(refresh.counts(family, original) == refresh.counts(family, actual),
            f"release {index} changed a source count")
    require(example is not None, "missing landfill response")
    return inventory, example


def finish(call, work, releases, observation):
    first, later = releases
    store = work / "series"
    baseline, additions = first[1][COUNTS], later[1][COUNTS]
    rows = baseline + additions
    cut = later[2]["known_from"]
    prior = (datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ") - timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
    imported(call, store, "series-retry", later, baseline)
    prefix = admission.prefix(rows)
    admission.verify(call("series-before", "snapshots", "--as-known-at", prior, store=store), baseline, prior)
    admission.verify(call("series-both", "snapshots", "--as-known-at", cut, store=store), rows, cut)
    backup, restored = work / "both-backup", work / "both-restored"
    receipt = call("series-backup", "backup", "--dest", backup, store=store)
    require(receipt["prefix_digest"] == prefix, "series backup differs from admitted releases")
    report = call("series-restore", "restore-drill", "--backup", backup, "--target", restored,
                  "--expected-prefix", prefix, "--expected-manifest", receipt["manifest_digest"])
    require(report["prefix_matches"] is True and report["restored_prefix_digest"] == prefix
            and report["payloads_verified"] == report["snapshots_replayed"] == len(rows)
            and report["payloads_expired"] == 0, "incomplete series restore")
    admission.verify(call("restored-before", "snapshots", "--as-known-at", prior, store=restored), baseline, prior)
    raw = {}
    result = call("restored-both", "snapshots", "--as-known-at", cut, store=restored, originals=raw)
    admission.verify(result, rows, cut)
    denied = work / "series-catalog"
    call("series-no-grant", "export-catalog", "--as-known-at", cut, "--out", denied,
         store=restored, expected=7, refusal=250)
    require(not denied.exists(), "unauthorized catalog from the restored series")

    old, left = compare_release(call, work, restored, 1, first, cut)
    new, right = compare_release(call, work, restored, 2, later, cut)
    require(left[3]["url"] == right[3]["url"] and all(left[3][key] != right[3][key] for key in
            ("id", "provenance", "retrieval_time", "known_from", "rights_ref")), "collapsed page identity")
    checker = Path(admission.__file__)
    for label, page, (_, native, path, row), expected in (
            ("first-citation", left[0], left, 0), ("swapped-citation", right[0], left, 8),
            ("later-citation", right[0], right, 0)):
        answer = call(label, sys.executable, "-I", "-B", checker, "--series", "counts",
                      "--observation", *observation, "--page", page, "--read-receipt", native, "--compare", path,
                      input_bytes=raw["restored-both"], mirror=False, expected=expected, refusal=531 if expected else None)
        if expected:
            require("read receipt differs" in answer["refusals"][0]["why"], "wrong reason for swapped citation")
        else:
            require(answer["citation"]["snapshot_id"] == row["id"] and answer["as_known_at"] == cut
                    and answer["prefix_digest"] == prefix and answer["export_authorized"] is False,
                    "read receipt does not resolve the original citation")
    return dict(as_known_at=cut, snapshots=len(rows), prefix_digest=prefix,
                records_sha256=hashlib.sha256(canonical(sorted((old + new).items()))).hexdigest(),
                cited_snapshots=[left[3]["id"], right[3]["id"]], export_authorized=False)
