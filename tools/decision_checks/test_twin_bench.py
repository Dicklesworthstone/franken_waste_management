"""Arithmetic controls for the local benchmark reader. No captures needed."""
from datetime import date
from fractions import Fraction as Q
from pathlib import Path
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
