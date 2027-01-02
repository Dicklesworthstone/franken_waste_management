"""BD-041. Check the join without requiring the local EPA WARC in a checkout."""
from collections import Counter
import csv
from fractions import Fraction
import io
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import texas_source as tx


class Links(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Separate retained facility metadata, never used by the WARC command.
        raw = tx.ghgrp.verified(tx.STATE.with_name("ghgrp_sites_TX_CA.csv"),
                                "6900c3cdb2bebdfbdb8600ee6195c37b695d5f7de6fa9e71ca16f1584adc4ee7", 2 << 20)
        cls.sites = {r["facility_id"]: r for r in csv.DictReader(io.StringIO(raw.decode()))}
        cls.programs, cls.permits = tx.read_csv(tx.FRS), tx.read_csv(tx.STATE)

    def test_entire_join_and_exclusions(self):
        self.assertEqual((len(self.programs), len(self.permits)), (558, 206))
        links, unmatched = tx.join(self.sites, self.programs, self.permits)
        self.assertEqual((len(links), len(unmatched)), (76, 22))
        self.assertEqual((links, unmatched), tx.join(dict(reversed(self.sites.items())),
                                                    self.programs[::-1], self.permits[::-1]))
        self.assertEqual(Counter(r["grade"] for r in links.values()), {"A": 39, "B": 20, "R": 17})
        saved = tx.read_csv(tx.texas.SOURCE)
        self.assertEqual(links.keys(), {r["facility_id"] for r in saved})
        for row in saved:
            match = links[row["facility_id"]]
            self.assertEqual(match["permits"], row["permits"].split("|"))
            self.assertEqual(match["grade"], row["grade"])
            self.assertEqual(match["name"], row["tx_site_name"])
            self.assertEqual(str(match["shared"]), row["permit_shared_with_other_fid"])
            self.assertEqual(match["state_st"], Fraction(row["s_rem_st"]))
        eligible = {i for i, r in links.items() if r["grade"] != "R" and r["is_open"] == "Y" and not r["shared"]}
        self.assertEqual(len(eligible), 54)
        self.assertEqual(eligible, tx.texas.balances(saved).keys())
        self.assertEqual(links["1007276"]["permits"], ["2302", "956C"])
        self.assertEqual(links["1007276"]["counted"], ["956C"])

    def test_broken_chain_and_duplicate_permits(self):
        with self.assertRaisesRegex(ValueError, "FRS identity"):
            tx.join(self.sites, [dict(self.programs[0], frs_id="other")], self.permits)
        with self.assertRaisesRegex(ValueError, "repeated AS-187"):
            tx.join(self.sites, self.programs, self.permits + self.permits[:1])

    def test_source_reviews_keep_distinct_pairs_and_short_tons(self):
        values = tx.texas.read_pinned()
        for width, count, reached in [(0, 172, 60), (5, 116, 58), (10, 87, 56), (20, 48, 40)]:
            result = {"sites": self.sites}
            tx.review_balances(result, values, values, 3, width, "optimal")
            self.assertEqual(result["mandatory"], ["1007276", "1007894"])
            self.assertEqual(result["conflicts"], count)
            self.assertEqual(result["changed_pairs"], [])
            review = result["review"]
            self.assertEqual(review["selected"], ["1002514", "1006465", "1006817"])
            self.assertEqual(len(review["reached"]), reached)
            self.assertEqual(review["untouched"], count - reached)
        values = {"a": (20, 40), "b": (50, 10), "c": (100, 100)}
        result = {"sites": {}}
        tx.review_balances(result, values, dict(values, a=(20, 10), c=(100, -1)), 1, 10, "degree")
        self.assertEqual(result["changed_mandatory"], ["c"])
        self.assertEqual(result["changed_pairs"], [("a", "b")])
        self.assertEqual(result["review"]["reached"], [
            dict(higher_state="b", higher_federal="a", min_state_lead_st=[23, 23], min_federal_lead_st=[25, 25])])

    def test_source_shortlist_counts_shared_endpoints_once_and_keeps_the_signed_audit(self):
        values = tx.texas.read_pinned()
        sites = ["1006538", "1002514", "1003044"]
        full = {"sites": self.sites}
        tx.review_balances(full, values, values, 3, 0, "optimal", proposed=sites)
        view = full.pop("review")
        self.assertEqual(view["balance_basis"], "unrounded_filings_plus_eight_months")
        proposal = view["proposal"]
        self.assertEqual((len(view["reached"]), proposal["reached_count"], proposal["both_count"]), (60, 26, 22))
        self.assertEqual((len(proposal["selected_only"]), len(proposal["proposed_only"])), (38, 4))
        partial = {"sites": self.sites}
        tx.review_balances(partial, values, values, 3, 0, "optimal", proposed=sites, seconds=0)
        self.assertIn("timed out", partial.pop("review_unavailable"))
        self.assertEqual(partial, full)

    def test_unsupported_review_keeps_the_audit_without_a_winner(self):
        values = {"a": (10, 30), "b": (20, 10)}
        report = {}
        tx.review_balances(report, values, values, 3, 0, "optimal")
        self.assertIn("review_unavailable", report)
        self.assertNotIn("review", report)
        self.assertEqual(report["conflicts"], 1)

    def test_spatial_grades_need_both_name_and_distance(self):
        site = dict(latitude="30", longitude="-98", facility_name="Juniper Valley Landfill")
        row = dict(site_name="Juniper Valley MSW", list_name="", list_lat="30", list_lon="-98")
        self.assertEqual(tx.spatial(site, [row]), ("B", [row]))
        relaxed = dict(row, list_lat="30.1")
        self.assertEqual(tx.spatial(site, [relaxed]), ("R", [relaxed]))
        for change in (dict(site_name="County Landfill"), dict(list_lat="31"), dict(list_lat="")):
            self.assertEqual(tx.spatial(site, [dict(row, **change)])[1], [])


def total(key, table, year, tons):
    return dict(facility_id=key, table=table, year=year, tons=tons, method="scale",
                reporting_vintage=2023, t3_isolated=False)


class Totals(unittest.TestCase):
    def setUp(self):
        self.sites, self.links, self.saved = {}, {}, []
        # Both sites report 10 + 30 t, then extend by 20 t. One has negative capacity left.
        for key, permit, capacity, remainder, history in (("a", "P", "150.718474", 100, 155),
                                                         ("b", "Q", "14.640763", -50, 5)):
            annual = total(key, "annual", 2023, "30")
            self.sites[key] = dict(capacity_t=capacity, historic=[total(key, "historic", 2022, "10")],
                                   annual=[total(key, "annual", 2022, "10.0"), annual,
                                           dict(annual, method="other")])
            self.links[key] = dict(grade="A", permits=[permit], counted=[permit], primary=permit, name=key,
                                   ghgrp_name=key, tx_type="1", shared=False, is_open="Y", state_st=Fraction(50))
            self.saved.append(dict(facility_id=key, ghgrp_name=key, tx_site_name=key, tx_type="1", grade="A",
                                   permits=permit, is_open="Y", permit_shared_with_other_fid="False",
                                   n_permits="1", n_type1="1", s_rem_st="50", capacity_t=capacity,
                                   g_cum_t_asof="60", g_rem_st_asof=str(remainder), g_rem_hist_only_st=str(history)))

    def test_overlap_repeated_methods_and_negative_remainder(self):
        report, balances = tx.reconstruct(self.sites, self.links)
        self.assertEqual(balances, {"a": (50, 100), "b": (50, -50)})
        self.assertEqual(report["sites"]["a"]["duplicate_rows"], 2)
        self.assertEqual(report["sites"]["b"]["contradictions"], ["negative_remaining"])
        self.assertEqual(report["union"]["median"], "0.500000")
        self.assertEqual(report["union"]["p25"], "-0.250000")
        self.assertEqual(report["union"]["p75"], "1.250000")
        self.assertEqual(tx.compare_saved(report, balances, self.saved), balances)
        self.sites["a"]["annual"].reverse()
        self.assertEqual(tx.reconstruct(self.sites, self.links), (report, balances))

    def test_permit_swap_and_single_site_mismatches(self):
        report, balances = tx.reconstruct(self.sites, self.links)
        a, b = self.saved
        swapped = [dict(a, permits="Q"), dict(b, permits="P")]
        self.assertEqual(tx.texas.balances(swapped), balances)
        with self.assertRaisesRegex(ValueError, "a differs at permits"):
            tx.compare_saved(report, balances, swapped)
        for field in ("s_rem_st", "capacity_t", "g_cum_t_asof", "g_rem_st_asof", "g_rem_hist_only_st"):
            with self.assertRaisesRegex(ValueError, field):
                tx.compare_saved(report, balances, [dict(a, **{field: "99"}), b])

    def test_disagreement_quarantines_instead_of_picking_a_total(self):
        site = self.sites["a"]
        site["annual"][0]["tons"] = "4"
        site["annual"][1]["tons"] = "45"
        interval = tx.union("a", site)
        self.assertEqual(interval["observed"], [34, 55])
        self.assertEqual(interval["extrapolation"], [20, 30])
        self.assertEqual(set(interval["quarantine"]), {"2022", "2023"})
        site["annual"].reverse()
        self.assertEqual(tx.union("a", site), interval)
        with self.assertRaisesRegex(tx.ghgrp.Refusal, "quarantined.*2023") as error:
            tx.reconstruct(self.sites, self.links)
        self.assertEqual(error.exception.status, 8)

    def test_incomplete_series_and_wrong_source(self):
        site = self.sites["a"]
        with self.assertRaises(tx.ghgrp.Refusal) as error:
            tx.union("a", dict(site, annual=[]))
        self.assertEqual((error.exception.code, error.exception.status), (260, 3))
        for change in (dict(year=2020), dict(year=2024), dict(facility_id="b"), dict(tons="-3"),
                       dict(t3_isolated=True), dict(reporting_vintage=2024), dict(table="annual")):
            with self.assertRaises(ValueError):
                tx.union("a", dict(site, historic=[dict(site["historic"][0], **change)]))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            tx.union("a", dict(site, annual=site["annual"][:1]))

    def test_cli_never_falls_back_to_saved_comparison(self):
        here = Path(__file__)
        for path, status, code in ((here, 8, 530), (here.with_name("missing-archive.gz"), 5, 253)):
            result = subprocess.run([sys.executable, "-I", "-B", here.with_name("check.py"), "texas-source",
                                     "--warc", path], capture_output=True, timeout=15, check=False)
            self.assertEqual(result.returncode, status, result.stderr)
            try:
                output = json.loads(result.stdout)
            except json.JSONDecodeError as exc:
                self.fail(f"invalid source refusal: {exc}")
            self.assertNotIn("result", output)
            self.assertEqual(output["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertTrue(output["next_actions"][0]["why"])
