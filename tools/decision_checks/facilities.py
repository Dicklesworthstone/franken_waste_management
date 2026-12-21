"""Build and query the local EPA facility and water histories against the national atlas."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import hashlib
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_assets as assets
from us_assets import canonical, payload, require, src
import echo_water as epa

FORMAT = "fwaste-echo-facilities-v1"
CLAIMS = dict(assets.CLAIMS, identity_resolved=False, operating_status=False, permit_authority=False,
              hydraulic_connection=False, discharge_measured=False, compliance_determination=False)
CODES = {
    "5621": "Collection",
    "56211": "Collection",
    "562111": "Solid waste collection or transfer",
    "562112": "Hazardous waste collection",
    "562119": "Other collection",
    "5622": "Treatment or disposal",
    "56221": "Treatment or disposal",
    "562211": "Hazardous treatment or disposal",
    "562212": "Solid waste landfill",
    "562213": "Combustion or incineration",
    "562219": "Other nonhazardous treatment or disposal",
    "56292": "Materials recovery",
    "562920": "Materials recovery",
}
PROGRAMS = ("Air", "NPDES", "SDWIS", "RCRA", "TRI", "GHG")


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def text(cell):
    # Source columns contain both multi-byte UTF-8 and legacy bytes.
    raw = cell.encode("latin-1")
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("cp1252")


def iso(raw):
    return datetime.strptime(raw, "%m/%d/%Y").date().isoformat() if raw else None


def atlas_keys(rows):
    keys = defaultdict(set)
    for row in rows:
        for field, value in (("FRS", row["frs"]), ("GHG", row["reporter"]), ("address", assets.street(row))):
            if value:
                keys[field, value].add(row["id"])
        if row["source"] == "rcra":
            keys["RCRA", row["id"].split(":", 1)[1]].add(row["id"])
    return keys


def direct(keys, r):
    via = defaultdict(set)
    for field, identifiers in (("FRS", [r[0]]), ("GHG", r[119].split()), ("RCRA", r[89].split())):
        for value in identifiers:
            if value:
                for key in keys.get((field, value), ()):
                    via[key].add(field)
    return via


def project(number, r, detail, via, keys, originals):
    ids = {label: r[i].split() for label, i in (("Air", 54), ("NPDES", 70), ("RCRA", 89), ("GHG", 119))}
    require(all(len(v) == len(set(v)) and bool(v) == (r[48+PROGRAMS.index(k)] == "Y")
                for k, v in ids.items()) and set(r[48:54]) <= {"Y", "N"}, "inconsistent EPA program keys")
    point = src.location(r[15], r[14])
    require(not r[0] or re.fullmatch(r"\d{12}", r[0]), "invalid registry key")
    # Only expand a previously admitted row. An address cannot bring unrelated industries into scope.
    if detail:
        street = assets.street(dict(address=text(r[2]), state=r[4], city=text(r[3])))
        if street:
            for key in keys.get(("address", street), ()):
                via[key].add("address")
    links = []
    issues = []
    for key, methods in sorted(via.items()):
        target = originals[key]
        conflict = bool(r[0] and target["frs"] and r[0] != target["frs"])
        length = assets.meters(point, target["point"])
        links.append(dict(to=key, via=sorted(methods), meters=length, registry_conflict=conflict))
    if any(link["registry_conflict"] for link in links):
        issues.append("Different registry IDs")
    if any((link["meters"] or 0) > 10000 for link in links):
        issues.append("Candidate over 10 km away")
    if len({originals[k]["source"] for k in via}) < len(via):
        issues.append("Multiple candidates in one source")
    if not r[0]:
        issues.append("No registry ID")
    if r[4] not in src.STATES:
        issues.append("Outside US reporting scope")
    if not point:
        issues.append("No usable point")
    accuracy = int(r[19]) if r[19] else None
    if not accuracy or accuracy >= 800:
        issues.append("Point accuracy missing or at least 800 m")
    codes = {label: r[i].split() for label, i in (("facility", 123), ("air", 56), ("water", 73), ("waste", 91))}
    if any(not re.fullmatch(r"\d{2,6}", v) for values in codes.values() for v in values):
        issues.append("Unrecognized industry token")
    return dict(row=number, frs=r[0], name=text(r[1]), city=text(r[3]), state=r[4], county=text(r[6]),
                point=point, method=text(r[17]), reference=text(r[18]), accuracy_m=accuracy, huc8=r[21],
                huc12=r[22], derived_county=r[23], active_flag=r[30], last_inspection=iso(r[33]),
                programs=[k for k, v in zip(PROGRAMS, r[48:54], strict=True) if v == "Y"], ids=ids,
                codes=codes, focus=sorted(detail), links=links, issues=issues)


def select(source, inventory):
    """Keep unlinked collection, disposal and recovery rows, plus direct ID matches of any industry."""
    originals = {r["id"]: r for r in inventory["records"]}
    require(len(originals) == len(inventory["records"]), "duplicate national ID")
    keys = atlas_keys(originals.values())
    registry_ids = {r["frs"] for r in originals.values() if r["frs"]}
    records, counts, by_code, by_state = {}, Counter(), Counter(), defaultdict(Counter)
    for number, r in source:
        counts["scanned"] += 1
        if not (r[0] in registry_ids or r[119] or r[89]
                or any("562" in r[i] for i in (123, 56, 73, 91))):
            continue
        sector = {k for i in (123, 56, 73, 91) for k in r[i].split() if k.startswith("562")}
        detail = sector & CODES.keys()
        if sector:
            counts["sector"] += 1
            by_code.update(sector)
            by_state[r[4]]["sector"] += 1
            by_state[r[4]]["focus"] += bool(detail)
        via = direct(keys, r)
        counts["direct_id"] += bool(via)
        if not detail and not via:
            counts["sector_unselected"] += bool(sector)
            continue
        counts["selected_outside_sector"] += not sector
        row = project(number, r, detail, via, keys, originals)
        key = f"echo:{number}"
        require(key not in records, "duplicate ECHO row")
        records[key] = row
    require(counts["sector"] + counts["selected_outside_sector"] == len(records) + counts["sector_unselected"],
            "industry selection does not reconcile")
    assets.check_points(records.values(), inventory["shapes"], inventory["counties"], count=False)
    return records, dict(**counts, sector_codes=by_code, sector_states=dict(by_state))


def position(x, y):
    point = src.location(x, y)
    if point:
        return dict(point=point, location="reported")
    if not x or not y:
        return dict(point=None, location="missing")
    return dict(point=None, location="zero pair" if float(x) == float(y) == 0 else "invalid")


def water(keys, reader):
    """Store each reported feature once per permit, never once per version or inspection."""
    data = {k: dict(interests=[], versions=[], features=[], inspections=[], components=[]) for k in sorted(keys)}
    for i, r in reader(epa.INTEREST):
        if r[1] in data:
            data[r[1]]["interests"].append(dict(row=i, interest=r[0], uin=r[2], state=r[9],
                                               **position(r[12], r[11])))
    pairs = set()
    for i, r in reader(epa.PERMIT):
        if r[1] not in data:
            continue
        pair = r[1], r[2]
        require(pair not in pairs and r[2].isdigit(), "repeated or invalid permit version")
        pairs.add(pair)
        data[r[1]]["versions"].append(dict(row=i, activity=r[0], version=r[2], type=r[4], status=r[6],
                                           original=iso(r[13]), issued=iso(r[14]), effective=iso(r[16]),
                                           expiration=iso(r[17]), retired=iso(r[18]), terminated=iso(r[19]),
                                           master=r[23]))
    for i, r in reader(epa.COMPONENT):
        if r[0] in data:
            data[r[0]]["components"].append(dict(row=i, code=r[1], description=text(r[2])))
    seen = set()
    for i, r in reader(epa.FEATURE):
        if r[0] in data:
            require(r[2] and r[2] not in seen, "missing or repeated permit feature identifier")
            seen.add(r[2])
            data[r[0]]["features"].append(dict(row=i, number=r[1], id=r[2], **position(r[4], r[3])))
    for i, r in reader(epa.INSPECTION):
        if r[1] in data:
            data[r[1]]["inspections"].append(dict(row=i, frs=r[0], activity=r[2], code=r[4], description=text(r[5]),
                                                  begin=iso(r[7]), end=iso(r[8])))
    for item in data.values():
        item["versions"].sort(key=lambda v: (v["effective"] or "", v["issued"] or "", v["row"]))
        item["inspections"].sort(key=lambda v: (v["end"] or v["begin"] or "", v["row"]))
    return data


def review_water(rows, histories):
    """A direct permit key can still point to a contradictory or incomplete registry record."""
    for r in rows.values():
        review = {}
        for key in r["ids"]["NPDES"]:
            h = histories[key]
            reasons = []
            if len(h["interests"]) != 1:
                reasons.append("Unresolved ICIS interest")
            else:
                interest, = h["interests"]
                if not interest["uin"] or not r["frs"]:
                    reasons.append("Incomplete ICIS registry")
                elif interest["uin"] != r["frs"]:
                    reasons.append("ICIS registry conflict")
                if not r["state"] or not interest["state"] or r["state"] != interest["state"]:
                    reasons.append("ICIS jurisdiction mismatch")
            if any(v["frs"] and r["frs"] and v["frs"] != r["frs"] for v in h["inspections"]):
                reasons.append("Inspection registry conflict")
            if reasons:
                review[key] = reasons
        r["water_review"] = review


def describe(records, water_rows, inventory):
    original = {r["id"]: r for r in inventory["records"]}
    domestic = {k: r for k, r in records.items() if r["state"] in src.STATES}
    land = [r for r in domestic.values() if "562212" in r["focus"]]
    old_counties = {r["map_county"] for r in original.values() if r["state"] in src.STATES
                    and assets.has_kind(r, "landfill") and r["map_county"]}
    counties = {r["map_county"] for r in land if r["map_county"]}
    candidate_pairs = [link for r in records.values() for link in r["links"]]
    counts = Counter(link["to"] for link in candidate_pairs)
    all_features = [f for v in water_rows.values() for f in v["features"]]
    def located(r):
        return any(f["point"] for name in r["ids"]["NPDES"] for f in water_rows[name]["features"])
    review = [reason for r in records.values() for flags in r["water_review"].values() for reason in flags]
    return dict(records=len(records), domestic=len(domestic), focus=sum(bool(r["focus"]) for r in domestic.values()),
                reviewed_keys=sum(len(r["water_review"]) for r in records.values()), review_reasons=Counter(review),
                interest_positions=Counter(i["location"] for v in water_rows.values() for i in v["interests"]),
                landfill=len(land), points=sum(bool(r["point"]) for r in land),
                coordinates=len({tuple(r["point"]) for r in land if r["point"]}),
                unmatched_landfill=sum(not r["links"] for r in land),
                new_counties=sorted(counties-old_counties), prior_counties=len(old_counties),
                candidates=len(candidate_pairs), national_linked=len(counts),
                address_only=sum(link["via"] == ["address"] for link in candidate_pairs),
                conflicts=sum(link["registry_conflict"] for link in candidate_pairs),
                beyond_10km=sum((link["meters"] or 0) > 10000 for link in candidate_pairs),
                multiple=sum(n > 1 for n in counts.values()), missing_registry=sum(not r["frs"] for r in records.values()),
                with_water=sum(bool(r["ids"]["NPDES"]) for r in records.values()),
                permits=len(water_rows), versions=sum(len(v["versions"]) for v in water_rows.values()),
                components=sum(len(v["components"]) for v in water_rows.values()),
                interests=sum(len(v["interests"]) for v in water_rows.values()),
                inspections=sum(len(v["inspections"]) for v in water_rows.values()),
                features=len(all_features), located_features=sum(bool(f["point"]) for f in all_features),
                mapped_landfill=sum(map(located, land)))


def study(inventory, national_pin, warc, cut):
    require(inventory["scope"] == "rcra" and inventory["isolated"] is False, "expected the national inventory")
    known = max(inventory["known_from"], *(info[1] for info in epa.PACKAGES.values()))
    available(known, cut)
    with epa.archive(warc) as stream:
        with epa.package(stream, epa.EXPORT) as (archive, exporter):
            rows, selection = select(epa.table(archive, epa.FACILITY), inventory)
        numbers = {n for r in rows.values() for n in r["ids"]["NPDES"]}
        with epa.package(stream, epa.WATER) as (archive, permits):
            histories = water(numbers, lambda key: epa.table(archive, key))
    review_water(rows, histories)
    return dict(format=FORMAT, national_pin=national_pin, known_from=known, records=rows, water=histories,
                selection=selection, summary=describe(rows, histories, inventory), warc=epa.frs.DIGEST,
                sources=dict(exporter=exporter, permits=permits),
                population={k: spec[1] for k, spec in epa.TABLES.items()}, **CLAIMS)


def available(known, cut):
    for stamp in (known, cut):
        require(datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == stamp, "invalid cutoff")
    if known > cut:
        raise payload.Refusal(253, 5, "facility comparison unavailable", f"Retry at {known} or later.")


def load(path, pin, cut):
    raw = payload.verified(path, pin, assets.LIMIT)
    data = src.debris.decode_json(raw, "EPA water history")
    require(canonical(data) == raw and data["format"] == FORMAT and data["warc"] == epa.frs.DIGEST
            and all(data[k] is value for k, value in CLAIMS.items()), "changed facility format or claims")
    available(data["known_from"], cut)
    return data


def summary(data, pin):
    return dict(pin=pin, national_pin=data["national_pin"], known_from=data["known_from"],
                **{k: v for k, v in data["summary"].items() if k != "new_counties"},
                new_counties=len(data["summary"]["new_counties"]), **CLAIMS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("build", "audit", "inspect", "search"):
        command = sub.add_parser(name)
        command.add_argument("--as-of", required=True)
        if name in ("build", "audit"):
            command.add_argument("--national", required=True, type=Path)
            command.add_argument("--national-pin", required=True)
            command.add_argument("--warc", type=Path, default=epa.frs.WARC)
        if name != "build":
            command.add_argument("--study", required=True, type=Path)
            command.add_argument("--pin", required=True)
        if name == "build":
            command.add_argument("--out", type=Path, required=True)
        if name == "inspect":
            command.add_argument("--id", required=True)
        if name == "search":
            command.add_argument("--state", choices=sorted(src.STATES))
            command.add_argument("--code", choices=sorted(CODES))
            command.add_argument("--linked-to")
            command.add_argument("--text", default="")
            command.add_argument("--features", action="store_true")
            command.add_argument("--limit", type=int, default=12, choices=range(1, 101), metavar="1..100")
    args = parser.parse_args()
    if args.action == "build":
        inventory = assets.load(args.national, args.national_pin, args.as_of)
        data = study(inventory, args.national_pin, args.warc, args.as_of)
        raw = canonical(data)
        require(len(raw) <= assets.LIMIT, "oversized EPA history")
        assets.private(args.out, raw)
        return summary(data, digest(raw))
    data = load(args.study, args.pin, args.as_of)
    if args.action == "audit":
        inventory = assets.load(args.national, args.national_pin, args.as_of)
        replay(data, inventory, args.national_pin, args.warc, args.as_of)
        return summary(data, args.pin)
    if args.action == "inspect":
        if args.id not in data["records"]:
            raise payload.Refusal(253, 5, "unknown ECHO row", "Select an ID returned by facilities.py search.")
        row = data["records"][args.id]
        return dict(id=args.id, pin=args.pin, known_from=data["known_from"], record=row, sources=data["sources"],
                    water={key: data["water"][key] for key in row["ids"]["NPDES"]}, **CLAIMS)
    matches = []
    query = assets.normal(args.text).split()
    for key, r in data["records"].items():
        if (args.state and r["state"] != args.state or args.code and args.code not in r["focus"]
                or args.linked_to and not any(link["to"] == args.linked_to for link in r["links"])
                or args.features and not any(f["point"] for n in r["ids"]["NPDES"] for f in data["water"][n]["features"])):
            continue
        label = assets.normal(" ".join([key, r["name"], r["city"], r["county"], r["frs"], *r["ids"]["NPDES"]]))
        if all(word in label for word in query):
            matches.append(dict(id=key, name=r["name"], state=r["state"], city=r["city"], focus=r["focus"],
                                links=len(r["links"]), permits=len(r["ids"]["NPDES"])))
    return dict(total=len(matches), rows=matches[:args.limit], pin=args.pin, known_from=data["known_from"], **CLAIMS)


def replay(data, inventory, national_pin, warc, cut):
    require(data["national_pin"] == national_pin, "different national comparison")
    rebuilt = study(inventory, national_pin, warc, cut)
    require(canonical(rebuilt) == canonical(data), "different EPA sources, coverage, links or water history")


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
