"""Known answers for the site screen. All data here are deliberately synthetic."""
import math
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import storm_case as model
import storm_pairs
import storm_weather as w
from storm import payload, relief

PLAN = model.options({})
FLAT = dict(cell_m2=1000, upslope_m2=0)
COEFF = w.weather.COEFF


def run(rain, *, site=FLAT, temperatures=None, smooth=False, **opts):
    return model.solve(rain, temperatures, site, COEFF, model.options(opts), detail=True, even=smooth)


class Terrain(unittest.TestCase):
    def test_solver_result_hash_survives_a_move_but_binds_every_observation(self):
        storm = model.storm
        a, b = (Path(p).resolve() for p in ("first/source.json", "second/renamed.json"))
        result = dict(scene=str(a), scene_digest="a"*64, samples=[0, 1], no_claim=True)
        digest = storm.portable_result(result, a)
        self.assertEqual(digest, storm.portable_result(dict(result, scene=str(b)), b))
        for update in (dict(samples=[0, 0]), dict(no_claim=False), dict(scene_digest="b"*64)):
            self.assertNotEqual(digest, storm.portable_result(dict(result, **update), a))
        with self.assertRaises(payload.Refusal):
            storm.portable_result(result, b)

    def test_step_down_to_east_matches_exact_area_and_centered_offsets(self):
        grid = [64 - x for _ in range(65) for x in range(65)]
        catch = model.drainage(grid, PLAN)
        self.assertEqual(catch["cell_m2"], 81*625)
        self.assertEqual(catch["offsets_m2"], [9*i*625 for i in (27, 23, 31, 27, 27)])
        self.assertEqual(catch["interior_stops"], 0)

    def test_grid_rows_increase_southward_and_north_uses_the_smaller_row(self):
        # The first row is farthest north. On a southward incline every upstream column
        # ends at row 1. Translating north by four rows shortens the catchment by 100 m.
        grid = [64-y for y in range(65) for _ in range(65)]
        areas = model.drainage(grid, PLAN)["offsets_m2"]
        self.assertEqual(areas, [9*n*625 for n in (27, 27, 27, 23, 31)])
        self.assertEqual(areas[3], model.drainage(grid, dict(PLAN, north=4))["upslope_m2"])
        self.assertEqual(areas[4], model.drainage(grid, dict(PLAN, north=-4))["upslope_m2"])

    def test_bowl_rim_and_flat(self):
        bowl = [(y-32)**2+(x-32)**2 for y in range(65) for x in range(65)]
        catch = model.drainage(bowl, PLAN)
        self.assertEqual(catch["upslope_m2"], (63*63-81)*625)
        self.assertEqual(catch["interior_stops"], 1)
        flat = model.drainage([0]*4225, PLAN)
        self.assertEqual([flat["upslope_m2"], flat["interior_stops"]], [0, 81])

    def test_missing_samples_never_supply_a_volume(self):
        with self.assertRaises(payload.Refusal):
            model.drainage([0]*4224+[relief.VOID], PLAN)

    def test_temperature_and_gauge_selection_refuse_silent_fallbacks(self):
        row = dict(full=True, rain={"2025": [["US00", 5]]}, temp={})
        data = dict(records={"x": row}, stations={"US00": {"years": {"2025": {
            "rain": w.weather.pack([w.weather.TRACE]*365)}}}})
        for year, station, thermal in (("2024", None, False), ("2025", "US01", False), ("2025", "US00", True)):
            with self.assertRaises(payload.Refusal) as e:
                model.forcing(data, "x", year, station, thermal)
            self.assertEqual((e.exception.code, e.exception.status), (253, 5))
        self.assertEqual(model.forcing(data, "x", "2025", None, False)[1], [0]*365)


class CoordinateContrasts(unittest.TestCase):
    def test_perfectly_shared_calendar_is_ranked_without_point_order(self):
        a = dict(full=True, rain={"2024": [["Y", 3], ["X", 8]]})
        b = dict(full=True, rain={"2024": [["X", 4], ["Y", 10]]})
        for l, r in ((a, b), (b, a)):
            self.assertEqual(storm_pairs.joint(l, r, "2024"), ("ready", ["X", "Y"]))
        b["rain"]["2024"] = [["X", 3], ["Y", 8]]
        self.assertEqual(storm_pairs.joint(b, a, "2024"), ("ready", ["X", "Y"]))
        b["rain"]["2024"] = [["A", 3]]
        self.assertEqual(storm_pairs.joint(b, a, "2024"), ("disjoint", []))
        self.assertEqual(storm_pairs.joint(b, a, "2025"), ("rain", []))
        self.assertEqual(storm_pairs.joint(dict(b, full=False), a, "2025"), ("terrain", []))

    def test_both_switches_and_their_interaction_remain_visible(self):
        only = storm_pairs.contrast([[0, 3]])
        self.assertEqual(only, dict(delta=3, point_flip=True, gauge_flip=None, gauge=None, interaction=None))
        pair = storm_pairs.contrast([[0, 6], [12, 0]])
        self.assertEqual(pair, dict(delta=-3, point_flip=True, gauge_flip=True, gauge=3, interaction=-18))
        self.assertEqual(storm_pairs.contrast([[1, 4], [8, 11]]),
                         dict(delta=3, point_flip=False, gauge_flip=False, gauge=7, interaction=0))
        with self.assertRaises(payload.Refusal):
            storm_pairs.contrast([[0, 3], [1]])

    def test_controlled_gauge_change_does_not_move_an_interruption(self):
        def series(start):
            return w.weather.pack([900 if start <= day < start+3 else 0 for day in range(365)])
        r = dict(grid=0, full=True, rain={"2025": [["G1", 10], ["G2", 11]]}, point=[-83, 37])
        records = {"echo:1": dict(r, links=["tt:2"], source="echo"),
                   "tt:2": dict(r, links=["echo:1"], source="tt")}
        gauges = {key: dict(years={"2025": dict(rain=series(day))}) for key, day in [("G1", 5), ("G2", 100)]}
        patch = dict(heights=storm_pairs.base64.b64encode(bytes(8450)).decode())
        data = dict(records=records, patches=[patch], stations=gauges, response=dict(coefficients=COEFF))
        actual = storm_pairs.build(data, data, "1"*64)
        self.assertEqual(actual["counts"]["2024"]["reasons"], {"rain": 1})
        row, = actual["years"]["2025"]
        self.assertEqual(row["start"], 5)
        _, rain, _ = model.forcing(data, "tt:2", "2025", "G2", False)
        site = dict(cell_m2=50625, upslope_m2=0)
        seen = run(rain, site=site, start=5)["deficit"]
        self.assertEqual(row["values"][1], [seen, seen])
        self.assertNotEqual(seen, run(rain, site=site)["deficit"])
        self.assertFalse(row["point_flip"])
        records["tt:2"]["links"] = []
        with self.assertRaises(payload.Refusal):
            storm_pairs.build(data, data, "1"*64)


class Archive(unittest.TestCase):
    def test_clean_paired_extrema_and_hourly_flags(self):
        key = b"US123456789"
        rows = []
        for d in range(366):
            day = (w.date(2024, 1, 1) + w.timedelta(days=d)).strftime("%Y%m%d").encode()
            for field in (b"TMIN,-100,H,,7,", b"TMAX,20,,,7,", b"PRCP,0,T,,7,"):
                rows.append(key+b","+day+b","+field+b"\n")
        rain, temperature, counts = w.read_year(rows, 2024, {key: True})
        self.assertEqual((temperature[key][0][59], temperature[key][1][59], temperature[key][2]), (-100, 20, 366))
        self.assertEqual(rain[key][59], w.weather.TRACE)
        self.assertEqual((counts["high"], counts["low"], counts["paired"]), (366, 366, 1))
        for value in (b"TMAX,50,,Q,7,", b"TMAX,-120,,,7,", b"TMAX,-9999,,,7,", b"TMAX,50,Z,,7,"):
            bad = rows.copy()
            bad[1] = key+b",20240101,"+value+b"\n"
            self.assertFalse(w.read_year(bad, 2024, {key: True})[1])
        self.assertFalse(w.read_year(rows[1:], 2024, {key: True})[1])
        with self.assertRaises(payload.Refusal):
            w.read_year(rows+rows[:1], 2024, {key: True})


class Balance(unittest.TestCase):
    def test_annual_fraction_separate_from_storage_timing(self):
        rain = [12.5, 0, 37.5, 0, 0]
        for cover, ratio in (("active", .30), ("covered", .05), ("capped", .02), ("mixed", .169)):
            r = run(rain, moisture=0, cover=cover, pump=0, sump=0)
            self.assertAlmostEqual(r["deficit"]+r["slow"], 50*ratio)
            self.assertAlmostEqual(r["surface"]+r["fast"], 50*(1-ratio))
            self.assertAlmostEqual(r["input_kg"], .02*50*ratio)

    def test_route_diversion_and_storage_are_distinct(self):
        r = run([50, 0, 0], site=dict(FLAT, upslope_m2=8000), moisture=0, divert=25)
        self.assertAlmostEqual(r["runon"], 75)
        self.assertAlmostEqual(r["excluded"], 325)
        self.assertAlmostEqual(r["input"], 450)
        self.assertAlmostEqual(r["input_kg"], 125*.169*.02)

    def test_snow_stock_spring_melt_and_mean_zero_snow_transition(self):
        opts = dict(moisture=0, thermal=True, temperatures=[-2, 1, 10])
        r = run([25, 0, 0], **opts)
        self.assertEqual([row["snow"] for row in r["rows"]], [25, 22, 0])
        self.assertEqual([row["melt"] for row in r["rows"]], [0, 3, 22])
        cold = run([25, 0, 0], thermal=True, temperatures=[-2]*3, moisture=0)
        self.assertEqual((cold["snow_m3"], cold["input"], cold["surface"], cold["held"]), (25,25,0,25))
        self.assertEqual(cold["input_kg"], 0)
        with self.assertRaises(payload.Refusal):
            run([1]*3, thermal=True)

    def test_concentration_and_load_bind_separately_and_tracer_follows_water(self):
        concentration = run([0]*3, outlet=24, moisture=12, outage="none", concentration=300, trucks=0)
        self.assertEqual(concentration["blocked_hours"], 72)
        self.assertEqual(concentration["treated"], 0)
        self.assertAlmostEqual(concentration["residual_kg"], 12.6)
        limited = run([0]*3, moisture=12, outage="none", concentration=400, load=2, trucks=0)
        self.assertAlmostEqual(limited["treated_kg"], 6)
        self.assertAlmostEqual(limited["treated"], 6/.35)
        self.assertEqual(limited["blocked_hours"], 0)
        self.assertGreater(limited["limited_hours"], 0)
        self.assertTrue(all(abs(row["load"]-2) < 1e-10 for row in limited["rows"]))

    def test_order_of_service_and_haul_slots(self):
        r = run([0]*4, moisture=24, outage="none", outlet=0, trucks=1, trigger=0, tank=30, sump=50)
        self.assertEqual([row["hauled"] for row in r["rows"]], [8,20,20,20])
        self.assertEqual((r["trips"], r["hauled"], r["service_usd"]), (4,68,1400))
        self.assertAlmostEqual(r["hauled_kg"], 68*.35)
        self.assertAlmostEqual(r["held"], 28)
        cut = run([0]*3, moisture=24, tank=5, sump=3, outage="pump", days=3)
        self.assertAlmostEqual(cut["deficit"], 69)
        self.assertAlmostEqual(cut["uncontained_kg"], .35*69)
        self.assertEqual(cut["first"], 3)
        self.assertEqual(cut["pumped"], 0)

    def test_equal_totals_change_peaks_and_outage_changes_feasibility(self):
        rain = [0]*10 + [60, 60, 60] + [0]*17
        site = dict(cell_m2=20000, upslope_m2=0)
        common = dict(site=site, moisture=0, cover="active", tank=400, sump=300,
                      pump=480, outlet=250, concentration=300, trucks=0, days=5)
        interrupted = run(rain, **common)
        normal = run(rain, outage="none", **common)
        steady = run(rain, smooth=True, **common)
        self.assertEqual([v["rain"] for v in (interrupted, normal, steady)], [180]*3)
        self.assertGreater(interrupted["deficit"], 0)
        self.assertGreater(interrupted["peak"], steady["peak"])
        self.assertEqual((normal["deficit"], steady["deficit"]), (0,0))
        self.assertEqual(steady["start"], 10)
        for v in (normal, interrupted, steady):
            self.assertLess(v["error_m3"], 1e-7)
            self.assertLess(v["error_kg"], 1e-8)

    def test_empty_reservoirs_tiny_tail_and_extreme_limits(self):
        empty = run([0]*365, moisture=0)
        self.assertTrue(all(empty[k] == 0 for k in ("tank","sump","input","held","treated","hauled","deficit")))
        self.assertIsNone(empty["first"])
        self.assertIsNone(empty["peak_day"])
        r = run([200,0,0], tank=0, sump=0, trigger=0, outlet=0, trucks=6)
        self.assertGreater(r["deficit"], 0)
        self.assertEqual(r["trips"], 0)

    def test_control_types_and_bounds(self):
        for name, value in (("tank", True), ("half", 0), ("moisture", -1), ("thermal", "no"), ("outage", "x"),
                            ("days", 31), ("trucks", 7), ("arbitrary", None)):
            with self.assertRaises(payload.Refusal):
                model.options({name: value})
        with self.assertRaises(payload.Refusal):
            run([0]*365, start=365)
        with self.assertRaises(payload.Refusal):
            run([0,math.inf,0])


if __name__ == "__main__":
    unittest.main()
