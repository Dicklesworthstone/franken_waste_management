"""Small deterministic station, storm and hydraulic tests. Live data replay is in tests/e2e/bd-140."""
import copy
import io
import math
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import weather as w
from weather import payload


class Stations(unittest.TestCase):
    def test_direct_archive_lookup_checks_observation_flags_clock_and_integrity(self):
        raw = b"US123456789,20250101,PRCP,52,,,7,0700\n"
        key, day = "US123456789", w.date(2025, 1, 1)
        result = w.original_day([b"other", raw], key, day, 52)
        self.assertEqual((result["row"], result["source"], result["observation_time"]), (2, "7", "0700"))
        self.assertEqual(result["row_sha256"], w.digest(raw))
        self.assertIsNone(w.original_day([], key, day, w.MISSING))
        for rows, expected in (([raw, raw], 52), ([raw], 51), ([], 0), ([raw], w.BAD_QUALITY)):
            with self.assertRaises(payload.Refusal):
                w.original_day(rows, key, day, expected)

    def test_flags_leap_day_and_held_out_observations(self):
        key = b"US10box_001"
        data = b"".join(key+b","+v+b"\n" for v in (
            b"20240228,PRCP,0,T,,7,", b"20240229,PRCP,300,D,,7,0700", b"20240301,PRCP,10,,X,7,",
            b"20240302,PRCP,100,H,,7,", b"20240303,TMAX,200,,,7,", b"20240304,PRCP,-9999,,,7,"))
        rows, stats = w.year_data(io.BytesIO(data), 2024, {key})
        self.assertEqual(stats, (6, len(data), 5))
        values = w.unpack(w.pack(rows[key]), 2024)
        self.assertEqual(values[58:64], (-2, 300, -3, -4, -1, -1))
        self.assertEqual(w.counts(values), dict(missing=362, flagged=1, unsupported=1, trace=1))
        self.assertFalse(w.complete(w.counts(values)))
        with self.assertRaises(payload.Refusal):
            w.year_data(io.BytesIO(data+data), 2024, {key})
        with self.assertRaises(payload.Refusal):
            w.unpack(w.pack(values), 2025)
        with self.assertRaises(payload.Refusal):
            w.unpack(w.pack([-5]*365), 2025)

    def test_station_layout_negative_elevation_and_duplicate(self):
        s = b"US10box_001  42.1911 -102.9518   -2.0 NE GAUGE".ljust(85)
        self.assertEqual(w.stations(s)[s[:11]]["elevation_m"], -2)
        with self.assertRaises(payload.Refusal):
            w.stations(s+b"\n"+s)

    def test_nearest_missing_kept_alongside_two_full_with_tie_break_and_antimeridian(self):
        catalog = {k: dict(point=[x, 67]) for k, x in (
            (b"A", -179.7), (b"B", -179.7), (b"C", 179.98), (b"D", 179.44), (b"E", -179.1))}
        years = {k: {2024: k != b"C", 2025: False} for k in catalog}
        index = w.Nearby(catalog, years)
        links = index.match([179.99, 67])
        self.assertEqual([k for k, m in links["2024"]], ["C", "A", "B"])
        self.assertEqual([k for k, m in links["2025"]], ["C"])
        self.assertFalse(index.match(None))
        self.assertFalse(index.match([0, 0]))

    def test_link_validation_does_not_allow_filled_gaps_or_reassigned_polygons(self):
        key = "US123456789"
        seq = [0]*364+[w.TRACE]
        station = dict(state="MA", point=[0., 0.], row=1, years={"2025": dict(w.counts(seq), daily=w.pack(seq))})
        entry = dict(id="terrain/648", point=[0., 0.], area=None)
        attached = dict(entry, links={"2025": [[key, 0]]})
        w.validate_links([attached], {key: station}, iter([entry]))
        for alt in (dict(attached, area=25), dict(attached, links={}),
                    dict(attached, links={"2025": [[key, 1]]})):
            with self.assertRaises(payload.Refusal):
                w.validate_links([alt], {key: station}, iter([entry]))
        altered = copy.deepcopy(station)
        altered["years"]["2025"]["daily"] = w.pack(seq[:-1]+[w.MISSING])
        with self.assertRaises(payload.Refusal):
            w.validate_links([attached], {key: altered}, iter([entry]))

    def test_early_cut_and_false_claim_refused_before_routing(self):
        data = dict(known_from="2026-12-20T00:00:00Z", format=w.FORMAT,
                    export_authorized=False, calibrated=True, decision_grade=False)
        for cut in ["2026-12-19T23:59:59Z", data["known_from"]]:
            with self.assertRaises(payload.Refusal):
                w.metadata(data, {}, {}, {}, "", cut)

    def test_excludes_incomplete_years_from_3d_replay(self):
        key = "US123456789"
        old = [0]*58+[401]+[0]*307
        new = [0]*364+[w.BAD_QUALITY]
        years = {y: dict(w.counts(z), daily=w.pack(z)) for y, z in (("2024", old), ("2025", new))}
        item = dict(id="terrain/6", links={y: [[key, 50]] for y in years})
        result = w.terrain_input(dict(records=[item], gauges={key: dict(years=years)}), "demo")
        self.assertEqual(result["links"]["6"], [dict(key="2024/"+key, meters=50)])
        self.assertEqual(result["series"]["2024/"+key]["wet"], 58)


class Water(unittest.TestCase):
    def test_midpoint_agrees_with_continuous_reservoir_and_half_hour_pulses(self):
        for share in w.landfill.SHARES:
            rows = w.pulse(share)
            annual = w.balance([10, 0], share=share, pump=0)
            self.assertEqual(len(rows), 97)
            for i, row in enumerate(rows):
                self.assertAlmostEqual(sum(row), min(i/48, 1))
                self.assertGreaterEqual(min(row), 0)
                for j, tau in enumerate((2, 36)):
                    f = (share if not j else 100-share)/100
                    wet = min(24, i/2)
                    exact = f*tau/24*(1-math.exp(-wet/tau))*math.exp((wet-i/2)/tau)
                    self.assertAlmostEqual(row[j], exact, delta=1e-5)
            for step in (1, 2):
                day = annual["rows"][step-1]
                for a, b in zip(rows[48*step], (day[0], day[1], day[5], day[2]), strict=True):
                    self.assertAlmostEqual(a, b)

    def test_equal_total_timing_and_pump_outage_change_storage_policy(self):
        seq = [0]*12+[1000]+[0]*17
        even = w.balance(seq, smooth=True)
        clustered = w.balance(seq)
        outage = w.balance(seq, start=12, duration=3)
        for case in (even, clustered, outage):
            self.assertAlmostEqual(case["rain"], 100)
        self.assertEqual(even["peak"], 0)
        self.assertEqual(clustered["peak"], 10)
        self.assertGreater(outage["needed"], clustered["needed"])
        self.assertGreater(outage["excess"], clustered["excess"])
        sufficient = clustered["needed"]
        self.assertAlmostEqual(w.balance(seq, capacity=sufficient)["excess"], 0)
        self.assertGreater(w.balance(seq, capacity=sufficient, start=12, duration=3)["excess"], 1)

    def test_final_day_retains_water_and_unsupported_input_fails(self):
        case = w.balance([w.TRACE, 1000], pump=0, capacity=0)
        self.assertEqual(case["pumped"], 0)
        self.assertGreater(case["held"], 30)
        self.assertAlmostEqual(case["rain"], case["held"]+case["runoff"]+case["excess"])
        for kw in (dict(seq=[]), dict(seq=[w.MISSING]), dict(seq=[w.OTHER]), dict(seq=[w.BAD_QUALITY]),
                   dict(seq=[1], share=0), dict(seq=[1], duration=2), dict(seq=[1], pump=-1)):
            with self.assertRaises(payload.Refusal):
                w.balance(**kw)

    def test_solver_input_tenths_to_cubic_metres_and_missing_output(self):
        scene = w.wet_scene([0, 125, 50])
        for i, split in ((0, .55), (3, .45)):
            table = scene["elements"][i]["flow"]["held_table"]
            self.assertEqual(table[1][0], "86400 s")
            self.assertAlmostEqual(-float(table[1][1].split()[0])*86400*1000, 12.5*split)
        with self.assertRaises(payload.Refusal):
            w.check_wet(dict(samples=[], steps=0, ledger_steps=0), [0])
        with self.assertRaises(payload.Refusal):
            w.proof(Path(__file__), None, [], [])


if __name__ == "__main__":
    unittest.main()
