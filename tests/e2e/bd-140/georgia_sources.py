"""Recount Georgia source cards using Calamine and column headings, without production layout tables."""
import argparse
from collections import Counter, defaultdict
from datetime import date, timedelta
from decimal import Decimal, ROUND_HALF_UP, localcontext
import io
from itertools import groupby
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
sys.path.insert(1, str(Path(__file__).resolve().parent))
from georgia_intervals import check_followup, check_history, check_workloads
from georgia import display, epd, load, payload, require, src, trends

CENT = Decimal("0.01")
REGISTER = "ga-facilities-next1"
HEADINGS = {
    "name": r"(facility(name)?|name)",
    "permit": r"permit(number)?",
    "county": "county",
    "status": r"(operation|operating)?status",
    "type": r"(interesttype|facilitytype|facilitytypedescription|facilitydescription|description)",
    "year": r"(fy)?reportingyear(fy)?",
    "latitude": "latitude",
    "longitude": "longitude",
    "gross": r"remainingcapacity(yd3|cy)?",
    "net": r"netremaining(yd3)?",
    "cover": "estdpctcover",
    "rate": r"rateoffill(yd3days?|cyd)",
    "daily": "averagedailytons",
    "annual": r"netvolumeperyear(yd3)?",
    "days": r"(total)?op(erating)?days((per)?year|yr)?",
    "fill": "estimatedfilldate",
    "years": "years?remaining",
    "total": r"(sumof|sumofsumof|totalof)?tonnagereported|totaltons(dispose[d]?|reported)",
    "recycled": r"cdrecyclingreported|(total)?tonsrecycled",
    **{f"q{i}": f"q?{i}({ending})?(qtr|tonsdisposed)?" for i, ending in enumerate(("st", "nd", "rd", "th"), 1)},
}


def headings(header):
    result = {}
    for j, value in enumerate(header):
        if not value or str(value).startswith("Column"):
            continue
        text = re.sub("[^a-z0-9]", "", str(value).casefold())
        for k, pattern in HEADINGS.items():
            if re.fullmatch(pattern, text):
                require(k not in result, "ambiguous header " + k)
                result[k] = j
    return result


def text(v):
    if isinstance(v, float) and v.is_integer():
        return str(int(v))
    return str(v).strip() or None


def key(value):
    return re.sub(r"\s+", "", value).upper() if value else None


def as_number(v):
    if isinstance(v, date):
        return Decimal((v-date(1899, 12, 30)).days)
    if v in ("", "NA", "n/a", "-", "none rptd"):
        return None
    return Decimal(str(v).strip())


def register(row, fields):
    lat, lon = text(fields["latitude"]), text(fields["longitude"])
    if not lat or not lon:
        where = "missing"
    elif float(lat) in (0, 90) and float(lon) == 0:
        where = "placeholder"
    elif 30 <= float(lat) <= 35.5 and -86 <= float(lon) <= -80.5:
        where = "reported"
    else:
        where = "outside bounds"
    expected = [round(float(lon), 6), round(float(lat), 6)] if where == "reported" else None
    require(row["point"] == expected and row["location"] == where, "wrong source coordinate or mask")
    require(row["landfill"] is text(fields["type"]).endswith("Landfill"), "incorrect landfill filter")


def quantities(row, fields, ref, counts):
    for name, value in row["values"].items():
        if name not in fields:
            require(value is None and name not in row["markers"], "absent column given a value "+ref)
            continue
        number = as_number(fields[name])
        if number is None:
            require(value is None and row["markers"][name] == fields[name].strip(), "lost missing marker "+ref)
            counts["markers"] += 1
        else:
            # Calamine exposes a double. Compare at its exact binary precision, including Excel dates.
            require(value is not None and float(value) == float(number) and name not in row["markers"],
                    "wrong numeric cell "+ref+" "+name)
            counts["numeric"] += 1
    if row["kind"] == "capacity":
        fill = as_number(fields["fill"])
        d = None if fill is None else date(1899, 12, 30)+timedelta(days=int(fill))
        reason = ("missing" if not d else "extrapolation" if d.year > 2200 else
                  "before report" if d.year < row["year"] else "reported")
        require(row["fill_check"] == reason and row["fill_date"] == (d.isoformat() if d and d.year <= 2200 else None),
                "incorrect date treatment "+ref)


def check_row(row, sheet, n, fields, ref, counts, copy=False):
    if not copy:
        require((row["sheet"], row["row"]) == (sheet, n), "wrong primary citation "+ref)
    for name in ("name", "permit", "county", "type", "status"):
        require(row[name] == text(fields.get(name, "")), "wrong "+name+" at "+ref)
        counts["text"] += name in fields
    require(row["key"] == key(text(fields["permit"])), "altered permit key "+ref)
    if row["kind"] == "register":
        register(row, fields)
    else:
        year = text(fields.get("year", ""))
        require(row["reported_year"] == year and row["year_check"] == (
            "source file" if year is None else "reported" if int(year) in (row["year"], row["year"]-2000)
            else "conflict"), "wrong report year "+ref)
        quantities(row, fields, ref, counts)


def read_tables(db, pages, workbook):
    counts = Counter()
    records = db["records"]
    seen, copies = set(), {}
    for code, row in records.items():
        for c in row.get("copies", []):
            pointer = c["source"], c["sheet"], c["row"]
            require(pointer not in copies, "duplicate copy citation")
            copies[pointer] = code
    for book, meta in db["workbooks"].items():
        data = workbook.from_filelike(io.BytesIO(pages[book]["body"]))
        kind = "register" if book == REGISTER else "capacity" if book.startswith("ga-cap-") else "tonnage"
        counts["workbooks"] += 1
        year = int(book[-4:]) if kind != "register" else None
        main = ({2019: 2, 2020: 3, 2021: 2}.get(year, 1) if kind == "capacity" else 1)
        require(main == meta["sheet"], "wrong primary sheet")
        rows = 0
        for number in range(1, len(data.sheet_names)+1):
            sheet = data.get_sheet_by_index(number-1)
            if sheet.start is None:
                require((book, number) == ("ga-cap-2019", 3), "unexpected blank sheet")
                counts["empty_sheets"] += 1
                continue
            require(sheet.start == (0, 0), "offset worksheet")
            if book == "ga-tons-2020" and number == 2:
                notes = sheet.to_python()
                require(notes[0][0] == "Priorities to correct" and len(notes) == 4
                        and all(not any(line[1:]) for line in notes[2:]), "unexpected supplementary correction data")
                counts["note_sheets"] += 1
                continue
            counts["data_sheets"] += 1
            header, *body = sheet.to_python()
            columns = headings(header)
            require({k: chr(65+i) for k, i in columns.items()} == meta["columns"], "heading disagreement "+book)
            if number == main and kind != "register":
                require({k: text(header[i]) for k, i in columns.items()} == meta["labels"],
                        "lost original headings "+book)
            for n, line in enumerate(body, 2):
                if not any(v != "" for v in line):
                    require((book, n) == ("ga-tons-2020", 95), "unexpected blank report row")
                    counts["blank_rows"] += 1
                    continue
                fields = {k: line[i] for k, i in columns.items()}
                ref = f"{book}/{number}/{n}"
                if number != main:
                    code = copies.pop((book, number, n))
                    check_row(records[code], number, n, fields, ref, counts, copy=True)
                    counts["copies"] += 1
                    continue
                if not text(fields["name"]) or str(fields["name"]).startswith("File Compiled at "):
                    require(meta["footer"] and meta["footer"]["row"] == n, "missing footer "+ref)
                    for k, v in meta["footer"].get("totals", {}).items():
                        require(float(v) == float(fields[k]), "control amount changed "+ref)
                    counts["footers"] += 1
                    continue
                code = f"r:{n}" if kind == "register" else f"{kind[0]}:{year}:{n}"
                row = records[code]
                require(code not in seen and row["kind"] == kind and row.get("year") == year, "duplicate source "+ref)
                rows += 1
                seen.add(code)
                if kind == "register" and any(line[11:]):
                    require(n == 6464 and row["location"] == "shifted"
                            and all(row[k] is None for k in ("name", "permit", "county", "point", "status", "type", "key")),
                            "shifted fields leaked")
                    counts["quarantined"] += 1
                else:
                    check_row(row, number, n, fields, ref, counts)
                counts[kind] += 1
        require(rows == meta["rows"], "primary record count drift "+book)
    require(seen == records.keys() and not copies and (counts["register"], counts["capacity"], counts["tonnage"],
            counts["copies"], counts["workbooks"]) == (7265, 1250, 2275, 510, 37), "missing or extra source rows")
    return counts


def check_reports(data):
    history, volumes, by_year = defaultdict(set), defaultdict(list), defaultdict(dict)
    rows = data["records"]
    for code, r in rows.items():
        if r["key"]:
            history[r["key"]].add(code)
        if r["kind"] == "capacity":
            volumes[r["year"], r["key"]].append(r)
        elif r["kind"] == "tonnage":
            by_year[r["year"]][code] = r
    require({k: sorted(v) for k, v in history.items()} == {k: sorted(v) for k, v in data["groups"].items()},
            "permit histories dropped or added a row")
    cap_checks = Counter()
    for (year, permit), group in volumes.items():
        valid = [r for r in group if r["year_check"] != "conflict" and permit]
        distinct = {tuple(sorted(r["values"].items())) for r in valid}
        for row in group:
            check = ("wrong year" if row["year_check"] == "conflict" else "no permit" if not permit else
                     "single" if len(valid) == 1 else "conflict" if len(distinct) > 1 else "repeated")
            require(row["check"] == check and row["unit"] == ("unstated" if year == 2025 else "yd3"),
                    "capacity comparison or units changed")
            if row in valid:
                require(sorted(row["group"]) == sorted(f"c:{year}:{r['row']}" for r in valid), "wrong capacity set")
            else:
                require("group" not in row, "unkeyed or misdated report elected")
            cap_checks[check] += 1
    require(dict(cap_checks) == data["summary"]["capacity"]["checks"], "different capacity results")
    checks, links = Counter(), Counter()
    for year, group in by_year.items():
        left, right, counts = {}, {}, Counter()
        available, totals = [], []
        for code, r in group.items():
            v = {k: Decimal(s) if s is not None else None for k, s in r["values"].items()}
            values = [v[k] for k in ("q1", "q2", "q3", "q4")]
            available.extend(v for v in values if v is not None)
            if v["total"] is not None:
                totals.append(v["total"])
            if all(v is not None for v in values[:3]):
                left[code] = sum(values[:3])
            if v["total"] is not None and v["q4"] is not None:
                right[code] = v["total"]-v["q4"]
            delta = left[code]-right[code] if code in left and code in right else None
            expected = "incomplete" if delta is None else "conflict" if abs(delta) > CENT else "agrees"
            require(r["check"] == expected and r["reconciled"] == (r["values"]["total"] if expected == "agrees" else None),
                    "wrong tonnage eligibility "+code)
            require((r["difference"] is None if delta is None else Decimal(r["difference"]) == delta), "tonnage delta")
            counts[expected] += 1
        pairs = [(i, j) for i, x in left.items() for j, y in right.items() if x-CENT <= y <= x+CENT]
        a, b = Counter(i for i, _ in pairs), Counter(j for _, j in pairs)
        distinct = {(i, j) for i, j in pairs if a[i] == b[j] == 1 and i != j}
        require(distinct == {(k, v["matches_to"]) for k, v in group.items() if "matches_to" in v}
                == {(v["matches_from"], k) for k, v in group.items() if "matches_from" in v}
                and all((v["match_count"], v["reverse_count"]) == (a[k], b[k]) for k, v in group.items()),
                "ambiguous cross-row match")
        s = data["summary"]["tonnage"]["years"][str(year)]
        report = s["amounts"]
        require(s["checks"] == dict(counts) and Decimal(report["quarters"]) == sum(available)
                and Decimal(report["annual"]) == sum(totals)
                and report["agrees"] is (abs(sum(available)-sum(totals)) <= CENT)
                and report["missing_quarters"] == 4*len(group)-len(available)
                and report["missing_annual"] == len(group)-len(totals)
                and report["other_row"] == len(distinct)
                and report["other_conflicts"] == sum(group[k]["check"] == "conflict" for k, _ in distinct),
                "wrong arithmetic summary")
        if distinct:
            links[year] += len(distinct)
        checks.update(counts)
    require(links == {2019: 86} and checks == {"agrees": 2125, "conflict": 89, "incomplete": 61},
            "different 23-year check totals")
    return dict(permits=len(history), capacity=cap_checks, tonnage=checks, other_rows=links)


def check_map(db):
    """Use a vertical ray and full polygon bounds instead of the latitude-binned production lookup."""
    outlines = []
    for k, c in db["counties"].items():
        points = [p for ring in c["rings"] for p in ring]
        xs, ys = zip(*points)
        outlines.append((k, min(xs), max(xs), min(ys), max(ys), c["rings"]))

    def contains(x, y, rings):
        hits = 0
        for ring in rings:
            for (u, v), (a, b) in zip(ring, ring[1:]):
                if (u > x) != (a > x) and v+(b-v)*(x-u)/(a-u) > y:
                    hits += 1
        return hits % 2 == 1

    areas, rows = db["counties"], db["records"]
    expected = defaultdict(set)
    named = {re.sub(r"\s+", "", c["name"].lower().removesuffix(" county")): k for k, c in areas.items()}
    mapped = 0
    for code, r in rows.items():
        name = re.sub(r"\s+", "", (r["county"] or "").lower().removesuffix(" county"))
        require(r["named_county"] == named.get(name), "different named county "+code)
        if r["kind"] != "register":
            continue
        choice = None
        if r["point"]:
            x, y = r["point"]
            ids = [k for k, l, h, s, n, rings in outlines if l <= x <= h and s <= y <= n and contains(x, y, rings)]
            if len(ids) == 1:
                choice, = ids
                mapped += 1
        require(choice == r["map_county"], "different mapped county "+code)
        if r["landfill"]:
            expected[r["named_county"], "named"].add(code)
            expected[choice, "landfill"].add(code)
            if r["status"] == "Operating":
                expected[choice, "operating"].add(code)
                if r["type"] == "SW- Municipal Solid Waste Landfill":
                    expected[choice, "municipal"].add(code)
    gaps = {k for k, c in areas.items() if not c["national"] and not c["echo"]}
    require(len(areas) == 159 and len(gaps) == db["summary"]["coverage"]["gaps"] == 80, "baseline mismatch")
    locations = defaultdict(list)
    for code, row in rows.items():
        if row.get("map_county") and row.get("landfill"):
            locations[tuple(row["point"])].append(code)
        else:
            require("at" not in row, "coordinate assigned to ineligible row")
    require(len(locations) == len(db["positions"]) == 1489, "wrong position denominator")
    for point, codes in locations.items():
        marker, = {rows[k]["at"] for k in codes}
        p = db["positions"][marker]
        require(tuple(p["point"]) == point and sorted(p["rows"]) == sorted(codes)
                and {p["county"]} == {rows[k]["map_county"] for k in codes}, "different colocated rows")
        for key_, field in [("keys", "key"), ("statuses", "status"), ("types", "type")]:
            require(p[key_] == len({rows[k][field] for k in codes} - {None}), "mixed location evidence")
    require(db["summary"]["positions"] == dict(distinct=1489, shared=473, rows_at_shared=1577,
            several_permits=120, several_statuses=48, several_types=13), "different location groups")
    for field in ("named", "landfill", "operating", "municipal"):
        require(all(sorted(expected[k, field]) == sorted(c[field]) for k, c in areas.items()), "different map grouping")
        for agreed in (False, True) if field != "named" else (False,):
            selected = {code for k in areas for code in expected[k, field]
                        if not agreed or rows[code]["named_county"] == k and not rows[code]["issues"]}
            scope = {rows[c]["named_county" if field == "named" else "map_county"] for c in selected}
            s = db["summary"]["coverage"][field]
            if agreed:
                s = s["agreed"]
            require((s["rows"], s["counties"], s["additional"], s["remaining"]) ==
                    (len(selected), len(scope), len(scope & gaps), len(gaps-scope)), "coverage mismatch")
            if field != "named":
                require(s["coordinates"] == len({tuple(rows[c]["point"]) for c in selected}), "coordinate count")
    return dict(counties=len(areas), gaps=len(gaps), mapped=mapped, positions=len(locations))


def check_guide(markdown, data, reports, workloads):
    """Match numeric columns in the worked tables to the release, never rewriting the guide."""
    tables = {}
    for is_table, lines in groupby(markdown.splitlines(), key=lambda line: line.startswith("|")):
        if is_table:
            headings, _, *rows = [[s.strip() for s in line.strip("|").split("|")] for line in lines]
            key = headings[1]
            require(key not in tables, "duplicate Georgia guide table")
            tables[key] = rows
    counts = Counter()

    def verify(title, expected, first=1, end=None):
        require(title in tables and len(tables[title]) == len(expected), "incomplete guide table "+title)
        for i, (row, values) in enumerate(zip(tables[title], expected, strict=True)):
            cells = row[first:end]
            require(cells == list(values), f"Georgia guide differs at {title}, data row {i+1}")
            counts["cells"] += len(cells)
            counts["rows"] += 1
        counts["tables"] += 1

    def show(q):
        return format(Decimal(q).quantize(Decimal(".01"), rounding=ROUND_HALF_UP), ",.2f")

    summary = data["summary"]
    coverage = summary["coverage"]
    choices = [c for k in ("landfill", "operating", "municipal") for c in (coverage[k], coverage[k]["agreed"])]
    choices.append(coverage["named"])
    verify("Rows in scope", [[format(row[k], ",") if k in row else "—" for k in
                              ("rows", "coordinates", "counties", "additional", "remaining")] for row in choices])
    positions = []
    for field in ("keys", "statuses", "types"):
        groups = [g for g in data["positions"].values() if g[field] > 1]
        positions.append([str(len(groups)), str(sum(len(g["rows"]) for g in groups)),
                          str(len({g["county"] for g in groups}))])
    verify("Locations", positions)
    verify("Primary rows", [[format(summary["capacity"]["checks"][k], ",")] for k in
                            ("single", "repeated", "conflict", "no permit", "wrong year")], end=2)
    sample = []
    for k in ("years", "gross", "cover", "net", "annual", "daily", "days"):
        raw = [data["records"][code]["values"][k] for code in ("c:2023:70", "c:2024:63")]
        sample.append([q+"%" if k == "cover" else q if k == "days" else show(q) for q in raw])
    verify("2023 row 70", sample)
    scores = data["comparisons"]["horizons"]

    def errors(s):
        return [format(s["total"], ","), str(s["n"]), show(s["median_error"]), show(s["median_unchanged_error"])]

    steps = ["1", "3", "5", "12"]
    verify("Starts", [[t, *errors(scores[t]["all"]), str(scores[t]["all"]["moved_over_year"])]
                      for t in steps], first=0)
    verify("Selected starts", [errors(scores["1"][k]) for k in ("all", "near", "bounded", "labels", "continuous")])
    screen = []
    for t in steps:
        r = reports[t]
        shared = r["at_end"]["short"]
        screen.append([t, str(r["starts"]), str(shared), str(r["at_end"].get("long", 0)), str(r["unknown"]),
                       str(r["ends"]), str(r["ends"]-shared)])
    verify("Earlier short", screen, first=0)
    groups = workloads["1"]["groups"]
    order = ("listed", "countdown", "one_gap", "older", "above", "older_above", "unusable", "unseen")
    verify("Cases", [[format(groups[k][metric], ",") for metric in
                      ("total", "short", "long", "absent", "conflict", "missing")] for k in order])
    for row, name in zip(tables["Cases"], order, strict=True):
        require(row[0].endswith("(`"+name+"`)"), "mislabelled review group "+name)
    return dict(counts)


def run(args):
    try:
        from python_calamine import CalamineWorkbook
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing Calamine", "Run with uv run --with python-calamine==0.11.0.") from exc
    stamp, pages = epd.read(args.archive, args.receipt)
    data = load(args.study, args.pin, args.as_of)
    require(data["receipt"] == args.receipt and data["received_at"] == stamp, "wrong Georgia archive")
    require(all(all(page[k] == value for k, value in data["sources"][name].items()) for name, page in pages.items()),
            "capture citation changed")
    with localcontext() as ctx:
        ctx.prec = 64
        reports = display(data, args.pin)["followup"]
        workloads = {k: trends.workload(data["comparisons"], report) for k, report in reports.items()}
        return dict(pin=args.pin, receipt=args.receipt, cells=read_tables(data, pages, CalamineWorkbook),
                    reports=check_reports(data), geography=check_map(data), intervals=check_history(data),
                    followup=check_followup(reports, data["records"]),
                    workload=check_workloads(workloads, data["records"]),
                    guide=check_guide(args.guide.read_text(encoding="utf-8"), data, reports, workloads)
                    if args.guide else None,
                    decision_grade=False, export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--receipt", required=True)
    parser.add_argument("--study", required=True, type=Path)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--guide", type=Path, help="also check the data columns of docs/georgia-reports.md")
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(parser.parse_args()))))
