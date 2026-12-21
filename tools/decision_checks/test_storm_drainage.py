"""Analytical checks for the cover and drainage experiment, all with synthetic assumptions."""
from fractions import Fraction
import math
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import storm_drainage as model
from storm_drainage import case, Drain, payload


class Benchmarks(unittest.TestCase):
    def test_annual_volumes_are_rounded_once_from_us_customary_units(self):
        self.assertEqual(model.annual(1, 1, 1), Fraction(43560*144, 231))
        e = model.examples()
        self.assertEqual([e[k] for k in ("active_gallons", "active_usd", "capped_gallons",
                                         "saved_gallons", "saved_usd")],
                         [6517029, 521362, 2172343, 2715429, 217234])
        self.assertFalse(e["decision_grade"])

    def test_collection_efficiency_is_a_separate_assumption(self):
        options = model.cover_trade(40, 10, "active", "covered", 60, .60, .75)
        self.assertEqual(options["gallons_saved"], 2715429)
        self.assertEqual(options["dollars_at_eight_cents"], 217234)
        self.assertAlmostEqual(options["extra_airspace_m3"], 2428.11385344)
        self.assertAlmostEqual(options["collection_delta_points"], 15.)
        reverse = model.cover_trade(40, 10, "covered", "active", -60, .75, .60)
        self.assertEqual(options, {k: -v for k, v in reverse.items()})
        zero = model.cover_trade(40, 10, "active", "covered", 0, .5, .5)
        self.assertEqual(zero["extra_airspace_m3"], 0.)
        self.assertEqual(zero["collection_delta_points"], 0.)
        self.assertEqual(zero["gallons_saved"], options["gallons_saved"])
        for ce in (None, -1, 2, True, math.nan):
            with self.assertRaises(payload.Refusal):
                model.cover_trade(40, 10, "active", "covered", 0, .5, ce)

    def test_unmodified_steady_formula_matches_locked_precision(self):
        values = [r["maximum_m"] for r in model.examples()["steady"]]
        self.assertEqual([round(v, n) for v, n in zip(values, [4, 3, 3], strict=True)], [.0015, .124, .695])
        self.assertEqual([v >= model.MARK for v in values], [False, False, True])
        self.assertAlmostEqual(model.steady(1e-8, 1e-4, 30., 0.), .3)
        self.assertEqual(model.steady(0., 1e-4, 30, 0.), 0.)
        self.assertGreater(model.steady(1e-25, 1., 30, 1.), 0)

    def test_conductivity_unknown_cannot_produce_a_point_estimate(self):
        with self.assertRaises(payload.Refusal) as err:
            model.steady(1e-8, None, 30., .02)
        self.assertEqual((err.exception.code, err.exception.status), (807, 4))
        for k in (0, -1., math.nan, math.inf, True, "1e-3"):
            with self.assertRaises(payload.Refusal):
                model.steady(0., k, 1., 0.)
        for g in ({"pipe": 30}, {"pores": 0}, {"grade": False}, {"length": 101}, {"thickness": 29}):
            with self.assertRaises(payload.Refusal):
                Drain(1000, 1e-3, g)


class HydraulicStock(unittest.TestCase):
    def test_constant_input_reproduces_original_steady_root_at_equilibrium(self):
        for k in model.CONDUCTIVITY:
            for grade in (0, 2, 10):
                with self.subTest(k=k, grade=grade):
                    d = Drain(8000, k, dict(grade=grade, thickness=120))
                    q = 1e-8
                    # Evaluate equation (16) in its direct form, separately from the transient solver.
                    s = grade/100
                    expected = 30*(math.sqrt(s*s+4*q/k)-s)/(2*math.cos(math.atan(s)))
                    rate = q*8000*3600
                    self.assertAlmostEqual(d.free_stock(d.scale*expected, rate)/d.scale, expected, places=10)

    def test_free_recession_converges_to_the_continuous_solution(self):
        d = Drain(225**2, 1e-3, {})
        # dh/dt = -u*h-v*h². Solve for 1/h, which satisfies a linear ODE.
        u, v = d.beta/d.scale, d.alpha/d.scale
        hours = 48
        reference = 1/((1/.5+v/u)*math.exp(u*hours*3600)-v/u)
        errors = []
        for n in (1, 2, 4, 8, 16, 32):
            stock = d.scale*.5
            exact = stock
            seconds = 3600/n
            for _ in range(hours*n):
                # Backward Euler is an independent convergence check against the exact propagator.
                b = d.scale+seconds*d.beta
                stock = d.scale*2*stock/(b+math.sqrt(b*b+4*seconds*d.alpha*stock))
                exact = d.free_stock(exact, seconds=seconds)
            self.assertAlmostEqual(exact/d.scale, reference, places=12)
            errors.append(abs(stock/d.scale-reference))
        for a, b in zip(errors, errors[1:]):
            self.assertLess(b, .55*a)
        self.assertLess(errors[-1], .0001)

    def test_no_drain_preserves_every_unit_then_reports_the_first_excess(self):
        d = Drain(1000., 1e-2, dict(grade=0, pores=20, thickness=60), detail=True)
        for _ in range(7):
            d.dispatch(10., 2., 0.)
        s = d.summary()
        self.assertAlmostEqual(s["held"], 60.)
        self.assertAlmostEqual(s["kg"], 12.)
        self.assertAlmostEqual(s["outside"], 10.)
        self.assertAlmostEqual(s["outside_kg"], 2.)
        self.assertEqual((s["first_mark"], s["first_excess"], s["hours_at_mark"], s["longest"]), (2, 6, 5, 5))
        self.assertEqual(s["delivery"], 0)
        self.assertEqual(s["constrained"], 7)
        self.assertEqual(len(d.samples), 7)
        self.assertAlmostEqual(d.samples[3]["height"], .4)

    def test_mass_conservation_through_mixing_and_reopening(self):
        d = Drain(1000., 1e-2, dict(grade=0))
        d.dispatch(9, 5., 0)
        vol, mass, extra, outside = d.dispatch(1, 0, .01)
        self.assertAlmostEqual(vol, .01)
        self.assertAlmostEqual(mass/vol, .5)
        self.assertEqual((extra, outside), (0, 0))
        for _ in range(500):
            moved, kg, _, _ = d.dispatch(0, 0, 1000)
            vol += moved
            mass += kg
        self.assertAlmostEqual(mass+d.mass, 5.)
        self.assertAlmostEqual(vol+d.held, 10.)
        # A flat bed drains only algebraically. The continuous solution still holds over one m³ at hour 500.
        expected = 1/(1/9.99+500*3600*d.alpha/d.scale**2)
        self.assertAlmostEqual(d.held, expected, places=12)
        self.assertGreater(d.held, 1.)
        for _ in range(10):
            moved, kg, _, _ = d.dispatch(0, 0, 1000)
            vol += moved
            mass += kg
        self.assertLess(d.held, 1.)
        self.assertAlmostEqual(mass+d.mass, 5.)
        self.assertAlmostEqual(vol+d.held, 10.)
        self.assertLess(d.summary()["residual_kg"], 1e-12)

    def test_zero_input_and_invalid_internal_transfers(self):
        d = Drain(1000., 1e-3, {})
        self.assertEqual(d.dispatch(0, 0, 0), (0, 0, 0, 0))
        self.assertIsNone(d.summary()["peak_hour"])
        for step in (0, -1, None, math.nan, math.inf, False):
            with self.assertRaises(payload.Refusal):
                d.free_stock(3., seconds=step)
        for inputs in ((0., 1., 2.), (math.inf, 1., 2.), (1., 2., -1.)):
            with self.assertRaises(payload.Refusal):
                d.dispatch(*inputs)


class Coupled(unittest.TestCase):
    site = dict(cell_m2=1000, upslope_m2=0)

    def solve(self, layer, water, temp=None, **changes):
        return case.solve(water, temp, self.site, case.weather.COEFF, case.options(changes),
                          detail=True, drain=layer)

    def test_dry_year_has_no_arrival_no_peak_and_no_lost_tracer(self):
        layer = Drain(1000., 1e-4, {}, detail=True)
        result = self.solve(layer, [0]*366, moisture=0, pump=0, sump=0)
        self.assertEqual(layer.hours, 8784)
        self.assertFalse(any(sample["height"] or sample["delivery"] for sample in layer.samples))
        self.assertIsNone(layer.summary()["peak_hour"])
        self.assertEqual((result["first"], result["held"], result["residual_kg"]), (None, 0., 0.))
        for invalid in (layer, Drain(999., 1e-4, {})):
            with self.assertRaises(payload.Refusal):
                self.solve(invalid, [1]*3)

    def test_total_shutdown_routes_excess_only_after_storage_fills(self):
        layer = Drain(1000., 1e-2, dict(grade=0, pores=10, thickness=30), detail=True)
        result = self.solve(layer, [0]*3, moisture=24, sump=0, tank=0, pump=0, outlet=0, trucks=0)
        self.assertEqual([r["deficit"] for r in result["rows"]], [9., 24., 24.])
        self.assertEqual((result["first"], layer.first_excess, layer.first), (15, 15, 14))
        self.assertEqual((layer.held, result["held"], result["deficit"]), (15., 15., 57.))
        self.assertAlmostEqual(result["uncontained_kg"], 57*.35)
        self.assertAlmostEqual(result["residual_kg"], 15*.35)
        self.assertEqual((result["treated"], result["hauled"], result["pumped"]), (0., 0., 0.))
        self.assertEqual((layer.marked, layer.constrained), (58, 72))
        self.assertEqual(layer.summary()["peak_hour"], 14)

    def test_pump_returns_after_thaw_with_space_and_restricted_tracer_load(self):
        layer = Drain(1000., 1e-2, dict(length=5, grade=10), detail=True)
        result = self.solve(layer, [40,0,0,0,0], [-10,5,10,10,5], thermal=True, cover="active",
                            start=1, days=2, outage="pump", sump=0, moisture=0, concentration=1000, load=1)
        self.assertEqual([r["melt"] for r in result["rows"]], [0., 15., 25., 0., 0.])
        self.assertEqual([r["inlet"] for r in result["rows"][:3]], [0., 0., 0.])
        self.assertTrue(all(s["constrained"] and s["delivery"] == 0 for s in layer.samples[24:72]))
        self.assertGreater(layer.samples[72]["delivery"], 0)
        self.assertAlmostEqual(layer.held+layer.delivered+result["slow"], 12.)
        self.assertAlmostEqual(result["treated"]+result["tank"], layer.delivered)
        self.assertAlmostEqual(result["input_kg"], .24)
        self.assertAlmostEqual(result["treated_kg"]+result["residual_kg"], .24)
        self.assertEqual(result["deficit"], 0.)

    def test_alternate_traces_keep_the_selected_peak_dates_and_identical_input(self):
        p = case.options(dict(moisture=12, outage="pump", days=3, sump=0, concentration=450, load=1))
        results = model.dispatch_scenarios([0,0,0,0,40,40,40], None, self.site, case.weather.COEFF,
                                          p, dict(pores=10, thickness=30), 1e-2, hourly=True)
        for v in results.values():
            flow, summary = v["service"], v["layer"]
            self.assertAlmostEqual(flow["input"], 204.)
            self.assertEqual(flow["start"], 4)
            self.assertLess(flow["error_m3"], 1e-8)
            self.assertLess(flow["error_kg"], 1e-8)
            self.assertEqual(len(v["hours"]), 168)
            self.assertAlmostEqual(sum(s["delivery"] for s in v["hours"]), summary["delivery"])
            self.assertAlmostEqual(sum(s["outside"] for s in v["hours"]), flow["deficit"])
            self.assertAlmostEqual(summary["outside_kg"], flow["uncontained_kg"])
            self.assertGreater(flow["limited_hours"], 0)
        self.assertGreater(results["selected"]["layer"]["outside"], 0)
        self.assertEqual(results["available"]["layer"]["outside"], 0)

    def test_equilibrium_ties_keep_first_timestamp_and_unrounded_maximum(self):
        d = Drain(1000., 1e-2, dict(grade=0, pores=20), detail=True)
        for v in [30., 1e-11, 1e-11]:
            d.dispatch(v, 0., 0.)
        self.assertEqual(d.peak_hour, 0)
        self.assertGreater(d.high, .30)
        self.assertEqual(d.high, d.samples[-1]["height"])
        d.dispatch(1e-6, 0., 0.)
        self.assertEqual(d.peak_hour, 3)

    def test_paired_temperature_year_and_coordinate_namespace_survive_terrain_lookup(self):
        encoded = case.weather.pack([0]*4225)
        settings = case.options(dict(thermal=True, moisture=0))
        station = dict(rain=case.weather.pack([10]*365), minimum=case.weather.pack([-60]*365),
                       maximum=case.weather.pack([0]*365))
        source = dict(grid=0, full=True, rain={"2025": [["G", 8]]}, temp={"2025": ["G", 8]})
        new = dict(records={"a": dict(source, source="echo"), "b": dict(source, source="hh")},
                   stations={"G": dict(years={"2025": station})}, response=dict(coefficients=case.weather.COEFF),
                   patches=[dict(heights=encoded, low_dm=52)])
        original = dict(patches=[dict(heights=encoded, low_dm=170)])
        self.assertEqual(case.terrain(new, original, "b", settings)["center_dm"], 170)
        self.assertIsNone(case.base_for(new, "a", None))
        with self.assertRaises(payload.Refusal) as missing:
            case.base_for(new, "b", None)
        self.assertEqual(missing.exception.status, 5)
        result = case.run(new, None, "a", "2025", settings)
        self.assertEqual(result["thermal"], ["G", 8])
        self.assertEqual(result["cell"]["center_dm"], 52)
        self.assertAlmostEqual(result["operation"]["snow_m3"], 365*50625/1000)
        self.assertEqual(result["operation"]["pumped"], 0.)

    def test_unsupported_recirculation_is_a_specific_rule_refusal(self):
        with self.assertRaises(payload.Refusal) as err:
            case.options({"recirculation": 1})
        self.assertEqual((err.exception.code, err.exception.status), (804, 3))
