"""Synthetic cells for Georgia report dialects, evidence sets and map sensitivity."""
from datetime import date
from decimal import Decimal as D
import io
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from xml.sax.saxutils import escape
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import georgia as app
from georgia import payload, tables as g


def workbook(rows):
    # A minimal worksheet for the real XML reader. No state records in these cells.
    buf = io.BytesIO()
    xml = '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
    for n, fields in rows:
        cells = [f'<c r="{col}{n}" t="inlineStr"><is><t>{escape(v)}</t></is></c>' for col, v in fields.items()]
        xml += f'<row r="{n}">' + "".join(cells) + '</row>'
    with zipfile.ZipFile(buf, "w") as book:
        book.writestr("xl/worksheets/sheet1.xml", xml + "</sheetData></worksheet>")
    return buf.getvalue()


def amounts(q1="1", q2="2", q3="3", q4="4", total="10"):
    return {k: g.number(v) for k, v in zip((*g.QUARTERS, "total"), (q1, q2, q3, q4, total), strict=True)}


def cap(n, permit="07-X", net="9", stamp="2024"):
    return g.report_row("capacity", 2024, 1, n,
                        dict(permit=permit, name="Synthetic", gross="10", net=net, cover="10", year=stamp,
                             daily="0", annual="1", rate="1", years="8", fill="45657", days="330"))


class GeorgiaRows(unittest.TestCase):
    def test_quarter_skip_and_numeric_decoy_in_2019(self):
        head = dict(A="County", B="Name", C="Permit", D="Status", E="Description", K="Reporting Year",
                    L="Q1", M="Q2", N="Q3", P="Q4", Q="Tons Disposed", R="Tons Recycled")
        line = dict(A="Alpha", B="One", C="09X", K="2019", L="1", M="2", N="3", O="900", P="4", Q="10", R="150")
        rows, sheet = g.report("ga-tons-2019", workbook([(1, head), (2, line), (93, dict(S="control"))]))
        self.assertEqual(sheet["columns"]["q4"], "P")
        self.assertEqual(sheet["footer"], dict(row=93, totals={}))
        self.assertEqual(rows["t:2019:2"]["reconciled"], "10")
        self.assertEqual(rows["t:2019:2"]["values"]["recycled"], "150")
        for change in [dict(P="Other", O="Q4"), dict(M="Q1", L="Q2"), dict(R="Total"), dict(A="Status")]:
            with self.assertRaises(payload.Refusal):
                g.report("ga-tons-2019", workbook([(1, dict(head, **change)), (2, line), (93, dict(S="control"))]))

    def test_2018_replay_controls_and_year_from_file(self):
        head = dict(A="Permit", B="Facility", C="Facility Description", D="Remaining Capacity (yd3)",
                    E="Average Daily Tons", F="Net Volume per year", G="Rate of fill", H="Years remaining",
                    I="Estimated fill date", J="Operating days per year")
        entries = [(1, head), (2, dict(A="X", B="Alpha", D="1.1")), (3, dict(A="Y", B="Beta", D="2.2"))]
        rows, meta = g.report("ga-cap-2018", workbook(entries+[(109, dict(D="3.3"))]))
        self.assertEqual((len(rows), meta["rows"], rows["c:2018:2"]["year_check"]), (2, 2, "source file"))
        for tail in ([], [(109, dict(D="2.3"))], [(109, dict(B="Site", D="3.3"))]):
            with self.assertRaises(payload.Refusal):
                g.report("ga-cap-2018", workbook(entries+tail))

    def test_all_reviewed_layouts_have_distinct_columns(self):
        for kind, first in (("tonnage", 2003), ("capacity", 2013)):
            for year in range(first, 2026):
                cols = g.layout(kind, year)
                self.assertEqual(len(cols), len(set(cols.values())))
                self.assertEqual("year" not in cols, year == 2018)
            for unreviewed in (first-1, 2026):
                with self.assertRaises(payload.Refusal):
                    g.layout(kind, unreviewed)

    def test_markers_and_zeros_stay_distinct(self):
        for v in ("", "NA", "n/a", "none rptd", "-", None):
            row = g.tonnage(amounts(q1=v, total="9"))
            self.assertEqual(row["check"], "incomplete")
            self.assertIsNone(row["reconciled"])
            self.assertIsNone(row["first_three"])
        self.assertEqual(g.tonnage(amounts(q1="0", total="9"))["reconciled"], "9")
        self.assertEqual(g.decimal(g.number("0.0000")), "0")
        for v in (False, 0, "nan", "Infinity", "-1", "1,000", "1E333", "missing"):
            with self.assertRaises(payload.Refusal):
                g.number(v)

    def test_decimal_threshold_and_aggregate_mask(self):
        self.assertEqual(g.tonnage(amounts(total="10.01"))["check"], "agrees")
        self.assertEqual(g.tonnage(amounts(total="9.99"))["check"], "agrees")
        self.assertEqual(g.tonnage(amounts(total="10.0100000001"))["check"], "conflict")
        rows = {}
        for n, values in enumerate([amounts(q1="1", total="11"), amounts(q1="2", total="10")]):
            rows[n] = dict(g.tonnage(values), values={k: g.decimal(v) for k, v in values.items()})
        g.amount_links(rows)
        self.assertTrue(all(r["reconciled"] is None for r in rows.values()))
        self.assertEqual(rows[0]["matches_to"], 1)
        self.assertEqual(rows[1]["matches_from"], 0)
        check = app.amount_check(list(rows.values()))
        self.assertEqual((check["agrees"], check["other_conflicts"]), (True, 2))
        self.assertEqual(rows[0]["values"]["total"], "11")

    def test_no_matches_when_nonunique_in_either_direction_or_missing(self):
        for values in ([amounts(total="11"), amounts(total="10"), amounts(total="10")],
                       [amounts(total="11"), amounts(total="11"), amounts(total="10")],
                       [amounts(total=None), amounts(q4=None)]):
            rows = {i: g.tonnage(v) for i, v in enumerate(values)}
            g.amount_links(rows)
            self.assertFalse(any("matches_to" in r or "matches_from" in r for r in rows.values()))
        self.assertIsNone(app.amount_check([])["agrees"])

    def test_capacity_same_number_is_not_enough(self):
        rows = dict(a=cap(2), b=cap(3, " 07 -x "), c=cap(4, "7-X"), d=cap(5, ""), e=cap(6, stamp="2023"))
        g.capacity_groups(rows)
        self.assertEqual([r["check"] for r in rows.values()], ["repeated", "repeated", "single", "no permit", "wrong year"])
        self.assertEqual(rows["a"]["group"], ["a", "b"])
        self.assertEqual(rows["a"]["cover_difference"], "0")
        rows["b"] = cap(3, net="8.999")
        g.capacity_groups(rows)
        self.assertEqual(rows["a"]["check"], "conflict")
        self.assertEqual(rows["b"]["cover_difference"], "0.001")
        self.assertNotIn("group", rows["d"])
        self.assertNotIn("group", rows["e"])
        self.assertEqual(app.histories(rows), {"07-X": ["a", "b", "e"], "7-X": ["c"]})
        self.assertNotEqual(g.key("007-02(L)"), g.key("007-02"))

    def test_date_limits_and_missing_unit(self):
        epoch = date(1899, 12, 30)
        self.assertEqual(g.fill_date(None, 2014), (None, "missing"))
        self.assertEqual(g.fill_date(D(2958465), 2014), (None, "extrapolation"))
        for year, why in [(2013, "before report"), (2200, "reported"), (2201, "extrapolation")]:
            stamp = date(year, 2, 1)
            self.assertEqual(g.fill_date(D((stamp-epoch).days), 2014)[1], why)
        for serial in [D(60), D(2958466), D("123.4")]:
            with self.assertRaises(payload.Refusal):
                g.fill_date(serial, 2014)
        row = g.report_row("capacity", 2025, 1, 2, dict(permit="P", name="A", year="2025", gross="5"))
        self.assertEqual(row["unit"], "unstated")

    def test_multiset_sheet_provenance_and_multiplicity(self):
        a, b = dict(permit="1", gross="1"), dict(permit="2", gross="2")
        primary = dict(alpha=a, beta=b, gamma=a)
        copy = [(2, b), (3, a), (4, a)]
        found = dict(g.match_copy(primary, copy, "another", 3))
        self.assertEqual([found[k]["row"] for k in primary], [3, 2, 4])
        for bad in (copy[:-1], copy+[(5, b)], [(2, b), (3, a), (4, b)]):
            with self.assertRaises(payload.Refusal):
                list(g.match_copy(primary, bad, "another", 3))

    def test_register_keeps_no_contact_or_street_and_masks_shift(self):
        cells = dict(A="Alpha", B="Beta", C="redact", D="SW- Transfer Station", E="90", F="0",
                     G="07", H="Operating", I="redact", J="redact", K="redact")
        for lat, lon, where in (("90", "0", "placeholder"), ("31", "", "missing"), ("36", "-84", "outside bounds")):
            r = g.register_row(2, dict(cells, E=lat, F=lon))
            self.assertNotIn("redact", repr(r))
            self.assertIsNone(r["point"])
            self.assertEqual(r["location"], where)
        shifted = dict(cells, L="redact", M="redact")
        self.assertIsNone(g.register_row(6464, shifted)["name"])
        for bad in (shifted, dict(cells, E="bad"), dict(cells, F="nan")):
            with self.assertRaises(payload.Refusal):
                g.register_row(2, bad)

    def test_register_decodes_line_breaks_once_before_trimming(self):
        cells = dict(A="_x000D_\nNorth_x000D_\nSite _x005F_x000D_", D="SW- Transfer Station")
        self.assertEqual(g.register_row(2, cells)["name"], "North\r\nSite _x000D_")

    def test_maps_counties_separately_from_labels_and_rows(self):
        def ring(x, w):
            return [[[x, 31], [x+w, 31], [x+w, 32], [x, 32], [x, 31]]]
        inv = dict(shapes=dict(GA=ring(-84, 2)), counties={
            k: dict(state="GA", rings=ring(x, 1), name=n+" County")
            for k, x, n in [("1", -84, "North"), ("2", -83, "South")]},
            records=[dict(id="p", state="GA", map_county="1", kinds=["a_landfill"])])
        epa = dict(records={"e": dict(state="GA", map_county="1", focus=["562212"])})
        sample = dict(A="One", B="North", D="SW- Inert Landfill", E="31.5", F="-82.5", H="Operating")
        rows = {str(i): g.register_row(i, sample) for i in (2, 3)}
        counties, s = app.coverage(rows, inv, epa)
        self.assertEqual((s["gaps"], s["landfill"]["remaining"], s["operating"]["additional"]), (1, 0, 1))
        self.assertEqual((s["operating"]["rows"], s["operating"]["coordinates"]), (2, 1))
        self.assertEqual(s["operating"]["agreed"]["additional"], 0)
        self.assertEqual(s["municipal"]["rows"], 0)
        self.assertEqual(counties["1"]["named"], counties["2"]["landfill"])
        self.assertEqual(rows["2"]["issues"], ["Point and named county disagree"])
        self.assertNotIn("landfill", inv["counties"]["2"])

    def test_cutoff_age_and_refusal_of_site_quantity(self):
        stamp = "2026-01-01T00:00:00Z"
        app.available(stamp, stamp, 0)
        app.available(stamp, "2026-01-02T00:00:00Z", 1)
        for code, status, action in [
                (253, 5, lambda: app.available(stamp, "2025-12-31T23:59:59Z")),
                (231, 4, lambda: app.available(stamp, "2026-01-02T00:00:01Z", 1)),
                (230, 3, lambda: app.card({"records": {"x": cap(2)}}, "x", point=True)),
                (253, 5, lambda: app.card({"records": {}}, "x"))]:
            with self.assertRaises(payload.Refusal) as caught:
                action()
            self.assertEqual((caught.exception.code, caught.exception.status), (code, status))
            self.assertTrue(caught.exception.remedy)

    def test_empty_identifier_never_joins_unkeyed_rows(self):
        rows = dict(records={"a": cap(2, ""), "b": cap(3, "07-X")})
        def find(**changes):
            options = dict(text="", permit=None, kind=None, year=None, county=None, mapped=None, position=None,
                           check=None, limit=10, cross_row=False)
            return app.search(rows, SimpleNamespace(**(options | changes)))
        self.assertEqual(find()["total"], 2)
        self.assertEqual(find(permit=" 07 - x ")["rows"][0]["id"], "b")
        self.assertEqual(find(year=0)["total"], 0)
        self.assertEqual(find(mapped="")["total"], 0)
        for blank in (dict(permit="   "), dict(permit=""), dict(county=" "), dict(text="!!!")):
            with self.assertRaises(payload.Refusal) as caught:
                find(**blank)
            self.assertEqual((caught.exception.code, caught.exception.status), (253, 5))

    def test_position_is_separate_from_permit_and_missing_status_is_not_conflict(self):
        fields = dict(A="A", D="SW- Inert Landfill", E="33", F="-83", H="Operating", G="07")
        rows = {}
        for n, change in enumerate([{}, dict(H="", G="07 "), dict(E="33.1", G="07"),
                                     dict(G="08"), dict(D="SW- Transfer Station"), dict(E="90", F="0")], 2):
            r = g.register_row(n, fields | change)
            rows[f"r:{n}"] = dict(r, map_county="1" if r["point"] else None)
        spots = app.positions(rows)
        self.assertNotIn("at", rows["r:6"])
        self.assertNotIn("at", rows["r:7"])
        point = spots["-83.000000,33.000000"]
        self.assertEqual(point["rows"], ["r:2", "r:3", "r:5"])
        self.assertEqual((point["statuses"], point["keys"], point["types"]), (1, 2, 1))
        self.assertNotEqual(point["rows"], app.histories(rows)["07"])
        rows["r:5"]["status"] = "Closed"
        counts = app.position_counts(app.positions(rows))
        self.assertEqual(counts, dict(distinct=2, shared=1, rows_at_shared=3, several_permits=1,
                                      several_statuses=1, several_types=0))

    def test_wrong_histories_positions_or_counts_refused_on_read(self):
        fields = dict(A="A", D="SW- Inert Landfill", E="33", F="-83", H="Operating", G="07")
        rows = {f"r:{n}": dict(g.register_row(n, fields), map_county="1") for n in (2, 3)}
        spots = app.positions(rows)
        data = dict(records=rows, groups=app.histories(rows), positions=spots,
                    summary=dict(positions=app.position_counts(spots)))
        app.check_links(data)
        for field in ("groups", "positions", "summary"):
            with self.assertRaises(payload.Refusal):
                app.check_links(data | {field: {}})
        rows["r:2"].pop("at")
        with self.assertRaises(payload.Refusal):
            app.check_links(data)


if __name__ == "__main__":
    unittest.main()
