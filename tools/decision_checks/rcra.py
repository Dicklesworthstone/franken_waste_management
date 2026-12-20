"""EPA RCRAInfo biennial reporting. WR receipts and GM shipments are independent accounts."""
from collections import Counter, defaultdict
import csv
from decimal import Decimal, localcontext
import hashlib
import io
import re
import zipfile

import asset_sources as src
from asset_sources import require
import frs
import operations

HEADER = "97872115e86fd75bd90c22f4b168338c7ada810092a1a8aa3e5dcee72d86db1e"
# These are observed activities in the report cycle, never a permit classification.
ACTIVITIES = {
    "H010": "metals_recovery", "H011": "mercury_recovery", "H020": "solvent_recovery",
    "H040": "rcra_incineration", "H050": "rcra_energy", "H061": "fuel_blending",
    "H130": "impoundment", "H131": "land_treatment", "H132": "rcra_landfill",
    "H134": "underground_injection", "H141": "storage_transfer",
}
KINDS = set(ACTIVITIES.values()) | {"rcra_receiver"}


def activity(method):
    # S132 is transfer for subsequent landfilling. It is not H132.
    return "storage_transfer" if method.startswith("S") else ACTIVITIES.get(method)


def records(body, year):
    names = [f"BR_REPORTING_{year}_{i}.csv" for i in (0, 1)]
    try:
        with zipfile.ZipFile(io.BytesIO(body)) as archive:
            require(sorted(archive.namelist()) == names, "missing, extra or repeated BR shard")
            for part, name in enumerate(names):
                with archive.open(name) as f, io.TextIOWrapper(f, newline="", encoding="utf-8") as text:
                    rows = csv.reader(text, strict=True)
                    header = next(rows, [])
                    require(len(header) == 61 and hashlib.sha256(",".join(header).encode()).hexdigest() == HEADER,
                            "BR column drift")
                    yield from ((part, n, row) for n, row in enumerate(rows, 2))
    except csv.Error as exc:
        raise ValueError("invalid BR CSV") from exc


def amount(value):
    require(re.fullmatch(r"(?:[0-9]{1,12}(?:\.[0-9]{1,12})?|[1-9]E-7)", value), "invalid BR tons")
    tons = Decimal(value)
    require(tons > 0, "nonpositive BR tons")
    return tons


def total(values):
    return format(sum(values, Decimal(0)), "f")


def aggregate(rows, year):
    """Group only included WR rows. Keep source locators for every origin/method subtotal."""
    sites, wr, gm = {}, Counter(), Counter()
    groups = defaultdict(dict)
    counts, methods = Counter(), Counter()
    for part, n, r in rows:
        require(len(r) == 61 and r[8] == str(year), "invalid BR cycle or row width")
        counts["rows"] += 1
        pair = r[45], r[41]
        if r[6] == "GM" and r[26:28] == ["Y", "Y"]:
            require(r[7] == "OFFSITE" and r[0] == r[45] and all(pair), "inconsistent GM shipper")
            counts["gm_shipments"] += 1
            gm[pair] += amount(r[39])
        if r[6] != "WR":
            continue
        if r[28:30] != ["Y", "Y"]:
            counts["excluded_wr"] += 1
            continue
        code, state, method, origin = r[0], r[9], r[34], r[46]
        require(len(code) == 12 and code == r[41] and state == r[17] == r[42] and state in src.STATES
                and r[45][:2] == origin and len(origin) == 2 and re.fullmatch(r"[HS]\d{3}", method)
                and r[36] in ("Y", "N"), "inconsistent WR participant, method or wastewater flag")
        require(sites.setdefault(code, r[12:21]) == r[12:21], "receiver changed within a cycle")
        q = amount(r[40])
        counts["included_wr"] += 1
        wr[pair] += q
        methods[method] += q
        g = groups[code].setdefault((origin, method), dict(origin=origin, method=method, rows=0,
                                    tons=Decimal(0), wastewater_tons=Decimal(0), first=[part, n]))
        g["rows"] += 1
        g["tons"] += q
        if r[36] == "Y":
            g["wastewater_tons"] += q
    require(sites and gm, "empty BR receiver or shipper account")
    both = wr.keys() & gm.keys()
    check = dict(wr_only=len(wr) - len(both), gm_only=len(gm) - len(both), shared=len(both),
                 equal_tons=sum(wr[k] == gm[k] for k in both), gm_shipped_tons=total(gm.values()),
                 shared_absolute_difference_tons=total(abs(wr[k] - gm[k]) for k in both))
    stats = dict(counts, receivers=len(sites), received_tons=total(wr.values()), counterparty_pairs=check,
                 methods={k: format(v, "f") for k, v in methods.items()})
    return sites, groups, stats


def registry(codes, links, facilities):
    by_code, by_registry = defaultdict(list), defaultdict(list)
    for n, r in links:
        if r[0] == "RCRAINFO" and r[1] in codes:
            by_code[r[1]].append((r[2], n))
    wanted = {key for entries in by_code.values() for key, _ in entries}
    for n, r in facilities:
        if r[5] in wanted:
            by_registry[r[5]].append(dict(state=r[3], facility_row=n, point=src.location(r[9], r[8])))
    return {code: [dict(frs=key, link_row=n, facilities=by_registry[key]) for key, n in by_code[code]]
            for code in codes}


def receiver(code, site, groups, year, candidates):
    point = key = None
    if len(candidates) == 1 and len(candidates[0]["facilities"]) == 1:
        reg = candidates[0]
        facility, = reg["facilities"]
        if facility["state"] == site[5] and re.fullmatch(r"\d{12}", reg["frs"]):
            key, point = reg["frs"], facility["point"]
    cells = sorted(groups.values(), key=lambda g: (g["origin"], g["method"]))
    part, n = min(g["first"] for g in cells)
    kinds = {"rcra_receiver"} | {activity(g["method"]) for g in cells}
    row = src.record("rcra:" + code, site[0], site[5], sorted(kinds - {None}), f"br-{year}", n,
                     city=site[4], county=site[8], address=" ".join(site[1:4]), frs=key, point=point,
                     details={"Source ID": code, "ZIP": site[6], "CSV": f"BR_REPORTING_{year}_{part}.csv",
                              "Point source": "EPA FRS snapshot " + frs.CAPTURED if point else None})
    if not key:
        row["issues"].append("No unique same-state FRS facility")
    row.update(year=year, links=[], registry_candidates=candidates,
               received_tons=total(g["tons"] for g in cells), receipt_rows=sum(g["rows"] for g in cells),
               receipts=[dict(g, tons=format(g["tons"], "f"), wastewater_tons=format(g["wastewater_tons"], "f"))
                         for g in cells])
    return row


def collect(pages, docs):
    snapshots, history, annual = {}, defaultdict(list), {}
    with localcontext() as ctx:
        ctx.prec = 40
        for y in operations.BR_YEARS:
            key = f"br-{y}"
            docs[key] = src.citation(pages[key])
            sites, groups, annual[str(y)] = aggregate(records(pages[key]["body"], y), y)
            snapshots[y] = sites, groups
        codes = set().union(*(s.keys() for s, _ in snapshots.values()))
        docs["rcra-frs"] = dict(url=frs.URL, sha256=frs.ZIP_SHA, captured_at=frs.CAPTURED,
                                warc_sha256=frs.DIGEST, members=[frs.LINKS, frs.FACILITIES])
        with zipfile.ZipFile(io.BytesIO(frs.download(frs.WARC))) as z:
            candidates = registry(codes, frs.members(z, frs.LINKS), frs.members(z, frs.FACILITIES))
        for year, (sites, groups) in snapshots.items():
            events = [receiver(k, s, groups[k], year, candidates[k]) for k, s in sites.items()]
            stats = annual[str(year)]
            stats.update(located=sum(bool(e["point"]) for e in events),
                         landfill_receivers=sum("rcra_landfill" in e["kinds"] for e in events))
            require(sum(e["receipt_rows"] for e in events) == stats["included_wr"]
                    and total(Decimal(e["received_tons"]) for e in events) == stats["received_tons"],
                    "receiver subtotals do not balance")
            for e in events:
                history[e["id"]].append(e)
    result = []
    for events in history.values():
        events.sort(key=lambda e: -e["year"])
        row = dict(events[0], receipt_history=events, issues=events[0]["issues"].copy())
        if row["year"] < max(operations.BR_YEARS):
            row["issues"].append("No included WR in latest cycle")
        result.append(row)
    return result, annual


def select(row, origin=None, method=None, kind=None):
    if kind == "landfill":
        kind = "rcra_landfill"
    cells = [g for g in row["receipts"] if (not origin or g["origin"] == origin)
             and (not method or g["method"] == method)
             and (kind in (None, "rcra_receiver") or activity(g["method"]) == kind)]
    if not cells:
        return None
    return dict(year=row["year"], received_tons=total(Decimal(g["tons"]) for g in cells),
                wastewater_tons=total(Decimal(g["wastewater_tons"]) for g in cells),
                receipt_rows=sum(g["rows"] for g in cells))


def compare(rows, *, origin=None, method=None, state=None):
    """Separate changes for continuing IDs from changes in who reported the selected activity."""
    first, last = sorted(operations.BR_YEARS)
    observations = []
    for row in rows:
        if "receipt_history" not in row:
            continue
        years = {}
        for event in row["receipt_history"]:
            if state and event["state"] != state:
                continue
            hit = select(event, origin, method)
            if hit:
                years[event["year"]] = event, Decimal(hit["received_tons"])
        if not years:
            continue
        earlier, a = years.get(first, (None, None))
        later, b = years.get(last, (None, None))
        same = earlier is not None and later is not None
        def value(q):
            return format(q, "f") if q is not None else None
        observations.append(dict(id=row["id"], earlier=value(a), later=value(b),
                                 change=value(b - a) if same else None,
                                 address_changed=any(earlier[k] != later[k] for k in ("address", "city", "state"))
                                 if same else None))
    earlier = [Decimal(e["earlier"]) for e in observations if e["earlier"] is not None]
    later = [Decimal(e["later"]) for e in observations if e["later"] is not None]
    changes = [Decimal(e["change"]) for e in observations if e["change"] is not None]
    lost = [Decimal(e["earlier"]) for e in observations if e["later"] is None]
    added = [Decimal(e["later"]) for e in observations if e["earlier"] is None]
    delta = sum(later) - sum(earlier)
    require(delta == sum(changes) + sum(added) - sum(lost), "WR change did not reconcile")
    return dict(first=first, last=last, method=method, origin=origin, state=state, unit="reported_tons",
                earlier=total(earlier) if earlier else None, later=total(later) if later else None,
                change=format(delta, "f") if earlier and later else None,
                matched=len(changes), matched_change=total(changes) if changes else None,
                first_only=len(lost), first_only_tons=total(lost), last_only=len(added), last_only_tons=total(added),
                observations=observations)


def trace(row, page, origin, method):
    """Return the actual WR records behind one subtotal, without free text or shipment inference."""
    expected = next((g for g in row["receipts"] if g["origin"] == origin and g["method"] == method), None)
    if expected is None:
        raise src.payload.Refusal(253, 5, "no matching receipt group", "Inspect this receiver's unfiltered methods.")
    year, code = row["year"], row["details"]["Source ID"]
    lines = []
    for part, n, r in records(page["body"], year):
        require(len(r) == 61 and r[8] == str(year), "BR row changed")
        if (r[6] == "WR" and r[28:30] == ["Y", "Y"] and r[0] == code and r[46] == origin and r[34] == method):
            require(r[41] == code and r[42] == row["state"] and r[45][:2] == origin, "BR identity changed")
            lines.append(dict(record=[part, n], shipper=r[45], form=r[33], wastewater=r[36],
                              tons=format(amount(r[40]), "f")))
    require(lines and len(lines) == expected["rows"] and lines[0]["record"] == expected["first"]
            and total(Decimal(x["tons"]) for x in lines) == expected["tons"]
            and total(Decimal(x["tons"]) for x in lines if x["wastewater"] == "Y") == expected["wastewater_tons"],
            "WR source records disagree with the index")
    return dict(group=expected, lines=lines, zip_sha256=page["sha256"])
