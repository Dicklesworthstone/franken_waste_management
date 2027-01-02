"""Check native mirror snapshots against the public baseline and optional pinned observations."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import payload
import stage


COUNTS = "epa.ghgrp_hh_tt-counts"
PARSER = "fwaste-mirror/warc-v1"
LAST_CAPTURE = "2026-12-01T05:48:39Z"
FLAGS = {"execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
         "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
         "competition_law_clearance_claim", "billing_entitlement_determination"}


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                      allow_nan=False).encode()


def require(condition, message):
    if not condition:
        raise payload.Refusal(531, 8, message, "Recheck the original capture and rebuild in a fresh store.")


def public_sources():
    return {name: family["id"] for name, (_, family) in payload.inventory().items()
            if family["tier"] == "T1" and not family["isolated"]}


def archives(counts_only):
    public = public_sources()
    # Replay in capture order so each source's knowledge cut is monotone.
    names = [COUNTS] if counts_only else sorted(public, key=lambda name: (last_stamp(name), name))
    return {name: public[name] for name in names}


def last_stamp(name):
    _, _, cdx, pin = payload.archive(name)
    index = payload.entries(payload.verified(cdx, pin, 128 << 10), name)
    return max(entry.stamp for entry in index.values())


def snapshot(name, source, row, known, *, refresh_pin=None, failure=None):
    """Independent encoding of the mirror's v1 identity, including both time axes."""
    # The subject is the HTTP observation on that day, never the effective date
    # of a permit or a quantity in the response. Publish the complete file at once.
    valid = row["date"][:10]
    require((refresh_pin is not None or valid == known[:10]) and row["date"] <= known,
            f"{name} incompatible observation time")
    status = "admitted" if 200 <= row["status"] < 300 else "fetch_failed"
    if failure is not None:
        require(refresh_pin and failure in ("parser_incompatible", "incomplete_export", "fetch_failed")
                and (failure == "fetch_failed") == (status == "fetch_failed"),
                "inconsistent diagnostic status")
        status = failure
    identity = hashlib.sha256(b"fwaste\0mirror_snapshot_id\0v1\0")
    for field in (source, row["url"], row["sha256"], valid, known, PARSER, status):
        identity.update(field.encode() + b"\0")
    # This identifies the actual tier evidence. It deliberately has no DatasetRights
    # grant in the release registry. Never label a mixed archive with one workbook's rights.
    reference = f"bd-000:{payload.REPORT}" if refresh_pin is None else f"bd-002:{refresh_pin}"
    if failure:
        reference = f"bd-004:{refresh_pin}"
    return dict(id="snap:" + identity.hexdigest()[:24], source=source, url=row["url"],
                retrieval_time=row["date"], http_status=row["status"], headers=row["headers"],
                payload_sha256=row["sha256"], cas_digest="sha256:" + payload.cas_hex(row["body"]),
                byte_len=row["bytes"], tier="T3" if source == "ca.swis" else "T1",
                rights_ref=f"{reference}#{source}",
                parser_version=PARSER, valid_from=valid, known_from=known,
                known_from_secs=int(datetime.strptime(known, "%Y-%m-%dT%H:%M:%SZ")
                                    .replace(tzinfo=timezone.utc).timestamp()),
                status=status, provenance=f'warc:{name}.warc.gz#{row["record_id"]}',
                baseline_immutable=refresh_pin is None)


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
    require(isinstance(result, dict) and set(result) == {"as_known_at", "count", "snapshots"}
            and result["as_known_at"] == cut, "wrong snapshot result or cut")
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


def locate(rows, page):
    """Resolve a page citation from a reconciled inventory, never from its URL alone."""
    candidates = [r for r in rows if r["url"] == page["url"]]
    if "record_id" in page:
        candidates = [r for r in candidates if r["provenance"].partition("#")[2] == page["record_id"]]
    if not candidates:
        raise payload.Refusal(253, 5, "no matching page in this inventory",
                              "Check the citation and select the complete capture.")
    if len(candidates) != 1:
        raise payload.Refusal(531, 8, "ambiguous page", "Include the WARC record_id in the citation.")
    row, = candidates
    require(row["status"] == "admitted" and row["http_status"] == 200 and row["byte_len"]
            and row["retrieval_time"] == page["captured_at"], "failed response or wrong capture time")
    if row["payload_sha256"] != page["sha256"]:
        raise payload.Refusal(530, 8, "page digest mismatch", "Check the original page SHA-256.")
    return row


def check_context(env):
    """Check the outer wire type and return the report fields for domain comparisons."""
    fields = {"fmt", "ok", "exit", "verb", "world", "mandate", "principal", "plan_digest", "as_of",
              "determinism", "result", "refusals", "next_actions", "receipts", "no_claim"}
    require(isinstance(env, dict), "expected a mirror envelope")
    flags = env.get("no_claim")
    try:
        clock = datetime.strptime(env.get("as_of"), "%Y-%m-%dT%H:%M:%SZ")
    except (ValueError, TypeError) as error:
        raise payload.Refusal(531, 8, "invalid mirror clock", "Use a mirror that emits UTC instants.") from error
    require(set(env) == fields and env["fmt"] == "FMT-ENV-1" and env["world"] == "sim"
            and clock.isoformat() + "Z" == env["as_of"] and isinstance(env["verb"], str)
            and re.fullmatch(r"mirror(?:\.[a-z][a-z0-9-]*)?", env["verb"])
            and env.get("determinism") == "bitwise" and env.get("receipts") == []
            and all(env[k] is None for k in ("mandate", "principal", "plan_digest"))
            and isinstance(flags, dict) and set(flags) == FLAGS and all(v is False for v in flags.values()),
            "expected a simulation with all eight no-claim flags false")
    result = env["result"]
    if result is None:
        require(env["ok"] is False, "missing successful mirror result")
        return None
    require(isinstance(result, dict) and result.get("kind") == "report", "expected a mirror report")
    return {k: v for k, v in result.items() if k != "kind"}


def check_body(row, stream):
    """Read at most one extra byte, including for a multi-gigabyte public response."""
    size = row["byte_len"]
    digest = hashlib.sha256()
    while size:
        data = stream.read(min(size, 1 << 20))
        if not data:
            break
        digest.update(data)
        size -= len(data)
    if size or stream.read(1) or digest.hexdigest() != row["payload_sha256"]:
        raise payload.Refusal(530, 8, "mirror read differs from the cited response",
                              "Read the cited snapshot ID again and compare the original response bytes.")


def success(stream, verb):
    raw = stream.read((8 << 20) + 1)
    require(len(raw) <= 8 << 20, "oversized mirror envelope")
    try:
        env = json.loads(raw)
        require(isinstance(env, dict) and raw == canonical(env) + b"\n", "expected one canonical envelope")
    except (ValueError, RecursionError) as error:
        raise payload.Refusal(531, 8, "invalid mirror envelope",
                              f"Use the original {verb} output for this check.") from error
    result = check_context(env)
    require(env.get("verb") == verb and env.get("next_actions") == []
            and env.get("ok") is True and type(env.get("exit")) is int and env["exit"] == 0
            and env.get("refusals") == [], f"expected a successful {verb} response")
    return result


def verify_read(result, row, cut, against=None):
    """Two releases can return identical bytes. Bind the native read to this precise citation."""
    expected = dict(as_known_at=cut, snapshot=row, byte_len=row["byte_len"],
                    written_to=str(against) if against is not None else None)
    require(canonical(result) == canonical(expected),
            "read receipt differs from the cited snapshot, knowledge cut or output path")


def check(stream, counts_only, page=None, *, scope=None, observations=(), against=None, receipt=None):
    result = success(stream, "mirror.snapshots")
    if scope is None:
        require(not observations, "select the source series for later observations")
        rows = [row for name, source in archives(counts_only).items() for row in release(name, source)]
        cut = LAST_CAPTURE
    else:
        # Verify the complete releases before looking for the cited URL.
        # This keeps an old record with matching bytes from standing in for
        # a missing or partly downloaded observation.
        import refresh

        require(not counts_only, "select one source series")
        releases = refresh.series(scope, observations)
        rows = [row for _, batches, _ in releases for batch in batches.values() for row in batch]
        cut = releases[-1][2]["known_from"]
    report = verify(result, rows, cut)
    if scope is not None:
        report["series"] = dict(scope=scope, releases=len(releases))
    require(page is not None or (against is None and receipt is None), "supply a page citation for the read")
    if page is not None:
        row = locate(rows, page)
        report["citation"] = dict(snapshot_id=row["id"], source=row["source"], known_from=row["known_from"],
                                  cas_digest=row["cas_digest"], bytes=row["byte_len"])
        if receipt is not None:
            with receipt.open("rb") as native:
                verify_read(success(native, "mirror.read"), row, cut, against)
            report["citation"]["read_as_known_at"] = cut
        if against is not None:
            try:
                with against.open("rb") as candidate:
                    check_body(row, candidate)
            except FileNotFoundError as error:
                raise payload.Refusal(253, 5, "missing comparison file",
                                      "Check the output path from fwaste-mirror read.") from error
            report["citation"]["compared_sha256"] = row["payload_sha256"]
    return report


def run(args):
    page = None
    if args.page:
        with args.page.open("rb") as stream:
            page = payload.read_page(stream)
    observations = [(Path(path), pin) for path, pin in args.observation]
    return check(sys.stdin.buffer, args.counts_only, page, scope=args.series, observations=observations,
                 against=args.compare, receipt=args.read_receipt)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--counts-only", action="store_true", help="expect only the original GHGRP count archive")
    mode.add_argument("--series", choices=("counts", "ghgrp", "lmop", "echo"),
                      help="expect the baseline and every supplied observation at the last publication")
    parser.add_argument("--observation", action="append", nargs=2, metavar=("DIR", "SHA256"), default=[],
                        help="later observation directory and its saved manifest pin, earliest first")
    parser.add_argument("--page", type=Path, help="also resolve this JSON page citation to a snapshot ID")
    parser.add_argument("--compare", type=Path, help="check the fwaste-mirror read output for that page")
    parser.add_argument("--read-receipt", type=Path,
                        help="match the native read envelope to the cited record, cut and --compare path")
    args = parser.parse_args()
    if bool(args.series) != bool(args.observation):
        parser.error("supply --series and one or more --observation DIR SHA256 together")
    if (args.compare or args.read_receipt) and not args.page:
        parser.error("--compare and --read-receipt require --page")
    sys.exit(payload.run(lambda: run(args)))
