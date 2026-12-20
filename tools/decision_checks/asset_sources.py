"""Public US waste records. Each adapter retains its own identities and its source rows."""
from collections import defaultdict
from fractions import Fraction
import hashlib
import io
from pathlib import Path
import re
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1] / "week1_capture")]
import debris
from admission import require
import national
from national import ghgrp, lmop
import payload
import refresh
import stage

STATES = frozenset(("AL AK AZ AR CA CO CT DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ "
                    "NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY DC AS GU MP PR VI").split())
OTHER = {"FM", "MH", "PW"}
RIMOM = ["electronics", "glass", "glass_secondary", "mrf", "paper", "plastics", "textiles", "wood", "wood_secondary"]
EFOM = "10b53e246c458c1ba37b051937f46d46d945d9aa8830e5b41abc392cbc87f96b"
PROJECTS = "a5c8bea26e7b5f6ecef247b762bde89b999915504814825a1eac7a1cd9f4ddd3"
SHAPES = "7bc773d83c01b6df69b8aada9c2b5983d97f22f4551947cc5c00b87c663223ef"
COUNTIES = "c9a54fd95422436b8822e0b070a45a9bc3de08eb13f943cdba66e7a9c2a135ff"


def clean(x):
    return " ".join(str(x).split()) if x is not None else ""


def location(lon, lat):
    if lon in ("", None) or lat in ("", None) or isinstance(lon, bool) or isinstance(lat, bool):
        return None
    x, y = float(lon), float(lat)
    if not (-180 <= x <= 180 and -90 <= y <= 90) or (x == 0 and y == 0):
        return None
    return [round(x, 6), round(y, 6)]


def record(key, name, state, kinds, doc, row, *, city=None, county=None, address=None, point=None,
           frs=None, reporter=None, details=None):
    state = clean(state).upper()
    state = "MN" if state == "MINNESOTA" else state
    issues = []
    data = {k: v for k, v in (details or {}).items() if v not in (None, "")}
    if state not in STATES | OTHER:
        if state:
            data["Reported state"] = state
        state = "??"
        issues.append("Unresolved state")
    if not point:
        issues.append("No usable point")
    if not clean(name):
        issues.append("Missing name")
    if frs and not re.fullmatch(r"\d{12}", clean(frs)):
        issues.append("Invalid registry key")
        data["Reported registry key"] = clean(frs)
        frs = None
    return dict(id=key, source=key.split(":")[0], name=clean(name), state=state, kinds=kinds, doc=doc, row=row,
                city=clean(city), county=clean(county), address=clean(address), point=point, frs=clean(frs),
                reporter=clean(reporter), details=data, issues=issues)


def citation(row, url=None):
    return dict(url=url or row["url"], sha256=row["sha256"], captured_at=row["date"], record_id=row["record_id"])


def outlines(body, *, counties=False):
    """Read only the pinned Census 2024 1:20m polygon file, in its original geographic CRS."""
    digest, level, expected = (COUNTIES, "county", 3222) if counties else (SHAPES, "state", 52)
    require(hashlib.sha256(body).hexdigest() == digest, "unrecognized Census boundary release")
    with zipfile.ZipFile(io.BytesIO(body)) as z:
        dbf, shp = (z.read(f"cb_2024_us_{level}_20m." + ext) for ext in ("dbf", "shp"))
    count, start, stride = struct.unpack_from("<IHH", dbf, 4)
    pos = 100
    result = {}
    for i in range(count):
        # Pinned DBF layouts. County rows include a county code and both name variants.
        base = start + stride*i
        at = base + (233 if counties else 24)
        state = dbf[at:at+2].decode("ascii")
        require(state in STATES, "unknown Census jurisdiction")
        _, size = struct.unpack_from(">ii", shp, pos)
        pos += 8
        parts, points = struct.unpack_from("<ii", shp, pos + 36)
        indexes = [*struct.unpack_from(f"<{parts}i", shp, pos+44), points]
        xy = [[round(v, 5) for v in struct.unpack_from("<dd", shp, pos+44+4*parts+16*j)] for j in range(points)]
        rings = [xy[a:b] for a, b in zip(indexes, indexes[1:])]
        if counties:
            key = dbf[base+28:base+33].decode("ascii")
            result[key] = dict(state=state, name=dbf[base+133:base+233].decode().strip(), rings=rings)
        else:
            result[state] = rings
        pos += size * 2
    require(len(result) == count == expected and len(shp) == pos, "invalid Census boundaries")
    return result


def recovery(directory, pin, docs):
    cut, features, pages, census = debris.read(directory, pin)
    docs["states"], docs["counties"] = map(citation, census)
    for i, page in enumerate(pages):
        docs[f"ddrt-{i}"] = citation(page)
    rows = []
    for i, n, a, geom in features:
        kinds = [kind for col, kind in debris.KINDS.items() if a[col]]
        if not kinds:
            kinds = ["unclassified"]
        point = location(geom["x"], geom["y"]) if geom else None
        reported = location(a["Longitude"], a["Latitude"])
        row = record("ddrt:" + a["GlobalID"].lower(), a["Company"], a["State"], kinds, f"ddrt-{i}", n,
                     point=point or reported, city=a["City"], county=a["County"], address=a["Address"],
                     frs=a["FRS_ID"], details={"Object ID": a["OBJECTID"], "Source ID": a["SOR_ID"],
                        "Source": a["Source"], "Last updated": a["Last_Updated"], "ZIP": a["Zip"],
                        "Landfill flag": a["Landfill"], "Recovery flag": a["Recovery"]})
        if point and reported and any(abs(x-y) > .001 for x, y in zip(point, reported)):
            row["issues"].append("Conflicting points")
            row["details"]["Attribute coordinates"] = reported
        if bool(a["Landfill"]) != any(k.endswith("_landfill") for k in kinds):
            row["issues"].append("Landfill flags disagree")
        rows.append(row)
    return cut, rows, outlines(census[0]["body"]), outlines(census[1]["body"], counties=True)


def archive(name):
    return stage.responses(name, payload.archive(name))


def recycling(docs):
    for layer, (resp, expected) in enumerate(zip(archive("epa.rimom-features"),
                                                 [772, 31, 52, 421, 57, 203, 77, 122, 15], strict=True)):
        ref = f"rimom-{layer}"
        docs[ref] = citation(resp)
        page = debris.decode(resp)
        require(f"/FeatureServer/{layer}/query?" in resp["url"] and len(page["features"]) == expected,
                "recycling layer or size changed")
        for n, feature in enumerate(page["features"], 1):
            a, g = feature["properties"], feature["geometry"]
            require(g["type"] == "Point", "expected a recycling point")
            yield record(f'rimom:{layer}:{a["OBJECTID"]}', a["Name"], a["State"], [RIMOM[layer]], ref, n,
                         point=location(*g["coordinates"]), city=a["City"], county=a["County"], address=a["Street"],
                         details={"Feedstock": a["Feedstock"], "Infrastructure": a["Infra_Type"],
                                  "NAICS": a["NAICS_Code"], "ZIP": a["Zip_Code"]})


def sheet(raw, expected, headings):
    """Only called after validating a pinned workbook or enclosing ZIP."""
    ns = lmop.NS
    with zipfile.ZipFile(io.BytesIO(raw)) as book:
        strings = ["".join(t.text or "" for t in s.iter(ns+"t"))
                   for s in ET.fromstring(book.read("xl/sharedStrings.xml"))]
        rows = list(ET.fromstring(book.read("xl/worksheets/sheet2.xml")).iter(ns+"row"))
    require(len(rows) == expected + 1, "spreadsheet row count changed")
    for n, row in enumerate(rows, 1):
        require(int(row.attrib["r"]) == n, "worksheet row gap")
        line = {}
        for c in row.findall(ns+"c"):
            col = c.attrib["r"].rstrip("0123456789")
            value = c.findtext(ns+"v")
            if value is not None:
                require(col not in line, "duplicate cell")
                line[col] = strings[int(value)] if c.get("t") == "s" else value
        if n == 1:
            require(headings.items() <= line.items(), "incompatible worksheet columns")
        else:
            yield n, line


def organics(docs):
    item, = (r for r in archive("epa.efom-fetch") if r["sha256"] == EFOM)
    ref = citation(item, "https://www.arcgis.com/home/item.html?id=62103e6a6f004217b9ee49fdfd1c2615")
    with zipfile.ZipFile(io.BytesIO(item["body"])) as data:
        for ad, total, key, label in [(True, 1850, "K", "AnaerobicDigestion"), (False, 5152, "M", "Composting")]:
            filename = f"ExcessFoodPublic_USTer_2024_R9/ExcelTables/{label}Facilities.xlsx"
            raw = data.read(filename)
            docs[label] = dict(ref, member=filename, member_sha256=hashlib.sha256(raw).hexdigest(), sheet=2)
            for n, r in sheet(raw, total, {"A": "Name", key: "Unique Identifier"}):
                address, city, county, state, food, feed, lon, lat = ("CDEFHIML" if ad else "BCDEGHON")
                kind = "digester" if ad else "compost"
                subtype = r.get("B" if ad else "I")
                kinds = [kind]
                if not ad and subtype:
                    roles = {role.strip() for role in subtype.split(",")}
                    services = {"Bike Hauler", "Micro Hauler", "Technical Assistance and Education"}
                    if roles & services:
                        kinds = ["organics_service"] if roles <= services else ["compost", "organics_service"]
                yield record("efom:" + r[key], r["A"], r.get(state), kinds, label, n,
                             address=r.get(address), city=r.get(city), county=r.get(county),
                             point=location(r.get(lon), r.get(lat)), details={"Facility type": subtype,
                             "Food waste reported": r.get(food), "Feedstock": r.get(feed),
                             "Source": r.get("J" if ad else "L"), "Updated": "Jan 2025" if ad else "Sep 2025"})


def gas(docs):
    files = {r["sha256"]: r for r in archive("epa.lmop-fetch") if r["sha256"] in (lmop.XLSX, PROJECTS)}
    listings, energy = files[lmop.XLSX], files[PROJECTS]
    docs["lmop"] = dict(citation(listings), sheet=2)
    docs["projects"] = dict(citation(energy), sheet=2)
    by_host = defaultdict(list)
    seen = set()
    for n, line in sheet(energy["body"], 3399, {"B": "Landfill ID", "U": "Project ID"}):
        host, project = line["B"], line["U"]
        require((host, project) not in seen, "duplicate LMOP project relationship")
        seen.add((host, project))
        by_host[host].append(dict(id=project, status=line["V"], row=n, name=line.get("W"),
                                  technology=line.get("AA"), rated_mw=line.get("AD"),
                                  actual_mw=line.get("AC"), gas_mmscfd=line.get("AE")))
    fields = {"M": "Ownership type", "N": "Reported owner", "O": "Reported operator",
              "P": "Opened", "Q": "Closure year (reported)", "R": "Status (Sep 2024)",
              "S": "Design area (acres)", "T": "Current area (acres)", "W": "Design capacity (LMOP tons)",
              "U": "Design depth (ft)", "V": "Reported depth (ft)", "AB": "Leachate recirculation",
              "AI": "Methane (reported percent)", "AK": "Flare count", "AL": "Gas flared (mmscfd)",
              "AM": "Gas flared year", "AO": "GCCS capacity (cfm)", "L": "Composting reported",
              "X": "Waste in place (LMOP tons)", "Y": "Waste in place year", "Z": "Acceptance (LMOP tons/yr)",
              "AA": "Acceptance year", "AF": "Gas collection", "AG": "Gas collected (mmscfd)",
              "AH": "Gas collection year", "AJ": "Flares", "AN": "Wells", "E": "Alias"}
    for n, r in sheet(listings["body"], 2641, lmop.CATALOGUE):
        key = r["B"]
        obj = record("lmop:" + key, r["C"], r["D"], ["msw_landfill"], "lmop", n,
                     point=location(r.get("K"), r.get("J")), address=r.get("F"), city=r.get("G"),
                     county=r.get("H"), reporter=r.get("A"), details={name: r.get(k) for k, name in fields.items()})
        projects = by_host.pop(key)
        obj["projects"] = projects
        if any(p["status"] == "Operational" for p in projects):
            obj["kinds"].append("gas_energy")
        yield obj
    require(not by_host, "unmatched LMOP hosts")


def same_year(entries):
    """Each method row can carry the same facility total. Never sum those columns."""
    if not entries:
        return None, "no_row"
    totals = {None if raw is None else Fraction(ghgrp.decimal(raw)) for _, _, raw in entries}
    if len(totals) != 1:
        return None, "conflict"
    amount = totals.pop()
    return (national.tons(amount), "reported") if amount is not None else (None, "blank")


def filings(docs):
    # Reporting years describe the observed facts, not the time a release became available.
    reports = defaultdict(lambda: defaultdict(list))
    dimension = {}
    annual = defaultdict(list)
    tables = {"tt_landfill_details": "tt", "hh_landfill_info": "hh", "pub_dim_facility": "dim"}
    for resp in archive("epa.ghgrp_hh_tt-rows"):
        parts = resp["url"].split("/")
        if parts[4] in ghgrp.FIELDS:
            docs[parts[4] + "-" + parts[6]] = citation(resp)
        if parts[4] == ghgrp.ANNUAL:
            quantities = debris.decode_json(resp["body"], parts[4], parse_int=str, parse_float=str)
            for n, r in enumerate(quantities, 1):
                if r["waste_disp_reporting_year"] == r["reporting_year"]:
                    annual[r["facility_id"], int(r["reporting_year"])].append(
                        (parts[4] + "-" + parts[6], n, r["total_waste_disposal_qty_ry"]))
        if parts[4] not in tables:
            continue
        scope = tables[parts[4]]
        ref = scope + "-" + parts[6]
        docs[ref] = citation(resp)
        records = debris.decode_json(resp["body"], parts[4], parse_int=str, parse_float=str)
        for n, r in enumerate(records, 1):
            key = r["facility_id"]
            year = int(r["year" if scope == "dim" else "reporting_year"])
            if scope == "dim":
                if (key, year) in dimension:
                    refresh.drift("repeated GHGRP dimension")
                dimension[key, year] = (ref, n, r)
            else:
                reports[scope, key][year].append((ref, n, r))
    sites, _ = ghgrp.read_release(history=True)
    require({k for (s, k), years in reports.items() if s == "hh" and 2023 in years} == sites.keys(),
            "HH inventory disagrees with the 2023 filings")
    for (scope, key), years in sorted(reports.items()):
        hh = scope == "hh"
        last = max(years)
        history = []
        for year, values in sorted(years.items()):
            # Industrial records can repeat by cover type. Keep every citation and require
            # agreement before displaying a single reported status or design field.
            def common(column):
                observed = {r[column] for _, _, r in values}
                if len(observed) != 1:
                    refresh.drift(f"conflicting {column} at {scope} {key} {year}")
                return observed.pop()
            dim, line, d = dimension[key, year]
            opened = common("is_landfill_open" if hh else "landfill_open")
            design = common("landfill_capacity" if hh else "landfillcapacity")
            gas = common("does_lndfil_have_gas_clct" if hh else "landfill_gas_coll_system_indic")
            info = {"Reporting year": year, "Open in filing year": opened, "Reported parent": d["parent_company"],
                    "Gas collection": gas, "Design capacity (t)" if hh else "TT landfillcapacity (raw)": design,
                    "Dimension citation": [dim, line]}
            ref, n, _ = values[0]
            event = record(scope + ":" + key, d["facility_name"], d["state"],
                           ["msw_landfill" if hh else "industrial_landfill"], ref, n,
                           point=location(d["longitude"], d["latitude"]), address=d["address1"], city=d["city"],
                           county=d["county"], frs=d["frs_id"], reporter=key, details=info)
            event.update(year=year, open=opened, design=design, gas=gas, links=[],
                         citations=[[page, n] for page, n, _ in values])
            if hh:
                entries = annual.pop((key, year), [])
                amount, status = same_year(entries)
                event.update(annual_t=amount, annual_status=status,
                             annual_citations=[[page, n] for page, n, _ in entries])
                event["details"].update({"Same-year disposal (t)": amount, "Annual row status": status})
                if status == "conflict":
                    event["issues"].append("Conflicting annual totals")
            history.append(event)
        latest = history[-1]
        info = dict(latest["details"])
        issues, disposal = [], []
        if last < 2023:
            issues.append("No 2023 filing in subpart")
        if hh and last == 2023:
            site = sites[key]
            balance = national.disposal(key, site)
            # Earlier disposal years can predate the first GHGRP filing. Keep both timelines.
            years_used = national.disposal_years(key, site)
            for year in sorted(years_used.keys() | set(balance["missing_years"])):
                amounts = set(years_used.get(year, ()))
                refs = []
                for m in site["quantity_sources"]["years"].get(year, []):
                    url = site["pages"][m["page"]-1]["url"].split("/")
                    refs.append([url[4] + "-" + url[6], m["row"]])
                disposal.append(dict(year=year, t=national.tons(amounts.pop()) if len(amounts) == 1 else None,
                                     citations=refs))
            require(balance["annual_2023_t"] == latest["annual_t"], "different annual total in the 2023 projection")
            info.update({k: v for k, v in {
                "Cumulative through 2023 (t)": balance["cumulative_t"],
                "Design minus disposal (t)": balance["remainder_t"], "History check": balance["status"]
            }.items() if v is not None})
            totals = {entry["year"]: entry["t"] for entry in disposal}
            compared = {e["year"]: e["annual_t"] for e in history
                        if e["annual_t"] is not None and totals.get(e["year"]) is not None}
            info["Comparable annual totals"] = len(compared)
            info["Years differing from 2023 submission"] = [y for y, t in compared.items() if totals[y] != t]
            if info["Years differing from 2023 submission"]:
                issues.append("Annual totals differ across filings")
            if balance["status"] != "nonnegative_remainder":
                issues.append(balance["status"].replace("_", " ").capitalize())
        obj = dict(latest, details=info, issues=list(latest["issues"]), history=history)
        if disposal:
            obj["disposal_ry2023"] = disposal
        obj["issues"].extend(issues)
        yield obj
    require(not annual, "annual total without a matching HH filing")
