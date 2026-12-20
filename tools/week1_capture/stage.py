"""Populate a fresh mirror CAS from BD-000 T1 captures. An existing stage is always read-only."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import payload


def sync_directory(directory):
    fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def responses(name, paths):
    warc, digest, cdx, pin = paths
    try:
        index = payload.entries(payload.verified(cdx, pin, 128 << 10), name)
        with warc.open("rb") as stream:
            # The ECHO capture exceeds a GiB. Retain just one of its seven compressed
            # spans at a time and authenticate the full input before each decode.
            batches = ([{record} for record in index] if os.fstat(stream.fileno()).st_size > 512 << 20
                       else [index])
            for wanted in batches:
                stream.seek(0)
                yield from payload.record_members(stream, index, wanted, digest, name)
    except FileNotFoundError as exc:
        raise payload.Refusal(253, 5, f"missing archive or index for {name}",
                              "Restore both files from the BD-000 backup.") from exc


def populate(objects, archives, *, write):
    seen = set()
    sources = {}
    unique_bytes = 0
    for name, paths in archives.items():
        statuses = Counter()
        identity = hashlib.sha256()
        size = 0
        # Two vintages can have the same WARC basename. A namespace in
        # the inventory key distinguishes them without changing the CDX.
        for row in responses(Path(name).name, paths):
            body = row["body"]
            if body is None:
                raise ValueError(f"entity too large for staging in {name}")
            address = payload.cas_hex(body)
            # Keep redirects as transport evidence, exactly as import_warc does.
            # Never emit URLs, cookies, redirects or response headers in the log.
            record = [row[k] for k in ("record_id", "url", "date", "status", "headers", "bytes", "sha256")]
            identity.update(json.dumps([*record, address], sort_keys=True, separators=(",", ":")).encode())
            statuses[row["status"]] += 1
            size += len(body)
            if address not in seen:
                seen.add(address)
                unique_bytes += len(body)
                if write:
                    shard = objects / address[:2]
                    shard.mkdir(mode=0o700, exist_ok=True)
                    with (shard / address[2:]).open("xb") as dest:
                        dest.write(body)
                        dest.flush()
                        os.fsync(dest.fileno())
            payload.check_object(objects, address, body, name)
        if not statuses:
            raise ValueError(f"no responses for {name}")
        sources[name] = dict(warc_sha256=paths[1], inventory_sha256=identity.hexdigest(),
                             responses=sum(statuses.values()), http=dict(statuses), bytes=size)

    # Check the whole directory, including objects outside the requested inventory.
    # A subset, another capture or a failed first import cannot pass as this stage.
    expected = {objects / h[:2] / h[2:] for h in seen}
    shards = {path.parent for path in expected}
    if (set(objects.iterdir()) != shards or any(s.is_symlink() or not s.is_dir() for s in shards)
            or {p for s in shards for p in s.iterdir()} != expected):
        raise payload.Refusal(530, 8, "unexpected objects in the staged capture",
                              "Use the original archive selection or a new directory.")
    if write:
        for shard in shards:
            sync_directory(shard)
        sync_directory(objects)
    return dict(source_only=True, tier="T1", archives=sources, objects=len(seen), object_bytes=unique_bytes,
                responses=sum(s["responses"] for s in sources.values()))


def materialize(root, archives, *, check=False):
    if not archives:
        raise ValueError("empty capture inventory")
    if check or root.exists() or root.is_symlink():
        return populate(payload.staged_objects(root), archives, write=False)

    # Work in a private, newly created root. Only publish the complete, reread
    # object set. No snapshot rows, rights decisions or knowledge dates are invented.
    root.mkdir(mode=0o700)
    cas = root / "cas"
    tmp = cas / "tmp"
    pending = tmp / "objects"
    pending.mkdir(parents=True, mode=0o700)
    result = populate(pending, archives, write=True)
    if set(root.iterdir()) != {cas} or set(cas.iterdir()) != {tmp} or set(tmp.iterdir()) != {pending}:
        raise payload.Refusal(531, 8, "another writer changed the staging directory",
                              "Use a new directory and finish staging before opening the native mirror.")
    pending.rename(cas / "objects")
    for directory in (tmp, cas, root, root.parent):
        sync_directory(directory)
    return result


def stage(root, archive=None, *, check=False):
    names = [archive] if archive is not None else [
        name for name, (_, family) in payload.inventory().items()
        if family["tier"] == "T1" and not family["isolated"]]
    return materialize(root, {name: payload.archive(name) for name in names}, check=check)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("store", type=Path, help="new private directory or a prior stage to verify")
    parser.add_argument("--archive", help="one BD-000 name without .warc.gz (default all T1)")
    parser.add_argument("--check", action="store_true", help="require an existing stage, never create one")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: stage(args.store, args.archive, check=args.check)))
