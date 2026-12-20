"""EIA-923 generation and fuel quantities with same-year EIA-860 plant locations."""
from collections import defaultdict
from decimal import Decimal, InvalidOperation
import hashlib
import io
import zipfile

from asset_sources import STATES, citation, clean, location, record, require
from operations import YEARS, sheet

# Other biomass gas includes digester gas but does not identify the feedstock.
FUELS = {"MSB": "msw_power", "MSN": "msw_power", "LFG": "landfill_gas_power",
         "TDF": "tire_fuel", "SLW": "sludge_power", "OBG": "other_biomass_gas"}
QUANTITY = "T U V W X Y Z AA AB AC AD AE".split()
NET = "CB CC CD CE CF CG CH CI CJ CK CL CM".split()
EXPECTED = {2025: (17349, 18979, 598, 499, 20), 2024: (16132, 18052, 615, 512, 16),
            2023: (15068, 17170, 641, 535, 11)}


def workbook(page, filename, docs, key):
    with zipfile.ZipFile(io.BytesIO(page["body"])) as archive:
        raw = archive.read(filename)
    docs[key] = dict(citation(page), member=filename, member_sha256=hashlib.sha256(raw).hexdigest())
    return raw


def amount(value):
    if value in (None, "", "."):
        return None
    try:
        number = Decimal(value)
    except InvalidOperation as exc:
        raise ValueError("invalid EIA quantity") from exc
    require(number.is_finite(), "non-finite EIA quantity")
    return number


def energy_row(r, year, worksheet, line):
    fuel = r["O"]
    unit = r["S"].lower()
    require(r["CS"] == str(year) and r["G"] in STATES and r["A"].isdigit()
            and unit == ("mcf" if fuel in ("LFG", "OBG") else "short tons"), "EIA year, location or unit")
    qty = [amount(r[k]) for k in QUANTITY]
    net = [amount(r[k]) for k in NET]
    total, heat, mwh = (amount(r[k]) for k in ("CN", "CP", "CR"))
    require(total is not None and heat is not None and mwh is not None, "absent EIA annual quantity")
    # Keep annual values authoritative. The published month series has gaps
    # and whole-plant annual MWh can differ slightly from summed months.
    if all(v is not None for v in qty):
        require(sum(qty) == total, "monthly and annual fuel disagree")
    if all(v is not None for v in net):
        require(abs(sum(net) - mwh) <= Decimal("0.0061"), "monthly and annual generation disagree")
    return dict(sheet=worksheet, row=line, fuel=fuel, prime_mover=r["N"], frequency=r["R"], chp=r["B"],
                unit=unit, quantity=r["CN"], heat_mmbtu=r["CP"], net_mwh=r["CR"],
                monthly_quantity=[str(x) if x is not None else None for x in qty],
                monthly_net_mwh=[str(x) if x is not None else None for x in net])


def totals(series):
    """Never combine gas volume with solid fuel mass or treat net output as plant-wide generation."""
    result = {}
    for fuel in sorted({s["fuel"] for s in series}):
        entries = [s for s in series if s["fuel"] == fuel]
        units = {s["unit"] for s in entries}
        require(len(units) == 1, "mixed fuel units")
        result[fuel] = dict(unit=units.pop(), rows=len(entries),
                            quantity=str(sum(Decimal(s["quantity"]) for s in entries)),
                            net_mwh=format(sum(Decimal(s["net_mwh"]) for s in entries), ".3f"))
    return result


def check_periods(series):
    # One plant / prime mover / fuel can have separate, disjoint reporting periods.
    occupied = defaultdict(set)
    for s in series:
        key = s["prime_mover"], s["fuel"]
        periods = {i for i, (q, n) in enumerate(zip(s["monthly_quantity"], s["monthly_net_mwh"], strict=True))
                   if q is not None or n is not None}
        require(not occupied[key].intersection(periods), "overlapping EIA fuel periods")
        occupied[key].update(periods)


def plant(year, code, source, entries, place):
    check_periods(entries)
    fuel = totals(entries)
    coords = None
    d = {}
    chp = sorted({s["chp"] for s in entries})
    info = {"Plant code": code, "Year": year, "Reported operator": source["E"],
            "Operator ID": source["F"], "Combined heat and power": chp}
    if place:
        n, d = place
        require(d["G"] == source["G"] and d["C"] == code, "EIA plant dimension mismatch")
        coords = location(d["K"], d["J"])
        info["Plant citation"] = [f"eia860-{year}", n]
    if {"MSB", "MSN"} <= fuel.keys():
        info["MSW fuel consumed (short tons)"] = str(sum(Decimal(fuel[k]["quantity"]) for k in ("MSB", "MSN")))
    obj = record("eia:" + code, source["D"], source["G"], sorted({FUELS[k] for k in fuel}),
                 f"eia923-{year}", entries[0]["row"], point=coords, address=d.get("E"), city=d.get("F"),
                 county=d.get("I"), details=info)
    if not place:
        obj["issues"].append("No same-year EIA-860 plant")
    if len(chp) > 1:
        obj["issues"].append("Combined heat and power differs by period")
    if any(Decimal(s["net_mwh"]) < 0 for s in entries):
        obj["issues"].append("Negative annual net generation")
    if not any(Decimal(s["quantity"]) > 0 for s in entries):
        obj["issues"].append("No positive annual fuel quantity")
    obj.update(year=year, fuel=fuel, energy=entries, links=[])
    return obj


def read_year(year, pages, docs):
    key = f"eia860-{year}"
    plants = workbook(pages[key], f"2___Plant_Y{year}.xlsx", docs, key)
    places = {}
    for n, r in sheet(plants, 1):
        if n == 2:
            require((r["C"], r["J"], r["K"]) == ("Plant Code", "Latitude", "Longitude"), "EIA-860 columns")
        if n > 2 and r.get("C", "").isdigit():
            require(r["C"] not in places, "repeated EIA-860 plant")
            places[r["C"]] = n, r

    key = f"eia923-{year}"
    filename = f"EIA923_Schedules_2_3_4_5_M_12_{year}_Final" + ("_Revision" if year == 2023 else "") + ".xlsx"
    data = workbook(pages[key], filename, docs, key)
    adjustments, groups, source = [], defaultdict(list), {}
    count = 0
    for worksheet in (1, 2):
        # Puerto Rico is on its own worksheet, with one extra header line.
        header = False
        for n, r in sheet(data, worksheet):
            if r.get("A") == "Plant Id":
                require(not header and clean(r["O"]) == "Reported Fuel Type Code" and r["CS"] == "YEAR"
                        and clean(r["CR"]) == "Net Generation (Megawatthours)", "EIA-923 columns")
                header = True
            if not header or not r.get("A", "").isdigit():
                continue
            count += 1
            if r["O"] not in FUELS:
                continue
            item = energy_row(r, year, worksheet, n)
            code = r["A"]
            if code == "99999":
                require(r["D"].startswith("State-Fuel"), "unexpected EIA aggregate")
                adjustments.append(dict(item, state=r["G"]))
                continue
            first = source.setdefault(code, r)
            require(all(first[k] == r[k] for k in ("D", "E", "F", "G")), "ambiguous plant-year")
            groups[code].append(item)
        require(header, "missing EIA-923 header")
    actual = len(places), count, sum(map(len, groups.values())), len(groups), len(adjustments)
    require(actual == EXPECTED[year], f"incomplete EIA releases for {year}: {actual}")
    rows = [plant(year, k, source[k], v, places.get(k)) for k, v in sorted(groups.items())]
    return rows, adjustments


def trends(records):
    """Decompose endpoint changes by EIA plant code. Absence is never a zero observation."""
    result = {}
    years = sorted(YEARS)
    first, last = years[0], years[-1]
    for code in ("MSW", "LFG", "SLW", "TDF", "OBG"):
        keys = ("MSB", "MSN") if code == "MSW" else (code,)
        unit = "mcf" if code in ("LFG", "OBG") else "short tons"
        by_year = {year: {} for year in years}
        for plant_record in records:
            for observation in plant_record["power_history"]:
                fuel = observation["fuel"]
                if not any(key in fuel for key in keys):
                    continue
                require(all(key in fuel and fuel[key]["unit"] == unit for key in keys),
                        "incomplete components or mismatched units")
                at_year = by_year[observation["year"]]
                key = observation["id"]
                require(key not in at_year, "duplicate plant-year in comparison")
                at_year[key] = sum(Decimal(fuel[k]["quantity"]) for k in keys)
        annual = {str(y): dict(plants=len(d), positive=sum(q > 0 for q in d.values()),
                               quantity=str(sum(d.values())) if d else None) for y, d in by_year.items()}
        a, b = by_year[first], by_year[last]
        both = a.keys() & b.keys()
        earlier, later = sorted(a.keys() - b.keys()), sorted(b.keys() - a.keys())
        common = sum(b[k]-a[k] for k in both)
        dropped, added = sum(a[k] for k in earlier), sum(b[k] for k in later)
        delta = sum(b.values()) - sum(a.values())
        require(delta == common + added - dropped, "fuel change did not reconcile")
        result[code] = dict(unit=unit, annual=annual, first=first, last=last, both=len(both),
                            matched_change=str(common) if both else None, change=str(delta) if a and b else None,
                            first_only=earlier, first_only_quantity=str(dropped),
                            last_only=later, last_only_quantity=str(added))
    return result


def collect(pages, docs):
    by_id, annual = defaultdict(list), {}
    for year in sorted(YEARS):
        rows, adjustments = read_year(year, pages, docs)
        for r in rows:
            by_id[r["id"]].append(r)
        annual[str(year)] = dict(plants=len(rows), located=sum(bool(r["point"]) for r in rows),
                                 fuel=totals([s for r in rows for s in r["energy"]]),
                                 state_fuel_rows=adjustments)
    records = []
    for series in by_id.values():
        latest = dict(series[-1], power_history=series, issues=list(series[-1]["issues"]))
        if len({r["state"] for r in series}) > 1:
            latest["issues"].append("Reported state changed across EIA years")
        if latest["year"] < max(YEARS):
            latest["issues"].append("No selected fuel record in latest year")
        records.append(latest)
    return records, annual
