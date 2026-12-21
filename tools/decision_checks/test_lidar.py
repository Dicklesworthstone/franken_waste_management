"""Synthetic inventory, masks, unit conversions and release controls for repeat lidar."""
from argparse import Namespace
from contextlib import closing
from importlib.util import find_spec
from pathlib import Path
import sqlite3
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lidar
from lidar import canonical, digest, opr, payload

CUT = "2026-12-20T00:00:00Z"


def unit(year, **updates):
    base = dict.fromkeys(lidar.FIELDS[1:])
    base.update(project=str(year), project_id=year, workunit_id=3, collect_start=f"{year}-01-01",
                collect_end=f"{year}-02-01", p_method="linear-mode lidar", dem_gsd_meters=1.0,
                horiz_crs="6348", vert_crs="5703", geoid="GEOID18", sourcedem_category="Meets",
                sourcedem_link="link", sourcedem_pub_date=f"{year}-06-01")
    return dict(base, **updates)


def fixture():
    row = dict(source="hh", kinds=["test_landfill"], name="Test", state="ME", city="", point=[-68, 45],
               year=2023, annual_t="90", annual_status="reported", annual_citations=[["a", 1]], links=[])
    inv = dict(scope="rcra", isolated=False, records=[
        dict(row, id="hh:11", reporter="11"), dict(row, id="hh:2", reporter="2", annual_t="90.00"),
        dict(row, id="hh:5", reporter="5", point=None, annual_t="100"),
        dict(row, id="hh:3", reporter="3", annual_status="missing", annual_t=None),
        dict(row, id="hh:6", reporter="6", year=2022),
        dict(row, id="tt:7", reporter="7", source="tt"),
        dict(row, id="other:1", source="other", kinds=["transfer"])])
    catalog = dict(hits=[["a", "b"]], units={"a": unit(2010), "b": unit(2012)}, captured_at=CUT,
                   sha256="1"*64, national_pin="3"*64, url=lidar.WESM)
    return inv, catalog


class Inventory(unittest.TestCase):
    def test_no_filter_before_ranking_no_id_merge(self):
        inv, cat = fixture()
        rows = lidar.records(inv, cat)
        self.assertEqual(len(rows), 6)
        self.assertEqual([(k, rows[k]["rank"]) for k in ("hh:5", "hh:2", "hh:11")],
                         [("hh:5", 1), ("hh:2", 2), ("hh:11", 3)])
        self.assertEqual(rows["hh:11"]["repeat_rank"], 2)
        self.assertEqual(rows["hh:5"]["repeat"], [])
        self.assertEqual(rows["hh:2"]["aligned"], [["a", "b"]])
        groups = lidar.cohorts(rows)
        self.assertEqual(groups["all"]["repeat"], 5)
        self.assertEqual(groups["top"]["records"], 3)
        self.assertEqual(groups["repeat_top"]["records"], 2)
        self.assertEqual(set(groups["states"]), set(lidar.STATES))

    def test_invalid_matches_and_early_work_units(self):
        inv, cat = fixture()
        for hits in ([], [["a", "b", "b"]], [["a"]], [["b", "a"]], [["a", "z"]]):
            with self.subTest(hits=hits), self.assertRaises(payload.Refusal):
                lidar.records(inv, dict(cat, hits=hits))
        for u in (unit(2027), unit(2012, p_method="Ifsar"), unit(2012, collect_end="2011-01-02")):
            with self.assertRaises(payload.Refusal):
                lidar.records(inv, dict(cat, units={"a": unit(2010), "b": u}))

    def test_disjoint_projects_outer_dates_and_order(self):
        units = {"a": unit(2016), "b": unit(2022, collect_end="2022-01-01"), "c": unit(2024)}
        r = lidar.classify(["c", "b", "a"], units)
        self.assertEqual(r["short"], [["a", "b"], ["b", "c"]])
        self.assertEqual(lidar.preferred(r, units), ["b", "c"])
        self.assertTrue(lidar.within_six("2016-02-29", "2022-02-28"))
        self.assertFalse(lidar.within_six("2016-02-29", "2022-03-01"))
        self.assertEqual(lidar.span(["a", "b"], units), [2161, 2192])
        for update in (dict(collect_start="2016-02-01"), dict(project="2016"), dict(project_id=2016)):
            self.assertFalse(lidar.classify(["a", "b"], dict(units, b=unit(2017, **update)))["repeat"])

    def test_all_reasons_and_priority_of_six_year_span(self):
        u = dict(a=unit(2014), b=unit(2016), c=unit(2025))
        self.assertEqual(lidar.preferred(lidar.classify(list(u), u), u), ["a", "b"])
        bad = unit(2025, horiz_crs="26919", geoid=None, vert_crs="6360", sourcedem_link=None, dem_gsd_meters=3)
        r = lidar.classify(["a", "c"], dict(u, c=bad))
        self.assertEqual(len(r["rejected"][0]["reasons"]), 5)
        self.assertFalse(r["aligned"])
        with self.assertRaises(payload.Refusal):
            lidar.choose({"row": r}, u, ["row"])
        with self.assertRaises(payload.Refusal):
            lidar.choose({"row": r}, u, ["row", "row"])

    @unittest.skipUnless(find_spec("shapely") and find_spec("pyproj"), "needs the geospatial environment")
    def test_geopackage_holes_boundaries_disconnected_components_and_radar(self):
        import shapely
        outer = shapely.box(-75, 40, -67, 46)
        hole = shapely.box(-72, 42, -70, 44)
        shape = shapely.MultiPolygon([outer.difference(hole), shapely.box(-65, 40, -63, 41)])
        packed = b"GP\x00\x03"+struct.pack("<i4d", 4269, -75, -63, 40, 46)+shapely.to_wkb(shape)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/"tiny.gpkg"
            with closing(sqlite3.connect(path)) as db:
                db.execute("CREATE TABLE gpkg_geometry_columns(table_name, column_name, geometry_type_name, srs_id)")
                db.execute("INSERT INTO gpkg_geometry_columns VALUES ('WESM','geometry','MULTIPOLYGON',4269)")
                db.execute("""CREATE TABLE WESM(
                    fid INTEGER PRIMARY KEY, geometry BLOB, workunit, workunit_id, project, project_id,
                    collect_start, collect_end, ql, p_method, dem_gsd_meters, horiz_crs, vert_crs, geoid,
                    sourcedem_category, sourcedem_pub_date, sourcedem_link, lpc_category, lpc_pub_date, metadata_link
                )""")
                for i, method in enumerate(("Ifsar", "linear-mode lidar")):
                    db.execute("""INSERT INTO WESM(fid, geometry, workunit, p_method, project_id, horiz_crs)
                                  VALUES(?, ?, ?, ?, 15, '6348')""", (i, packed, str(i), method))
                db.commit()
            result = lidar.intersect(path, [(-74, 43), (-71, 43), (-75, 43), (-64, 40.5), (-60, 43)])
            self.assertEqual(result["hits"], [["1"], [], [], ["1"], []])
            self.assertEqual(result["methods"], {"Ifsar": 1, "linear-mode lidar": 1})
            self.assertEqual(result["units"]["1"]["project_id"], 15)
            self.assertEqual(result["units"]["1"]["horiz_crs"], "6348")
            with self.assertRaises(payload.Refusal):
                lidar.checked_file(path, "0"*64)


class Surface(unittest.TestCase):
    def test_support_closure_rim_and_missing(self):
        a, b = [None]*10000, [None]*10000
        a[0], b[0] = 0, -120
        a[5050], b[5050] = -20, 180
        a[5051], b[5051] = 220, 120
        a[5149], b[5150] = 8000, 9000
        result = lidar.account([a, b], 200)
        self.assertEqual(result, dict(width_m=200, cells=400, earlier=3, later=3, valid=2,
                                     mean_mm=50, median_mm=50, rise_m3=20, fall_m3=10, net_m3=10,
                                     min_mm=-100, max_mm=200, rim_median_mm=-120, rim_cells=1))
        self.assertEqual(lidar.account([a, b], 1000)["net_m3"], -2)
        self.assertIsNone(lidar.account([a, [None]*10000], 1000)["net_m3"])
        self.assertEqual(lidar.account([a, a], 1000)["net_m3"], 0)

    def test_each_nested_square_equals_direct_sum(self):
        a = [None if i%23 == 0 else i for i in range(10000)]
        b = [None if i%3 == 0 else 967-i for i in range(10000)]
        series = lidar.sensitivity([a, b])
        self.assertEqual(len(series), 41)
        for width, entry in zip(range(200, 1001, 20), series, strict=True):
            expected = lidar.account([a, b], width)
            self.assertEqual(entry, {k: expected[k] for k in ("width_m", "valid", "net_m3")})

    def test_no_holes_replaced_no_partial_grid(self):
        for data, w in (([[0], [1]], 200), ([[0]*10000], 1000), ([[0]*10000]*2, 210)):
            with self.assertRaises(payload.Refusal):
                lidar.account(data, w)
        series = lidar.sensitivity([[None]*10000]*2)
        self.assertTrue(all(r["net_m3"] is None and r["valid"] == 0 for r in series))

    def test_systematic_bias_lives_on_area_outward_elapsed_bounds(self):
        raw = dict(net_m3=-40, valid=10)
        curves = {"8": [0, .1, .3, .5]}
        result = lidar.scenario(raw, [180, 366], curves, 8, 5, 20)
        self.assertEqual(result["years"], [0, 1.5])
        self.assertEqual(result["adjusted_m3"], [-90, 110])
        self.assertEqual(raw, dict(net_m3=-40, valid=10))
        self.assertIsNone(lidar.scenario({"valid": 0}, [1, 20], curves, 8, 5, 20))
        for days, bias in (([0, 10], 5), ([181, 180], 0), ([10, 2000], 1), ([1, 20], -1)):
            with self.assertRaises(payload.Refusal):
                lidar.scenario(raw, days, curves, 8, bias, 20)

    def test_cutoff_binding_and_capacity_refusal(self):
        inv, cat = fixture()
        cp = digest(canonical(cat))
        manifest = dict(catalog_pin=cp, files={})
        d = dict(format=lidar.FORMAT, catalog=cat, catalog_pin=cp, national_pin=cat["national_pin"],
                 manifest=manifest, receipt=digest(canonical(manifest)), solver=lidar.landfill.SIM,
                 known_from=CUT, records=lidar.records(inv, cat), **lidar.CLAIMS)
        for bad in (dict(d, consumption_claim=True), dict(d, receipt=cp),
                    dict(d, catalog=dict(cat, captured_at="2026-12-21T00:00:00Z"))):
            with self.assertRaises(payload.Refusal):
                lidar.available(bad, CUT)
        for cut, key, code in (("2026-01-01T00:00:00Z", "hh:2", 253), (CUT, "unknown", 253), (CUT, "hh:2", 909)):
            with self.assertRaises(payload.Refusal) as err:
                lidar.inspect(d, Namespace(as_of=cut, id=key, remaining_capacity=True, pin=cp, study="study.json",
                                           tau=8, width=480, bias_cm=5, settlement_cm=8))
            self.assertEqual(err.exception.code, code)
            self.assertTrue(err.exception.remedy)
            if code == 909:
                self.assertEqual(err.exception.status, 3)
                self.assertEqual(err.exception.argv, ("python3", "-I", "-B", "tools/decision_checks/lidar.py",
                                 "inspect", "--study", "study.json", "--pin", cp, "--as-of", cut, "--id", key,
                                 "--width", "480", "--tau", "8", "--bias-cm", "5", "--settlement-cm", "8"))


if __name__ == "__main__":
    unittest.main()
