"""The retained P02 extract is an independent reader for the archive join."""
from collections import Counter
from fractions import Fraction
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import california as ca


class Activities(unittest.TestCase):
    def test_known_zip_separator_only(self):
        prefix = ['"A. B., County"', '"3.5"'] + ['""'] * 46 + ['"90210"']
        line = ','.join(prefix) + '."Reporting, Division","Office",'
        cells = ca.activity_cells(line, 2, 52)
        self.assertEqual(cells[:2], ["A. B., County", "3.5"])
        self.assertEqual(cells[-4:], ["90210", "Reporting, Division", "Office", ""])
        for bad in (line.replace('"."', '","'), line.replace('","', '"."', 1),
                    line[1:], line[:-1], line + "a", '"extra",' + line):
            with self.assertRaises(ValueError):
                ca.activity_cells(bad, 2, 52)
        with self.assertRaisesRegex(ValueError, "header"):
            ca.parse_activity("SWIS Number,Site Name".encode("utf-16-le"))

    @classmethod
    def setUpClass(cls):
        cls.reference = ca.saved(ca.DISPOSAL, ca.DISPOSAL_SHA)
        cls.activities = [ca.activity(r) for r in cls.reference]
        data = ca.saved(ca.DISPOSAL.with_name("ghgrp_sites_TX_CA.csv"),
                        "6900c3cdb2bebdfbdb8600ee6195c37b695d5f7de6fa9e71ca16f1584adc4ee7")
        cls.sites = {r["facility_id"]: r for r in data}
        cls.saved = ca.saved(ca.JOINED, ca.JOINED_SHA)

    def test_complete_multiset_including_closed_and_changed_units(self):
        self.assertEqual(len(self.activities), 1821)
        ca.check_disposal(self.activities[::-1], self.reference)
        for change in (dict(cap_uom="tons/day"), dict(frs_id="123"), dict(act_status="Inactive")):
            with self.assertRaisesRegex(ValueError, "disposal"):
                ca.check_disposal([dict(self.activities[0], **change), *self.activities[1:]], self.reference)
        with self.assertRaisesRegex(ValueError, "disposal"):
            ca.check_disposal(self.activities + self.activities[:1], self.reference)

    def test_rebuild_all_links_without_an_epa_archive(self):
        for sites, rows in ((self.sites, self.activities),
                            (dict(reversed(self.sites.items())), self.activities[::-1])):
            links, unmatched, count = ca.join(sites, rows)
            self.assertEqual((len(links), len(unmatched), count), (71, 22, 228))
            self.assertEqual(links.keys() | set(unmatched), {k for k, s in sites.items() if s["state"] == "CA"})
            self.assertEqual(Counter(x["grade"] for x in links.values()), {"A": 27, "B": 31, "R": 13})
            self.assertEqual(sum(x["frs_conflict"] for x in links.values() if x["grade"] == "B"), 29)
            self.assertEqual(links.keys(), {row["facility_id"] for row in self.saved})
            for row in self.saved:
                link = links[row["facility_id"]]
                self.assertEqual(link["grade"], row["grade"])
                self.assertEqual(link["swis"], row["swis"].split("|"))
                self.assertEqual(str(link["shared"]), row["swis_shared_with_other_fid"])
                self.assertEqual(sum(r["rem_cap"] for r in link["cy"]), Fraction(row["s_rem_cy"]))
                self.assertEqual(sum(r["max_permit_cap"] for r in link["cy"]), Fraction(row["s_max_permit_cy"]))
                self.assertEqual(max(ca.measurement_date(r["rem_cap_date"])[1] for r in link["cy"]),
                                 Fraction(row["s_rem_date"]))

    def test_all_candidates_count_before_excluding_closed_and_non_volume(self):
        site = dict(state="CA", facility_name="Pine Valley", frs_id="X", latitude="33", longitude="-117")
        act = dict(swis="123", site_name="Pine Valley", frs_id="X", lat=33, lon=-117,
                   act_status="Active", cap_uom="Cubic Yards per year", rem_cap=10)
        sites = {"a": dict(site, is_open="Y"), "b": dict(site, is_open="N", frs_id="Y")}
        links, unmatched, _ = ca.join(sites, [act, dict(act, swis="456", frs_id="Z", act_status="Closed")])
        self.assertFalse(unmatched)
        self.assertEqual([r["grade"] for r in links.values()], ["A", "B"])
        for row in links.values():
            self.assertTrue(row["shared"])
            with self.assertRaisesRegex(ValueError, "cubic-yard"):
                ca.compare_site("a", sites["a"], row)
        with self.assertRaisesRegex(ValueError, "identity"):
            ca.join(sites, [act, dict(act, frs_id="Y")])
        links, _, _ = ca.join({"a": dict(site, frs_id="")}, [dict(act, frs_id="")])
        self.assertEqual(links["a"]["grade"], "B")

    def test_cli_refuses_foreign_archive_without_leaking_filename(self):
        here = Path(__file__)
        for path, status, code in ((here, 8, 530), (here.with_name("absent.warc.gz"), 5, 253), (here.parent, 8, 531)):
            run = subprocess.run([sys.executable, "-I", "-B", here.with_name("check.py"),
                                  "california-source", "--swis-warc", path],
                                 capture_output=True, text=True, timeout=10, check=False)
            self.assertEqual(run.returncode, status, run.stderr)
            self.assertNotIn(path.name, run.stdout)
            try:
                event = json.loads(run.stdout)
            except json.JSONDecodeError as exc:
                self.fail(f"invalid California source refusal on exit {status}: {exc}")
            self.assertNotIn("result", event)
            self.assertEqual(event["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertTrue(event["next_actions"][0]["why"])


class Balances(unittest.TestCase):
    def setUp(self):
        def row(year, amount, table="annual"):
            return dict(facility_id="a", reporting_vintage=2023, t3_isolated=False,
                        year=year, tons=str(amount), table=table)

        self.site = dict(is_open="Y", facility_name="Test", capacity_t="100",
                         historic=[row(2021, 20, "historic")],
                         annual=[row(2022, 10), row(2022, 10), row(2023, 4)])
        self.act = dict(rem_cap_date="1/1/2024 12:00:00 AM", max_permit_cap=Fraction(100), rem_cap=Fraction(80))
        self.link = dict(swis=["s"], cy=[self.act], grade="A", frs_conflict=False, shared=False,
                         n_disposal_acts_with_rem=1, n_acts_cy=1, uoms=["Cubic Yards"])

    def test_exact_partial_year_duplicate_and_projection(self):
        self.assertEqual(ca.measurement_date("1/1/2024 12:00:00 AM"), ("2024-01-01", Fraction(2024001, 1000)))
        for month in range(12*5):
            t = 2021 + Fraction(month, 12)
            rates = [20, 10, 4, 4, 4]
            total = sum((Fraction(rates[m//12], 12) for m in range(month)), Fraction(0))
            observed, projection, repeated = ca.cumulative("a", self.site, t)
            self.assertEqual(observed + projection, total)
            self.assertEqual(projection, max(0, total-34))
            self.assertEqual(repeated, 1)
        with self.assertRaisesRegex(ValueError, "predates"):
            ca.cumulative("a", self.site, 2020)
        self.site["annual"][1]["tons"] = "11"
        with self.assertRaisesRegex(ca.Refusal, "2022") as err:
            ca.cumulative("a", self.site, 2024)
        self.assertEqual((err.exception.code, err.exception.status), (531, 8))

    def test_open_gaps_and_closed_extrapolation(self):
        self.site["annual"].pop()
        with self.assertRaisesRegex(ValueError, "incomplete"):
            ca.cumulative("a", self.site, 2024)
        self.site["is_open"] = "N"
        row, _, _ = ca.compare_site("a", self.site, self.link)
        self.assertEqual(row["excluded_for"], ["closed"])
        self.assertEqual(row["extrapolated_t"], "10.010000")
        self.assertNotIn("conditional_airspace", row)

    def test_mixed_dates_replay_but_do_not_screen(self):
        other = dict(self.act, rem_cap_date="1/1/2022 12:00:00 AM")
        for acts in ([other, self.act], [self.act, other]):
            row, saved, ratio = ca.compare_site("a", self.site, dict(self.link, cy=acts, n_acts_cy=2))
            self.assertEqual(saved["s_rem_date_spread_yrs"], 2)
            self.assertEqual(row["screen_unavailable"], "mixed_activity_dates")
            self.assertNotIn("conditional_airspace", row)
            self.assertEqual(ratio, Fraction(65996, 80000))
            self.assertNotEqual(ratio, saved["ratio_frac"])

    def test_fixed_mass_vs_airspace_before_outward_rounding(self):
        for mass, position in (("3.99999", "below"), ("4", "inside"), ("9", "inside"),
                               ("9.00001", "above"), ("-1", "below")):
            value = Fraction(mass) * Fraction("0.90718474")
            screen = ca.airspace_screen(value, 10)
            self.assertEqual(screen["position"], position)
            self.assertEqual(screen["state_st"], [4, 9])
            self.assertLessEqual(screen["federal_minus_state_st"][0], Fraction(mass)-9)
            self.assertGreaterEqual(screen["federal_minus_state_st"][1], Fraction(mass)-4)

    def test_same_totals_cannot_mask_changed_identity_or_basis(self):
        results = {"a": ca.compare_site("a", self.site, self.link)}
        record = dict(facility_id="a", swis="s", grade="A", ghgrp_name="Test", is_open="Y",
                      swis_shared_with_other_fid="False", uoms="Cubic Yards", **results["a"][1])
        args = ({"a": self.site}, {"a": self.link}, results)
        ca.check_join(*args, [record])
        for bad in ([], [record, record], [dict(record, swis="t")], [dict(record, uoms="Tons")],
                    [dict(record, s_rem_date=2024)], [dict(record, g_rem_t_at_sdate=67)]):
            with self.assertRaisesRegex(ValueError, "differs"):
                ca.check_join(*args, bad)
