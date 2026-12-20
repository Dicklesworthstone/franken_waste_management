"""Water continuity, map sampling and promotion checks independent of external engines."""
import base64
import copy
import math
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landfill as model
from landfill import payload
import terrain


class Terrain(unittest.TestCase):
    def test_replay_requires_state_capture_solver_and_unmodified_claim_limits(self):
        cut = "2026-12-01T01:00:00Z"
        state_pin = "1"*64
        shape = dict(row=1, rings=[[[0, 0], [2, 0], [2, 2], [0, 0]]], possible_default_area=True)
        record = dict(id="ma:test", name="Synthetic", city="Test", geometry=[shape])
        inventory = dict(records=[record], scope="massdep", known_from=cut)
        site = dict(shape, id=record["id"], name=record["name"], city=record["city"], register_acres=None,
                    flags=["Possible default footprint"], heights=None, tiles=[next(iter(terrain.SHA))],
                    span=640, polygon_m2=2, drainage=None, coarse=None)
        sources = {k: dict(sha256=sha, url=terrain.url(k), captured_at=cut) for k, sha in terrain.SHA.items()}
        cases = []
        for depth in model.DEPTHS:
            for share in model.SHARES:
                rows = []
                for index in range(97):
                    wet, dry = min(index/2, 6), max(0, index/2-6)
                    rates = [depth*share/600, depth*(100-share)/600]
                    stored = [q*tau*(1-math.exp(-wet/tau))*math.exp(-dry/tau)
                              for q, tau in zip(rates, (2, 36))]
                    rows.append(stored+[q*wet-v for q, v in zip(rates, stored)])
                cases.append(dict(mm=depth, surface_pct=share, max_error_mm=0., scene="2"*64, rows=rows))
        study = dict(format=model.FORMAT, export_authorized=False, decision_grade=False, calibrated=False,
                     solver=model.SIM, grid=81, epsg=26986, state_pin=state_pin, capture_pin="a"*64,
                     sources=sources, known_from=cut, sites=[site], scenarios=cases)

        def check(data, at=cut):
            return model.metadata(data, inventory, state_pin, model.digest(model.canonical(data)), at)

        self.assertEqual(check(study)["scaled"], 0)
        with self.assertRaises(payload.Refusal) as earlier:
            check(study, "2026-12-01T00:59:59Z")
        self.assertEqual(earlier.exception.status, 5)
        for change in (dict(calibrated=True), dict(export_authorized=True), dict(decision_grade=True),
                       dict(solver="0"*64), dict(state_pin="3"*64), dict(sources={}), dict(scenarios=cases[:-1]),
                       dict(sites=[site, site]), dict(sites=[dict(site, flags=[])]),
                       dict(sites=[dict(site, drainage={"to_edge": 1})])):
            with self.subTest(key=next(iter(change))), self.assertRaises(payload.Refusal):
                check(dict(study, **change))

    def test_retained_tile_keys_and_wrong_receipts(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict.fromkeys(terrain.FILES, "a"*64)
            raw = terrain.receipt(files, "2026-12-01T00:00:00Z")
            model.private(root / "observation.json", raw)
            self.assertEqual(terrain.read(root, model.digest(raw))[1], files)
            with self.assertRaises(payload.Refusal):
                terrain.read(root, "0"*64)
            with self.assertRaises(payload.Refusal):
                next(terrain.pages(root, files, "2026-12-01T00:00:00Z"))
            self.assertEqual(len(files), 14)

    def test_bad_binary_is_never_executed(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(payload.Refusal):
                model.simulate(Path(__file__), Path(tmp)/"scenes")
            self.assertFalse((Path(tmp)/"scenes").exists())

    def test_arbitrary_rings_keep_holes_and_separate_pieces(self):
        outer = [(-2.2, -2.2), (2.2, -2.2), (2.2, 2.2), (-2.2, 2.2), (-2.2, -2.2)]
        inner = [(x*.25, y*.25) for x, y in outer]
        separate = [(x+4, y) for x, y in inner]
        cells = model.inside_nodes([outer, inner, separate], 11, 10)
        self.assertEqual(len(cells), 25)
        self.assertNotIn(60, cells)
        self.assertIn(64, cells)
        self.assertEqual(cells, model.inside_nodes([outer[::-1], inner[::-1], separate[::-1]], 11, 10))
        with self.assertRaises(payload.Refusal):
            model.inside_nodes([inner[:-1]], 11, 10)

    def test_step_uses_slope_and_stops_at_first_exit(self):
        heights = [10]*25
        heights[6], heights[7], heights[8] = 0, 2, 1
        # From centre 12 the cardinal drop of 8 beats a diagonal drop of 10.
        self.assertEqual(model.route(heights, {12}, 5), ({12: 1}, {}))
        self.assertEqual(model.route(heights, {12, 7, 6}, 5), ({}, {6: 3}))
        self.assertEqual(model.route(heights, {12, 6}, 5), ({12: 1}, {6: 1}))
        self.assertEqual(model.route([0]*25, {6, 7, 8}, 5), ({}, {6: 1, 7: 1, 8: 1}))
        with self.assertRaises(payload.Refusal):
            model.route(heights, {0}, 5)

    def test_signed_grid_mass_and_resolution_guard(self):
        ring = [[-24, -24], [24, -24], [24, 24], [-24, 24], [-24, -24]]
        raw = b"".join(struct.pack("<h", 40-i%81) for i in range(81*81))
        sample = dict(rings=[ring], flags=[], heights=base64.b64encode(raw).decode(), span=640, polygon_m2=48**2)
        result = model.drainage(sample, 1)
        self.assertEqual(result["samples"], 36)
        self.assertEqual(result["to_edge"], 36)
        self.assertEqual(len(result["endpoints"]), 6)
        self.assertEqual({p[0] % 81 for p in result["endpoints"]}, {42})
        self.assertIsNone(model.drainage(sample, 2))
        self.assertIsNone(model.drainage(dict(sample, polygon_m2=1200), 1))
        self.assertIsNone(model.drainage(dict(sample, flags=["uncertain"]), 1))

    def test_bilinear_interpolation_and_nodata(self):
        try:
            import numpy as np
            from rasterio.transform import from_origin
        except ImportError:
            self.skipTest("requires the geospatial preparation environment")
        a = np.array([[0, 10, 20], [20, 30, 40], [40, 50, -999]])
        transform = from_origin(0, 3, 1, 1)
        x = np.array([.5, 1, 1.75])
        y = np.array([2.5, 2, 1.25])
        vals = model.interpolate(a, transform, -999, x, y)
        self.assertEqual(vals[:2].tolist(), [0, 15])
        self.assertTrue(math.isnan(vals[-1]))
        with self.assertRaises(payload.Refusal):
            model.interpolate(a, transform, -999, x-1, y)
        self.assertIsNone(model.encode(dict(flags=[]), vals)["heights"])


class Water(unittest.TestCase):
    def test_all_input_pulses_conserve_depth(self):
        for depth in model.DEPTHS:
            for share in model.SHARES:
                scene = model.scene(depth, share)
                tables = [e["flow"]["held_table"] for e in scene["elements"] if "flow" in e]
                self.assertEqual([t[1] for t in tables], [["21600 s", "0 m^3/s"]]*2)
                volumes = [-float(t[0][1].split()[0])*21600*1000 for t in tables]
                self.assertAlmostEqual(sum(volumes), depth)
                self.assertAlmostEqual(volumes[0], depth*share/100)

    def test_analytic_oracle_and_negative_controls(self):
        # Analytic input exercises the checker only. Real solver runs use the pinned executable.
        samples, previous = [], [0., 0.]
        for step in range(577):
            t = step/12
            values = {}
            for j, (name, rate, tau) in enumerate((("surface", 2., 2.), ("slow", 8.0/6, 36.))):
                v = rate*tau*(1-math.exp(-min(t, 6)/tau))*math.exp(-max(0, t-6)/tau)
                flow = (previous[j]+(rate/12 if 0 < step <= 72 else 0)-v)/300000
                values[name+".volume_m3"] = v/1000
                values[name+"_out.flow_m3_s"] = flow
                previous[j] = v
            samples.append(dict(time_s=step*300, values=values))
        # Use a 20 mm analytic storm with 60% fast share to separate the oracle from the nine controls.
        result = dict(steps=576, ledger_steps=576, time_s=172800, totals=dict(energy_residual_j=0),
                      samples=samples, scene_digest="a"*64)
        case = model.verify_trace(result, 20, 60)
        model.check_case(case)
        self.assertEqual(len(case["rows"]), 97)
        for field in ("surface.volume_m3", "slow_out.flow_m3_s"):
            altered = copy.deepcopy(result)
            altered["samples"][73]["values"][field] += .0001
            with self.assertRaises(payload.Refusal):
                model.verify_trace(altered, 20, 60)
        case["rows"][23][0] += .1
        case["rows"][23][2] -= .1
        with self.assertRaises(payload.Refusal):
            model.check_case(case)
        result["samples"][13]["time_s"] += 1
        with self.assertRaises(payload.Refusal):
            model.verify_trace(result, 20, 60)
