"""Synthetic disposal and measurement controls. The separate browser replay uses the full release."""
import math
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import airspace as air


def filing(year, rows, capacity="100", first=2020):
    return dict(air.ledger(year, capacity, first, rows), area="50", annual_t="12")


class History(unittest.TestCase):
    def test_total_once_with_all_method_citations(self):
        f = filing(2021, [(2020, ".8", -1), (2020, "0.800", -2), (2021, "12", 3), (None, None, -4)])
        self.assertEqual(f["cohorts"], [[2020, "0.8", [-1, -2]], [2021, "12", [3]]])
        self.assertEqual(f["balance_t"], "87.2")
        self.assertEqual(f["undated"], [-4])

    def test_blanks_gaps_future_conflicts_and_missing_current(self):
        for issue, row in [("blank", (2020, None, -1)), ("gap", (2019, "5", -1)),
                           ("future", (2022, "4", -1)), ("conflict", (2021, "1", 1)),
                           ("conflict", (2021, None, 1))]:
            with self.subTest(issue=issue):
                f = filing(2021, [row, (2021, "12", 2)])
                self.assertIn(issue, f["issues"])
                self.assertIsNone(f["submitted_t"])
                self.assertIsNone(f["balance_t"])
                self.assertIsNone(air.volume(f, {}, .8, .1, 0))
        self.assertIn("no_annual", filing(2020, [(2020, "1", -3)])["issues"])
        for row in ((None, "5", -1), (2020, "-1", 1), (2020, "NaN", 1)):
            with self.assertRaises(ValueError):
                filing(2020, [row])

    def test_zero_capacity_and_partial_span_are_distinct_from_unknown(self):
        rows = [(2020, "20", 1)]
        f = filing(2020, rows, "0", 1951)
        self.assertEqual((f["balance_t"], f["first_accepted"], f["start"]), ("-20", 1951, 2020))
        self.assertIsNone(filing(2020, rows, None)["balance_t"])
        self.assertEqual(filing(2020, [(2020, "0", 1)])["submitted_t"], "0")

    def test_balances_and_one_year_estimate_use_different_vintages(self):
        old = filing(2020, [(2020, "95", 1)])
        new = filing(2021, [(2020, "101.25", -1), (2021, "12", 2)], "105")
        b = air.compare(old, new)
        self.assertEqual((b["prior_t"], b["design_delta_t"], b["revision_t"], b["placed_t"]),
                         ("5", "5", "6.25", "12"))
        self.assertEqual((b["change_t"], b["carry_t"], b["error_t"]), ("-13.25", "-90", "-81.75"))
        self.assertTrue(b["crossed_zero"])
        altered = filing(2021, [(2020, "19", -1), (2021, "1", 2)], "200")
        self.assertEqual(air.compare(old, altered)["carry_t"], b["carry_t"])
        with self.assertRaises(air.payload.Refusal):
            air.compare(old, dict(new, balance_t="0"))

    def test_separate_revision_count_even_when_net_is_zero(self):
        old = filing(2021, [(2020, "20", -1), (2021, "20", 2)])
        new = filing(2022, [(2020, "18", -1), (2021, "22", 2), (2022, "9", 3)])
        b = air.compare(old, new)
        self.assertEqual((b["revised_years"], b["revision_t"]), (2, "0"))

    def test_scope_changes_are_never_disposal(self):
        old = filing(2020, [(2020, "3", 1)])
        for f, status in [(filing(2021, [(2021, "12", 1)]), "different first year"),
                          (filing(2021, []), "incomplete inputs"),
                          (filing(2022, [(2022, "1", 1)]), "no adjacent filing")]:
            self.assertEqual(air.compare(old, f), {"status": status})

    def test_one_based_page_citations(self):
        self.assertEqual(air.citation(10000), [air.ANNUAL+"-0:9999", 10000])
        self.assertEqual(air.citation(-10001), [air.HIST+"-10000:19999", 1])
        for value in (0, True, 116620, -689313):
            with self.assertRaises(air.payload.Refusal):
                air.citation(value)


class Listings(unittest.TestCase):
    def test_two_dates_and_exact_units(self):
        reports = [filing(2020, [(2020, "10000", 1)]), filing(2021, [(2021, "12", 2)])]
        listing = dict(id="lmop:11", name="Test", row=1, state="CA",
                       details={"Waste in place year": "2020", "Waste in place (LMOP tons)": "11025",
                                "Acceptance year": "2021", "Acceptance (LMOP tons/yr)": "12"})
        stock = air.compare_listing(listing, reports)["stock"]
        self.assertEqual(stock["hh_t"], "10000")
        self.assertEqual(stock["metric_t"], "10001.71175850")
        self.assertTrue(stock["rounded_pattern"])
        self.assertEqual(air.compare_listing(listing, reports)["intake"]["hh_t"], "12")
        self.assertIsNone(air.compare_listing(listing, reports[1:])["stock"]["gap_t"])
        self.assertIsNone(air.compare_listing(listing, reports[1:])["stock"]["rounded_pattern"])

    def test_ambiguous_candidates_never_enter_pair_statistics(self):
        s = air.listing_stats({"hh:1": dict(listings=[{}, {}]), "hh:2": dict(listings=[])})
        self.assertEqual((s["ambiguous"], s["missing"], s["stock"]["pairs"]), (1, 1, 0))


class Relaxation(unittest.TestCase):
    def test_volume_change_ages_the_original_cohort_once(self):
        old = filing(2020, [(2020, "100", 1)])
        now = filing(2021, [(2020, "80", -1), (2021, "12", 2)])
        now["bridge"] = air.compare(old, now)
        result = air.volume_change(old, now, dict(response=[0., .125, .25, .375]), 1., .25, .5)
        self.assertEqual(result, dict(previous_year=2020, prior_m3=118.75, new_cohort_m3=14.25,
                                      revised_m3=-21.25, older_settlement_m3=12.5, net_change_m3=-19.5))
        self.assertIsNone(air.volume_change(None, dict(now, bridge={"status": "no adjacent filing"}), {}, 1., 0., 0.))

    def test_midyear_and_no_cover_credit(self):
        f = filing(2021, [(2020, "100", -1), (2021, "20", 1)])
        result = air.volume(f, dict(response=[0, .1, .2, .3]), .5, .2, .5)
        self.assertEqual(result, dict(waste_m3=240., cover_m3=48., settlement_m3=32., occupied_m3=256.,
                                      equivalent_depth_m=5.12, recoverable_m3=None))
        no_area = air.volume(dict(f, area="0"), dict(response=[0, .1, .2, .3]), 1., 0., 0.)
        self.assertIsNone(no_area["equivalent_depth_m"])
        self.assertEqual(no_area["occupied_m3"], 120)
        for bad in [(0, .1, .1), (math.nan, .1, 0), (.8, -.1, .1), (.8, .1, .6)]:
            with self.assertRaises(air.payload.Refusal):
                air.volume(f, {}, *bad)

    def test_dimensionless_response(self):
        for tau in air.TAUS:
            self.assertAlmostEqual(air.response(tau, 0.), 0)
            self.assertAlmostEqual(air.response(tau, tau), air.response(1, 1))
            self.assertLess(air.response(tau, .5), air.response(tau, 1.5))

    def test_release_claims_and_cutoff(self):
        cut = "2026-12-20T22:19:53Z"
        study = dict(known_from=cut, format=air.FORMAT, ghgrp_warc_sha256=air.src.ghgrp.DIGEST,
                     solver=air.landfill.SIM, records={}, **air.CLAIMS)
        air.available(study, cut)
        with self.assertRaises(air.payload.Refusal) as early:
            air.available(study, "2026-12-20T22:19:52Z")
        self.assertEqual(early.exception.code, 253)
        for k in air.CLAIMS:
            with self.assertRaises(air.payload.Refusal):
                air.available(dict(study, **{k: True}), cut)
        with self.assertRaises(air.payload.Refusal):
            air.inspect(study, "tt:123", 2020, cut)


if __name__ == "__main__":
    unittest.main()
