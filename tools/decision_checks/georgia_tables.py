"""Reviewed Georgia EPD spreadsheet dialects. Use only after georgia_epd.read verifies the bodies."""
from collections import defaultdict, deque
from datetime import date, timedelta
from decimal import Decimal, InvalidOperation, localcontext
import io
import re

from us_assets import operations, payload, require

REGISTER = "ga-facilities-next1"
CAP = ("permit", "name", "type", "county", "year", "gross", "cover", "net", "daily", "annual",
       "rate", "years", "fill", "days")
TONS = ("permit", "name", "type", "status", "county", "year", "q1", "q2", "q3", "q4", "total", "recycled")
QUARTERS = TONS[6:10]
TOLERANCE = Decimal("0.01")
# First year of each layout, descending. "-" means the column did not exist.
# The first ten tonnage releases are BIFF workbooks. In 2019, column O is empty, not Q4.
LAYOUTS = {
    "capacity": (
        (2019, "ABC-DEFGHIJKLM"),
        (2018, "ABC--D--EFGHIJ"),
        (2017, "ABCDFG--H-IJKM"),
        (2015, "BCJAEF--G-HLIM"),
        (2014, "BCDAFG--H-IJKM"),
        (2013, "BCDAFG--H-IJK-"),
    ),
    "tonnage": (
        (2021, "CBEDAKLMNOPQ"),
        (2020, "CBEDAMNOPQRS"),
        (2019, "CBEDAKLMNPQR"),
        (2018, "CBEDA-MNOPQ-"),
        (2017, "CBEDAMNOPQR-"),
        (2016, "CBEDAGHIJKLM"),
        (2013, "CB--ADEFGHIJ"),
        (2012, "CBEDAGHIJKLM"),
        (2011, "CBEDAGHIJKL-"),
        (2010, "CB--AKMNOPL-"),
        (2003, "CBD-AFHIJKG-"),
    ),
}
# Primary sheet numbers are one-based, as are the citations. The 2024 workbook
# labels its sheet "2023 RCR". Use the reporting-year column, not the tab name.
PRIMARY = {2019: 2, 2020: 3, 2021: 2}
EXTRA = {("ga-cap-2018", 109): ("gross",), ("ga-tons-2018", 96): (*QUARTERS, "total"),
         ("ga-tons-2019", 93): (), ("ga-tons-2020", 96): ("total", "recycled")}


def layout(kind, year):
    if kind not in LAYOUTS or year > 2025:
        raise payload.Refusal(254, 4, "unreviewed Georgia table", "Review the new workbook and pin its headings.")
    fields = CAP if kind == "capacity" else TONS
    for first, spec in LAYOUTS[kind]:
        if year >= first:
            return {field: col for field, col in zip(fields, spec, strict=True) if col != "-"}
    raise payload.Refusal(254, 4, "unreviewed Georgia column layout", "Review the year and add a dialect fixture.")


def number(raw):
    if raw is None or raw in ("", "NA", "n/a", "-", "none rptd"):
        return None
    require(isinstance(raw, str) and len(raw) <= 32 and re.fullmatch(r"[0-9]+(?:\.[0-9]+)?(?:E-[1-9])?", raw),
            "invalid quantity in Georgia table")
    return Decimal(raw)


def decimal(value):
    if value is None:
        return None
    text = format(value, "f")
    return text.rstrip("0").rstrip(".") if "." in text else text


def key(permit):
    """A lookup key only. Keep punctuation, activity qualifiers and leading zeros."""
    return "".join(permit.upper().split()) or None


def cell_text(value):
    # OOXML encodes carriage returns. One pass preserves an escaped literal "_x000D_".
    return re.sub(r"_x(000D|005F)_", lambda m: chr(int(m[1], 16)), value).strip()


def legacy(body):
    try:
        import xlrd
    except ImportError as exc:
        raise payload.Refusal(253, 5, "older Georgia reports require xlrd",
                              "Run with uv run --no-project --with xlrd==2.0.2 python -I -B.") from exc
    try:
        workbook = xlrd.open_workbook(file_contents=body)
    except xlrd.XLRDError as exc:
        raise payload.Refusal(254, 4, "invalid Georgia BIFF workbook", "Check the original workbook digest.") from exc
    require(workbook.nsheets == 1, "unexpected legacy sheet count")
    sheet = workbook.sheet_by_index(0)
    require(1 < sheet.nrows <= 200 and sheet.ncols <= 20, "unexpected legacy sheet extent")
    for i in range(sheet.nrows):
        row = {chr(65+j): str(value) for j, value in enumerate(sheet.row_values(i)) if value != ""}
        if row:
            yield i+1, row


def register_row(n, cells):
    # Do not retain or display addresses or the contact columns. One broken row
    # split a quoted name and shifted the rest of the fields across those columns.
    if cells.keys() - set("ABCDEFGHIJK"):
        require(n == 6464 and cells.keys() == set("ABCDEFGHIJKLM"), "unexpected shifted Georgia record")
        return dict(kind="register", row=n, sheet=1, name=None, permit=None, key=None, county=None, type=None,
                    status=None, point=None, location="shifted", landfill=False)
    name, county, typ, lat, lon, permit, status = [cell_text(cells.get(c, "")) for c in "ABDEFGH"]
    require(name and typ.startswith("SW-"), "invalid Georgia interest")
    point = None
    if not lat or not lon:
        location = "missing"
    else:
        try:
            y, x = Decimal(lat), Decimal(lon)
        except InvalidOperation as exc:
            raise payload.Refusal(254, 4, "invalid Georgia coordinate",
                                  "Recheck columns E and F in the register.") from exc
        require(y.is_finite() and x.is_finite(), "invalid Georgia coordinate")
        if y in (90, 0) and x == 0:
            location = "placeholder"
        elif 30 <= y <= Decimal("35.5") and -86 <= x <= Decimal("-80.5"):
            location, point = "reported", [round(float(x), 6), round(float(y), 6)]
        else:
            location = "outside bounds"
    return dict(kind="register", row=n, sheet=1, name=name, county=county or None, type=typ, permit=permit or None,
                key=key(permit), status=status or None, point=point, location=location, landfill=typ.endswith("Landfill"))


def register(body):
    rows = iter(operations.sheet(body, 1))
    require(next(rows, None) == (1, dict(zip("ABCDEFGHIJK", (
        "Facility Name", "County", "Address", "Interest Type", "Latitude", "Longitude", "Permit Number",
        "Operating Status", "Contact Duty", "Contact Name", "Contact Phone"), strict=True))),
        "different Georgia register columns")
    records = {}
    for n in range(2, 7267):
        position, cells = next(rows, (None, None))
        require(position == n, "gap in Georgia register")
        records[f"r:{n}"] = register_row(n, cells)
    require(next(rows, None) == (7267, {"A": "File Compiled at 4/10/2026 12:00:03 PM"})
            and next(rows, None) is None, "changed or missing Georgia register footer")
    return records


def fill_date(serial, year):
    """The frozen workbooks use the Windows epoch. Never turn extrapolations into a closure."""
    if serial is None:
        return None, "missing"
    require(serial == int(serial) and 61 <= serial <= 2958465, "unexpected Excel fill date")
    stamp = date(1899, 12, 30) + timedelta(days=int(serial))
    if stamp.year > 2200:
        return None, "extrapolation"
    return stamp.isoformat(), "before report" if stamp.year < year else "reported"


def tonnage(values):
    quarters = [values[name] for name in QUARTERS]
    subtotal = sum(quarters[:3]) if None not in quarters[:3] else None
    total, last = values["total"], quarters[-1]
    implied = total - last if total is not None and last is not None else None
    summed = sum(quarters) if None not in quarters else None
    delta = summed - total if summed is not None and total is not None else None
    state = "incomplete" if delta is None else "agrees" if abs(delta) <= TOLERANCE else "conflict"
    return dict(check=state, first_three=decimal(subtotal), annual_less_q4=decimal(implied),
                quarters_sum=decimal(summed), difference=decimal(delta),
                reconciled=decimal(total) if state == "agrees" else None)


def amount_links(rows):
    """Look for two-way unique numerical agreements within a year, never reassign a cell."""
    left, right = defaultdict(list), defaultdict(list)
    for a, row in rows.items():
        if row["first_three"] is None:
            continue
        for b, target in rows.items():
            value = target["annual_less_q4"]
            if value is not None and abs(Decimal(row["first_three"]) - Decimal(value)) <= TOLERANCE:
                left[a].append(b)
                right[b].append(a)
    for a, row in rows.items():
        row["match_count"] = len(left[a])
        row["reverse_count"] = len(right[a])
        if len(left[a]) == 1:
            b, = left[a]
            if len(right[b]) == 1 and a != b:
                row["matches_to"] = b
                rows[b]["matches_from"] = a


def capacity(values, year):
    fill, reason = fill_date(values["fill"], year)
    delta = None
    if values["cover"] is not None:
        require(0 <= values["cover"] <= 100, "invalid Georgia cover fraction")
    if values["net"] is not None and values["cover"] is not None:
        delta = values["gross"]*(100-values["cover"])/100 - values["net"]
    return dict(fill_date=fill, fill_check=reason, cover_difference=decimal(delta),
                unit="unstated" if year == 2025 else "yd3")


def capacity_groups(rows):
    """Only collapse like-for-like reports in the same publication and reporting year."""
    groups = defaultdict(list)
    for code, row in rows.items():
        if row["year_check"] == "conflict":
            row["check"] = "wrong year"
        elif not row["key"]:
            row["check"] = "no permit"
        else:
            groups[row["year"], row["key"]].append(code)
    for ids in groups.values():
        # A single gross value alone cannot reconcile a conflicting net volume or rate.
        equal = len({tuple(rows[c]["values"][f] for f in CAP[5:]) for c in ids}) == 1
        for code in ids:
            rows[code]["check"] = ("single" if len(ids) == 1 else "repeated" if equal else "conflict")
            rows[code]["group"] = sorted(ids, key=lambda k: rows[k]["row"])


def check_header(kind, columns, header):
    """Reject column shifts even when the cells on both sides are numeric."""
    labels = {name: re.sub("[^a-z0-9]", "", header.get(col, "").lower()) for name, col in columns.items()}
    require("permit" in labels["permit"] and labels["name"] in ("facilityname", "facility", "name")
            and ("year" not in labels or "year" in labels["year"])
            and ("county" not in labels or labels["county"] == "county")
            and ("type" not in labels or any(t in labels["type"] for t in ("type", "description")))
            and ("status" not in labels or labels["status"].endswith("status")), "Georgia identifier headers changed")
    if kind == "capacity":
        require(labels["gross"].startswith("remainingcapacity") and "filldate" in labels["fill"]
                and "rateoffill" in labels["rate"] and "remaining" in labels["years"]
                and labels["daily"] == "averagedailytons"
                and ("annual" not in labels or labels["annual"].startswith("netvolumeperyear"))
                and ("cover" not in labels or labels["cover"].endswith("cover"))
                and ("days" not in labels or "days" in labels["days"])
                and ("net" not in labels or labels["net"].startswith("netremaining")),
                "Georgia capacity headers changed")
    else:
        require(all(re.fullmatch(f"(q?{i}|{i}{ending})(qtr|tonsdisposed)?", labels[f"q{i}"])
                    for i, ending in enumerate(("st", "nd", "rd", "th"), 1))
                and "ton" in labels["total"] and "rec" not in labels["total"]
                and ("recycled" not in labels or "recycl" in labels["recycled"]),
                "Georgia tonnage headers changed")


def project(cells, cols):
    return {field: cells.get(col, "").strip() for field, col in cols.items()}


def report_row(kind, year, sheet, n, fields):
    stamp = fields.get("year")
    if stamp is not None:
        require(re.fullmatch(r"(?:20)?[0-9]{2}", stamp), "invalid Georgia reporting year")
    match = "source file" if stamp is None else "reported" if int(stamp[-2:]) == year % 100 else "conflict"
    require(fields["name"], "unclassified Georgia report row")
    record = dict(kind=kind, year=year, sheet=sheet, row=n, reported_year=stamp, year_check=match,
                  name=fields["name"], permit=fields["permit"] or None, key=key(fields["permit"]),
                  type=fields.get("type") or None, status=fields.get("status") or None,
                  county=fields.get("county") or None)
    names = CAP[5:] if kind == "capacity" else TONS[6:]
    values = {k: number(fields.get(k)) for k in names}
    record["values"] = {k: decimal(value) for k, value in values.items()}
    record["markers"] = {k: fields[k] for k, v in values.items() if v is None and k in fields}
    if kind == "tonnage":
        require(match != "conflict" and record["key"], "unexpected Georgia tonnage year or permit")
        record.update(tonnage(values))
    else:
        require(values["gross"] is not None, "missing Georgia remaining capacity")
        record.update(capacity(values, year))
    return record


def report(key_, body):
    year = int(key_[-4:])
    cap = key_.startswith("ga-cap-")
    kind = "capacity" if cap else "tonnage"
    sheet = PRIMARY.get(year, 1) if cap else 1
    cols = layout(kind, year)
    rows = iter(legacy(body) if not cap and year <= 2012 else operations.sheet(body, sheet))
    first, header = next(rows, (None, None))
    require(first == 1, "missing Georgia header")
    check_header(kind, cols, header)
    records, footer = {}, {}
    for n, cells in rows:
        fields = project(cells, cols)
        if (key_, n) in EXTRA:
            require(not fields["name"] and not fields["permit"], "unexpected named Georgia footer")
            footer = dict(row=n, totals={k: fields[k] for k in EXTRA[key_, n]})
            continue
        records[f"{kind[0]}:{year}:{n}"] = report_row(kind, year, sheet, n, fields)
    require(records and bool(footer) == any(k == key_ for k, _ in EXTRA), "missing data or control row")
    for field, printed in footer.get("totals", {}).items():
        # A check of the source's SUM range, not an aggregate over reconciled permits.
        numeric = [Decimal(r["values"][field]) for r in records.values() if r["values"][field] is not None]
        require(numeric and abs(sum(numeric) - number(printed)) <= TOLERANCE, "different Georgia footer")
    if cap:
        capacity_groups(records)
    else:
        amount_links(records)
    return records, dict(columns=cols, labels=project(header, cols), sheet=sheet, rows=len(records), footer=footer or None)


def match_copy(primary, copy, book_name, sheet):
    """Match as a multiset. The 2021 workbook reorders part of the 2020 table."""
    lookup = defaultdict(deque)
    for n, fields in copy:
        lookup[tuple(fields[k] for k in CAP if k in fields)].append(n)
    for code, fields in primary.items():
        same = lookup[tuple(fields[k] for k in CAP if k in fields)]
        require(same, f"different repeated capacity row in {book_name} sheet {sheet}")
        yield code, dict(source=book_name, sheet=sheet, row=same.popleft())
    require(not any(lookup.values()), f"extra repeated capacity row in {book_name} sheet {sheet}")


def sources(pages, records):
    """Reopen all four appearances of each 2019 and 2020 entry, with no second contribution."""
    primary = defaultdict(dict)
    cols = layout("capacity", 2019)
    for source, sheets in (("ga-cap-2019", (1, 2)), ("ga-cap-2020", (1, 2, 3)), ("ga-cap-2021", (1,))):
        for sheet in sheets:
            table = operations.sheet(pages[source]["body"], sheet)
            first, header = next(table, (None, None))
            require(first == 1, "missing repeated Georgia header")
            check_header("capacity", cols, header)
            years = defaultdict(list)
            for n, cells in table:
                fields = project(cells, cols)
                years[int(fields["year"])].append((n, fields))
            require(set(years) == ({2019, 2020} if sheet == 1 and source != "ga-cap-2021"
                                    else {2019} if sheet == 2 else {2020}), "wrong years in capacity copies")
            for year, data in years.items():
                primary[year][source, sheet] = data
    for y, appearances in primary.items():
        main = appearances.pop((f"ga-cap-{y}", PRIMARY[y]))
        original = {f"c:{y}:{n}": row for n, row in main}
        require(len(appearances) == 3 and original.keys() == {k for k, v in records.items() if
                v["kind"] == "capacity" and v["year"] == y}, "missing Georgia source copies")
        for (source, sheet), data in appearances.items():
            for code, pointer in match_copy(original, data, source, sheet):
                records[code].setdefault("copies", []).append(pointer)


def extract(pages, files):
    with localcontext() as ctx:
        ctx.prec = 64
        records = register(pages[REGISTER]["body"])
        tables = {REGISTER: dict(sheet=1, rows=len(records), footer=dict(row=7267),
                                 columns=dict(name="A", county="B", type="D", latitude="E", longitude="F",
                                              permit="G", status="H"))}
        for source in files:
            rows, tables[source] = report(source, pages[source]["body"])
            require(not rows.keys() & records.keys(), "duplicate Georgia source reference")
            records.update(rows)
        sources(pages, records)
        return records, tables
