"""Compare RY2023 HH registry IDs to E-GGRT links in the frozen EPA ECHO download."""
import argparse
from collections import Counter, defaultdict
import csv
import gzip
import hashlib
import io
from pathlib import Path
import re
import sys
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ghgrp
import lmop
import payload
import warcread

WARC = ghgrp.WARC.with_name("epa.echo-fetch.warc.gz")
DIGEST = "2d3d8224ca649d132a11481284f3d7a66a99be88628d66fcf08ee4cb3bae8d62"
URL = "https://echo.epa.gov/files/echodownloads/frs_downloads.zip"
ZIP_SHA = "8d92a808cc5cb90a6d10210198f397d5b4ef80939d3201f32601731fa87b1c42"
CAPTURED = "2026-12-01T05:48:39Z"
# CDX offset of the last response in this exact gzip-per-record capture.
OFFSET, SIZE = 1_071_085_570, 1_446_885_898
LINKS = "FRS_PROGRAM_LINKS.csv"
FACILITIES = "FRS_FACILITIES.csv"
HEADERS = {
    LINKS: ("PGM_SYS_ACRNM PGM_SYS_ID REGISTRY_ID PRIMARY_NAME LOCATION_ADDRESS SUPPLEMENTAL_LOCATION "
            "CITY_NAME COUNTY_NAME FIPS_CODE STATE_CODE STATE_NAME COUNTRY_NAME POSTAL_CODE").split(),
    FACILITIES: ("FAC_NAME FAC_STREET FAC_CITY FAC_STATE FAC_ZIP REGISTRY_ID FAC_COUNTY FAC_EPA_REGION "
                 "LATITUDE_MEASURE LONGITUDE_MEASURE").split(),
}
ROWS = {LINKS: 4_539_249, FACILITIES: 3_385_065}


def verified_tail(stream, offset, size, digest):
    """Hash the entire archive, retaining only the bytes starting at the target member."""
    checksum = hashlib.sha256()
    remaining = offset
    while remaining:
        piece = stream.read(min(remaining, 1 << 20))
        if not piece:
            break
        checksum.update(piece)
        remaining -= len(piece)
    tail = stream.read(size - offset + 1)
    checksum.update(tail)
    if remaining or len(tail) != size - offset or checksum.hexdigest() != digest:
        raise ghgrp.Refusal(530, 8, "unrecognized EPA ECHO archive", "Restore the pinned ECHO WARC.")
    return tail


def download(path, *, stage=None):
    with path.open("rb") as stream:
        tail = verified_tail(stream, OFFSET, SIZE, DIGEST)
    with gzip.GzipFile(fileobj=io.BytesIO(tail), mode="rb") as stream:
        records = list(warcread.responses(stream, keep_limit=360 << 20))
    if len(records) != 1:
        raise ValueError("expected exactly one FRS response at the pinned offset")
    row = records[0]
    if (row["url"], row["date"], row["status"]) != (URL, CAPTURED, 200) or not row["body"]:
        raise ValueError("wrong or unsuccessful FRS response")
    if row["sha256"] != ZIP_SHA:
        raise ghgrp.Refusal(530, 8, "FRS download digest mismatch", "Restore the anchored EPA ECHO release.")
    if stage is not None:
        payload.check_object(payload.staged_objects(stage), payload.cas_hex(row["body"]), row["body"],
                             "epa.echo-fetch")
    return row["body"]


def records(stream, member):
    # Read only ASCII identifiers and coordinates. Preserve the bytes in all
    # other fields one for one. Quoted newlines do not start another record.
    rows = csv.reader(stream, strict=True)
    header = HEADERS[member]
    if next(rows, None) != header:
        raise ValueError(f"unexpected columns in {member}")
    for number, row in enumerate(rows, 2):
        if len(row) != len(header):
            raise ValueError(f"wrong column count at {member} record {number}")
        yield number, row


def members(archive, member):
    if archive.namelist().count(member) != 1:
        raise ValueError(f"missing or repeated {member}")
    with archive.open(member) as raw, io.TextIOWrapper(raw, encoding="latin-1", newline="") as stream:
        count = 0
        for number, row in records(stream, member):
            count += 1
            yield number, row
        if count != ROWS[member]:
            raise ValueError(f"incomplete {member}")


def reconcile(sites, links, facilities):
    """Join by reporting ID only. Even a unique program link need not identify one physical site."""
    by_id, shared = {}, defaultdict(list)
    wanted = {s["frs_id"] for s in sites.values() if s["frs_id"]}
    for number, row in links:
        program, key, registry = row[:3]
        if program != "E-GGRT" or key not in sites:
            continue
        if key in by_id or not re.fullmatch("[0-9]{12}", registry):
            raise ValueError(f"ambiguous or invalid E-GGRT link for {key}")
        by_id[key] = registry, number
        shared[registry].append(key)
        wanted.add(registry)
    if sites.keys() != by_id.keys():
        raise ValueError(f"missing E-GGRT link for {min(sites.keys() - by_id.keys())}")
    points = {}
    for number, row in facilities:
        registry = row[5]
        if registry not in wanted:
            continue
        if registry in points:
            raise ValueError(f"duplicate FRS facility {registry}")
        points[registry] = number, lmop.point(row[8] or None, row[9] or None)

    def evidence(registry, location):
        record, point = points.get(registry, (None, None))
        return dict(frs_id=registry, facility_record=record, distance_m=lmop.meters(location, point))

    result = {}
    for key, site in sorted(sites.items()):
        current, record = by_id[key]
        reported = site["frs_id"] or None
        location = lmop.point(site["latitude"], site["longitude"])
        result[key] = dict(
            relation="CandidateMatch", program_record=record,
            comparison="missing_hh_id" if not reported else "same" if current == reported else "different",
            hh=evidence(reported, location), echo=evidence(current, location),
            other_hh_reporters=sorted(k for k in shared[current] if k != key),
        )
    return result


def compare(sites, path, *, stage=None, downloaded=None):
    """The same full-release join for an original capture or an admitted HTTP body."""
    if downloaded is not None:
        if path is not None or stage is not None:
            raise ValueError("choose either the ECHO archive or the recovered FRS download")
        if hashlib.sha256(downloaded).hexdigest() != ZIP_SHA:
            raise ghgrp.Refusal(530, 8, "FRS download digest mismatch", "Restore the pinned FRS response.")
    try:
        body = download(path, stage=stage) if downloaded is None else downloaded
        with zipfile.ZipFile(io.BytesIO(body)) as archive:
            rows = reconcile(sites, members(archive, LINKS), members(archive, FACILITIES))
    except (csv.Error, zipfile.BadZipFile, EOFError, ArithmeticError) as exc:
        raise ValueError("invalid FRS download") from exc
    for key, site in sites.items():
        rows[key]["hh_dimension"] = site["parent_source"]
    return dict(source=URL, tier="T1", captured_at=CAPTURED, records=ROWS,
                digest_sha256={WARC.name: DIGEST, "frs_downloads.zip": ZIP_SHA, ghgrp.WARC.name: ghgrp.DIGEST},
                comparisons=dict(Counter(row["comparison"] for row in rows.values())),
                shared_ids=len({r["echo"]["frs_id"] for r in rows.values() if r["other_hh_reporters"]}),
                sites=rows)


def national(hh, echo):
    sites = ghgrp.read_sites(hh, include_parents=True)
    report = compare(sites, echo)
    return dict(report, reporting_year=2023, diagnostic_only=True, export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ghgrp-warc", type=Path, default=ghgrp.WARC)
    parser.add_argument("--echo-warc", type=Path, default=WARC)
    args = parser.parse_args()
    sys.exit(ghgrp.run(lambda: national(args.ghgrp_warc, args.echo_warc)))
