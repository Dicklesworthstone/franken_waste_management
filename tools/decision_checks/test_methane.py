"""Small synthetic controls. The complete EPA and solver replay lives in tests/e2e/bd-140."""
import math
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import methane as gas


def component(**kw):
    return dict(dict(share="1", doc="0.2", docf="0.5", k="0.07"), **kw)


def model(part=None, history="nonnegative_remainder", **kw):
    report = dict(dict(fraction="0.5", mcf="1", model="0.676"), **kw)
    cohorts = [dict(year=2022, t="150", parts=[part or component()]),
               dict(year=2023, t="300", parts=[component()])]
    return gas.replay(history, cohorts, report)


class Decay(unittest.TestCase):
    def test_disposal_year_excluded_and_mass_is_conserved(self):
        self.assertEqual(gas.generation([(2023, 4, 1)], 2023), 0)
        self.assertEqual(gas.generation([(1950, 7, 0)], 2023), 0)
        self.assertAlmostEqual(gas.generation([(2022, 2, 1e-14)], 2023), 2e-14, places=25)
        out = model()
        self.assertEqual(out["status"], "sensitivity")
        self.assertAlmostEqual(out["rebuilt"], 10*(1-math.exp(-0.07)))
        for f, values in zip(gas.LAG, out["paths"], strict=True):
            self.assertEqual(len(values), 30)
            reserve = 10*math.exp(-0.07*f)+20
            self.assertAlmostEqual(sum(values), reserve*(1-math.exp(-30*0.07*f)))
            self.assertAlmostEqual(values[0], reserve*(1-math.exp(-0.07*f)))

    def test_collection_changes_leave_generation_unchanged(self):
        self.assertEqual(model(recovered=None), model(recovered="40", efficiency="0.95", wells="10"))

    def test_declines_impossible_or_missing_coefficients(self):
        for p in [component(doc="-1"), component(docf="2"), component(k="-0.01"), component(share="1.1")]:
            self.assertEqual(model(p), dict(status="invalid_component", year=2022))
        self.assertEqual(model(component(k=None))["status"], "missing_components")
        self.assertEqual(model(fraction=None)["status"], "missing_coefficients")
        self.assertEqual(model(mcf="1.001")["status"], "invalid_coefficients")

    def test_unrounded_weights_and_empty_years(self):
        self.assertEqual(model(component(share="0.9999999")), dict(status="component_weights",
                         discrepancies=[dict(year=2022, share="0.9999999")]))
        report = dict(mcf="1", fraction="0.5", model="0")
        for t in (None, "-0.5"):
            self.assertEqual(gas.replay("nonnegative_remainder", [dict(year=2023, t=t)], report)["status"],
                             "missing_or_invalid_disposal")
        self.assertEqual(gas.replay("nonnegative_remainder", [dict(year=2023, t="0")], report)["rebuilt"], 0)
        self.assertEqual(gas.replay("nonnegative_remainder", [dict(year=2022)], report)["status"], "gap")

    def test_disagreement_and_negative_capacity_allow_only_reconstruction(self):
        for r in [model(model="0"), model(model="0.66"), model(history="negative_remainder")]:
            self.assertIn("delta", r)
            self.assertNotIn("paths", r)
        self.assertEqual(model(history="missing_annual"), {"status": "missing_annual"})
        self.assertEqual(gas.replay(None, [], None), {"status": "no_2023_filing"})

    def test_cover_rows_are_not_additive(self):
        record = dict(refs=[])
        for n in (1, 2):
            gas.merge(record, dict(recovered="19", model=None), ["tt", n])
        self.assertEqual(record, dict(recovered="19", model=None, refs=[["tt", 1], ["tt", 2]]))
        for key in ("recovered", "model"):
            with self.assertRaises(gas.payload.Refusal):
                gas.merge(record, {key: "0"}, ["tt", 3])

    def test_experiment_is_a_finite_reservoir_with_a_passive_tracer(self):
        a, b, link = gas.header(200)["elements"]
        self.assertEqual((a["carried"], b["carried"], link["conductance"]), ([1.], [0.], "200 g/s/MPa"))
        self.assertEqual((a["volume"], b["volume"]), ("20 m^3", "1 m^3"))
        self.assertEqual([a["pressure"], b["pressure"]], ["101325 Pa", "99325 Pa"])


class ClosedLandfill(unittest.TestCase):
    def setUp(self):
        self.filing = dict(year=2020, open="N", first="2019", last="2019", capacity="200",
                           fraction="0.5", mcf="1", model="0.676")
        self.mass = {2019: [dict(t="150", ref=["a", 1]), dict(t="150.0", ref=["a", 2])],
                     None: [dict(t=None, ref=["b", 1])]}
        self.parts = {2019: [component()]}

    def test_no_later_inputs_or_duplicate_mass(self):
        out = gas.closed_trial(self.filing, self.mass, self.parts)
        self.assertEqual(out["status"], "held_out")
        self.assertEqual(out["blank_rows"], [["b", 1]])
        self.assertEqual(len(out["cohorts"][0]["citations"]), 2)
        self.assertAlmostEqual(out["rebuilt"], 10*(1-math.exp(-0.07)))
        for i, value in enumerate(out["predicted"], 1):
            self.assertAlmostEqual(value, out["rebuilt"]*math.exp(-0.07*i))
        reports = [dict(year=y, model=self.filing["model"]) for y in (2021, 2022, 2023)]
        self.assertIsNone(gas.compare(out, reports[:-1]))
        self.assertEqual(gas.compare(out, reports)[1], 0)
        reports[0]["model"] = None
        self.assertIsNone(gas.compare(out, reports))
        with self.assertRaises(gas.payload.Refusal):
            gas.closed_trial(dict(self.filing, year=2023), self.mass, self.parts)

    def test_incomplete_inconsistent_or_excess_disposal_is_held(self):
        for change, status in [({"first": "2018"}, "gap"), ({"capacity": "100"}, "capacity_check"),
                               ({"last": "2018"}, "inconsistent_operating_years")]:
            trial = gas.closed_trial(dict(self.filing, **change), self.mass, self.parts)
            self.assertEqual(trial["status"], status)
            self.assertNotIn("predicted", trial)
        self.mass[2019][1]["t"] = "149"
        conflict = gas.closed_trial(self.filing, self.mass, self.parts)
        self.assertEqual(conflict["status"], "missing_or_invalid_disposal")


class Evidence(unittest.TestCase):
    def setUp(self):
        self.cut = "2026-12-01T10:00:00Z"
        row = dict(year=2019, cover=[], monthly=[], refs=[["tt", 4]], emitted="2", recovered="0")
        self.data = dict(known_from=self.cut, format=gas.FORMAT, ghgrp_warc_sha256=gas.src.ghgrp.DIGEST,
                         solver=gas.landfill.SIM, calibrated=False, complete_census=False, export_authorized=False,
                         decision_grade=False, records={"tt:1": dict(name="test", state="TX", reports=[row])},
                         sources=dict(tt={"url": "example"}), national_pin="a"*64)

    def test_inspect_is_exact_on_year_subpart_and_cut(self):
        out = gas.inspect(self.data, "tt:1", 2019, self.cut)
        self.assertEqual(out["filing"]["recovered"], "0")
        self.assertNotIn("replay", out)
        for args in [("tt:1", 2018, self.cut), ("hh:1", 2019, self.cut), ("tt:1", 2019, "2026-12-01T09:59:59Z")]:
            with self.assertRaises(gas.payload.Refusal) as refused:
                gas.inspect(self.data, *args)
            self.assertEqual(refused.exception.code, 253)

    def test_no_elevation_or_cross_inventory_publication(self):
        for key in ("decision_grade", "export_authorized", "calibrated", "complete_census"):
            with self.assertRaises(gas.payload.Refusal):
                gas.available(dict(self.data, **{key: True}), self.cut)
        with self.assertRaises(gas.payload.Refusal):
            gas.metadata(self.data, {}, "b"*64, "c"*64, self.cut)

    def test_source_text_cannot_close_data_script(self):
        html = gas.render({"name": "</script><img>"}, "a"*64)
        self.assertIn(b"\\u003c/script>\\u003cimg>", html)
        self.assertNotIn(b"__METHANE__", html)


if __name__ == "__main__":
    unittest.main()
