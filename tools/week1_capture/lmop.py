"""Reconcile the BD-000 LMOP program IDs with GHGRP HH and export twin-crosswalk inputs."""
import argparse
from collections import defaultdict
from fractions import Fraction
import hashlib
import io
import json
import math
from pathlib import Path
import re
from statistics import median
import sys
import xml.etree.ElementTree as ET
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ghgrp
from payload import selected

WARC = ghgrp.WARC.with_name("epa.lmop-fetch.warc.gz")
DIGEST = "9d9edbd8da63fe67b4cf1b69cf5147fd2efb37d278c8699ced762ea9a372ad60"
URL = "https://www.epa.gov/system/files/documents/2024-09/landfilllmopdata.xlsx"
XLSX = "2fc1d72ca9c022fb3ce9225f3b4ae5466b0b9c28b7d7efe7a10d2ac1415a0aa6"
NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
FIELDS = dict(A="GHGRP ID", B="Landfill ID", C="Landfill Name", D="State", H="County",
              J="Latitude", K="Longitude")
CATALOGUE = dict(FIELDS, E="Landfill Alias", G="City", N="Landfill Owner Organization(s)",
                 O="Landfill Operator Organization", R="Current Landfill Status")
TARGET = (1120, 1125)


def point(lat, lon):
    if lat is None and lon is None:
        return None
    if lat is None or lon is None:
        raise ValueError("incomplete coordinate pair")
    # The public releases include Guam, Puerto Rico and the US Virgin Islands.
    a, b = (round(Fraction(v) * 1_000_000) for v in (lat, lon))
    if not 0 < a <= 90_000_000 or not 0 < abs(b) <= 180_000_000:
        raise ValueError("invalid facility coordinates")
    return dict(lat_e6=a, lon_e6=b)


def meters(a, b):
    if a is None or b is None:
        return None
    x, y = math.radians(a["lat_e6"]/1e6), math.radians(b["lat_e6"]/1e6)
    delta = math.radians((b["lon_e6"] - a["lon_e6"])/1e6)
    h = math.sin((y-x)/2)**2 + math.cos(x)*math.cos(y)*math.sin(delta/2)**2
    return round(2 * 6371008.8 * math.asin(math.sqrt(min(1, h))))


def landfill(row):
    lid, gid = row["B"], row.get("A")
    if not re.fullmatch("[0-9]+", lid) or (gid is not None and not re.fullmatch("[0-9]{7}", gid)):
        raise ValueError(f"invalid landfill or reporting ID on LMOP row {lid}")
    return dict(lmop_id=lid, ghgrp_id=gid, name=row["C"], state=row["D"], county=row.get("H", ""),
                location=point(row.get("J"), row.get("K")), source_snapshot="sha256:" + XLSX)


def workbook(body, *, catalogue=False):
    # Only this exact September release may reach ZIP/XML processing. The database is
    # sheet2.xml. The spreadsheet has no FRS column, so there is no second A-level key.
    if hashlib.sha256(body).hexdigest() != XLSX:
        raise ghgrp.Refusal(530, 8, "LMOP workbook digest mismatch", "Restore the anchored LMOP capture.")
    with zipfile.ZipFile(io.BytesIO(body)) as book:
        strings = ["".join(t.text or "" for t in s.iter(NS+"t"))
                   for s in ET.fromstring(book.read("xl/sharedStrings.xml"))]
        sheet = ET.fromstring(book.read("xl/worksheets/sheet2.xml"))
    fields = CATALOGUE if catalogue else FIELDS
    records = []
    for index, row in enumerate(sheet.iter(NS+"row")):
        cells = {}
        for cell in row.findall(NS+"c"):
            col = cell.attrib["r"].rstrip("0123456789")
            value = cell.findtext(NS+"v")
            if col not in fields or not value:
                continue
            if col in cells:
                raise ValueError(f"duplicate field at {cell.attrib['r']}")
            cells[col] = strings[int(value)] if cell.get("t") == "s" else value
        if index == 0:
            if cells != fields:
                raise ValueError("LMOP database columns changed")
        elif cells:
            record = landfill(cells)
            if catalogue:
                if cells["R"] not in ("Open", "Closed", "Unknown"):
                    raise ValueError("unrecognized LMOP status")
                record.update(workbook_row=int(row.attrib["r"]), alias=cells.get("E"), city=cells.get("G"),
                              reported_owner=cells.get("N"), reported_operator=cells.get("O"),
                              status=cells["R"])
            records.append(record)
    if len(records) != 2641:
        raise ValueError(f"expected 2641 LMOP landfills, got {len(records)}")
    return sorted(records, key=lambda r: r["lmop_id"])


def read_landfills(path, *, stage=None, catalogue=False):
    rows = list(selected("epa.lmop-fetch", {URL}, path=path, standalone_limit=16 << 20, stage=stage))
    if len(rows) != 1 or rows[0]["status"] != 200 or not rows[0]["body"]:
        raise ValueError("missing, repeated or unsuccessful LMOP database response")
    return workbook(rows[0]["body"], catalogue=catalogue), rows[0]["date"]


def facilities(sites):
    return [dict(ghgrp_id=key, frs_id=r["frs_id"], name=r["facility_name"], state=r["state"],
                 county=r["county"] or "", location=point(r["latitude"], r["longitude"]),
                 source_snapshot="sha256:" + ghgrp.DIGEST) for key, r in sorted(sites.items())]


def reconcile(hh, lmop):
    """Reproduce only the exact program-ID arm. No inference or geometry tie-breaks."""
    if len({r["lmop_id"] for r in lmop}) != len(lmop):
        raise ValueError("duplicate LMOP landfill ID")
    candidates = defaultdict(list)
    for r in lmop:
        if r["ghgrp_id"] is not None:
            candidates[r["ghgrp_id"]].append(r)
    exact, ambiguous, absent = {}, {}, []
    distances, distant, missing_location = [], {}, []
    names = 0
    seen = set()
    for site in sorted(hh, key=lambda s: s["ghgrp_id"]):
        key = site["ghgrp_id"]
        if not re.fullmatch("[0-9]{7}", key) or key in seen:
            raise ValueError(f"invalid or duplicate GHGRP ID {key}")
        seen.add(key)
        matches = candidates.get(key, [])
        if not matches:
            absent.append(key)
        elif len(matches) > 1:
            ambiguous[key] = [dict(lmop_id=r["lmop_id"], name=r["name"],
                                   meters=meters(site["location"], r["location"]))
                              for r in sorted(matches, key=lambda r: r["lmop_id"])]
        else:
            match = matches[0]
            exact[key] = match["lmop_id"]
            names += site["name"].strip().upper() == match["name"].strip().upper()
            distance = meters(site["location"], match["location"])
            if distance is None:
                missing_location.append(key)
            else:
                distances.append(distance)
                if distance > 10_000:
                    distant[key] = distance
    return dict(hh_rows=len(hh), lmop_rows=len(lmop), hh_with_frs=sum(bool(s["frs_id"]) for s in hh),
                with_program_id=len(exact)+len(ambiguous), unique_program_ids=len(exact),
                ambiguous=ambiguous, no_program_match=absent, exact_names=names,
                measured_pairs=len(distances), median_meters=median(distances) if distances else None,
                over_10km_meters=distant, missing_location=missing_location, unique_pairs=exact)


def check_target(report):
    if (report["unique_program_ids"], report["hh_rows"]) != TARGET:
        raise ghgrp.Refusal(531, 8,
                            f"GATE-TWIN-02 expects {TARGET[0]}/{TARGET[1]} unique matches, observed "
                            f"{report['unique_program_ids']}/{report['hh_rows']}. "
                            f"Ambiguous {sorted(report['ambiguous'])}, absent {report['no_program_match']}.",
                            "Review duplicate program IDs against both releases. Never auto-merge a candidate.")


def crosswalk(hh_path, lmop_path, out=None, *, strict=False):
    lmop, captured = read_landfills(lmop_path)
    sites, latest_hh = ghgrp.read_release(hh_path)
    return compile_rows(sites, lmop, latest_hh, captured, out=out, strict=strict)


def compile_rows(sites, lmop, latest_hh, captured, *, out=None, strict=False, known_from=None):
    hh = facilities(sites)
    report = reconcile(hh, lmop)
    # A workbook may arrive before its archive is admitted.
    cut = max(latest_hh, captured, known_from or captured)
    report.update(diagnostic_only=True, parser="lmop-2024-09-v1", lmop_release="2024-09",
                  target_unique=TARGET[0], target_met=(report["unique_program_ids"], report["hh_rows"]) == TARGET,
                  reporting_year=2023, ghgrp_warc_sha256=ghgrp.DIGEST, lmop_warc_sha256=DIGEST,
                  workbook_sha256=XLSX, workbook_url=URL, lmop_captured_at=captured, hh_last_page_at=latest_hh)
    if strict:
        check_target(report)
    if out is not None:
        out.mkdir(mode=0o700)
        argv = ["fwaste-mirror", "twin-crosswalk"]
        for name, records in (("ghgrp", hh), ("lmop", lmop)):
            path = out / (name + ".json")
            with path.open("x", encoding="utf-8") as f:
                json.dump(records, f, sort_keys=True)
            argv.extend(["--" + name, str(path)])
        # Conservative observation cut for this replay. Never backdate joins to the reporting year.
        report["mirror_argv"] = argv + ["--valid-from", cut[:10], "--known-from", cut]
    return report


def query(args):
    if args.from_mirror is None:
        return crosswalk(args.warc or ghgrp.WARC, args.lmop_warc or WARC, args.out, strict=args.check_target)
    return ghgrp.from_mirror(args, lambda *records, known_from: compile_rows(
        *records, out=args.out, strict=args.check_target, known_from=known_from))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ghgrp-warc", type=Path, dest="warc")
    parser.add_argument("--lmop-warc", type=Path)
    parser.add_argument("--out", type=Path, help="new directory for both twin-crosswalk arrays")
    parser.add_argument("--check-target", action="store_true", help="require GATE-TWIN-02 unique ID count")
    args = ghgrp.source_args(parser)
    sys.exit(ghgrp.run(lambda: query(args)))
