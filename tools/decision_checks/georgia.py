"""Replay Georgia EPD reports in isolation. Search source rows and inspect their evidence sets."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
from decimal import Decimal, localcontext
import hashlib
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_assets as assets
from us_assets import canonical, payload, require, src
import facilities
import georgia_epd as epd
import georgia_tables as tables
import georgia_history as trends

FORMAT = "fwaste-ga-reports-v2"
CLAIMS = dict(assets.CLAIMS, **epd.FLAGS,
              identity_resolved=False, current_capacity=False, operating_status=False, permit_authority=False,
              corrected_tonnage=False, site_forecast=False, closure_determined=False, retrospective_only=True)
TIME = "%Y-%m-%dT%H:%M:%SZ"
KINDS = ("register", "tonnage", "capacity")


def available(known, cut, max_age_days=None):
    a, b = (datetime.strptime(stamp, TIME) for stamp in (known, cut))
    require(a.strftime(TIME) == known and b.strftime(TIME) == cut, "invalid Georgia UTC clock")
    if a > b:
        raise payload.Refusal(253, 5, "Georgia comparison unavailable", f"Retry at {known} or later.")
    if max_age_days is not None:
        require(max_age_days >= 0, "negative capture age limit")
        if (b-a).total_seconds() > max_age_days*86400:
            raise payload.Refusal(231, 4, "Georgia snapshot exceeds the requested capture age",
                                  "Review the Georgia source dates and obtain a newer verified capture.")


def county_name(name):
    return assets.normal(name or "").removesuffix(" county").replace(" ", "")


def coverage(records, inventory, epa):
    """Count map leads under three definitions. Never transfer a point or a status across sources."""
    counties = {k: dict(name=c["name"], rings=c["rings"], state="GA", national=[], echo=[],
                        landfill=[], operating=[], municipal=[], named=[])
                for k, c in inventory["counties"].items() if c["state"] == "GA"}
    labels = {county_name(c["name"]): k for k, c in counties.items()}
    require(len(counties) == len(labels) and "" not in labels, "ambiguous Georgia county names")
    for record in inventory["records"]:
        if record["state"] == "GA" and record["map_county"] and assets.has_kind(record, "landfill"):
            counties[record["map_county"]]["national"].append(record["id"])
    for code, record in epa["records"].items():
        if record["state"] == "GA" and record["map_county"] and "562212" in record["focus"]:
            counties[record["map_county"]]["echo"].append(code)
    register = {}
    for code, r in records.items():
        r["named_county"] = labels.get(county_name(r["county"]))
        if r["kind"] == "register":
            r.update(state="GA", issues=[])
            register[code] = r
    assets.check_points(register.values(), {"GA": inventory["shapes"]["GA"]}, counties, count=False)
    for code, r in register.items():
        named, mapped = r["named_county"], r["map_county"]
        if mapped and named and named != mapped:
            r["issues"].append("Point and named county disagree")
        if r["point"] and not mapped:
            r["issues"].append("No unique county outline")
        if not r["landfill"]:
            continue
        if named:
            counties[named]["named"].append(code)
        if mapped:
            county = counties[mapped]
            county["landfill"].append(code)
            if r["status"] == "Operating":
                county["operating"].append(code)
                if r["type"] == "SW- Municipal Solid Waste Landfill":
                    county["municipal"].append(code)
    base = {k for k, c in counties.items() if c["national"] or c["echo"]}
    summary = dict(counties=len(counties), baseline=len(base), gaps=len(counties)-len(base))
    for field in ("national", "echo", "landfill", "operating", "municipal", "named"):
        found = {k for k, c in counties.items() if c[field]}
        summary[field] = dict(rows=sum(len(c[field]) for c in counties.values()), counties=len(found),
                              additional=len(found-base), remaining=len(counties)-len(base | found))
        if field in ("landfill", "operating", "municipal"):
            mapped = [records[code] for c in counties.values() for code in c[field]]
            agreed = [r for r in mapped if r["map_county"] == r["named_county"] and not r["issues"]]
            same = {r["map_county"] for r in agreed}
            summary[field].update(coordinates=len({tuple(r["point"]) for r in mapped}),
                                  agreed=dict(rows=len(agreed), coordinates=len({tuple(r["point"]) for r in agreed}),
                                              counties=len(same), additional=len(same-base),
                                              remaining=len(counties)-len(base | same)))
    return counties, summary


def amount_check(rows):
    """Compare sums of available cells. Missing observations have no numeric interpretation."""
    with localcontext() as ctx:
        ctx.prec = 64
        numeric = [[Decimal(r["values"][k]) for r in rows for k in columns if r["values"][k] is not None]
                   for columns in (tables.QUARTERS, ("total",))]
        quarters, annual = [sum(group) if group else None for group in numeric]
        diff = quarters-annual if quarters is not None and annual is not None else None
        return dict(quarters=tables.decimal(quarters), annual=tables.decimal(annual),
                    missing_quarters=4*len(rows)-len(numeric[0]), missing_annual=len(rows)-len(numeric[1]),
                    difference=tables.decimal(diff), agrees=None if diff is None else abs(diff) <= tables.TOLERANCE,
                    other_row=sum("matches_to" in r for r in rows),
                    other_conflicts=sum("matches_to" in r and r["check"] == "conflict" for r in rows))


def histories(records):
    groups = defaultdict(list)
    for code, r in records.items():
        if r["key"]:
            groups[r["key"]].append(code)
    for ids in groups.values():
        ids.sort(key=lambda k: (-records[k].get("year", 9999), records[k]["kind"], records[k]["row"]))
    return dict(groups)


def positions(records):
    """Group only mapped landfill rows at the same displayed coordinate, across all statuses."""
    members = defaultdict(list)
    for code, r in records.items():
        if r["kind"] == "register" and r["landfill"] and r["map_county"]:
            lon, lat = r["point"]
            r["at"] = f"{lon:.6f},{lat:.6f}"
            members[r["at"]].append(code)
    result = {}
    for where, ids in members.items():
        ids.sort(key=lambda k: records[k]["row"])
        group = [records[k] for k in ids]
        county, = {r["map_county"] for r in group}
        result[where] = dict(point=group[0]["point"], county=county, rows=ids,
                             keys=len({r["key"] for r in group if r["key"]}),
                             statuses=len({r["status"] for r in group if r["status"]}),
                             types=len({r["type"] for r in group if r["type"]}))
    return result


def position_counts(spots):
    shared = [p for p in spots.values() if len(p["rows"]) > 1]
    return dict(distinct=len(spots), shared=len(shared), rows_at_shared=sum(len(p["rows"]) for p in shared),
                several_permits=sum(p["keys"] > 1 for p in shared),
                several_statuses=sum(p["statuses"] > 1 for p in shared),
                several_types=sum(p["types"] > 1 for p in shared))


def check_links(data):
    records = data["records"]
    require(histories(records) == data["groups"], "invalid Georgia permit history")
    register = {k: r.copy() for k, r in records.items() if r["kind"] == "register"}
    for r in register.values():
        r.pop("at", None)
    expected = positions(register)
    require(all(r.get("at") == register.get(k, {}).get("at") for k, r in records.items())
            and canonical(expected) == canonical(data.get("positions"))
            and canonical(position_counts(expected)) == canonical(data["summary"].get("positions")),
            "invalid Georgia coordinate groups")


def describe(records, groups, areas):
    by_kind = {kind: [r for r in records.values() if r["kind"] == kind] for kind in KINDS}
    register = by_kind["register"]
    summary = dict(total=len(records), coverage=areas, permit_keys=len(groups),
                   all_three=sum(len({records[c]["kind"] for c in ids}) == 3 for ids in groups.values()),
                   unkeyed=sum(not r["key"] for r in records.values()),
                   register=dict(rows=len(register), landfill=sum(r["landfill"] for r in register),
                                 mapped=sum(bool(r["map_county"]) for r in register),
                                 issues=Counter(reason for r in register for reason in r["issues"]),
                                 locations=Counter(r["location"] for r in register)))
    for kind in ("tonnage", "capacity"):
        whole = by_kind[kind]
        years = {}
        for year in sorted({r["year"] for r in whole}):
            rows = [r for r in whole if r["year"] == year]
            result = dict(rows=len(rows), checks=Counter(r["check"] for r in rows),
                          keys=len({r["key"] for r in rows if r["key"]}))
            if kind == "tonnage":
                result["amounts"] = amount_check(rows)
            else:
                result["copies"] = sum(len(r.get("copies", [])) for r in rows)
                result["fill"] = Counter(r["fill_check"] for r in rows)
            years[str(year)] = result
        summary[kind] = dict(rows=len(whole), checks=Counter(r["check"] for r in whole), years=years)
    return summary


def study(inventory, national_pin, epa, facilities_pin, archive, receipt, cut):
    require(inventory["scope"] == "rcra" and inventory["isolated"] is False
            and epa["national_pin"] == national_pin, "mismatched Georgia comparison inventories")
    received, pages = epd.read(archive, receipt)
    known = max(inventory["known_from"], epa["known_from"], received)
    available(known, cut)
    records, workbooks = tables.extract(pages, epd.FILES)
    require(sum(t["rows"] for t in workbooks.values()) == len(records), "Georgia workbook row loss")
    sources = {k: {f: p[f] for f in ("url", "date", "record_id", "sha256", "bytes", "status")}
               for k, p in pages.items()}
    counties, areas = coverage(records, inventory, epa)
    require(len(counties) == 159, "incomplete Georgia county outlines")
    groups = histories(records)
    spots = positions(records)
    stats = describe(records, groups, areas)
    stats["positions"] = position_counts(spots)
    require(stats["positions"]["distinct"] == areas["landfill"]["coordinates"],
            "different Georgia coordinate denominators")
    return dict(format=FORMAT, known_from=known, received_at=received, receipt=receipt, sources=sources,
                national_pin=national_pin, facilities_pin=facilities_pin, workbooks=workbooks, counties=counties,
                records=records, groups=groups, positions=spots, summary=stats,
                comparisons=trends.history(records, workbooks), **CLAIMS)


def load(path, pin, cut, max_age_days=None):
    raw = payload.verified(path, pin, assets.LIMIT)
    data = src.debris.decode_json(raw, "Georgia reports")
    require(isinstance(data, dict) and data.get("format") == FORMAT and raw == canonical(data),
            "wrong Georgia study format")
    if any(k not in data or type(data[k]) is not type(v) or data[k] != v for k, v in CLAIMS.items()):
        raise payload.Refusal(252, 7, "wrong Georgia lane or claims",
                              "Use the isolated Georgia study with all restrictions intact.")
    require(data["known_from"] >= data["received_at"] and data["sources"].keys() == epd.URLS.keys()
            and data["workbooks"].keys() == set(epd.FILES) | {tables.REGISTER}, "incomplete Georgia sources")
    available(data["known_from"], cut)
    available(data["received_at"], cut, max_age_days)
    check_links(data)
    require(canonical(trends.history(data["records"], data["workbooks"])) == canonical(data.get("comparisons")),
            "Georgia comparisons disagree with report rows")
    return data


def replay(data, inventory, national_pin, epa, facilities_pin, archive, receipt, cut):
    require((data["national_pin"], data["facilities_pin"], data["receipt"]) ==
            (national_pin, facilities_pin, receipt), "different Georgia parent or archive")
    rebuilt = study(inventory, national_pin, epa, facilities_pin, archive, receipt, cut)
    require(canonical(rebuilt) == canonical(data), "changed Georgia source rows, histories or coverage")


def source_key(row):
    if row["kind"] == "register":
        return tables.REGISTER
    return ("ga-cap-" if row["kind"] == "capacity" else "ga-tons-") + str(row["year"])


def card(data, code, point=False):
    if code not in data["records"]:
        raise payload.Refusal(253, 5, "unknown Georgia row", "Choose a row ID from georgia.py search.")
    if point:
        raise payload.Refusal(230, 3, "no single site quantity from Georgia source rows",
                              "Run georgia.py inspect without --point to review the full evidence set.")
    row = data["records"][code]
    source = source_key(row)
    related = data["groups"].get(row["key"], [code])
    timeline = {k: {f: data["records"][k].get(f) for f in
                    ("kind", "year", "row", "sheet", "status", "check", "location", "unit", "reconciled", "values")}
                for k in related}
    observations = {year: pairs[row["key"]] for year, pairs in data["comparisons"]["series"].items()
                    if row["key"] in pairs}
    return dict(id=code, record=row, source=source, citation=data["sources"][source], history=timeline,
                annual_observations=observations,
                table=data["workbooks"][source], same_key=related, same_point=data["positions"].get(row.get("at")),
                checks={k: row[k] for k in ("matches_to", "matches_from", "group") if k in row})


def search(data, opts):
    matches = []
    words = assets.normal(opts.text).split()
    permit = tables.key(opts.permit) if opts.permit is not None else None
    county = county_name(opts.county) if opts.county is not None else None
    if (opts.permit is not None and not permit or opts.county is not None and not county
            or opts.text and not words):
        raise payload.Refusal(253, 5, "missing Georgia search value",
                              "Use a printed identifier or county, or inspect an unkeyed row by ID.")
    for code, r in data["records"].items():
        check = r.get("check", r.get("location"))
        if (opts.kind and r["kind"] != opts.kind or opts.year is not None and r.get("year") != opts.year
                or permit is not None and r["key"] != permit or opts.check is not None and check != opts.check
                or county is not None and county != county_name(r["county"])
                or opts.mapped is not None and opts.mapped != r.get("map_county")
                or opts.cross_row and "matches_to" not in r):
            continue
        if opts.position:
            group = data["positions"].get(r.get("at"))
            if not group or (len(group["rows"]) if opts.position == "shared" else group[opts.position]) < 2:
                continue
        label = assets.normal(" ".join([code, *(r[k] or "" for k in ("name", "permit", "type", "county", "status"))]))
        if all(word in label for word in words):
            matches.append(dict(id=code, kind=r["kind"], name=r["name"], permit=r["permit"], check=check))
    return dict(total=len(matches), rows=matches[:opts.limit])


def display(data, pin):
    """Derive report screens from the same checked observations used by the CLI."""
    review = data["comparisons"]
    return dict(data, pin=pin, followup={t: trends.followup(review, int(t)) for t in review["horizons"]})


def summary(data):
    s = data["summary"]
    return dict(receipt=data["receipt"], total=s["total"], coverage=s["coverage"], register=s["register"],
                positions=s["positions"], intervals=len(data["comparisons"]["spans"]),
                adjacent=data["comparisons"]["horizons"]["1"], schedules=data["comparisons"]["mass"],
                permit_keys=s["permit_keys"], all_three=s["all_three"], unkeyed=s["unkeyed"],
                **{k: {field: s[k][field] for field in ("rows", "checks")} for k in ("tonnage", "capacity")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("build", "audit", "inspect", "search", "compare", "followup"):
        command = sub.add_parser(name)
        command.add_argument("--as-of", required=True)
        if name in ("build", "audit"):
            for key in ("national", "facilities"):
                command.add_argument("--"+key, required=True, type=Path)
                command.add_argument("--"+key+"-pin", required=True)
            command.add_argument("--archive", required=True, type=Path)
            command.add_argument("--receipt", required=True)
        if name == "build":
            command.add_argument("--out", required=True, type=Path)
        else:
            command.add_argument("--study", required=True, type=Path)
            command.add_argument("--pin", required=True)
            command.add_argument("--max-age-days", type=int, help="maximum age of the capture, in 24h periods")
        if name == "inspect":
            command.add_argument("--id", required=True)
            command.add_argument("--point", action="store_true", help="request a single site quantity (refused)")
        if name == "followup":
            command.add_argument("--years", required=True, type=int, help="distance between files, in years")
            command.add_argument("--workload", action="store_true",
                                 help="count extra reviews for wider lists and trace the last earlier report")
        if name == "compare":
            command.add_argument("--from-year", type=int, required=True)
            command.add_argument("--to-year", type=int, required=True)
            command.add_argument("--cohort", choices=trends.COHORTS, default="all")
        if name in ("search", "compare"):
            command.add_argument("--permit")
            command.add_argument("--limit", type=int, default=12, choices=range(1, 101), metavar="1..100")
        if name == "search":
            command.add_argument("--text", default="")
            command.add_argument("--kind", choices=KINDS)
            command.add_argument("--year", type=int)
            command.add_argument("--check")
            command.add_argument("--county", help="source label only")
            command.add_argument("--mapped", help="county FIPS containing the register point")
            command.add_argument("--position", choices=("shared", "keys", "statuses", "types"),
                                 help="mapped landfill rows sharing a position or having multiple distinct fields there")
            command.add_argument("--cross-row", action="store_true")
    args = parser.parse_args()
    if args.action in ("build", "audit"):
        inventory = assets.load(args.national, args.national_pin, args.as_of)
        epa = facilities.load(args.facilities, args.facilities_pin, args.as_of)
        inputs = (inventory, args.national_pin, epa, args.facilities_pin, args.archive, args.receipt, args.as_of)
    if args.action == "build":
        data = study(*inputs)
        raw = canonical(data)
        require(len(raw) <= assets.LIMIT, "oversized Georgia study")
        assets.private(args.out, raw)
        pin = hashlib.sha256(raw).hexdigest()
    else:
        pin = args.pin
        data = load(args.study, pin, args.as_of, args.max_age_days)
        if args.action == "audit":
            replay(data, *inputs)
    if args.action == "inspect":
        result = card(data, args.id, args.point)
    elif args.action == "followup":
        result = trends.followup(data["comparisons"], args.years)
        if args.workload:
            result["workload"] = trends.workload(data["comparisons"], result)
    elif args.action == "compare":
        result = trends.compare(data, args.from_year, args.to_year, args.permit, args.cohort, args.limit)
    elif args.action == "search":
        result = search(data, args)
    else:
        result = summary(data)
    return dict(pin=pin, known_from=data["known_from"], as_of=args.as_of, **result, **CLAIMS)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
