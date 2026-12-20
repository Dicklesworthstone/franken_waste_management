"""Check a native mirror snapshots envelope against the public BD-000 transport records."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import payload
import stage


COUNTS = "epa.ghgrp_hh_tt-counts"
PARSER = "fwaste-mirror/warc-v1"
LAST_CAPTURE = "2026-12-01T05:48:39Z"


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                      allow_nan=False).encode()


def require(condition, message):
    if not condition:
        raise payload.Refusal(531, 8, message, "Recheck the original capture and rebuild in a fresh store.")


def archives(counts_only):
    public = {name: family["id"] for name, (_, family) in payload.inventory().items()
              if family["tier"] == "T1" and not family["isolated"]}
    # Replay in capture order so each source's knowledge cut is monotone.
    names = [COUNTS] if counts_only else sorted(public, key=lambda name: (last_stamp(name), name))
    return {name: public[name] for name in names}


def last_stamp(name):
    _, _, cdx, pin = payload.archive(name)
    index = payload.entries(payload.verified(cdx, pin, 128 << 10), name)
    return max(entry.stamp for entry in index.values())


def snapshot(name, source, row, known):
    """Independent encoding of the mirror's v1 identity, including both time axes."""
    # The subject is the HTTP observation on that day, never the effective date
    # of a permit or a quantity in the response. Publish the complete file at once.
    valid = row["date"][:10]
    require(valid == known[:10] and row["date"] <= known, f"{name} spans multiple observation days")
    status = "admitted" if 200 <= row["status"] < 300 else "fetch_failed"
    identity = hashlib.sha256(b"fwaste\0mirror_snapshot_id\0v1\0")
    for field in (source, row["url"], row["sha256"], valid, known, PARSER, status):
        identity.update(field.encode() + b"\0")
    # This identifies the actual tier evidence. It deliberately has no DatasetRights
    # grant in the release registry. Never label a mixed archive with one workbook's rights.
    return dict(id="snap:" + identity.hexdigest()[:24], source=source, url=row["url"],
                retrieval_time=row["date"], http_status=row["status"], headers=row["headers"],
                payload_sha256=row["sha256"], cas_digest="sha256:" + payload.cas_hex(row["body"]),
                byte_len=row["bytes"], tier="T1", rights_ref=f"bd-000:{payload.REPORT}#{source}",
                parser_version=PARSER, valid_from=valid, known_from=known,
                known_from_secs=int(datetime.strptime(known, "%Y-%m-%dT%H:%M:%SZ")
                                    .replace(tzinfo=timezone.utc).timestamp()),
                status=status, provenance=f'warc:{name}.warc.gz#{row["record_id"]}',
                baseline_immutable=True)


def release(name, source):
    known = datetime.strptime(last_stamp(name), "%Y%m%d%H%M%S").strftime("%Y-%m-%dT%H:%M:%SZ")
    rows = [snapshot(name, source, row, known) for row in stage.responses(name, payload.archive(name))]
    require(rows and len(rows) == len({r["id"] for r in rows}) and known <= LAST_CAPTURE,
            f"{name} has missing, late or duplicate records")
    return rows


def prefix(rows):
    """MirrorStore::prefix_of for a fresh baseline with no expiries."""
    digest = hashlib.sha256(b"fwaste\0mirror_prefix\0v1\0")
    for row in rows:
        digest.update(canonical(row) + b"\n")
    digest.update(b"--expiries--\n")
    return "sha256:" + digest.hexdigest()


def verify(result, rows, cut=LAST_CAPTURE):
    require(isinstance(result, dict) and result.get("as_known_at") == cut, "wrong snapshot cut")
    actual = result.get("snapshots")
    require(isinstance(actual, list) and type(result.get("count")) is int
            and result["count"] == len(actual) == len(rows), "wrong snapshot count")
    for number, (got, expected) in enumerate(zip(actual, rows), 1):
        # Also distinguish JSON booleans from integers and integers from floats.
        require(canonical(got) == canonical(expected),
                f'{expected["source"]} snapshot {number} differs from the capture')
    return dict(snapshots=len(rows), bytes=sum(r["byte_len"] for r in rows),
                failed_fetches=sum(r["status"] == "fetch_failed" for r in rows),
                prefix_digest=prefix(rows), as_known_at=cut, export_authorized=False)


def check(stream, counts_only):
    raw = stream.read((8 << 20) + 1)
    require(len(raw) <= 8 << 20, "oversized mirror envelope")
    try:
        env = json.loads(raw)
        require(isinstance(env, dict) and raw == canonical(env) + b"\n", "expected one canonical envelope")
    except (ValueError, RecursionError) as error:
        raise payload.Refusal(531, 8, "invalid mirror envelope",
                              "Pipe the unmodified snapshots output into this check.") from error
    require(env.get("fmt") == "FMT-ENV-1" and env.get("verb") == "mirror snapshots"
            and env.get("ok") is True and type(env.get("exit")) is int and env["exit"] == 0
            and env.get("refusals") == [], "expected a successful mirror snapshots read")
    rows = [row for name, source in archives(counts_only).items() for row in release(name, source)]
    return verify(env.get("result"), rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--counts-only", action="store_true", help="expect only the GHGRP count archive")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: check(sys.stdin.buffer, args.counts_only)))
