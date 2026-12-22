"""Historical observations, source chronology, unknown receivers and fixed-origin comparisons."""

import sys
import unittest
from itertools import permutations
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import airspace
import intake
import intake_flow as flow


def report(year, placed, design, earlier, old=None):
    cohorts = [(year - i, str(mass), i + 1) for i, mass in enumerate([placed, *earlier])]
    item = airspace.ledger(year, str(design), year - len(earlier), cohorts)
    item.update(open="Y", annual_t=str(placed), ref=["test", year])
    item["bridge"] = airspace.compare(old, item)
    return item


class HistoricalTests(unittest.TestCase):
    def test_error_closes_with_a_revised_prior_year(self):
        a = report(2021, 30, 135, [60])
        b = report(2022, 45, 140, [32, 64], a)
        result = intake.history([b, a])
        bridge = result["2022"]["change"]
        self.assertEqual(bridge["carry_t"], "15")
        self.assertEqual(bridge["revision_t"], "6")
        self.assertEqual(bridge["design_delta_t"], "5")
        self.assertEqual(bridge["error_t"], "16")
        years = intake.backtest({"1": {"history": result}})
        self.assertEqual(years["2021"]["balance"]["missed_negative"], 1)
        self.assertEqual(years["2021"]["tests"]["50"]["reserve"]["screened_in_met"], 1)
        b["bridge"]["revision_t"] = "0"
        with self.assertRaises(ValueError):
            intake.history([a, b])

    def test_unknown_and_measured_zero_have_different_outcomes(self):
        start = {"open": "Y", "annual_t": "100", "balance_t": None, "peak_t": None}
        self.assertEqual(
            intake.observed(start, None, 25), {"pace": True, "reserve": False, "peak": False, "observed": None}
        )
        self.assertFalse(intake.observed(start, {"annual_t": "0"}, 25)["observed"])
        self.assertIsNone(intake.observed(start, {"annual_t": None}, 25)["observed"])
        self.assertEqual(intake.reason(None), "no_report")
        self.assertEqual(intake.reason(dict(start, open=None)), "unknown_status")
        self.assertEqual(intake.reason(dict(start, annual_t=None)), "missing_intake")
        self.assertEqual(intake.reason(dict(start, annual_t="0")), "zero_intake")
        self.assertEqual(intake.reason(dict(start, open="N")), "closed")

    def test_next_year_cannot_raise_the_past_peak(self):
        seq = {
            y: {"annual_t": str(x), "open": "Y"}
            for y, x in zip(range(2018, 2024), [90, 110, 125, 80, 100, 10000], strict=True)
        }
        self.assertEqual(intake.peak(seq, 2022), "125")
        self.assertIsNone(intake.peak(seq, 2021))
        self.assertEqual(intake.peak(seq, 2023), "10000")
        seq[2020]["open"] = "N"
        self.assertIsNone(intake.peak(seq, 2022))
        del seq[2020]
        self.assertIsNone(intake.peak(seq, 2023))

    def test_intake_and_stock_thresholds_compare_before_rounding(self):
        orig = {"annual_t": "100", "balance_t": "125", "peak_t": "125"}
        after = {"annual_t": "125"}
        self.assertTrue(all(intake.observed(orig, after, 25).values()))
        for field, outcome in (("peak_t", "peak"), ("balance_t", "reserve")):
            result = intake.observed(dict(orig, **{field: "124.999999999999999"}), after, 25)
            self.assertFalse(result[outcome])
            self.assertFalse(result["peak"])
        self.assertFalse(intake.observed(orig, {"annual_t": "124.999999999999999"}, 25)["observed"])

    def test_repeat_and_foreign_filing(self):
        initial = report(2010, 2, 100, [])
        for rows in ([initial, initial], [dict(initial, year=2009)], [dict(initial, annual_t="-1")], []):
            with self.assertRaises(ValueError):
                intake.history(rows)

    def test_fixed_cases_and_every_receiver_veto(self):
        sites = {
            k: {
                "annual_t": str(mass),
                "status": "active",
                "balance_t": stock,
                "peak_t": "2000",
                "point": [lon, 35.0],
            }
            for k, mass, stock, lon in (
                ("1", 300, "2000", -90),
                ("2", 200, "2000", -90.15),
                ("3", 600, None, -90.35),
                ("4", 1000, "1900", -90.05),
                ("5", 15, "10", -99),
            )
        }
        edges, close = intake.geography(sites)
        data = {"sites": sites, "neighbors": edges}
        self.assertEqual(close, [])
        self.assertEqual(len(list(intake.cases(data))), 11)
        for radius in flow.RADII:
            screen = intake.sweep(data, radius=radius)
            self.assertEqual(len(screen["rows"]), 11)
            for row in screen["rows"]:
                for policy in flow.POLICIES:
                    ids = row["origins"]
                    solution = flow.compare(data, ids, radius=radius, priority=policy)
                    vetoes = [
                        flow.compare(data, ids, radius=radius, priority=policy, excluded=[k])
                        for k in solution["receivers"]
                    ]
                    for mode, test in solution["tests"].items():
                        worst = max([test["missed_kg"], *[v["tests"][mode]["missed_kg"] for v in vetoes]])
                        self.assertEqual(row[mode], [test["missed_kg"], test["overcount_kg"], worst])
                    self.assertGreaterEqual(row["peak"][0], row["reserve"][0])
                    self.assertGreaterEqual(row["reserve"][0], row["pace"][0])
        for a, b in permutations(sites, 2):
            left = flow.compare(data, [a, b], priority="first")
            right = flow.compare(data, [b, a], priority="second")
            self.assertEqual(left["kg_m"], right["kg_m"])
            self.assertEqual(left["tests"]["reserve"]["quota_kg"], right["tests"]["reserve"]["quota_kg"][::-1])
