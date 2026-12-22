"""Constructed inputs for the paired drainage calculation. The full archive replay runs separately."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hourly_drainage as study
from hourly_drainage import drain, payload
from test_hourly import A, B, hpd, small

SITE = dict(cell_m2=225**2, upslope_m2=100000, offsets_m2=[100000, 20000, 45000, 5000, 0])
COEFF = drain.case.weather.COEFF


def points():
    data = small()
    for record in data["records"].values():
        record.update(cell=SITE.copy())
    return data


class Stations(unittest.TestCase):
    def test_a_missing_neighbor_does_not_discard_an_observation_or_substitute_a_gauge(self):
        data = points()
        data["catalog"][A]["years"]["2024"]["status"] = "missing"
        data["catalog"][B]["years"]["2024"]["status"] = "missing"
        data["catalog"][B]["years"]["2025"]["point"] = [.25, 0.]
        data["catalog"][A]["years"]["2025"]["status"] = "flag"
        data["links"], data["support"], data["summary"] = hpd.match(
            data["records"], data["groups"], data["catalog"])
        self.assertEqual(study.supported(data, "2024"), [])
        self.assertEqual(study.supported(data, "2025"), ["b"])
        self.assertEqual(study.coverage(data, "2025"), dict(points=1, gauges=1, complete_group_points=[]))
        self.assertEqual(study.forcing(data, "b", "2025")[0]["station"], B)
        for key, year in (("b", "2024"), ("a", "2025"), ("absent", "2025"), ("b", "2023")):
            with self.assertRaises(payload.Refusal) as exc:
                study.forcing(data, key, year)
            self.assertEqual((exc.exception.code, exc.exception.status), (253, 5))

    def test_count_a_point_once_even_when_reused_and_keep_distinct_points_on_one_gauge(self):
        data = points()
        data["groups"]["b"] = dict(members=list("bac"))
        data["support"]["2025"]["b"] = "complete"
        self.assertEqual(study.coverage(data, "2025"),
                         dict(points=3, gauges=2, complete_group_points=list("abc")))
        data["summary"]["2025"]["linked"] = 4
        with self.assertRaises(ValueError):
            study.coverage(data, "2025")

    def test_placement_uses_only_the_corresponding_area_without_moving_the_gauge(self):
        data = points()
        base, days, hours = study.forcing(data, "a", "2024")
        for name, area in (("center", 100000), ("west", 20000), ("east", 45000), ("north", 5000), ("south", 0)):
            other, daily, recorded = study.forcing(data, "a", "2024", name)
            self.assertEqual((daily, recorded), (days, hours))
            self.assertEqual(other, dict(base, position=name, cell=dict(cell_m2=50625, upslope_m2=area)))
        self.assertEqual(data["records"]["a"]["cell"], SITE)
        for values in ([100000], [100000]*6, [100000, 1, 0, 0, 0], [100000, 0, False, 0, 0],
                       [100000, 0, 0, -625, 0], [100000, 0, 0, 0, 4225*625]):
            data["records"]["a"]["cell"]["offsets_m2"] = values
            with self.assertRaises(ValueError):
                study.forcing(data, "a", "2024")

    def test_choose_earliest_by_integer_depth_then_fit_four_whole_days(self):
        data = points()
        obs = data["catalog"][A]["years"]["2024"]
        for entries, wet, start in (([[24*10, 50], [24*12, 50], [8783, 100]], 10, 10),
                                    ([[8783, 100]], 363, 362), ([], 0, 0)):
            obs.update(wet=entries, total=sum(n for _, n in entries))
            p, days, hours = study.forcing(data, "a", "2024")
            self.assertEqual((p["wettest"], p["start"], len(days), len(hours)), (wet, start, 366, 8784))
            self.assertAlmostEqual(sum(days), sum(hours))
            self.assertAlmostEqual(sum(hours), obs["total"]*.254)
        data["records"]["a"]["cell"]["upslope_m2"] = 0
        with self.assertRaises(ValueError):
            study.forcing(data, "a", "2024")


class PairedHours(unittest.TestCase):
    def setUp(self):
        self.inputs = dict(start=4, cell=SITE)
        self.rain = [0.]*20
        self.hours = [0.]*480
        self.rain[6] = self.hours[6*24+15] = 200.

    def run_pair(self, k, outage, **kwargs):
        return study.pair(self.inputs, self.rain, self.hours, COEFF, k, outage, **kwargs)

    def test_missing_conductivity_calendar_and_unsupported_service(self):
        with self.assertRaises(payload.Refusal) as exc:
            self.run_pair(None, "outlet")
        self.assertEqual((exc.exception.code, exc.exception.status), (807, 4))
        for k, action in ((1e-7, "outlet"), (1e-4, "haul")):
            with self.assertRaises(ValueError):
                self.run_pair(k, action)
        self.inputs["start"] = 17
        with self.assertRaises(ValueError):
            self.run_pair(1e-4, "outlet")
        self.inputs["start"] = 16
        self.hours[-1] = .254
        with self.assertRaises(ValueError):
            self.run_pair(1e-4, "outlet")

    def test_uniform_hours_match_and_an_end_of_year_pulse_has_upstream_carry(self):
        self.hours[6*24:7*24] = [200./24]*24
        row = self.run_pair(1e-3, "outlet")
        for field in ("inflow", "held", "max_height", "peak_hour", "delivery", "outside"):
            self.assertAlmostEqual(row["uniform"]["layer"][field], row["measured"]["layer"][field])
        self.rain = [0.]*19+[200.]
        self.hours = [0.]*479+[200.]
        row = self.run_pair(1e-3, "none")
        a, b = row["uniform"], row["measured"]
        self.assertGreater(a["layer"]["inflow"], b["layer"]["inflow"])
        self.assertAlmostEqual(a["service"]["slow"]+a["layer"]["inflow"],
                               b["service"]["slow"]+b["layer"]["inflow"])
        self.assertGreater(b["service"]["slow"], 1000)

    def test_pump_and_outlet_are_different_limits_and_water_never_disappears(self):
        pair = self.run_pair(1e-3, "pump", trace=True)
        for mode in study.TIMING:
            row = pair[mode]
            self.assertEqual(len(row["hours"]), 480)
            self.assertEqual(len(row["service_hours"]), 480)
            self.assertTrue(all(step["pumped"] == 0 for step in row["service_hours"][96:192]))
            v = sump = tank = 0.
            for i, (drip, service) in enumerate(zip(row["hours"], row["service_hours"], strict=True)):
                self.assertEqual(drip["hour"], i)
                self.assertAlmostEqual(drip["delivery"], service["inlet"])
                v += drip["inflow"]-drip["delivery"]-drip["outside"]
                sump += service["inlet"]-service["pumped"]
                tank += service["pumped"]-service["treated"]-service["hauled"]
                self.assertAlmostEqual(v, drip["retained"])
                self.assertAlmostEqual(sump, service["sump"])
                self.assertAlmostEqual(tank, service["tank"])
                if service["hauled"]:
                    self.assertIn(i % 24, (7, 9))
            r = row["service"]
            self.assertAlmostEqual(r["input_kg"], sum(r[f] for f in
                                   ("treated_kg", "hauled_kg", "uncontained_kg", "residual_kg")))
        outlet = self.run_pair(1e-3, "outlet", trace=True)
        other = outlet["measured"]
        self.assertTrue(all(step["treated"] == 0 for step in other["service_hours"][96:192]))
        self.assertGreater(sum(step["pumped"] for step in other["service_hours"][96:192]), 0)
        self.assertGreater(pair["measured"]["layer"]["max_height"], other["layer"]["max_height"])
        self.assertEqual([pair[m]["service"]["trips"] for m in study.TIMING], [18, 18])
        self.assertEqual([outlet[m]["service"]["trips"] for m in study.TIMING], [24, 22])
        self.assertNotEqual(pair["uniform"]["layer"]["max_height"], pair["measured"]["layer"]["max_height"])

    def test_excess_is_booked_once_even_after_the_mark_has_been_crossed(self):
        self.rain[6] = self.hours[6*24+15] = 800.
        for mode in study.TIMING:
            row = self.run_pair(1e-5, "outlet", trace=True)[mode]
            layer, service = row["layer"], row["service"]
            self.assertAlmostEqual(layer["max_height"], .60)
            self.assertLess(layer["first_mark"], layer["first_excess"])
            self.assertEqual(layer["first_excess"], service["first"])
            self.assertGreater(service["deficit"], 0)
            self.assertAlmostEqual(layer["outside"], service["deficit"])
            self.assertAlmostEqual(layer["outside_kg"], service["uncontained_kg"])
            self.assertAlmostEqual(sum(s["outside"] for s in row["hours"]), layer["outside"])
            self.assertAlmostEqual(service["input"], sum(service[f] for f in
                                   ("surface", "held", "excluded", "treated", "hauled", "deficit")))

    def test_count_status_separately_from_duration_or_display_rounding(self):
        def condition(mark, extra):
            return dict(layer=dict(hours_at_mark=mark, outside=extra), service=dict(trips=0))
        a, b = condition(0, 0), condition(1, 1e-8)
        counts = study.contrast(a, b)
        self.assertEqual([counts[k] for k in ("longer", "marked_second_only", "excess_second_only")], [1]*3)
        self.assertEqual(study.contrast(b, a)["excess_first_only"], 1)
        c = study.contrast(condition(10, 1e-9), condition(7, 0))
        self.assertEqual([c[k] for k in ("shorter", "excess_neither", "marked_both")], [1]*3)
        rows = [dict(scenarios=[dict(k=k, outage=outage, uniform=a, measured=b if outage == "pump" else a)
                                for k in drain.CONDUCTIVITY for outage in study.OUTAGES])]
        report = study.summarize(rows)
        self.assertEqual(len(report["timing"]), 12)
        self.assertEqual(len(report["interruptions"]), 16)
        self.assertEqual(report["interruptions"]["0.0001-pump-measured"]["marked_second_only"], 1)
        self.assertEqual(report["interruptions"]["0.0001-pump-uniform"]["marked_neither"], 1)
        rows[0]["scenarios"][-1] = rows[0]["scenarios"][0]
        with self.assertRaises(ValueError):
            study.summarize(rows)


if __name__ == "__main__":
    unittest.main()
