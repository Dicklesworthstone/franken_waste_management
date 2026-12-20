"""Build and query a local, source-preserving national waste inventory."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
from decimal import Decimal
from fractions import Fraction
import hashlib
import itertools
import math
import os
from pathlib import Path
import re
import sys
import unicodedata
import zipfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import asset_sources as src
from asset_sources import payload, require
from admission import canonical
import massdep
import operations
import power
import rcra

FORMAT = "fwaste-us-assets-v1"
LIMIT = 96 << 20
CLAIMS = dict(source_only=True, complete_census=False, physical_asset_count=None, current_control_claim=False,
              waste_acceptance_determination=False, decision_grade=False, export_authorized=False)


def normal(text):
    return " ".join(re.findall(r"[a-z0-9]+", unicodedata.normalize("NFKD", text).casefold()))


def street(row):
    address = normal(row["address"])
    city = normal(row["city"])
    if not city or row["state"] == "??" or not re.match(r"^\d+\w* \w", address):
        return None
    aliases = {"road": "rd", "street": "st", "avenue": "ave", "highway": "hwy", "drive": "dr",
               "boulevard": "blvd", "lane": "ln", "parkway": "pkwy", "north": "n", "south": "s",
               "east": "e", "west": "w"}
    return row["state"], city, " ".join(aliases.get(s, s) for s in address.split())


def meters(a, b):
    if a is None or b is None:
        return None
    x, y = math.radians(a[1]), math.radians(b[1])
    h = math.sin((y-x)/2)**2 + math.cos(x)*math.cos(y)*math.sin(math.radians(a[0]-b[0])/2)**2
    return round(12742017.6 * math.asin(math.sqrt(min(1, h))))


def connect(rows):
    """Direct evidence only. Never use the point, a name or a transitive path as proof of identity."""
    ids = {r["id"]: r for r in rows}
    require(len(ids) == len(rows), "duplicate source record")
    groups = defaultdict(list)
    links = defaultdict(set)
    for r in rows:
        for via, value in (("ghgrp", r["reporter"]), ("frs", r["frs"]), ("address", street(r))):
            if value:
                groups[via, value].append(r["id"])
    for (via, _), members in groups.items():
        for a, b in itertools.combinations(sorted(members), 2):
            if ids[a]["source"] != ids[b]["source"]:
                links[a, b].add(via)
    for r in rows:
        r["links"] = []
    for (a, b), via in sorted(links.items()):
        length = meters(ids[a]["point"], ids[b]["point"])
        for key, other in ((a, b), (b, a)):
            ids[key]["links"].append(dict(to=other, via=sorted(via), meters=length))
    for r in rows:
        counts = Counter(ids[c["to"]]["source"] for c in r["links"])
        if any(n > 1 for n in counts.values()) and "Multiple candidates in one source" not in r["issues"]:
            r["issues"].append("Multiple candidates in one source")
        if any((c["meters"] or 0) > 10000 for c in r["links"]) and "Candidate over 10 km away" not in r["issues"]:
            r["issues"].append("Candidate over 10 km away")
    return len(links)


def check_points(rows, shapes, counties, *, count=True):
    # Pre-index ray intersections by latitude band. These are generalized map outlines,
    # never permit boundaries. Flag disagreements without rewriting a source location.
    edges = defaultdict(list)
    def add(state, key, rings):
        for ring in rings:
            for (x, y), (u, v) in zip(ring, ring[1:]):
                if y != v:
                    for band in range(math.floor(min(y, v)*10), math.floor(max(y, v)*10)+1):
                        edges[state, band].append((key, x, y, u, v))
    for state, rings in shapes.items():
        add(state, state, rings)
    for key, county in counties.items():
        add(county["state"], key, county["rings"])
        if count:
            county.update(records=0, landfill_records=0)
    for r in rows:
        r["map_county"] = None
        if not r["point"] or r["state"] not in shapes:
            continue
        lon, lat = r["point"]
        hits = set()
        for key, x, y, u, v in edges[r["state"], math.floor(lat*10)]:
            if (y > lat) != (v > lat) and lon < x + (lat-y)*(u-x)/(v-y):
                hits.symmetric_difference_update((key,))
        if r["state"] not in hits and "Outside generalized state outline" not in r["issues"]:
            r["issues"].append("Outside generalized state outline")
        hits.discard(r["state"])
        if len(hits) == 1:
            key = hits.pop()
            r["map_county"] = key
            if count:
                counties[key]["records"] += 1
                counties[key]["landfill_records"] += any(k.endswith("_landfill") for k in r["kinds"])
    if not count:
        return
    return dict(boundaries=len(counties), mapped_records=sum(c["records"] for c in counties.values()),
                with_records=sum(c["records"] > 0 for c in counties.values()),
                with_landfill_records=sum(c["landfill_records"] > 0 for c in counties.values()),
                without_records=sorted(key for key, c in counties.items() if not c["records"]),
                no_outline=sorted(src.STATES - {c["state"] for c in counties.values()}))


def has_kind(row, kind):
    if kind == "landfill":
        return any(k.endswith("_landfill") for k in row["kinds"])
    return not kind or kind in row["kinds"]


def county_gaps(rows, counties, state, kind):
    """Keep places with no map evidence distinct from jurisdictions without outlines."""
    scope = {k: c for k, c in counties.items() if not state or c["state"] == state}
    # A county name is a useful lead for an unlocated listing. Never assign a
    # coordinate or resolve a city/county homonym using that label.
    labels = defaultdict(set)
    for k, c in scope.items():
        name = normal(c["name"])
        labels[c["state"], name].add(k)
        short = re.sub(r" (?:county|parish|city|municipio|borough|census area|planning region)$", "", name)
        labels[c["state"], short].add(k)
    leads = defaultdict(list)
    counts, matches, transfers = Counter(), Counter(), Counter()
    unassigned = Counter()
    for r in rows:
        if r["state"] not in src.STATES or (state and r["state"] != state):
            continue
        key = r["map_county"]
        if has_kind(r, kind) and r["county"]:
            named = labels.get((r["state"], normal(r["county"])), set())
            if len(named) == 1 and key not in named:
                leads[next(iter(named))].append(dict(id=r["id"], map_county=key, reported_county=r["county"]))
        if key is None:
            if has_kind(r, kind):
                unassigned[r["state"]] += 1
            continue
        counts[key] += 1
        transfers[key] += "transfer" in r["kinds"]
        matches[key] += has_kind(r, kind)
    gaps = [dict(geoid=k, state=c["state"], name=c["name"], other_records=counts[k], transfer_records=transfers[k],
                 reported_county_leads=leads[k])
            for k, c in scope.items() if not matches[k]]
    gaps.sort(key=lambda c: (-c["transfer_records"], -c["other_records"], c["geoid"]))
    return dict(kind=kind or "any", boundaries=len(scope), without_matching_points=len(gaps),
                gaps_with_name_leads=sum(bool(c["reported_county_leads"]) for c in gaps),
                no_outline=sorted(({state} if state else src.STATES) - {c["state"] for c in scope.values()}),
                matching_records_without_county=dict(unassigned), gaps=gaps)


def coverage(rows):
    return dict(records=len(rows), located=sum(bool(r["point"]) for r in rows),
                landfill_records=sum(has_kind(r, "landfill") for r in rows),
                multiple_activities=sum(len(r["kinds"]) > 1 for r in rows),
                with_candidates=sum(bool(r["links"]) for r in rows),
                flagged=sum(bool(r["issues"]) for r in rows),
                issues=dict(Counter(issue for r in rows for issue in r["issues"])),
                sources=dict(Counter(r["source"] for r in rows)),
                kinds=dict(Counter(k for r in rows for k in r["kinds"])))


def reporting(events):
    """One observation per program, reporter and filing year. Never carry an absent reporter forward."""
    quantities = [Fraction(r["annual_t"]) for r in events if r.get("annual_t") is not None]
    return dict(filings=len(events), located=sum(r["point"] is not None for r in events),
                hh=sum(r["source"] == "hh" for r in events), tt=sum(r["source"] == "tt" for r in events),
                open=sum(r["open"] == "Y" for r in events), closed=sum(r["open"] == "N" for r in events),
                unknown_open=sum(r["open"] not in ("Y", "N") for r in events),
                gas_collection=sum(r["gas"] == "Y" for r in events),
                hh_annual_status=dict(Counter(r["annual_status"] for r in events if r["source"] == "hh")),
                hh_reported_t=src.national.tons(sum(quantities)) if quantities else None)


def citations(r):
    refs = {r["doc"]}
    if "receipts" in r:
        refs.add("rcra-frs")
        refs.update(e["doc"] for e in r.get("receipt_history", [r]))
    if r.get("geometry") or r.get("earlier"):
        refs.add("ma-shapes")
    if "energy" in r:
        for p in r.get("power_history", [r]):
            refs.add(p["doc"])
            if "Plant citation" in p["details"]:
                refs.add(p["details"]["Plant citation"][0])
    if r.get("projects"):
        refs.add("projects")
    for e in r.get("history", [r]):
        if "Dimension citation" in e["details"]:
            refs.add(e["details"]["Dimension citation"][0])
        refs.update(doc for doc, _ in e.get("citations", []) + e.get("annual_citations", []))
    for entry in r.get("disposal_ry2023", []):
        refs.update(doc for doc, _ in entry["citations"])
    return refs


def private(path, raw):
    with open(path, "xb", opener=lambda name, flags: os.open(name, flags, 0o600)) as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())


def build(directory, pin, output):
    docs = {}
    cut, rows, shapes, counties = src.recovery(directory, pin, docs)
    for reader in (src.recycling, src.organics, src.gas, src.filings):
        rows.extend(reader(docs))
    groups = defaultdict(list)
    for r in rows:
        groups[r["state"]].append(r)
    rows.sort(key=lambda r: r["id"])
    require(all(citations(r) <= docs.keys() for r in rows), "unbound source row")
    vintages = defaultdict(list)
    for r in rows:
        for event in r.get("history", []):
            vintages[event["year"]].append(event)
    check_points(itertools.chain.from_iterable(vintages.values()), shapes, counties, count=False)
    # A point outside its state or a shared key cannot move a record across the US boundary.
    county_coverage = check_points(rows, shapes, counties)
    domestic = [r for r in rows if r["state"] in src.STATES]
    links = connect(domestic)
    for r in rows:
        if r["state"] not in src.STATES:
            r["links"] = []
    summary = dict(us=coverage(domestic), all_records=len(rows), candidate_pairs=links, county_coverage=county_coverage,
                   reporting={str(y): reporting(events) for y, events in vintages.items()},
                   excluded=dict(Counter(r["state"] for r in rows if r["state"] not in src.STATES)),
                   jurisdictions={state: coverage(groups[state]) for state in sorted(src.STATES)})
    known = max(cut, max(d["captured_at"] for d in docs.values()))
    result = dict(format=FORMAT, known_from=known, debris_pin=pin, bootstrap_report=payload.REPORT, **CLAIMS,
                  summary=summary, sources=docs, shapes=shapes, counties=counties, records=rows)
    raw = canonical(result)
    require(len(raw) <= LIMIT, "inventory exceeds the offline read limit")
    private(output, raw)
    return dict(pin=hashlib.sha256(raw).hexdigest(), known_from=known, bytes=len(raw),
                all_records=len(rows), candidate_pairs=links, us=summary["us"], excluded=summary["excluded"], **CLAIMS)


def extend(base, opts):
    """Attach federal operations or start a separate state view using only the Census basemap."""
    scope = opts.source
    if scope == "rcra":
        require(base.get("scope") == "eia", "attach RCRA to the national EIA inventory")
    else:
        require("scope" not in base, "use the original national inventory as the base")
    cut, pages = operations.read(scope, opts.capture, opts.receipt)
    known = max(cut, base["known_from"])
    if opts.as_of < known:
        raise payload.Refusal(253, 5, "later release not yet known", "Retry at " + known + " or later.")
    isolated = scope == "massdep"
    if isolated:
        docs = {k: base["sources"][k] for k in ("states", "counties")}
        rows, stats = massdep.collect(pages, docs)
        areas = {"MA"}
        shapes = {"MA": base["shapes"]["MA"]}
        counties = {k: v for k, v in base["counties"].items() if v["state"] == "MA"}
        extra = dict(massdep=stats)
    else:
        docs = base["sources"]
        if scope == "rcra":
            additions, annual = rcra.collect(pages, docs)
            extra = {k: base["summary"][k] for k in ("power", "power_trends", "reporting")}
            extra["receiving"] = annual
            history = "receipt_history"
        else:
            additions, annual = power.collect(pages, docs)
            extra = dict(power=annual, power_trends=power.trends(additions), reporting=base["summary"]["reporting"])
            history = "power_history"
        rows = base["records"] + additions
        areas = src.STATES
        shapes, counties = base["shapes"], base["counties"]
        check_points((e for r in additions for e in r[history]), shapes, counties, count=False)
    rows.sort(key=lambda r: r["id"])
    require(len({r["id"] for r in rows}) == len(rows) and all(citations(r) <= docs.keys() for r in rows),
            "duplicate or unbound operating record")
    county = check_points(rows, shapes, counties)
    county["no_outline"] = sorted(areas - {c["state"] for c in counties.values()})
    if isolated:
        extra["massdep"]["landfills_by_county"] = massdep.landfill_counts(rows)
    domestic = [r for r in rows if r["state"] in areas]
    links = 0 if isolated else connect(domestic)
    by_state = defaultdict(list)
    for r in domestic:
        by_state[r["state"]].append(r)
    summary = dict(us=coverage(domestic), all_records=len(rows), candidate_pairs=links, county_coverage=county,
                   excluded=dict(Counter(r["state"] for r in rows if r["state"] not in areas)),
                   jurisdictions={s: coverage(by_state[s]) for s in sorted(areas)}, **extra)
    dataset = dict(format=FORMAT, scope=scope, isolated=isolated, base_pin=opts.pin, capture_pin=opts.receipt,
                   bootstrap_report=payload.REPORT, known_from=known, summary=summary, sources=docs, shapes=shapes,
                   counties=counties, records=rows, **CLAIMS)
    if not isolated:
        dataset["debris_pin"] = base["debris_pin"]
    if scope == "rcra":
        dataset.update(base_pin=base["base_pin"], eia_pin=opts.pin, eia_capture_pin=base["capture_pin"])
    raw = canonical(dataset)
    require(len(raw) <= LIMIT, "extended inventory exceeds the offline limit")
    private(opts.out, raw)
    return dict(pin=hashlib.sha256(raw).hexdigest(), known_from=known, bytes=len(raw), scope=scope, isolated=isolated,
                records=len(domestic), located=summary["us"]["located"], sources=summary["us"]["sources"], **CLAIMS)


def load(index, pin, cut):
    raw = payload.verified(index, pin, LIMIT)
    data = src.debris.decode_json(raw, "inventory")
    require(isinstance(data, dict) and data.get("format") == FORMAT
            and all(k in data and data[k] is v for k, v in CLAIMS.items())
            and data.get("bootstrap_report") == payload.REPORT, "wrong inventory format, origin or claim")
    if "scope" in data:
        ma = data["scope"] == "massdep"
        require(data["scope"] in operations.FEEDS and data["isolated"] is ma
                and all((r["source"] in {"ma", "magis", "mrf"}) == ma for r in data["records"]),
                "invalid operations scope")
    for stamp in (data["known_from"], cut):
        require(datetime.strptime(stamp, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == stamp, "invalid UTC cutoff")
    if cut < data["known_from"]:
        raise payload.Refusal(253, 5, "combined inventory not available", "Retry at " + data["known_from"] + " or later.")
    return data


def near(text):
    try:
        lat, lon, km = map(float, text.split(","))
        if -90 <= lat <= 90 and -180 <= lon <= 180 and 0 < km <= 21000:
            return [lon, lat], km * 1000
    except ValueError:
        pass
    raise argparse.ArgumentTypeError("expected latitude,longitude,radius_km")


def search(rows, opts):
    hits, missing, total = [], 0, 0
    term = normal(opts.query)
    for r in rows:
        if (opts.state and opts.state != r["state"]) or (opts.county and opts.county != r["map_county"]):
            continue
        if not opts.state and r["state"] not in src.STATES:
            continue
        if not has_kind(r, opts.kind) or (opts.source and opts.source != r["source"]):
            continue
        if getattr(opts, "status", None) and opts.status != r.get("status"):
            continue
        if getattr(opts, "waste_category", None) and opts.waste_category != r["details"].get("Waste category"):
            continue
        if opts.flagged and not r["issues"]:
            continue
        if re.fullmatch(r"\d{7}|\d{12}", term):
            if term not in (r["reporter"], r["frs"]):
                continue
        elif term and term not in normal(" ".join([r[k] for k in ("id", "name", "address", "city", "county",
                                                                "frs", "reporter")] + [str(r["details"].get(
                                                                    k, "")) for k in ("Reported owner",
                                                                    "Reported operator", "Alias", "Source ID")])):
            continue
        receipt = None
        if getattr(opts, "receipt_year", None):
            receipt = rcra.select(r, opts.origin, opts.method, opts.kind)
            if receipt is None:
                continue
        total += 1
        distance = None
        if opts.near:
            distance = meters(opts.near[0], r["point"])
            if distance is None:
                missing += 1
                continue
            if distance > opts.near[1]:
                continue
        hit = dict(meters=distance, **{k: r[k] for k in ("id", "name", "state", "city", "map_county",
                                                        "kinds", "issues")})
        if "status" in r:
            hit.update(status=r["status"], waste_category=r["details"].get("Waste category"))
        if "energy" in r:
            hit.update(year=r["year"], fuel=r["fuel"])
        if receipt:
            hit.update(receipt)
        elif "receipts" in r:
            hit.update(year=r["year"], receipt_rows=r["receipt_rows"])
        hits.append(hit)
    hits.sort(key=lambda r: (r["meters"], r["id"]))
    if getattr(opts, "receipt_year", None):
        if not opts.near:
            hits.sort(key=lambda r: -Decimal(r["received_tons"]))
        return dict(in_scope=total, skipped_missing_points=missing, matches=len(hits),
                    origin=opts.origin, method=opts.method, kind=opts.kind,
                    receipt_rows=sum(h["receipt_rows"] for h in hits),
                    received_tons=rcra.total(Decimal(h["received_tons"]) for h in hits) if hits else None,
                    wastewater_tons=rcra.total(Decimal(h["wastewater_tons"]) for h in hits) if hits else None,
                    hits=hits[opts.offset:opts.offset + opts.limit])
    return dict(in_scope=total, skipped_missing_points=missing, matches=len(hits),
                hits=hits[opts.offset:opts.offset + opts.limit])


def render(data, pin, *, released=False):
    template = Path(__file__).with_name("atlas.html").read_bytes()
    require(template.count(b"__INVENTORY__") == 1, "invalid map template")
    review = county_gaps(data["records"], data["counties"], "MA" if data.get("isolated") else None, "landfill")
    view = dict(data, pin=pin, landfill_review=review, released=released)
    if data.get("scope") == "rcra":
        methods = sorted({m for s in data["summary"]["receiving"].values() for m in s["methods"]})
        receivers = [r for r in data["records"] if r["source"] == "rcra"]
        view["changes"] = {k: rcra.compare(receivers, method=k or None) for k in ["", *methods]}
    raw = canonical(view).replace(b"<", b"\\u003c")
    return template.replace(b"__INVENTORY__", raw)


def run(opts):
    if opts.command == "build":
        return build(opts.capture, opts.pin, opts.out)
    data = load(opts.index, opts.pin, opts.as_of)
    if opts.command == "extend":
        return extend(data, opts)
    base = dict(known_from=data["known_from"], as_of=opts.as_of, pin=opts.pin, **CLAIMS)
    if "scope" in data:
        base.update(scope=data["scope"], isolated=data["isolated"], capture_pin=data["capture_pin"])
    if opts.command == "atlas":
        private(opts.out, render(data, opts.pin))
        return dict(base, records=len(data["records"]), offline=True)
    rows = data["records"]
    if opts.command == "compare":
        if data.get("scope") != "rcra":
            raise payload.Refusal(253, 5, "RCRA cycles missing", "Use the combined national inventory.")
        trend = rcra.compare(rows, origin=opts.origin, method=opts.method, state=opts.state)
        if not trend["observations"]:
            raise payload.Refusal(253, 5, "no matching receipts in either cycle", "Broaden the receipt selection.")
        return dict(base, **trend)
    if opts.command == "search" and opts.source:
        programs = data["summary"]["us"]["sources"]
        if opts.energy_year:
            programs = {"eia"} if "power" in data["summary"] else set()
        elif opts.receipt_year:
            programs = {"rcra"} if "receiving" in data["summary"] else set()
        elif opts.year:
            programs = {"hh", "tt"} if not data.get("isolated") else set()
        if opts.source not in programs:
            raise payload.Refusal(253, 5, "program outside this view", "Use the matching index and reporting series.")
    if (getattr(opts, "status", None) or getattr(opts, "waste_category", None)) and not data.get("isolated"):
        raise payload.Refusal(253, 5, "state register missing", "Use the separate Massachusetts index.")
    if data.get("isolated") and (opts.year or getattr(opts, "state", None) not in (None, "MA")):
        raise payload.Refusal(253, 5, "outside Massachusetts register", "Use the federal index for other areas or years.")
    if (getattr(opts, "origin", None) or getattr(opts, "method", None)) and not opts.receipt_year:
        raise payload.Refusal(253, 5, "missing receipt cycle", "Select --receipt-year 2023 or 2025.")
    if getattr(opts, "receipt_year", None):
        if data.get("scope") != "rcra":
            raise payload.Refusal(253, 5, "RCRA release missing", "Use the national index with RCRA receipts.")
        if getattr(opts, "kind", None) not in rcra.KINDS | {None, "landfill"}:
            raise payload.Refusal(253, 5, "activity outside RCRA", "Select an RCRA activity or use --method.")
        base["receipt_year"] = opts.receipt_year
        stats = data["summary"]["receiving"][str(opts.receipt_year)]
        if opts.command == "summary":
            return dict(base, **stats)
        rows = [e for r in rows for e in r.get("receipt_history", []) if e["year"] == opts.receipt_year]
        if opts.command == "search":
            if opts.method and opts.method not in stats["methods"]:
                raise payload.Refusal(253, 5, "unobserved method", "Check summary for the selected cycle.")
            if opts.origin and not any(g["origin"] == opts.origin for r in rows for g in r["receipts"]):
                raise payload.Refusal(253, 5, "unobserved shipper code", "Use an observed origin for this cycle.")
    if getattr(opts, "energy_year", None):
        if "power" not in data["summary"]:
            raise payload.Refusal(253, 5, "EIA release missing", "Supply an index extended with EIA filings.")
        if getattr(opts, "kind", None) and opts.kind not in power.FUELS.values():
            raise payload.Refusal(253, 5, "activity outside EIA", "Use a power plant activity or omit --energy-year.")
        rows = [e for r in rows for e in r.get("power_history", []) if e["year"] == opts.energy_year]
        base["energy_year"] = opts.energy_year
        if opts.command == "summary":
            return dict(base, **data["summary"]["power"][str(opts.energy_year)])
    if opts.year:
        rows = [e for r in rows for e in r.get("history", []) if e["year"] == opts.year]
        base["reporting_year"] = opts.year
        if opts.command == "summary":
            return dict(base, **reporting(rows))
    if opts.command == "summary":
        return dict(base, **data["summary"])
    if opts.command == "gaps":
        state = "MA" if data.get("isolated") else opts.state
        return dict(base, **county_gaps(rows, data["counties"], state, opts.kind))
    if opts.command == "search":
        if opts.county and opts.county not in data["counties"]:
            raise payload.Refusal(253, 5, "unknown county", "Use a five-digit GEOID from the 2024 map.")
        return dict(base, **search(rows, opts))
    row = next((r for r in rows if r["id"] == opts.id), None)
    if not row:
        raise payload.Refusal(253, 5, "unknown source record", "Search by name or identifier first.")
    refs = citations(row)
    if row["map_county"]:
        refs.add("counties")
    if opts.command == "show" and (opts.origin or opts.method or opts.capture):
        if not all((opts.receipt_year, opts.origin, opts.method, opts.capture)):
            raise payload.Refusal(253, 5, "incomplete trace",
                                  "Supply --receipt-year, --origin, --method and --capture together.")
        cut, pages = operations.read("rcra", opts.capture, data["capture_pin"])
        page = pages[row["doc"]]
        require(cut <= data["known_from"] and src.citation(page) == data["sources"][row["doc"]],
                "inconsistent BR source")
        base["trace"] = rcra.trace(row, page, opts.origin, opts.method)
    return dict(base, record=row, citations={k: data["sources"][k] for k in sorted(refs)})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    builder = commands.add_parser("build")
    builder.add_argument("--capture", type=Path, required=True)
    builder.add_argument("--pin", required=True, help="DDRT capture receipt SHA-256")
    builder.add_argument("--out", type=Path, required=True)
    for command in ("atlas", "summary", "search", "show", "gaps", "extend", "compare"):
        p = commands.add_parser(command)
        p.add_argument("--index", type=Path, required=True)
        p.add_argument("--pin", required=True, help="inventory SHA-256")
        p.add_argument("--as-of", required=True, help="UTC instant to the second")
        if command == "extend":
            p.add_argument("--capture", type=Path, required=True)
            p.add_argument("--receipt", required=True, help="capture receipt SHA-256")
            p.add_argument("--source", choices=operations.FEEDS, required=True)
            p.add_argument("--out", type=Path, required=True)
        elif command == "atlas":
            p.add_argument("--out", type=Path, required=True)
        elif command == "compare":
            p.add_argument("--state", type=str.upper, choices=sorted(src.STATES), help="BR receiver state")
        else:
            view = p.add_mutually_exclusive_group()
            view.add_argument("--year", type=int, choices=range(2010, 2024), help="only that year's HH and TT filings")
            view.add_argument("--energy-year", type=int, choices=operations.YEARS, help="EIA reporting year")
            view.add_argument("--receipt-year", type=int, choices=operations.BR_YEARS, help="RCRA receipt cycle")
        if command == "show":
            p.add_argument("id")
            p.add_argument("--capture", type=Path, help="original RCRA WARC directory to trace one receipt group")
        if command in ("search", "gaps"):
            areas = src.STATES if command == "gaps" else src.STATES | src.OTHER | {"??"}
            p.add_argument("--state", type=str.upper, choices=sorted(areas))
            p.add_argument("--kind", choices=sorted(set(src.RIMOM) | set(src.debris.KINDS.values()) | set(power.FUELS.values()) | rcra.KINDS |
                           {"state_landfill", "dumping_ground", "handling", "combustion", "recycling", "conversion"} |
                           {"landfill", "industrial_landfill", "digester", "organics_service", "gas_energy", "unclassified"}))
        if command in ("show", "search", "compare"):
            p.add_argument("--origin", type=str.upper, help="BR shipper state code for --receipt-year")
            p.add_argument("--method", type=str.upper, help="BR management method for --receipt-year")
        if command == "search":
            p.add_argument("--county", help="mapped Census county GEOID (5 digits)")
            p.add_argument("--source", choices=["ddrt", "hh", "tt", "lmop", "efom", "rimom", "eia", "rcra", "ma", "magis", "mrf"])
            p.add_argument("--flagged", action="store_true")
            p.add_argument("--status", choices=["Active", "Inactive", "Closed"], help="MassDEP master status")
            p.add_argument("--waste-category", choices=["MSW", "ASH", "SLUDGE", "C&D WASTE", "WOODWASTE", "TIRES"],
                           help="MassDEP reported waste class, no waste acceptance determination")
            p.add_argument("--query", default="")
            p.add_argument("--near", type=near)
            p.add_argument("--offset", type=int, default=0)
            p.add_argument("--limit", type=int, default=50)
    opts = parser.parse_args()
    if opts.command == "search" and (opts.offset < 0 or not 1 <= opts.limit <= 500
                                     or (opts.query and not normal(opts.query))):
        parser.error("use a nonnegative offset, 1–500 records and searchable text")
    def checked():
        try:
            return src.debris.checked(lambda: run(opts))
        except (zlib.error, zipfile.BadZipFile) as exc:
            raise payload.Refusal(531, 8, "invalid archive", "Check the pinned archives before retrying.") from exc

    return payload.run(checked)


if __name__ == "__main__":
    sys.exit(main())
