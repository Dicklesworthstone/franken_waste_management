"""Small constructed HPD records and hydraulic checks. The live archive has a separate replay."""
import copy
import csv
from datetime import date
import gzip
import io
import math
from pathlib import Path
import sys
import tarfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch import assets, cell, payload
import hourly
import hourly_model as model
import hourly_timing as timing
import hpd

A, B = "USC00000001", "USC00000002"


def row(day, station=A):
    return [station, "One, TX US", "0", "0", "40", day]+["0", " ", " ", "H", "C"]*24+["0", " ", " ", " ", "C"]


def raw_csv(rows):
    output = io.StringIO(newline="")
    csv.writer(output, quoting=csv.QUOTE_ALL, lineterminator="\n").writerows(rows)
    return output.getvalue().encode("ascii")


def gauge(point, *, offset=-6, status="complete"):
    return dict(inventory_point=point, offset=offset, years={y: dict(status=status, point=point,
                wet=[[0, 100]], rows=len(hpd.DATES[y]), first_row=2, last_row=len(hpd.DATES[y])+1,
                total=100) for y in hpd.YEARS})


def small():
    records = {k: dict(point=[x, 0], cell=dict(cell_m2=20000, upslope_m2=40000))
               for k, x in zip("abc", (0., .04, -.08))}
    groups = {"a": dict(members=list("abc"), radial_m=[assets.meters([0., 0], r["point"]) for r in records.values()])}
    catalog = {B: gauge([.04, 0]), A: gauge([0., 0])}
    links, support, summary = hpd.match(records, groups, catalog)
    return dict(records=records, groups=groups, links=links, support=support, catalog=catalog, summary=summary,
                response=dict(coefficients=cell.weather.COEFF))


class Records(unittest.TestCase):
    def test_inventory_station_time_and_duplicate(self):
        fields = [A, "5.1250", "179.8750", "10", "AS", "Place, AS", "", "15", "-11"]+[""]*6
        one = hpd.inventory(gzip.compress(raw_csv([hpd.INVENTORY, fields])))
        self.assertEqual(one[A]["inventory_point"], [179.875, 5.125])
        self.assertEqual(one[A]["offset"], -11)
        for items in ([hpd.INVENTORY, fields, fields], [hpd.INVENTORY, fields[:-1]], [hpd.INVENTORY[:-1], fields]):
            with self.assertRaises(payload.Refusal):
                hpd.inventory(gzip.compress(raw_csv(items)))

    def test_leap_day_and_last_bucket_go_to_the_right_date(self):
        rows = [row(d) for d in hpd.DATES["2024"]]
        rows[59][6] = rows[59][126] = "11"
        rows[-1][121] = rows[-1][126] = "2"
        years = hpd.station(A, raw_csv([hpd.HEADER, row("2023-12-31"), *rows]))
        result = years["2024"]
        self.assertEqual(result["wet"], [[59*24, 11], [8783, 2]])
        self.assertEqual((result["first_row"], result["last_row"], result["total"]), (3, 368, 13))
        self.assertEqual(years["2025"]["status"], "absent")
        daily, hourly_mm = model.climate(result, "2024")
        self.assertEqual([daily[59], daily[-1]], [11, 2])
        self.assertAlmostEqual(hourly_mm[-1], .508)
        self.assertEqual(sum(n > 0 for n in hourly_mm), 2)
        self.assertEqual(len(hourly_mm), 8784)

    def test_incomplete_calendar_duplicate_move_or_foreign_station(self):
        days = [row(d) for d in hpd.DATES["2025"]]
        for records in (days[1:], days+[days[-1]], [days[1], days[0], *days[2:]], [days[0]]+days[:-1]):
            self.assertEqual(hpd.annual("2025", list(enumerate(records, 2)))["status"], "calendar")
        days[15][2] = ".00001"
        self.assertEqual(hpd.annual("2025", list(enumerate(days, 2)))["status"], "moved")
        for records in ([hpd.HEADER, row("2025-04-01", B)], [hpd.HEADER[:-1], days[0]], [hpd.HEADER, days[0][:-1]]):
            with self.assertRaises(payload.Refusal):
                hpd.station(A, raw_csv(records))

    def test_never_dry_fill_a_gap_or_ignore_an_uncertain_sum(self):
        records = [row(d) for d in hpd.DATES["2025"]]
        for day, (field, val, expected) in enumerate(((6, "-9999", "missing"), (7, "g", "flag"),
                 (8, "O", "flag"), (9, " ", "source"), (10, " ", "source"), (126, "1", "sum"),
                 (128, "P", "partial"), (130, " ", "partial"))):
            records[day][field] = val
            self.assertEqual(hpd.values(records[day]), expected)
        result = hpd.annual("2025", list(enumerate(records, 2)))
        self.assertEqual(result["status"], "missing")
        self.assertNotIn("wet", result)
        self.assertEqual(result["first_bad_row"], 2)
        self.assertEqual(sum(result["failed_days"].values()), 8)
        for invalid in ("-1", "", "1.0", "9999", " 2"):
            records[0][6] = invalid
            with self.assertRaises(payload.Refusal):
                hpd.values(records[0])

    def test_sparse_hours_are_not_arbitrary_indices_or_bools(self):
        good = gauge([0,0])["years"]["2025"]
        hourly.verify_calendar(good, "2025", True)
        for wet in ([[0, 100], [0, 1]], [[8760, 100]], [[-1, 100]], [[True, 100]], [[1, True]], [[10, 50]], []):
            with self.assertRaises(payload.Refusal):
                hourly.verify_calendar(dict(good, wet=wet), "2025", True)
        with self.assertRaises(payload.Refusal):
            hourly.verify_calendar(good, "2025", False)

    def test_tar_links_and_unexpected_locations_are_refused_before_extraction(self):
        for name, kind in (("../"+A+".csv", tarfile.REGTYPE), (A+".csv", tarfile.SYMTYPE),
                           (A+".csv", tarfile.LNKTYPE), (B+".csv", tarfile.REGTYPE)):
            buffer = io.BytesIO()
            with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
                info = tarfile.TarInfo(name)
                info.type, info.size = kind, 1
                tar.addfile(info, io.BytesIO(b"x"))
            with self.assertRaises(payload.Refusal):
                hpd.members(buffer.getvalue(), {A: {}})


class Pairing(unittest.TestCase):
    def test_use_dated_coordinates_and_the_nearest_complete_station_with_id_tie(self):
        catalog = {B: gauge([-.1, 0]), A: gauge([.1, 0]), "far": gauge([0, .24]),
                   "invalid": gauge([0, 0], status="missing")}
        catalog[A]["inventory_point"] = [55, 55]
        picks = hpd.choose([0,0], catalog, "2024")
        self.assertEqual(picks["eligible"], [[A,11120], [B,11120]])
        self.assertEqual(picks["rejected"], [["invalid",0]])
        self.assertEqual(hpd.choose([0,0], {"edge": gauge([0, math.degrees(25000/6371008.8)])}, "2025")
                         ["eligible"], [["edge",25000]])

    def test_do_not_shop_for_an_offset_or_missing_gauge(self):
        data = small()
        self.assertEqual(data["summary"]["2025"]["shared"], 1)
        self.assertEqual(data["support"]["2025"]["a"], "complete")
        for reason in ("clock", "missing"):
            temp = copy.deepcopy(data)
            if reason == "clock":
                temp["catalog"][B]["offset"] = -5
            else:
                temp["records"]["b"]["point"] = [1., 0.]
            _, support, counts = hpd.match(temp["records"], temp["groups"], temp["catalog"])
            self.assertEqual(counts["2025"][reason], 1)
            self.assertEqual(support["2025"]["a"], reason)
            with self.assertRaises(payload.Refusal) as refusal:
                model.prepare(dict(temp, support=support), "a", "2025", 2, "none")
            self.assertEqual((refusal.exception.code, refusal.exception.status), (253, 5))

    def test_integer_calendar_earliest_tie_and_year_boundary(self):
        data = small()
        for s in data["catalog"].values():
            s["years"]["2025"].update(wet=[[24*3, 100], [24*7, 100]], total=200)
        _, _, _, p, wet = model.prepare(data, "a", "2025", 1, "none")
        self.assertEqual((wet,p["start"]), (1,1))
        for s in data["catalog"].values():
            s["years"]["2025"].update(wet=[[8759, 200]])
        _, _, _, p, wet = model.prepare(data, "a", "2025", 2, "outlet")
        self.assertEqual((wet,p["start"]), (362,361))
        for trucks, outage in ((True,"outlet"), (3,"none"), (1,"pump")):
            with self.assertRaises(payload.Refusal):
                model.prepare(data, "a", "2025", trucks, outage)

    def test_complete_pair_reconciles_hours_book_and_annual_balances(self):
        pair = model.compare(small(), "a", "2025", 1, "outlet", trace=True)
        for k in ("input", "input_kg"):
            self.assertAlmostEqual(pair["uniform"][k], pair["measured"][k])
        for label in ("measured","uniform"):
            r = pair[label]
            self.assertEqual(r["book"]["trips"], r["trips"])
            for hours, site in zip(r["hours"], r["operation"]["sites"], strict=True):
                self.assertEqual(len(hours), 8760)
                for k in ("deficit","treated","hauled","pumped"):
                    self.assertAlmostEqual(math.fsum(h[k] for h in hours), site[k])
                self.assertAlmostEqual(hours[-1]["tank"], site["tank"])
        self.assertGreater(pair["measured"]["hours"][0][0]["inlet"], pair["uniform"]["hours"][0][0]["inlet"])
        self.assertEqual(pair["change"]["trips"], pair["measured"]["trips"]-pair["uniform"]["trips"])


class Interval(unittest.TestCase):
    def test_strict_reversal_excludes_both_kinds_of_tie_and_tracks_feasibility_separately(self):
        def case(n):
            return dict(deficit_l=abs(n), feasible=n == 0)

        rows = [dict(uniform=[case(x),case(y)], measured=[case(a),case(b)]) for x,y,a,b in
                ((20,10,10,15), (0,10,15,0), (0,0,1,0), (1,2,0,0), (0,0,0,0))]
        counts = timing.summarize(rows)
        self.assertEqual(counts["starts"], 5)
        self.assertEqual(counts["reversals"], 2)
        self.assertEqual((counts["both_tied"], counts["only_uniform_tied"], counts["only_measured_tied"]), (1,1,1))
        self.assertEqual((counts["uniform_newly_fits"], counts["measured_newly_fits"]), (0,2))
        self.assertEqual((counts["uniform_only_fits"], counts["measured_only_fits"]), (2,3))

    def test_wet_day_matches_the_paired_model_and_a_late_start_is_refused(self):
        data = small()
        for when in (date(2023,12,31), date(2024,12,29), date(2025,1,1)):
            with self.assertRaises(payload.Refusal) as error:
                timing.experiment(data,"a","2024",when)
            self.assertEqual((error.exception.code,error.exception.status),(253,5))
        with self.assertRaises(payload.Refusal):
            timing.experiment(data,"a","2024",trace=True)
        first = timing.experiment(data,"a","2024",date(2024,1,1))
        row, = first["rows"]
        self.assertEqual(first["settings"]["start"], row["day"])
        for n in (1,2):
            expected = model.compare(data, "a", "2024", n, "outlet")
            for label in ("uniform","measured"):
                for field, value in row[label][n-1].items():
                    self.assertEqual(value, expected[label][field])
        last = timing.experiment(data,"a","2024",date(2024,12,28),trace=True)
        self.assertEqual(last["rows"][0]["day"],362)
        for label in ("uniform","measured"):
            for result in last["rows"][0][label]:
                self.assertEqual(result["trips"], result["book"]["trips"])
                rows = result["operation"]["sites"][0]["rows"]
                self.assertEqual([r["day"] for r in rows if r["outage"] == "outlet"],list(range(362,366)))
