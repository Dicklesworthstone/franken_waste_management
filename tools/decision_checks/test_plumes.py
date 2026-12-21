"""Synthetic geometry, evidence binding and refusal tests for EMIT V002."""
from argparse import Namespace
from contextlib import redirect_stdout
from importlib.util import find_spec
from io import StringIO
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plumes as p
from plumes import canonical, digest, emit, payload

STAMP = "2023-01-02T00:20:00Z"
FIRST = "EMIT_L2B_CH4ENH_V002_20230102T002000_2300116_007"
SECOND = "EMIT_L2B_CH4ENH_V002_20230102T002012_2300116_008"
GEO = all(find_spec(k) for k in ("shapely", "pyproj", "numpy"))


def extent(points):
    vertices = [dict(Longitude=x, Latitude=y) for x, y in points]
    shape = dict(Boundary=dict(Points=vertices))
    return dict(SpatialExtent=dict(HorizontalSpatialDomain=dict(Geometry=dict(GPolygons=[shape]))))


class Source(unittest.TestCase):
    def test_scene_list_parts_are_multivalued_and_never_evaluated(self):
        expected = [v.replace("_V002_", "_002_") for v in (FIRST, SECOND)]
        self.assertEqual(p.references([f"['{FIRST}'", f" '{SECOND}']"]), expected)
        self.assertEqual(p.references([f"['{FIRST}']"]), expected[:1])
        for v in ([], ["[]"], [f"['{FIRST}'"], [f"['{FIRST}', '{FIRST}']"], ["[function()]"],
                  [f"['{FIRST}']".replace("V002", "V001")], [f"['{FIRST}']\n"]):
            with self.subTest(v=v), self.assertRaises(payload.Refusal):
                p.references(v)

    def test_orbits_count_once_and_a_nearby_scene_need_not_contain_the_point(self):
        scenes = {"a": dict(orbit="12"), "b": dict(orbit="12"), "c": dict(orbit="13")}
        plumes = {"2": dict(orbit="12", start="2", scenes=["a", "b"]),
                  "3": dict(orbit="13", start="3", scenes=["d"])}
        sample = dict(scenes=["a", "c", "b"], near={"3": 1000000, "2": 499999})
        report = p.comparison(sample, scenes, plumes, 1000)
        self.assertEqual(report, dict(scenes=3, orbits=2, nearby=["2", "3"], nearby_orbits=2,
                                      shared_scenes=["2"], shared_orbits=1))
        self.assertEqual(p.comparison(sample, scenes, plumes, 500)["nearby"], ["2"])
        self.assertEqual(p.comparison(sample, scenes, plumes, 250)["nearby"], [])
        self.assertIsNone(p.comparison(None, scenes, plumes, 1000))
        with self.assertRaises(payload.Refusal):
            p.comparison(sample, scenes, plumes, 999)

    def test_distinct_sets_direct_links_and_unlocated_endpoints(self):
        rows = {k: {} for k in "abcd"}
        def edges(k, adjacent):
            return dict(id=k, links=[dict(to=a, via=["ghgrp"], meters=30) for a in adjacent])
        data = dict(records=[edges("a", "b"), edges("b", "ac"), edges("c", "bd"), edges("d", "c")])
        p.links(rows, data)
        self.assertEqual(p.location_tests(rows, {"a": {"1"}, "b": {"2"}, "c": set()}),
                         dict(pairs=3, located=2, differ=2, switch=1, ghgrp=2, ghgrp_differ=2, ghgrp_switch=1))
        data["records"][-1]["links"] = []
        with self.assertRaises(payload.Refusal):
            p.links(rows, data)

    def test_primary_threshold_and_duplicate_points(self):
        rows = {"a": dict(grid=0, links=[]), "b": dict(grid=0, links=[]), "c": dict(grid=None, links=[])}
        samples = [dict(near={"1": 1000000, "2": 1000001}, scenes=["b"])]
        plumes = {"1": dict(candidates={"a": 1000000, "b": 1000000}, scenes=["b"], orbit="x"),
                  "2": dict(candidates={"a": 1000001, "b": 1000001}, scenes=["c"], orbit="y")}
        report = p.sensitivity(rows, samples, plumes)
        self.assertEqual(report["500"]["records"], 0)
        primary = report["1000"]
        self.assertEqual([primary[k] for k in ("points", "records", "complexes", "multiple", "links", "shared", "repeat")],
                         [1, 2, 1, 1, 2, 2, 0])
        self.assertEqual(report["2000"]["repeat"], 2)
        plumes["2"]["candidates"].pop("a")
        with self.assertRaises(payload.Refusal):
            p.sensitivity(rows, samples, plumes)

    def test_terrain_context_preserves_record_and_grid(self):
        d = dict(national_pin="1"*64, records={"a": dict(grid=0, point=[-73, 42])},
                 samples=[dict(near={"1": 0})])
        t = dict(national_pin=d["national_pin"], records=d["records"], patches=[{"valid": 0}])
        self.assertEqual(p.backdrop(d, t), {"0": {"valid": 0}})
        with self.assertRaises(payload.Refusal):
            p.backdrop(d, dict(t, records={"a": dict(grid=0, point=[-74, 42])}))
        with self.assertRaises(payload.Refusal):
            p.backdrop(d, dict(t, national_pin="2"*64))


@unittest.skipUnless(GEO, "Install the geospatial packages in docs/landfill-plumes.md")
class Geometry(unittest.TestCase):
    def test_wrap_near_dateline_does_not_cover_mainland(self):
        coordinates = [(179.3, 51), (-179.5, 51), (-179.5, 52), (179.3, 52), (179.3, 51)]
        shape, ring, wraps = p.footprint(extent(coordinates))
        self.assertTrue(wraps)
        self.assertEqual(ring[1], [-179.5, 51])
        self.assertAlmostEqual(shape.area, 1.2)
        points = p.Locations([(179.5, 51.5), (-179.6, 51.5), (-110, 51.5), (179.3, 51.5)])
        self.assertEqual(points.search(shape, "contains"), [0, 1])
        with self.assertRaises(payload.Refusal):
            p.Locations([(0, 10)])

    def test_refuses_bow_ties_unclosed_rings_and_unknown_holes(self):
        for points in ([(0, 0), (1, 0), (0, 1), (1, 1), (0, 0)],
                       [(0, 0), (1, 0), (0, 1), (0, .02)], [(0, 0), (1, 0), (0, 91), (0, 0)]):
            with self.assertRaises(payload.Refusal):
                p.footprint(extent(points))
        item = extent([(0, 0), (1, 0), (0, 1), (0, 0)])
        item["SpatialExtent"]["HorizontalSpatialDomain"]["Geometry"]["GPolygons"][0]["ExclusiveZone"] = {}
        with self.assertRaises(payload.Refusal):
            p.footprint(item)

    def test_orthogonal_projection_uses_segments_and_outward_rounding(self):
        # A box starts exactly one kilometre to the east in the local azimuthal plane.
        import pyproj
        import math
        points = p.Locations([(-80, 37), (-80, 38)])
        geod = pyproj.Geod(ellps="WGS84")
        for metres in (249.9995, 500.0001, 999.9999, 1999.9991, 4999.9992, 5000.0002):
            ring = [geod.fwd(-80, 37, math.degrees(math.atan2(x, y)), math.hypot(x, y))[:2]
                    for x, y in ((metres, -200), (metres+10, -200), (metres+10, 200), (metres, 200), (metres, -200))]
            shape, vertices, _ = p.footprint(extent(ring))
            self.assertEqual(list(points.nearby(shape, vertices)),
                             [(0, math.ceil(metres*1000))] if metres < 5000 else [])
        shape, vertices, _ = p.footprint(extent([(-81, 36), (-79, 36), (-80, 37.5), (-81, 36)]))
        self.assertEqual(list(points.nearby(shape, vertices)), [(0, 0)])

    def test_previous_orbit_day_only_around_midnight(self):
        attrs = dict(ORBIT="2300116", SCENE="7", SOLAR_AZIMUTH="12", SOLAR_ZENITH="43",
                     Identifier_product_doi="10.5067/EMIT/EMITL2BCH4ENH.002")
        item = dict(GranuleUR=FIRST.replace("_V002_", "_002_"),
                    AdditionalAttributes=[dict(Name=k, Values=[v]) for k, v in attrs.items()],
                    Platforms=[dict(ShortName="ISS", Instruments=[dict(ShortName="EMIT Imaging Spectrometer")])],
                    DataGranule=dict(DayNightFlag="Day"), CloudCover=0,
                    TemporalExtent=dict(RangeDateTime=dict(BeginningDateTime=STAMP, EndingDateTime=STAMP)),
                    **extent([(-75, 40), (-74, 39), (-74, 40), (-75, 40)]))
        row = dict(umm=item, meta={"concept-id": "G1-LPCLOUD", "revision-id": 1, "revision-date": STAMP})
        self.assertEqual(p.observation("ENH", 1, row)[0]["orbit"], "2300116")
        item["GranuleUR"] = item["GranuleUR"].replace("002000", "142000")
        item["TemporalExtent"]["RangeDateTime"] = dict.fromkeys(("BeginningDateTime", "EndingDateTime"),
                                                               "2023-01-02T14:20:00Z")
        with self.assertRaises(payload.Refusal):
            p.observation("ENH", 1, row)


class Claims(unittest.TestCase):
    def setUp(self):
        catalog = dict(pages=[dict(received=STAMP)])
        cp = digest(canonical(catalog))
        bp = digest(canonical(dict(format="fwaste-emit-preview-v1", cmr_pin=cp, files={})))
        self.data = dict(format=p.FORMAT, cmr_pin=cp, catalog=catalog, known_from=STAMP, receipt=bp, plumes={},
                         records={"hh:1": dict(grid=None)}, samples=[], scenes={}, methane_pin="e"*64,
                         national_pin="a"*64, annual_interval=None, rate_kg_h=None, **p.CLAIMS)
        self.args = Namespace(id="hh:1", as_of=STAMP, study=Path("test study.json"), pin=digest(canonical(self.data)),
                              radius=500, plume=None, as_annual=False, add_to_model=False, original_rows=None)

    def test_refusals_and_inspectable_next_actions(self):
        for field, code in (("as_annual", 908), ("add_to_model", 130)):
            setattr(self.args, field, True)
            out = StringIO()
            with redirect_stdout(out):
                status = payload.run(lambda: p.inspect(self.data, self.args))
            env = emit.debris.decode_json(out.getvalue(), "test refusal")
            self.assertEqual(status, 3)
            self.assertEqual(env["refusals"][0]["code"], f"FWASTE-REF-{code}")
            action, = env["next_actions"]
            self.assertEqual(action["kind"], "cmd")
            self.assertEqual(action["argv"], ["python3", "-I", "-B", "tools/decision_checks/plumes.py", "inspect",
                                               "--study", "test study.json", "--pin", self.args.pin,
                                               "--as-of", STAMP, "--id", "hh:1", "--radius", "500"])
            setattr(self.args, field, False)
        self.assertIsNone(p.inspect(self.data, self.args)["screen"])

    def test_repinning_a_preview_captured_before_its_catalog_fails(self):
        files = {"first": dict(received="2023-01-02T00:19:59Z"), "second": dict(received=STAMP)}
        self.data["plumes"] = {key: dict(name=key, preview=f) for key, f in files.items()}
        self.data["receipt"] = digest(canonical(dict(format="fwaste-emit-preview-v1",
                                                     cmr_pin=self.data["cmr_pin"], files=files)))
        with self.assertRaises(payload.Refusal):
            p.available(self.data, STAMP)

    def test_wrong_dates_invented_rates_and_claims_never_admitted(self):
        for patch in (dict(receipt="0"*64), dict(rate_kg_h=0), dict(annual_interval=[0, 10]), dict(attributed=True),
                      dict(annualized=True), dict(export_authorized=True), dict(decision_grade=True)):
            with self.assertRaises(payload.Refusal):
                p.available(dict(self.data, **patch), STAMP)
        with self.assertRaises(payload.Refusal) as err:
            p.available(self.data, "2023-01-01T00:00:00Z")
        self.assertEqual((err.exception.code, err.exception.status), (253, 5))


if __name__ == "__main__":
    unittest.main()
