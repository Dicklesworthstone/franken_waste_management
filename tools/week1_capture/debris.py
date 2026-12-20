"""Operator capture of EPA disaster debris facilities and Census map outlines."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import math
import os
import re
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
import payload
import refresh
import stage
import warcread

ROOT = ("https://services.arcgis.com/cJ9YHowT8TU7DUyn/arcgis/rest/services/"
        "EPA_Disaster_Debris_Recovery_Data/FeatureServer")
ITEM = "https://www.arcgis.com/sharing/rest/content/items/9bb31b863df0491aa209cc91d15defb1?f=json"
CENSUS = "https://www2.census.gov/geo/tiger/GENZ2024/shp/cb_2024_us_state_20m.zip"
COUNTIES = "https://www2.census.gov/geo/tiger/GENZ2024/shp/cb_2024_us_county_20m.zip"
CONTROL = [ROOT + "/0?f=json", ROOT + "/0/query?where=1%3D1&returnCountOnly=true&f=json",
           ROOT + "/0/query?where=1%3D1&returnIdsOnly=true&f=json"]
KINDS = {"LF_MSW": "msw_landfill", "LF_C_D": "cd_landfill", "LF_HW": "hazardous_landfill",
         "C_D": "cd_recycling", "Composting": "compost", "Demolition": "demolition_contractor",
         "Electronics": "electronics", "HHW": "household_hazardous", "Metals": "metals",
         "Tires": "tires", "Transfer_Station": "transfer", "Vehicles": "vehicles"}
FIELDS = ["OBJECTID", "GlobalID", "Company", "Address", "City", "State", "Zip", "County",
          "Latitude", "Longitude", "Landfill", "Recovery", "FRS_ID", "SOR_ID",
          "Source", "Last_Updated", *KINDS]
PAGE = 2000
NAMES = ("epa.ddrt-start", "epa.ddrt-pages", "epa.ddrt-end", "census.states")


def pages(n):
    return [ROOT + "/0/query?where=1%3D1&outFields=" + ",".join(FIELDS)
            + f"&orderByFields=OBJECTID&resultOffset={start}&resultRecordCount={PAGE}&outSR=4326&f=json"
            for start in range(0, n, PAGE)]


def decode_json(raw, label, **options):
    try:
        return json.loads(raw, object_pairs_hook=refresh.distinct, parse_constant=refresh.invalid_number, **options)
    except (json.JSONDecodeError, UnicodeDecodeError, RecursionError) as exc:
        raise payload.Refusal(531, 8, f"malformed JSON in {label}",
                              "Inspect the retained bytes and check the capture receipt.") from exc


def decode(record):
    if record["status"] != 200 or not record["body"]:
        refresh.incomplete("missing ArcGIS response")
    data = decode_json(record["body"], "ArcGIS response")
    if not isinstance(data, dict) or "error" in data:
        refresh.incomplete("ArcGIS did not return the requested data")
    return data


def control(records):
    meta, count, listing = map(decode, records)
    if (meta["objectIdField"] != "OBJECTID" or meta["geometryType"] != "esriGeometryPoint"
            or not set(FIELDS) <= {f["name"] for f in meta["fields"]}
            or listing["objectIdFieldName"] != "OBJECTID"):
        refresh.drift("DDRT identifier, geometry or attributes changed")
    ids = listing["objectIds"]
    n = count["count"]
    if (type(n) is not int or not 0 < n <= 100000 or not isinstance(ids, list)
            or not all(type(x) is int and x > 0 for x in ids) or len(ids) != n or len(set(ids)) != n):
        refresh.incomplete("DDRT count and object identifiers disagree")
    edits = meta["editingInfo"]
    if not isinstance(edits, dict) or any(type(edits.get(k)) is not int or edits[k] <= 0
                                          for k in ("lastEditDate", "schemaLastEditDate", "dataLastEditDate")):
        refresh.drift("missing DDRT edit times")
    return edits, sorted(ids)


def validate_pages(records, ids):
    seen = set()
    rows = []
    for i, record in enumerate(records):
        data = decode(record)
        if i*PAGE >= len(ids):
            refresh.incomplete("surplus DDRT page")
        if data["spatialReference"]["wkid"] != 4326 or not isinstance(data["features"], list):
            refresh.drift("expected geographic coordinates")
        page = data["features"]
        if [f["attributes"]["OBJECTID"] for f in page] != ids[i*PAGE:(i+1)*PAGE]:
            refresh.incomplete("missing, repeated or reordered DDRT page")
        if data.get("exceededTransferLimit") and (i+1)*PAGE >= len(ids):
            refresh.incomplete("last DDRT page truncated")
        for ordinal, feature in enumerate(page, 1):
            row = feature["attributes"]
            gid = row["GlobalID"]
            if (set(row) != set(FIELDS) or type(row["OBJECTID"]) is not int or not isinstance(gid, str)
                    or not re.fullmatch(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}", gid.lower())
                    or gid.lower() in seen):
                refresh.drift("DDRT schema or global identifier changed")
            seen.add(gid.lower())
            if any(type(row[k]) is not int or row[k] not in (0, 1) for k in [*KINDS, "Landfill", "Recovery"]):
                refresh.drift("unrecognized DDRT activity flag")
            geom = feature.get("geometry")
            numbers = [row["Longitude"], row["Latitude"]]
            if geom is not None:
                if not isinstance(geom, dict) or not {"x", "y"} <= geom.keys():
                    refresh.drift("invalid DDRT point")
                numbers.extend([geom["x"], geom["y"]])
            if any(v is not None and (type(v) not in (int, float) or not math.isfinite(v)) for v in numbers):
                refresh.drift("invalid DDRT coordinate")
            rows.append((i, ordinal, row, geom))
    if len(rows) != len(ids):
        refresh.incomplete("DDRT records do not cover the inventory")
    return rows


def read(directory, pin):
    """Authenticate the complete transaction, including two independent server inventories."""
    manifest = directory / "observation.json"
    require(not directory.is_symlink() and manifest.is_file() and not manifest.is_symlink(), "missing manifest")
    raw = payload.verified(manifest, pin, 8192)
    data = decode_json(raw, "capture manifest")
    files, cut = data["files"], data["received_at"]
    require(raw == canonical(dict(format="fwaste-ddrt-v1", files=files, received_at=cut))
            and set(files) == {n + ext for n in NAMES for ext in (".warc.gz", ".cdx")}
            and datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" == cut
            and cut <= datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "invalid DDRT manifest")
    prior = ""

    def batch(name, urls):
        nonlocal prior
        warc, cdx = name + ".warc.gz", name + ".cdx"
        require(all((directory / f).is_file() and not (directory / f).is_symlink() for f in (warc, cdx)),
                "missing or linked capture")
        records = list(stage.responses(name, (directory / warc, files[warc], directory / cdx, files[cdx])))
        if [r["url"] for r in records] != urls:
            refresh.incomplete("unexpected response inventory")
        for r in records:
            require(prior <= r["date"] <= cut and r["status"] == 200 and r["body"], "invalid response or time")
            prior = r["date"]
        return records

    first, pages_name, last, boundaries = NAMES
    start = batch(first, [ITEM, *CONTROL])
    item = decode(start[0])
    require(item["id"] == ITEM.split("/")[-1].split("?")[0] and item["access"] == "public"
            and item["url"].lower() == ROOT.lower(),
            "unexpected ArcGIS item")
    edits, ids = control(start[1:])
    records = batch(pages_name, pages(len(ids)))
    if control(batch(last, CONTROL)) != (edits, ids):
        refresh.incomplete("DDRT inventory changed during download")
    census = batch(boundaries, [CENSUS, COUNTIES])
    return cut, validate_pages(records, ids), records, census


def capture(directory):
    directory.mkdir(mode=0o700)
    first, data, last, outlines = NAMES
    refresh.fetch(directory, first, [ITEM, *CONTROL])
    responses = list(warcread.responses(directory / (first + ".warc.gz")))
    _, ids = control(responses[1:])
    refresh.fetch(directory, data, pages(len(ids)))
    refresh.fetch(directory, last, CONTROL)
    refresh.fetch(directory, outlines, [CENSUS, COUNTIES])
    files = {name + ext: refresh.sha(directory / (name + ext))
             for name in NAMES for ext in (".warc.gz", ".cdx")}
    manifest = dict(format="fwaste-ddrt-v1", files=files,
                    received_at=datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"))
    raw = canonical(manifest)
    with (directory / "observation.json").open("xb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())
    pin = hashlib.sha256(raw).hexdigest()
    cut, rows, _, _ = read(directory, pin)
    return dict(pin=pin, known_from=cut, records=len(rows), export_authorized=False)


def checked(action):
    try:
        return action()
    except (TypeError, AttributeError, IndexError, RecursionError, OverflowError, EOFError) as exc:
        raise payload.Refusal(531, 8, "invalid release structure",
                              "Check the capture and retry in a fresh directory.") from exc


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", required=True, type=Path, metavar="NEW_DIRECTORY")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: checked(lambda: capture(args.fetch))))
