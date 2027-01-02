"""Read one T1 page reference from stdin and recover its exact BD-000 response offline."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import stat
import sys
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import warcread

ROOT = Path(__file__).resolve().parents[2]
BUNDLE = ROOT / "evidence/bootstrap/BD-000"
MANIFEST = "4a33a527109d54bb974b55fb2875ae5e15ac32d1f39825bd71d2c1867c8d6e17"
REPORT = "6192f115d168c09df14803feba39637720ca2697d9030df4b6164b2e46ecaafe"


class Refusal(ValueError):
    def __init__(self, code, status, why, remedy, *, argv=()):
        super().__init__(why)
        self.code, self.status, self.remedy = code, status, remedy
        self.argv = tuple(argv)


def verified(path, digest, limit):
    """Read once so the parser consumes the exact bytes whose digest matched."""
    with path.open("rb") as source:
        raw = source.read(limit + 1)
    if len(raw) > limit or hashlib.sha256(raw).hexdigest() != digest:
        raise Refusal(530, 8, f"unrecognized capture bytes for {path.name}",
                      "Restore the pinned artifact and check its SHA-256 before retrying.")
    return raw


def inventory():
    try:
        report = json.loads(verified(BUNDLE / "report.json", REPORT, 64 << 10))
    except json.JSONDecodeError as exc:
        raise ValueError("invalid BD-000 report") from exc
    families = {f["id"]: f for f in report["families"]}
    return {Path(p).name.removesuffix(".warc.gz"): (p, families[Path(p).name.rsplit("-", 1)[0]])
            for p in report["warcs"]}


def archive(name):
    item = inventory().get(name)
    if item is None:
        raise Refusal(253, 5, "unknown BD-000 archive", "Check the archive name in WARC.sha256.")
    # Two T3 sources share a directory with T1. Classify by family before opening either file.
    path, row = item
    if row["tier"] != "T1" or row["isolated"]:
        raise Refusal(252, 7, f"{row['id']} is outside the T1 reader",
                      "Check source rights and use the isolated evidence lane.")
    return retained_pair(path, os.environ.get("FWASTE_WEEK1_SOURCE"))


def retained_pair(path, source):
    """Resolve an already classified archive and index against the frozen manifest."""
    files = verified(BUNDLE / "WARC.sha256", MANIFEST, 8192).decode().splitlines()
    pins = {path: digest for digest, path in (line.split("  ") for line in files)}
    index = path.removesuffix(".warc.gz") + ".cdx"
    # A clean runner checkout contains the anchored inventory, never the
    # retained bytes. Only the location changes. Classify first and verify
    # both files against the checkout's pins just as for a local capture.
    base = ROOT if source is None else Path(source)
    if source is not None:
        if not base.is_absolute():
            raise Refusal(253, 5, "relative retained source", "Use an absolute capture root.")
        for relative in (path, index):
            current = base
            for part in Path(relative).parts:
                current = current / part
                if current.is_symlink():
                    raise Refusal(530, 8, "linked retained input",
                                  "Restore the original file below the retained source.")
    return base / path, pins[path], base / index, pins[index]


class Entry(NamedTuple):
    offset: int
    url: str
    stamp: str
    status: int
    payload_digest: str


def entries(raw, name):
    """Index by WARC record ID in capture order. A URL may have several responses."""
    # Wget records an absolute path from the capture host. Never open it.
    lines = raw.decode().splitlines()
    if len(lines) < 2 or lines[0].split() != "CDX a b a m s k r M V g u".split():
        raise ValueError("unrecognized CDX layout")
    result = {}
    previous = -1
    for line in lines[1:]:
        url, stamp, target, _, status, digest, _, _, offset, path, record = line.split()
        if (url != target or record in result or not re.fullmatch(r"<[^<>\s]+>", record)
                or Path(path).name != name + ".warc.gz"
                or not re.fullmatch("[0-9]{14}", stamp) or not re.fullmatch("[1-5][0-9]{2}", status)
                or not re.fullmatch("[0-9]+", offset) or int(offset) <= previous):
            raise ValueError("repeated or invalid CDX entry")
        previous = int(offset)
        result[record] = Entry(previous, url, stamp, int(status), "sha1:" + digest)
    return result


def members(stream, index, wanted, digest, name, *, record_id=None):
    """Resolve each requested URL once, refusing ambiguity before reading any bodies."""
    wanted = set(wanted)
    matches = {record: entry.url for record, entry in index.items() if entry.url in wanted}
    if not wanted or set(matches.values()) != wanted:
        raise Refusal(253, 5, f"missing response in {name}", "Check the archive and the page reference.")
    if record_id is not None:
        if len(wanted) != 1 or record_id not in matches:
            raise Refusal(531, 8, f"wrong record ID in {name}", "Check the URL and WARC record ID together.")
        records = {record_id}
    elif len(matches) != len(wanted):
        raise Refusal(531, 8, f"ambiguous response in {name}", "Supply the WARC record_id from the CDX index.")
    else:
        records = matches.keys()
    yield from record_members(stream, index, records, digest, name)


def record_members(stream, index, records, digest, name):
    """Hash even skipped members. Keep only selected compressed spans, then decode those exact bytes."""
    records = set(records)
    if not records or not records <= index.keys():
        raise Refusal(253, 5, f"missing record in {name}", "Check the record IDs in the CDX index.")
    checksum = hashlib.sha256()
    spans = {}
    kept = 0
    sink = None
    for record in [*index, None]:
        stop = index[record].offset if record is not None else None
        while stop is None or stream.tell() < stop:
            size = warcread.CHUNK if stop is None else min(warcread.CHUNK, stop - stream.tell())
            piece = stream.read(size)
            if not piece:
                break
            checksum.update(piece)
            if sink is not None:
                kept += len(piece)
                if kept > 512 << 20:
                    raise Refusal(530, 8, f"oversized response span in {name}", "Restore the pinned WARC.")
                sink.write(piece)
        sink = None
        if record in records:
            sink = spans[record] = io.BytesIO()
    if checksum.hexdigest() != digest:
        raise Refusal(530, 8, f"archive digest mismatch for {name}", "Restore the pinned WARC.")
    for record, span in spans.items():
        span.seek(0)
        with span, gzip.GzipFile(fileobj=span) as source:
            row, = warcread.responses(source, keep_limit=512 << 20)
        _, url, stamp, status, payload_digest = index[record]
        date = f"{stamp[:4]}-{stamp[4:6]}-{stamp[6:8]}T{stamp[8:10]}:{stamp[10:12]}:{stamp[12:]}Z"
        if (row["url"], row["date"], row["status"], row["record_id"], row["warc_payload_digest"]) != (
                url, date, status, record, payload_digest):
            raise ValueError(f"CDX record mismatch in {name}")
        yield row


def _selected(name, wanted, paths, path, standalone_limit, record_id):
    pinned, digest, cdx, index_digest = paths
    try:
        # ghgrp.py and lmop.py also accept a standalone copy without the local CDX.
        # Never fall back on an invalid index.
        if standalone_limit and record_id is None and not cdx.exists():
            raw = verified(path or pinned, digest, standalone_limit)
            with gzip.GzipFile(fileobj=io.BytesIO(raw)) as stream:
                yield from (r for r in warcread.responses(stream) if r["url"] in wanted)
            return
        index = entries(verified(cdx, index_digest, 128 << 10), name)
        with (path or pinned).open("rb") as stream:
            yield from members(stream, index, wanted, digest, name, record_id=record_id)
    except FileNotFoundError as exc:
        raise Refusal(253, 5, f"missing input for {name}", "Restore the pinned WARC and CDX.") from exc


def selected(name, wanted, *, path=None, standalone_limit=None, stage=None, record_id=None):
    """Check each requested entity against the standalone stage before parsing it."""
    paths = archive(name)  # Check tier before touching a supplied path.
    objects = staged_objects(stage) if stage is not None else None
    for row in _selected(name, wanted, paths, path, standalone_limit, record_id):
        if objects is not None:
            body = row["body"]
            if body is None:
                raise Refusal(530, 8, f"unavailable payload in {name}", "Check the capture and entity size.")
            check_object(objects, cas_hex(body), body, name)
        yield row


def compare(stream, body):
    for start in range(0, len(body), warcread.CHUNK):
        part = memoryview(body)[start:start + warcread.CHUNK]
        if stream.read(len(part)) != part:
            return False
    return not stream.read(1)


def cas_hex(body):
    """Digest::of(CAS_KIND, 1, body) for fwaste-mirror, distinct from the HTTP SHA-256."""
    cas = hashlib.sha256(b"fwaste\0mirror_snapshot\0v1\0")
    cas.update(body)
    return cas.hexdigest()


def staged_objects(root):
    """Never treat a native store as a stage. Its reads must enforce retention and fetch status."""
    cas = root / "cas"
    objects = cas / "objects"
    tmp = cas / "tmp"
    if not root.exists() and not root.is_symlink():
        raise Refusal(253, 5, "missing capture stage", "Stage the anchored T1 archives first.")
    if (root.is_symlink() or not root.is_dir() or set(root.iterdir()) != {cas}
            or cas.is_symlink() or not cas.is_dir() or set(cas.iterdir()) != {objects, tmp}
            or objects.is_symlink() or not objects.is_dir() or tmp.is_symlink() or not tmp.is_dir()
            or any(tmp.iterdir())):
        raise Refusal(531, 8, "expected a complete standalone capture stage",
                      "Use a fresh directory for staging. Read an admitted store through fwaste-mirror.")
    return objects


def check_object(objects, address, body, name):
    shard = objects / address[:2]
    remedy = "Quarantine this stage and rebuild from the pinned WARC in a new directory."
    try:
        directory = os.open(shard, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        try:
            flags = os.O_NOFOLLOW | os.O_NONBLOCK
            with open(address[2:], "rb", opener=lambda p, f: os.open(p, f | flags, dir_fd=directory)) as source:
                info = os.fstat(source.fileno())
                if (stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size == len(body)
                        and compare(source, body)):
                    return
        finally:
            os.close(directory)
    except OSError as exc:
        raise Refusal(530, 8, f"unreadable CAS object for {name} at sha256:{address}", remedy) from exc
    raise Refusal(530, 8, f"unsafe or changed CAS object for {name} at sha256:{address}", remedy)


def read_page(stream):
    def distinct(pairs):
        obj = dict(pairs)
        if len(obj) != len(pairs):
            raise ValueError("duplicate field in page reference")
        return obj

    raw = stream.read(16385)
    if len(raw) > 16384:
        raise ValueError("oversized page reference")
    try:
        page = json.loads(raw, object_pairs_hook=distinct)
    except (ValueError, RecursionError) as exc:
        raise ValueError("invalid page reference") from exc
    if not isinstance(page, dict) or not all(isinstance(page.get(k), str)
                                            for k in ("url", "captured_at", "sha256")):
        raise ValueError("expected a page reference with url, captured_at and sha256")
    if "record_id" in page and (not isinstance(page["record_id"], str) or not page["record_id"].strip()):
        raise ValueError("expected a nonempty WARC record_id")
    return page


def recover(name, page, *, out=None, against=None, stage=None):
    row, = selected(name, {page["url"]}, record_id=page.get("record_id"))
    if row["status"] != 200 or not row["body"] or page["captured_at"] != row["date"]:
        raise Refusal(531, 8, f"wrong response or capture time in {name}",
                      "Check the page against the original source release.")
    body = row["body"]
    if page["sha256"] != row["sha256"]:
        raise Refusal(530, 8, f"payload digest mismatch for {name}", "Check the cited page SHA-256.")
    address = cas_hex(body)
    if stage is not None:
        check_object(staged_objects(stage), address, body, name)
    if against is not None:
        try:
            with against.open("rb") as candidate:
                if not compare(candidate, body):
                    raise Refusal(530, 8, f"byte comparison failed for {name}",
                                  "Quarantine the differing payload and check the snapshot identity.")
        except FileNotFoundError as exc:
            raise Refusal(253, 5, f"missing comparison file for {name}",
                          "Check the output path from fwaste-mirror read.") from exc
    if out is not None:
        with open(out, "xb", opener=lambda path, flags: os.open(path, flags, 0o600)) as dest:
            dest.write(body)
    return dict(archive=name, captured_at=row["date"], sha256=row["sha256"], bytes=len(body),
                expected_cas_digest="sha256:" + address, tier="T1", source_only=True,
                compared=against is not None or stage is not None, written=out is not None)


def run(action):
    try:
        result = action()
    except Refusal as exc:
        error = exc
    except FileNotFoundError:
        error = Refusal(253, 5, "missing frozen input or output parent",
                        "Restore the local source files and check the output parent directory.")
    except FileExistsError:
        print("Choose a new output path. Existing files are never replaced.", file=sys.stderr)
        return 2
    except (ValueError, KeyError, OSError) as exc:
        error = Refusal(531, 8, str(exc), "Check the first differing record and replay from the pinned inputs.")
    else:
        print(json.dumps(result, sort_keys=True, allow_nan=False))
        return 0
    print(json.dumps(dict(refusals=[dict(code=f"FWASTE-REF-{error.code}", why=str(error))],
                          next_actions=[dict(kind="cmd" if error.argv else "human", argv=error.argv, why=error.remedy)])))
    return error.status


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", default="epa.ghgrp_hh_tt-rows", help="BD-000 name without .warc.gz")
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--out", type=Path, help="new local file for the original entity bytes")
    output.add_argument("--compare", type=Path, help="compare the entity to fwaste-mirror read --out FILE")
    output.add_argument("--compare-stage", type=Path, help="reopen and compare the staged CAS object")
    args = parser.parse_args()
    sys.exit(run(lambda: recover(args.archive, read_page(sys.stdin.buffer),
                                 out=args.out, against=args.compare, stage=args.compare_stage)))
