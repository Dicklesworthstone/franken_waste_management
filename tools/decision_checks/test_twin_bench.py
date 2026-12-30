"""Arithmetic controls for the local benchmark reader. No captures needed."""
from datetime import date
from fractions import Fraction as Q
from itertools import combinations, product
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import twin_bench as bench


class Texas(unittest.TestCase):
    def test_signed_sites_and_exact_interpolation(self):
        values = [Q(-3), Q(1), Q(0), Q(2)]
        self.assertEqual(bench.quantile(values, Q(1, 4)), Q(-3, 4))
        self.assertEqual(bench.quantile(values, Q(1, 2)), Q(1, 2))
        self.assertEqual(bench.quantile(values, Q(1)), 2)

    def test_request_with_no_archived_inputs(self):
        self.assertEqual(bench.cases(["KA-WST-64b", "KA-WST-65"]), {})

    def test_digest_binds_order_but_normalizes_object_keys(self):
        sites = [{"annual": ["3", "7"], "site_id": "a"}]
        self.assertEqual(bench.digest(sites), bench.digest([dict(reversed(sites[0].items()))]))
        self.assertNotEqual(bench.digest(sites), bench.digest([dict(sites[0], annual=["7", "3"])]))


class California(unittest.TestCase):
    def test_direct_active_only_all_activities_latest_date(self):
        site = dict(state="CA", is_open="Y", frs_id="A")
        sites = {"1": site, "2": dict(site, is_open="N"), "3": dict(site, state="TX"),
                 "4": dict(site, frs_id=""), "5": dict(site, frs_id="B")}
        row = dict(frs_id="A", act_status="Active", activity="Solid Waste Landfill",
                   cap_uom="Cubic Yards", rem_cap=Q(32), rem_cap_date="12/31/2018 12:00:00 AM")
        rows = [row, dict(row, act_status="Inactive"), dict(row, frs_id=""),
                dict(row, activity="Transfer"), dict(row, frs_id="B")]
        self.assertEqual(list(bench.dated_landfills(sites, rows)), [])
        rows.append(dict(row, rem_cap=Q(8), rem_cap_date="01/01/2019 12:00:00 AM"))
        self.assertEqual(list(bench.dated_landfills(sites, rows)), [("1", Q(40), date(2019, 1, 1))])
        for bad in [dict(row, rem_cap=None), dict(row, cap_uom="Tons")]:
            self.assertEqual(list(bench.dated_landfills(sites, rows + [bad])), [])

    def test_duplicate_years_and_b4_projection(self):
        annual = [dict(year=y, tons=str(t), facility_id="one", table="annual",
                       reporting_vintage=2023, t3_isolated=False)
                  for y, t in [(2021, 2), (2022, 4), (2023, 6)]]
        site = dict(capacity_t="20", annual=annual, historic=[dict(annual[0], table="historic")])
        # B4 omitted all of 2024. This control preserves the defect explicitly.
        self.assertEqual(bench.historical_balance("one", site, date(2025, 1, 1)),
                         (20, 8 - Q(4, 365), 4))
        site["historic"][0]["tons"] = "3"
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            bench.historical_balance("one", site, date(2025, 1, 1))

    def test_basis_and_denominators_are_separate(self):
        # A designed conflict becomes a nonempty interval after changing basis.
        cases = [(Q(1000000), date(2025, 5, 4), (Q(400000), Q(380000), Q(100000))),
                 (Q(1000000), date(2023, 5, 4), (Q(600000), Q(400000), Q(50000)))]
        legacy = bench.ca_control(cases, Q(1))
        corrected = bench.ca_control(cases, bench.T_PER_ST)
        self.assertEqual((legacy["sites"], legacy["eligible"], legacy["empty"]), ("2", "1", "1"))
        self.assertEqual(corrected["survivors"], "1")
        self.assertEqual(corrected["pairs"], "0")
        self.assertEqual(Q(corrected["p50"]) * bench.T_PER_ST, Q(legacy["p50"]))
        self.assertEqual(bench.ca_control(cases, bench.T_PER_ST, 1)["empty"], "1")

    def test_touching_intervals_do_not_order(self):
        self.assertEqual(bench.disjoint([(1, 2), (2, 3), (4, 8)]), 2)

    def test_swapped_joins_preserve_counts_but_not_site_results(self):
        cases = [(Q(v), date(2023, 1, 1), (Q(600000), Q(400000), Q(100000))) for v in (700000, 900000)]
        a = bench.ca_control(cases, bench.T_PER_ST, keys=["A", "B"])
        b = bench.ca_control(cases, bench.T_PER_ST, keys=["B", "A"])
        self.assertNotEqual(a.pop("site_results_sha256"), b.pop("site_results_sha256"))
        self.assertEqual(a, b)

    def test_pair_changes_count_unavailable_intersections_without_manufacturing_ties(self):
        intervals = [None, (1, 2), (2, 2), (3, 4)]
        for a, b, c, d in product(intervals, repeat=4):
            def sign(x, y):
                if x is None or y is None:
                    return None
                return int(x[0] > y[1]) - int(y[0] > x[1])

            old, new = sign(a, b), sign(c, d)
            expected = {
                (None, None): "unavailable", (None, 0): "gained_overlap", (0, None): "lost_overlap",
                (None, 1): "gained_order", (1, None): "lost_order", (0, 0): "overlap",
                (1, 0): "order_to_overlap", (0, 1): "overlap_to_order", (1, 1): "same_order",
            }
            key = tuple(abs(x) if x is not None else None for x in (old, new))
            kind = "reversed" if old and new and old != new else expected[key]
            r = bench.transitions({"b": b, "a": a}, {"a": c, "b": d}, details=True)
            self.assertEqual((r["pairs"], r["counts"]), (1, {kind: 1}))
            self.assertEqual(r["reversed"], int(kind == "reversed"))
            self.assertEqual(len(r["changed"]), int(old != new))
            if old != new:
                self.assertEqual((r["changed"][0]["left"], r["changed"][0]["right"]), ("a", "b"))
        with self.assertRaisesRegex(ValueError, "cohort"):
            bench.transitions({"a": (1, 1)}, {"b": (1, 1)})

    def test_physical_bounds_preserve_every_window_and_numeric_bounds_need_not(self):
        keys = ["A", "B", "C", "D"]
        day = date(2026, 1, 1)
        rows = [(Q(1000000), day, (Q(400000), Q(380000), Q(100000))),
                (Q(1800000), date(2024, 6, 1), (Q(1200000), Q(1000000), Q(100000))),
                (Q(1000000), day, (Q(600000), Q(400000), Q(50000))),
                (Q(1000000), day, (Q(600000), Q(-1), Q(60000)))]
        result = bench.sensitivity(keys, rows, details=True)
        self.assertEqual(result, bench.sensitivity(keys[::-1], rows[::-1], details=True))
        self.assertEqual((result["eligible_sites"], result["excluded_sites"]), (2, 2))
        self.assertEqual(result["metric_to_short"]["changed"],
                         [dict(left="A", right="B", before="unavailable", after="left_shorter")])
        self.assertEqual(result["short_to_one_rate"]["counts"], dict(lost_order=1))
        self.assertEqual(result["omitted_site_years"], 6)
        self.assertEqual(result["short_to_one_rate"]["windows_changed"], 1)
        self.assertEqual(result["metric_to_one_rate"]["windows_changed"], 0)
        a, b, c, d = (result["sites"][key] for key in keys)
        self.assertEqual(a["omitted_years"], [2024, 2025])
        self.assertEqual(b["omitted_years"], [])
        self.assertEqual(b["b4_year_fraction"], "153/365")
        self.assertEqual(b["short_intersection_years"], b["with_gap_years"]["short_two"])
        self.assertIn("50000", c["excluded"])
        self.assertIn("nonpositive", d["excluded"])
        self.assertIsNone(a["metric_intersection_years"])
        self.assertEqual(list(map(Q, a["short_intersection_years"])), [Q("4.5359237"), Q("4.8")])
        self.assertIsNone(a["with_gap_years"]["short_one"])
        self.assertIsNone(c["short_state_years"])
        self.assertEqual(Q(a["implied_st_cy"]) * Q("0.90718474"), Q(a["implied_t_cy"]))
        self.assertEqual(list(map(Q, result["short_band_as_t_cy"])), [Q("0.45359237"), Q("0.816466266")])
        self.assertTrue(result["physical_intervals_preserved"])
        for row in rows:
            for unit in (Q(1), Q("0.90718474")):
                for gap in (0, 1, 2):
                    self.assertEqual(bench.windows(row, unit, gap),
                                     bench.windows(row, Q(1), gap, (unit / 2, unit * 9 / 10)))
        for broken in (keys[:-1], ["A", "A", "C", "D"]):
            with self.assertRaisesRegex(ValueError, "distinct"):
                bench.sensitivity(broken, rows)

    def test_common_pair_counts_reconcile_to_each_separate_control(self):
        rows = [(Q(1000000), date(y, 3, 1), (Q(1000000), Q(rem), Q(80000)))
                for rem, y in product((100000, 240000, 400000, 700000, 1000000), (2021, 2024, 2025, 2026))]
        keys = [f"row-{i}" for i in range(len(rows))]
        result = bench.sensitivity(keys, rows)
        self.assertNotIn("sites", result)
        self.assertNotIn("changed", result["metric_to_short"])
        for arm, unit, gap in [("metric_to_short", Q(1), 0), ("metric_to_one_rate", Q(1), 1),
                               ("metric_to_two_rates", Q(1), 2), ("short_to_one_rate", bench.T_PER_ST, 1),
                               ("short_to_two_rates", bench.T_PER_ST, 2)]:
            a = bench.ca_control(rows, unit)
            b = bench.ca_control(rows, unit if gap else bench.T_PER_ST, gap)
            counts = result[arm]["counts"]
            self.assertEqual(sum(counts.values()), len(list(combinations(rows, 2))))
            same = counts.get("same_order", 0) + counts.get("reversed", 0)
            self.assertEqual(int(a["robust"]), same + counts.get("lost_order", 0) + counts.get("order_to_overlap", 0))
            self.assertEqual(int(b["robust"]), same + counts.get("gained_order", 0) + counts.get("overlap_to_order", 0))
            both = same + counts.get("overlap", 0) + counts.get("overlap_to_order", 0) + counts.get("order_to_overlap", 0)
            self.assertEqual(int(a["pairs"]), both + counts.get("lost_order", 0) + counts.get("lost_overlap", 0))
            self.assertEqual(int(b["pairs"]), both + counts.get("gained_order", 0) + counts.get("gained_overlap", 0))

    def test_basis_cli_never_substitutes_another_release_or_exposes_input_paths(self):
        here = Path(__file__).resolve()
        for args, expected, code in [
            (["--swis-warc", here.with_suffix(".missing")], 5, "FWASTE-REF-253"),
            (["--swis-warc", here], 8, "FWASTE-REF-530"),
            (["--as-of", "2026-12-01"], 2, None),
            (["--point"], 2, None),
            (["--facility-id", "1000046"], 2, None),
            (["--hh-store", here.parent, "--warc", here], 2, None),
        ]:
            p = subprocess.run([sys.executable, "-I", "-B", here.with_name("check.py"),
                                "california-basis", *args], text=True, capture_output=True, timeout=30)
            self.assertEqual(p.returncode, expected, p.stderr)
            self.assertNotIn(str(here.parent), p.stdout)
            if code:
                result = json.loads(p.stdout)
                self.assertNotIn("result", result)
                self.assertNotIn(here.name, p.stdout)
                self.assertEqual(result["refusals"][0]["code"], code)
                self.assertTrue(result["next_actions"][0]["why"])
            else:
                self.assertIn("usage:", p.stderr)
