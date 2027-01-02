"""Capture a later public observation without changing the BD-000 release."""
import argparse
from datetime import datetime, timezone
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib
import zipfile
import zlib

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import admission
import payload
import stage
import warcread

INVENTORY = "008971860f7e9878caf43ecac3cc1322cfd01d571773c5bbe6d1494a594a8775"
SOURCES = {"counts": "epa.ghgrp_hh_tt", "ghgrp": "epa.ghgrp_hh_tt",
           "lmop": "epa.lmop", "echo": "epa.echo"}


def family(scope):
    raw = payload.verified(HERE / "inventory.toml", INVENTORY, 64 << 10)
    item, = (f for f in tomllib.loads(raw.decode())["family"] if f["id"] == SOURCES[scope])
    if item["tier"] != "T1" or item.get("isolated"):
        raise payload.Refusal(252, 7, "not a public source", "Use the isolated rights workflow.")
    return item


def count_urls(item):
    base = item["base"]
    return ([f"{base}/{table}/COUNT/JSON" for table in item["tables"]]
            + [f'{base}/{c["table"]}/{c["where"].replace("=", "/")}/COUNT/JSON' for c in item["plan_checks"]])


def drift(message):
    raise payload.Refusal(254, 4, message, "Retain the capture and review the endpoint before retrying.")


def incomplete(message):
    raise payload.Refusal(256, 5, message, "Keep the failed WARC and repeat in a new directory.")


def distinct(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        drift("repeated JSON field")
    return result


def invalid_number(_):
    drift("non-finite Envirofacts number")


def count_value(body):
    try:
        rows = json.loads(body, object_pairs_hook=distinct, parse_constant=invalid_number)
    except (ValueError, RecursionError):
        drift("invalid Envirofacts count JSON")
    if (not isinstance(rows, list) or len(rows) != 1 or not isinstance(rows[0], dict)
            or set(rows[0]) != {"TOTALQUERYRESULTS"}):
        drift("unexpected Envirofacts count schema")
    value = rows[0]["TOTALQUERYRESULTS"]
    if type(value) is not int or value < 0:
        drift("unexpected Envirofacts count value")
    return value


def counts(item, records):
    values = []
    expected = count_urls(item)
    records = list(records)
    if len(records) != len(expected):
        incomplete("missing or excess count observations")
    for url, record in zip(expected, records):
        if record["url"] != url or record["status"] != 200 or not record["body"]:
            incomplete("missing or reordered Envirofacts count")
        values.append(count_value(record["body"]))
    # Each CDX row contains the URL twice. Reject impossible requests before
    # allocating a page list or invoking wget (the reader caps CDX at 128 KiB).
    size = item["page_rows"]
    lower_bound = sum(max(1, (n + size - 1) // size) * 2 * len(f'{item["base"]}/{table}/ROWS/0:0/JSON')
                      for table, n in zip(item["tables"], values))
    if lower_bound > 128 << 10:
        drift("Envirofacts pages would exceed the CDX read limit")
    for control, count in zip(item["plan_checks"], values[len(item["tables"]):], strict=True):
        if count > values[item["tables"].index(control["table"])]:
            drift("filtered count exceeds the complete table")
    return values


def pages(item, values):
    size = item["page_rows"]
    # Even an explicit zero requires an observed empty row page.
    return {f'{item["base"]}/{table}/ROWS/{i}:{i + size - 1}/JSON': (table, min(size, n - i))
            for table, n in zip(item["tables"], values)
            for i in range(0, max(n, 1), size)}


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def wget_command(name, urls):
    command = ["wget", "--no-config", "--no-hsts", "--no-cookies", "--max-redirect=0",
               "--output-document=/dev/null", "--compression=none",
               "--warc-file=" + name, "--warc-cdx", "--warc-header=fwaste-bead: BD-002",
               "--user-agent=fwaste-refresh/1 (+https://github.com/Dicklesworthstone/franken_waste_management)",
               "--tries=2", "--waitretry=10", "--timeout=150", "--no-verbose",
               "--output-file=" + name + ".log"]
    if name.endswith("-rows"):
        command.append("--wait=1")
    # Wget can split a long input pipe mid-URL. Each bounded inventory URL
    # travels as one separate argument, never as shell text or a pipe fragment.
    return [*command, "--", *urls]


def fetch(root, name, urls):
    try:
        result = subprocess.run(wget_command(name, urls), cwd=root, timeout=5400, check=False)
    except subprocess.TimeoutExpired:
        result = None
    if result is None or result.returncode:
        raise payload.Refusal(256, 5, f"{name} fetch failed",
                              "Inspect the private wget log and retry in a new directory.")


def capture(root, scope):
    item = family(scope)
    root.mkdir(mode=0o700)
    names = []

    def collect(part, urls):
        name = item["id"] + "-" + part
        fetch(root, name, urls)
        names.append(name)
        return root / (name + ".warc.gz")

    if scope in ("counts", "ghgrp"):
        path = collect("counts", count_urls(item))
        try:
            values = counts(item, warcread.responses(path, keep_limit=4096))
        except warcread.TruncatedResponse as exc:
            incomplete(f"{scope} counts: {exc}")
        if scope == "ghgrp":
            collect("rows", pages(item, values))
    else:
        collect("fetch", item["urls"])
    # A successful Wget can still contain a short response. Keep the
    # original files, but only issue a usable receipt after offline checks.
    receipt = finish(root, scope, names)
    checked(root, scope, receipt["capture_sha256"])
    return receipt


def finish(root, scope, names):
    """Release the set together. Wget dates a response before finishing a large download."""
    pins = {name + ext: sha(root / (name + ext)) for name in names for ext in (".warc.gz", ".cdx")}
    received = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    manifest = dict(format="fwaste-refresh-v1", inventory_sha256=INVENTORY, scope=scope,
                    received_at=received, files=pins)
    raw = admission.canonical(manifest)
    with (root / "observation.json").open("xb") as stream:
        stream.write(raw)
        stream.flush()
        os.fsync(stream.fileno())
    return dict(scope=scope, capture_sha256=hashlib.sha256(raw).hexdigest(), export_authorized=False)


def inputs(root, scope, pin):
    parts = {"counts": ["counts"], "ghgrp": ["counts", "rows"]}.get(scope, ["fetch"])
    return pinned_files(root, scope, pin, [SOURCES[scope] + "-" + part for part in parts])


def pinned_files(root, scope, pin, names):
    # The pin comes from the caller. Only derive paths from the compiled inventory.
    if root.is_symlink() or (root / "observation.json").is_symlink():
        incomplete("linked observation manifest")
    if not (root / "observation.json").is_file():
        raise payload.Refusal(253, 5, "missing observation manifest", "Select a complete private capture.")
    raw = payload.verified(root / "observation.json", pin, 8192)
    try:
        data = json.loads(raw, object_pairs_hook=distinct, parse_constant=invalid_number)
    except (ValueError, RecursionError):
        drift("invalid observation manifest JSON")
    if isinstance(data, dict) and data.get("scope") == "swis-isolated" and scope in SOURCES:
        raise payload.Refusal(252, 7, "isolated SWIS input in a T1 lane", "Use swis-isolated in a fresh store.")
    files = data.get("files") if isinstance(data, dict) else None
    received = data.get("received_at") if isinstance(data, dict) else None
    if (not isinstance(files, dict) or admission.canonical(dict(format="fwaste-refresh-v1",
            inventory_sha256=INVENTORY, scope=scope, received_at=received, files=files)) != raw
            or set(files) != {name + ext for name in names for ext in (".warc.gz", ".cdx")}
            or any(not isinstance(v, str) or not re.fullmatch("[0-9a-f]{64}", v) for v in files.values())):
        drift("capture manifest differs from the requested inventory")
    try:
        instant = datetime.strptime(received, "%Y-%m-%dT%H:%M:%SZ")
    except (TypeError, ValueError):
        drift("invalid receipt time")
    if instant.isoformat() + "Z" != received or received > datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"):
        drift("invalid receipt time")
    for leaf in files:
        if (root / leaf).is_symlink() or not (root / leaf).is_file():
            incomplete("missing or linked refresh input")
    return received, {n: (root / (n + ".warc.gz"), files[n + ".warc.gz"], root / (n + ".cdx"),
                          files[n + ".cdx"]) for n in names}


def check_download(record):
    url, body = record["url"], record["body"]
    mime = record["headers"].get("content-type", "").split(";")[0].strip().lower()
    if not url.endswith((".zip", ".xlsx")):
        if mime != "text/html" or b"<html" not in body[:4096].lower():
            drift("expected an HTML landing page")
        return
    if mime == "text/html" or not body.startswith(b"PK\x03\x04"):
        drift("expected a ZIP download, received a different document")
    # Check the container without extracting or executing any member.
    try:
        with zipfile.ZipFile(io.BytesIO(body)) as archive:
            members = {m.filename for m in archive.infolist() if not m.is_dir() and m.file_size}
            if not members or (url.endswith(".xlsx") and not {"[Content_Types].xml", "xl/workbook.xml"} <= members):
                drift("empty ZIP or incompatible workbook")
    except zipfile.BadZipFile:
        drift("invalid ZIP directory")


def check_pages(item, values, records):
    """Check full pagination and independent filtered counts, one table at a time."""
    controls = {c["table"]: c["where"].split("=") for c in item["plan_checks"]}
    totals = dict.fromkeys(controls, 0)
    seen = set()
    previous = None
    requested = pages(item, values)
    records = iter(records)
    for url, (table, count) in requested.items():
        record = next(records, None)
        if record is None:
            incomplete(f"{table} missing page")
        if url != record["url"] or record["status"] != 200 or not record["body"]:
            incomplete(f"{table} missing, reordered or failed page")
        if previous != table:
            seen.clear()
            previous = table
        try:
            rows = json.loads(record["body"], object_pairs_hook=distinct, parse_constant=invalid_number)
        except (ValueError, RecursionError):
            drift(f"{table} invalid row JSON")
        if not isinstance(rows, list) or len(rows) != count:
            incomplete(f"{table} page length disagrees with the count")
        page = set()
        for row in rows:
            if not isinstance(row, dict) or not row:
                drift(f"{table} invalid row")
            if table in controls:
                key, value = controls[table]
                if key not in row:
                    drift(f"{table} missing control field")
                totals[table] += str(row[key]) == value
            # Identical rows within one page can be genuine. Overlapping pages
            # can conceal a skipped row even when the server totals match.
            page.add(hashlib.sha256(admission.canonical(row)).digest())
        if not seen.isdisjoint(page):
            incomplete(f"{table} overlapping pages")
        seen.update(page)
    if next(records, None) is not None:
        incomplete("unexpected extra page")
    if list(totals.values()) != values[len(item["tables"]):]:
        incomplete("filtered counts disagree with the row pages")
    return totals


def inspect(root, scope, pin):
    """Bind the later observations to their WARC and CDX, with no network access."""
    item = family(scope)
    received, archives = inputs(root, scope, pin)
    previous = admission.LAST_CAPTURE
    batches = {}
    summary = dict(scope=scope, capture_sha256=pin, export_authorized=False, tier="T1")
    for name, paths in archives.items():
        if name.endswith("-counts"):
            expected = count_urls(item)
        elif name.endswith("-rows"):
            expected = list(pages(item, values))
        else:
            expected = item["urls"]
        index = payload.entries(payload.verified(paths[2], paths[3], 128 << 10), name)
        if [entry.url for entry in index.values()] != expected:
            incomplete(f"{name} unexpected URL, order or response count")
        stamps = [entry.stamp for entry in index.values()]
        cut = datetime.strptime(stamps[-1], "%Y%m%d%H%M%S").strftime("%Y-%m-%dT%H:%M:%SZ")
        # The response carries its own day. Midnight does not publish a
        # partial download. Every member must still precede the receipt.
        if stamps != sorted(stamps) or not previous <= cut <= received:
            drift(f"{name} invalid observation chronology")
        batch = []

        def observations():
            for row in stage.responses(name, paths):
                if row["status"] != 200 or not row["body"]:
                    incomplete(f"{name} failed or empty response")
                if row["date"] < previous or row["date"] <= admission.LAST_CAPTURE:
                    drift(f"{name} observation overlaps the prior release")
                snap = admission.snapshot(name, item["id"], row, received, refresh_pin=pin)
                batch.append(snap)
                yield row

        if name.endswith("-counts"):
            values = counts(item, observations())
            summary["counts"] = dict(zip(item["tables"], values))
            summary["filtered_counts"] = dict(zip((c["table"] for c in item["plan_checks"]),
                                                   values[len(item["tables"]):]))
        elif name.endswith("-rows"):
            summary["verified_filtered_rows"] = check_pages(item, values, observations())
        else:
            for row in observations():
                check_download(row)
        batches[name] = batch
        previous = cut
    summary.update(known_from=received, responses=sum(map(len, batches.values())))
    return archives, batches, summary


def checked(root, scope, pin):
    try:
        return inspect(root, scope, pin)
    except warcread.TruncatedResponse as exc:
        incomplete(f"{scope} response: {exc}")
    except (EOFError, RecursionError, zlib.error) as exc:
        raise payload.Refusal(531, 8, "invalid archive or manifest", "Restore the verified capture.") from exc


def compare(earlier, later):
    """Count changes to response bodies, never interpret a byte change as a revised fact."""
    before = {r["url"]: r["payload_sha256"] for r in earlier}
    after = {r["url"]: r["payload_sha256"] for r in later}
    if len(before) != len(earlier) or len(after) != len(later):
        drift("ambiguous response URL in the selected source")
    shared = before.keys() & after.keys()
    changed = sum(before[url] != after[url] for url in shared)
    return dict(unchanged=len(shared) - changed, changed=changed,
                added=len(after.keys() - before.keys()), removed=len(before.keys() - after.keys()))


def ordered_observations(scope, observations):
    """Validate complete captures in acquisition order, including the first retrieval of each."""
    if not observations:
        incomplete("no later observations")
    previous = admission.LAST_CAPTURE
    for root, pin in observations:
        paths, batches, summary = checked(root, scope, pin)
        first = min(r["retrieval_time"] for batch in batches.values() for r in batch)
        if first <= previous:
            raise payload.Refusal(208, 3, "overlapping or backdated federal observations",
                                  "Supply disjoint complete captures, earliest first.")
        previous = summary["known_from"]
        yield paths, batches, summary


def series(scope, observations):
    """Reconstruct the baseline and each supplied observation in acquisition order."""
    releases = []
    for paths, batches, summary in ordered_observations(scope, observations):
        if not releases:
            base_paths = {n: payload.archive(n) for n in paths}
            base_batches = {n: admission.release(n, SOURCES[scope]) for n in paths}
            releases.append((base_paths, base_batches, dict(known_from=admission.LAST_CAPTURE,
                              report_sha256=payload.REPORT, export_authorized=False)))
        prior = releases[-1][1]
        summary["body_changes"] = {n: compare(prior[n], rows) for n, rows in batches.items()}
        releases.append((paths, batches, summary))
    return releases


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=SOURCES)
    parser.add_argument("directory", type=Path, help="new private directory")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--fetch", action="store_true", help="download the selected T1 source")
    mode.add_argument("--check-pin", help="check a prior capture offline against its SHA-256")
    options = parser.parse_args()
    sys.exit(payload.run(lambda: capture(options.directory, options.scope) if options.fetch
                         else checked(options.directory, options.scope, options.check_pin)[2]))
