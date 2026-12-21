"""Recount ECHO selections and water histories by column name, directly from the WARC."""
import argparse
from collections import Counter, defaultdict
import csv
from datetime import datetime
import io
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import facilities as app
from facilities import assets, epa, payload, require, src


def records(z, name):
    with z.open(name) as raw, io.TextIOWrapper(raw, encoding="latin-1", newline="") as text:
        rows = csv.DictReader(text, strict=True)
        n = 1
        for n, row in enumerate(rows, 2):
            yield n, row
        require(n == epa.TABLES[name][1]+1, "incomplete original table")


def day(s):
    return datetime.strptime(s, "%m/%d/%Y").date().isoformat() if s else None


def point(lon, lat):
    if not lon or not lat:
        return None
    x, y = map(float, (lon, lat))
    if x == 0 and y == 0:
        return None
    require(-180 <= x <= 180 and -90 <= y <= 90 and (x or y), "unsupported original location")
    return [round(x, 6), round(y, 6)]


def check_export(z, inventory, data):
    by_key = defaultdict(set)
    for t in inventory["records"]:
        for method, value in (("FRS", t["frs"]), ("GHG", t["reporter"]),
                              ("RCRA", t["id"][5:] if t["source"] == "rcra" else "")):
            if value:
                by_key[method, value].add(t["id"])
    seen, water_ids, sector, direct, mapped = set(), set(), Counter(), 0, 0
    codes_by_member = dict(facility="FAC_NAICS_CODES", air="CAA_NAICS", water="CWA_NAICS", waste="RCRA_NAICS")
    scope = set("5621 56211 562111 562112 562119 5622 56221 562211 562212 562213 562219 56292 562920".split())
    for i, row in records(z, epa.FACILITY):
        raw = set(" ".join(row[k] for k in codes_by_member.values()).split())
        sector.update(k for k in raw if k[:3] == "562")
        included = raw & scope
        hits = set()
        for method, k in (("FRS", "REGISTRY_ID"), ("GHG", "GHG_IDS"), ("RCRA", "RCRA_IDS")):
            for code in row[k].split():
                for match in by_key.get((method, code), ()):
                    hits.add((method, match))
        if not (hits or included):
            continue
        direct += bool(hits)
        key = "echo:"+str(i)
        result = data["records"][key]
        seen.add(key)
        actual = {(via, pair["to"]) for pair in result["links"] for via in pair["via"] if via != "address"}
        require(result["row"] == i and result["frs"] == row["REGISTRY_ID"] and actual == hits
                and result["focus"] == sorted(included) and result["state"] == row["FAC_STATE"]
                and result["codes"] == {label: row[col].split() for label, col in codes_by_member.items()}
                and result["point"] == point(row["FAC_LONG"], row["FAC_LAT"])
                and result["ids"]["NPDES"] == row["NPDES_IDS"].split(), "EPA comparison differs at "+key)
        mapped += len(hits)
        water_ids.update(row["NPDES_IDS"].split())
    require(data["selection"]["sector_codes"] == sector and data["selection"]["direct_id"] == direct
            and seen == data["records"].keys() and water_ids == data["water"].keys(), "coverage changed")
    return dict(rows=len(seen), id_evidence=mapped, permit_keys=len(water_ids))


def check_water(z, data):
    water = data["water"]
    census = Counter()
    for name, foreign, field in (
            (epa.INTEREST, "NPDES_ID", "interests"), (epa.PERMIT, "EXTERNAL_PERMIT_NMBR", "versions"),
            (epa.FEATURE, "EXTERNAL_PERMIT_NMBR", "features"), (epa.COMPONENT, "EXTERNAL_PERMIT_NMBR", "components"),
            (epa.INSPECTION, "NPDES_ID", "inspections")):
        expected = {(key, t["row"]): t for key, row in water.items() for t in row[field]}
        require(len(expected) == sum(len(row[field]) for row in water.values()), "repeated water row")
        for i, row in records(z, name):
            key = row[foreign]
            if key not in water:
                continue
            item = expected.pop((key, i))
            census[field] += 1
            if name == epa.INTEREST:
                if (row["GEOCODE_LONGITUDE"], row["GEOCODE_LATITUDE"]) == ("0", "0"):
                    require(item["point"] is None and item["location"] == "zero pair", "zero coordinate plotted")
                elif not row["GEOCODE_LONGITUDE"] or not row["GEOCODE_LATITUDE"]:
                    require(item["point"] is None and item["location"] == "missing", "missing coordinate plotted")
                require(item["interest"] == row["ICIS_FACILITY_INTEREST_ID"] and item["point"] ==
                        point(row["GEOCODE_LONGITUDE"], row["GEOCODE_LATITUDE"]) and item["uin"] == row["FACILITY_UIN"]
                        and item["state"] == row["STATE_CODE"], "changed facility interest")
            elif name == epa.PERMIT:
                require(item["version"] == row["VERSION_NMBR"] and item["status"] == row["PERMIT_STATUS_CODE"]
                        and item["activity"] == row["ACTIVITY_ID"] and all(
                            item[a] == day(row[b+"_DATE"]) for a, b in (
                                ("effective", "EFFECTIVE"), ("issued", "ISSUE"), ("expiration", "EXPIRATION"),
                                ("retired", "RETIREMENT"), ("terminated", "TERMINATION"),
                                ("original", "ORIGINAL_ISSUE"))), "changed permit dates")
            elif name == epa.FEATURE:
                require(item["number"] == row["PERM_FEATURE_NMBR"] and item["id"] == row["PERM_FEATURE_ID"]
                        and item["point"] == point(row["LONGITUDE_MEASURE"], row["LATITUDE_MEASURE"]),
                        "changed permit feature")
                census["located_features"] += item["point"] is not None
            elif name == epa.COMPONENT:
                require(item["code"] == row["COMPONENT_TYPE_CODE"], "changed permit component")
            else:
                require(item["frs"] == row["REGISTRY_ID"] and item["activity"] == row["ACTIVITY_ID"]
                        and item["code"] == row["COMP_MONITOR_TYPE_CODE"]
                        and item["begin"] == day(row["ACTUAL_BEGIN_DATE"]) and item["end"] == day(row["ACTUAL_END_DATE"]),
                        "changed inspection")
        require(not expected, "water history includes rows absent from the export")
    require(all(v == data["summary"][k] for k, v in census.items()), "different water history totals")
    require(data["summary"]["interest_positions"] == {"reported": 8851, "missing": 33, "zero pair": 14},
            "changed ICIS location exceptions")
    return census


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("study", "national"):
        parser.add_argument("--"+name, required=True, type=Path)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--warc", type=Path, default=epa.frs.WARC)
    opts = parser.parse_args()
    data = app.load(opts.study, opts.pin, opts.as_of)
    inventory = assets.load(opts.national, data["national_pin"], opts.as_of)
    with epa.archive(opts.warc) as stream:
        with epa.package(stream, epa.EXPORT) as (z, receipt):
            require(receipt == data["sources"]["exporter"], "different facility receipt")
            totals = check_export(z, inventory, data)
        with epa.package(stream, epa.WATER) as (z, receipt):
            require(receipt == data["sources"]["permits"], "different water receipt")
            totals.update(check_water(z, data))
    return dict(pin=opts.pin, original_records=sum(data["population"].values()), checked=totals, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
