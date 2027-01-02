"""Small counterexamples for the national reader. The pinned archives run in bd-001/national.sh."""
from fractions import Fraction
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import national
import federal_mirror


def row(year, qty, table="annual", method="weighed"):
    return dict(year=year, tons=qty, table=table, facility_id="1000001", method=method,
                t3_isolated=False, reporting_vintage=2023)


class Disposal(unittest.TestCase):
    def calculate(self, annual, historic=(), cap="10"):
        return national.disposal("1000001", dict(annual=annual, historic=historic, capacity_t=cap))

    def test_history_counts_once_at_equality_and_preserves_every_method(self):
        earlier = row(2022, "1.000", "historic")
        annual = [row(2022, "1", method="volume"), row(2023, ".000000000000000001")]
        sources = national.ghgrp.quantity_sources([dict(url="a"), dict(url="b"), dict(url="c")], [
            ("a", 5, national.ghgrp.INFO, None), ("b", 94, national.ghgrp.HIST, earlier),
            ("c", 88, national.ghgrp.ANNUAL, annual[0]), ("c", 31, national.ghgrp.ANNUAL, annual[1])])
        site = dict(annual=annual, historic=[earlier], capacity_t="1", quantity_sources=sources)
        amount = national.disposal("1000001", site)
        detail = amount.pop("history")
        self.assertEqual(amount, self.calculate(annual, [earlier], "1"))
        self.assertEqual(detail["first_above_2023_capacity"], 2023)
        first, last = detail["years"]
        self.assertEqual(first["total_t"], "1")
        self.assertEqual([(r["method"], r["page"], r["row"]) for r in first["rows"]],
                         [("weighed", 2, 94), ("volume", 3, 88)])
        self.assertEqual(last["cumulative_t"], "1.000000000000000001")
        self.assertEqual(last["cumulative_t"], amount["cumulative_t"])
        sources["years"][2022][0]["reported_t"] = "2"
        with self.assertRaisesRegex(ValueError, "citations disagree"):
            national.disposal("1000001", site)
        del sources["years"][2022]
        with self.assertRaisesRegex(ValueError, "unmatched source year"):
            national.disposal("1000001", site)

    def test_history_cannot_supply_a_missing_or_conflicting_year(self):
        annual = [row(2020, "2"), row(2022, "3"), row(2022, "1"), row(2023, "0")]
        records = [("a", 1, national.ghgrp.INFO, None)]
        records.extend(("b", n, national.ghgrp.ANNUAL, item) for n, item in enumerate(annual, 1))
        sources = national.ghgrp.quantity_sources([dict(url="a"), dict(url="b")], records)
        amount = national.disposal("1000001", dict(annual=annual, historic=[], capacity_t="1",
                                                  quantity_sources=sources))
        years = amount["history"]["years"]
        self.assertEqual([y["total_t"] for y in years], ["2", None, None, "0"])
        self.assertEqual([len(y["rows"]) for y in years], [1, 0, 2, 1])
        self.assertEqual(amount["quarantine"], {"2022": ["1", "3"]})
        self.assertIsNone(amount["history"]["first_above_2023_capacity"])
        self.assertTrue(all(y["cumulative_t"] is None for y in years))

    def test_count_each_year_once_and_preserve_sub_microton_contradictions(self):
        annual = [row(2023, "9.000000000000000001"), row(2022, "1.00"), row(2022, "1", method="volume")]
        history = [row(2022, "1.0", "historic")]
        result = self.calculate(annual, history)
        self.assertEqual(result, self.calculate(annual[::-1], history))
        self.assertEqual(result["status"], "negative_remainder")
        self.assertEqual(result["cumulative_t"], "10.000000000000000001")
        self.assertEqual(result["remainder_t"], "-0.000000000000000001")
        self.assertEqual((result["repeat_rows"], result["reported_years"]), (2, 2))
        zero = self.calculate([row(2023, "0")], cap="0")
        self.assertEqual((zero["annual_2023_t"], zero["remainder_t"]), ("0", "0"))
        with self.assertRaises(ValueError):
            national.tons(Fraction(1, 3))

    def test_conflicting_repeats_are_never_resolved_by_position_or_magnitude(self):
        history = [row(2022, "15", "historic")]
        annual = [row(2022, "2"), row(2023, "0"), row(2023, ".123")]
        result = self.calculate(annual, history)
        self.assertEqual(result, self.calculate(annual[::-1], history))
        self.assertEqual(result["status"], "conflicting_totals")
        self.assertEqual(result["quarantine"], {"2022": ["2", "15"], "2023": ["0", "0.123"]})
        for field in ("annual_2023_t", "cumulative_t", "remainder_t"):
            self.assertIsNone(result[field])

    def test_missing_is_never_zero_or_filled_from_history(self):
        for history, annual, status, missing, rate in (
                ([], [], "missing_annual", [2023], None),
                ([row(2023, "1", "historic")], [], "missing_annual", [], None),
                ([], [row(2021, "1")], "missing_2023_annual", [2022, 2023], None),
                ([row(2023, "1", "historic")], [row(2022, "1")], "missing_2023_annual", [], None),
                ([row(2020, "1", "historic")], [row(2023, "5")], "gap", [2021, 2022], "5")):
            with self.subTest(status=status, missing=missing):
                result = self.calculate(annual, history)
                self.assertEqual((result["status"], result["missing_years"]), (status, missing))
                self.assertEqual(result["annual_2023_t"], rate)
                self.assertIsNone(result["cumulative_t"])
                self.assertIsNone(result["remainder_t"])

    def test_foreign_rows_cannot_hide_in_an_incomplete_series(self):
        for edit in (dict(t3_isolated=True), dict(reporting_vintage=2024), dict(year=2024),
                     dict(table="annual"), dict(facility_id="1000002"), dict(tons="-1")):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                self.calculate([], [dict(row(2011, "1", "historic"), **edit)])


class Search(unittest.TestCase):
    def test_outcomes_distinguish_direction_and_no_answer(self):
        compare = national.site_card.compare
        cases = ((10, (4, 4), "federal_only"), (4, (5, 10), "state_only"),
                 (5, (5, 8), "both_at_least"), (4, (2, 4), "both_below"),
                 (8, (4, 5), "density_sensitive"), (2, (4, 5), "density_sensitive"),
                 (-1, (4, 5), "negative_remaining"))
        for value, band, expected in cases:
            self.assertEqual(national.outcome(compare(value, band, 5, ranges=True)), expected)
        self.assertEqual(national.outcome(compare(5, (1, 6), None)), "comparable")
        self.assertEqual(national.outcome(None), "unavailable")

    def setUp(self):
        self.early = "2026-12-01T05:44:05Z"
        self.late = "2026-12-01T05:46:21Z"
        site = dict(facility_name="Main", state="PA", county="A", latitude="42", longitude="-74",
                    parent_company="Example", parent_source={"row": 5}, frs_id=None, pages=[],
                    is_open="Y", annual=[row(2023, "1")], historic=[], capacity_t="10")
        self.sites = {"1000001": site, "1000002": dict(site, state="GU", annual=[], is_open="N"),
                      "1000003": dict(site, facility_name="Other", annual=[])}
        first = dict(lmop_id="1", name="Near", alias=None, state="PA", county="A", ghgrp_id="1000001",
                     status="Closed", reported_owner="County", reported_operator=None,
                     location=national.lmop.point("42", "-74"))
        self.rows = [first, dict(first, lmop_id="2", name="Far", alias="Old Road", status="Open",
                                 location=national.lmop.point("41", "-74")),
                     dict(first, lmop_id="3", ghgrp_id="1000003", location=None),
                     dict(first, lmop_id="4", state="VI", name="Island", alias="Bay", ghgrp_id=None),
                     dict(first, lmop_id="5", state="AK", name="Hill", ghgrp_id="1999999", status="Unknown")]

    def search(self, **selection):
        return national.investigate(self.sites, self.rows, self.early, self.late, **selection)

    def test_a_name_hit_on_only_one_candidate_keeps_both_and_the_original_population(self):
        summary = self.search()
        self.assertEqual(summary["sites"], {})
        self.assertEqual(summary["cohort"]["by_state"], {"PA": 2, "GU": 1})
        result = self.search(name="  fAr ", state="PA")
        self.assertEqual(result["cohort"], summary["cohort"])
        self.assertEqual(list(result["sites"]), ["1000001"])
        site = result["sites"]["1000001"]
        self.assertEqual(site["program_match"], "ambiguous")
        near, far = site["lmop_candidates"]
        self.assertEqual((near["meters"], far["lmop_id"]), (0, "2"))
        self.assertGreater(far["meters"], 100000)
        self.rows.reverse()
        self.assertEqual(result, self.search(ids=["1000001"]))
        self.assertEqual(result, self.search(lmop_id="2"))
        self.assertEqual(result, self.search(name="OLD Road"))
        self.assertEqual((near["status"], far["status"], site["open_2023"]), ("Closed", "Open", True))
        self.assertEqual(self.search(state="GU", name="MAIN")["sites"]["1000002"]["program_match"], "unmatched")
        unique = self.search(all_sites=True)["sites"]["1000003"]
        self.assertEqual(unique["program_match"], "unique")
        self.assertIsNone(unique["lmop_candidates"][0]["meters"])

    def test_program_only_listings_remain_searchable_without_inventing_filing_data(self):
        island = self.search(name="bay")
        self.assertEqual(island, self.search(state="VI"))
        self.assertEqual(island, self.search(lmop_id="4"))
        self.assertEqual(island["sites"], {})
        self.assertEqual(island["lmop_only"], {"4": self.rows[-2]})
        self.assertEqual(island["cohort"]["lmop_only_status"], {"Closed": 1, "Unknown": 1})
        all_rows = self.search(all_sites=True)
        self.assertEqual(all_rows["lmop_only"]["5"]["ghgrp_id"], "1999999")
        ids = list(all_rows["lmop_only"])
        for card in all_rows["sites"].values():
            ids.extend(r["lmop_id"] for r in card["lmop_candidates"])
        self.assertCountEqual(ids, [r["lmop_id"] for r in self.rows])
        with self.assertRaises(national.ghgrp.Refusal):
            self.search(lmop_id="4", state="PA")

    def test_outside_the_pilot_never_reads_state_inputs_or_counts_unlinked_landfills_as_filings(self):
        missing = Path(__file__).with_name("absent-swis")
        for filters, counts in ((dict(all_sites=True), (3, 2)), (dict(lmop_id="4"), (0, 1)),
                                (dict(ids=["1000001"]), (1, 0))):
            result = self.search(**filters)
            pilot = national.state_comparison(self.sites, result, missing, self.late, 100)
            self.assertEqual((pilot["outside_pilot"], pilot["lmop_only"]), counts)
            self.assertEqual(pilot["sites"], {})
            self.assertFalse(pilot["outcomes"])
            self.assertEqual(pilot["known_from"], self.late)
            self.assertFalse(pilot["export_authorized"] or pilot["decision_grade"])
        self.sites["1000001"]["state"] = "CA"
        with self.assertRaises(FileNotFoundError):
            national.state_comparison(self.sites, self.search(ids=["1000001"]), missing, self.late, 100)

    def test_near_search_keeps_source_points_separate_and_never_breaks_a_tie(self):
        query = national.radius_query("41", "-74", "1000")
        result = self.search(near=query)
        self.assertEqual(result["sites"], self.search(lmop_id="2")["sites"])
        self.assertEqual(result["sites"]["1000001"]["program_match"], "ambiguous")
        self.assertEqual([r["id"] for r in result["nearby"]["hits"]], ["2"])
        self.assertEqual(result["nearby"]["missing_points"], {"hh": 0, "lmop": 1})
        self.assertEqual(result["lmop_only"], {})
        self.rows.reverse()
        self.assertEqual(result, self.search(near=query))
        at_site = national.radius_query("42", "-74", "1")
        pa = self.search(near=at_site, state="PA")
        self.assertEqual([(r["source"], r["id"]) for r in pa["nearby"]["hits"]],
                         [("hh", "1000001"), ("hh", "1000003"), ("lmop", "1")])
        vi = self.search(near=at_site, state="VI")
        self.assertEqual(list(vi["lmop_only"]), ["4"])
        self.assertEqual(vi["sites"], {})
        self.assertEqual(vi["nearby"]["missing_points"], {"hh": 0, "lmop": 0})
        self.assertEqual(self.search(near=query, state="VI")["nearby"]["hits"], [])
        with self.assertRaises(national.ghgrp.Refusal) as exc:
            self.search(near=query, state="ZZ")
        self.assertEqual((exc.exception.code, exc.exception.status), (253, 5))

    def test_dateline_whole_meter_boundary_and_missing_positions(self):
        self.sites["1000001"].update(latitude="60", longitude="179.999")
        self.sites["1000002"].update(latitude=None, longitude=None)
        # 0.002 degrees along the 60th parallel spans about 111.195 m.
        at = self.search(near=national.radius_query("60", "-179.999", "111"))
        self.assertEqual([(r["id"], r["meters"]) for r in at["nearby"]["hits"]], [("1000001", 111)])
        self.assertEqual(at["nearby"]["missing_points"], {"hh": 1, "lmop": 1})
        outside = self.search(near=national.radius_query("60", "-179.999", "110"))
        self.assertEqual(outside["nearby"]["hits"], [])
        self.assertEqual(outside["sites"], {})
        self.rows[0].update(location=national.lmop.point("13.5", "144.75"), state="GU")
        gu = self.search(near=national.radius_query("13.5", "144.75", "50"), state="GU")
        self.assertEqual(gu["nearby"]["hits"][0]["id"], "1")
        self.assertEqual(gu["sites"]["1000001"]["program_match"], "ambiguous")

    def test_bad_coordinates_and_radii(self):
        for lat, lon, radius in (("90.000001", "0", "1"), ("0", "-180.000001", "1"),
                                 ("-91", "0", "1"), ("1.0000001", "1", "1"), ("NaN", "1", "1"),
                                 ("1", "1e2", "1"), ("0", "0", "-1"), ("0", "0", "1.1"),
                                 ("0", "0", "0"), ("0", "0", "２")):
            with self.subTest(lat=lat, lon=lon, radius=radius), self.assertRaises(ValueError):
                national.radius_query(lat, lon, radius)

    def test_latest_cut_before_selection_and_no_partial_batch(self):
        for selection in (dict(ids=["1000001", "1999999"]), dict(name="absent"), dict(state="ZZ"),
                          dict(ids=["1000001", "1000002"], state="GU")):
            with self.assertRaises(national.ghgrp.Refusal) as exc:
                self.search(**selection)
            self.assertEqual((exc.exception.code, exc.exception.status), (253, 5))
        for hh, lmop in ((self.early, self.late), (self.late, self.early)):
            with self.assertRaisesRegex(national.ghgrp.Refusal, "incomplete national"):
                national.investigate(self.sites, self.rows, hh, lmop, as_of=self.early, ids=["1999999"])
        result = self.search(as_of=self.late, all_sites=True)
        self.assertEqual(result["known_from"], self.late)
        self.assertEqual(result["cohort"]["open_2023"], 2)
        self.assertFalse(result["sites"]["1000002"]["open_2023"])
        self.assertFalse(result["decision_grade"] or result["export_authorized"] or result["current_control_claim"])
        self.rows.append(self.rows[-1])
        with self.assertRaisesRegex(ValueError, "duplicate LMOP"):
            self.search(ids=["1000001"])


class Command(unittest.TestCase):
    def cli(self, *args):
        return subprocess.run([sys.executable, "-I", "-B", Path(__file__).with_name("check.py"), *args],
                              text=True, capture_output=True, timeout=12)

    def test_filing_only_reads_require_the_source_cut_and_a_separate_destination(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            store, pages = root / "store", root / "pages"
            read = ["--hh-store", store, "--pages", pages, "--as-of", federal_mirror.HH_CUT]
            for args in [
                ["national", *read], ["texas", *read], ["texas-source", *read[:-2]],
                ["texas-source", *read, "--warc", "other"], ["texas-source", *read, "--from-mirror", store],
                ["site", "--state", "TX", *read, "--lmop-warc", "other"],
                ["contradictions", *read, "--frs-pages", "echo"],
                ["california-owners", *read, "--stage", "other"],
            ]:
                with self.subTest(args=args):
                    run = self.cli(*args)
                    self.assertEqual((run.returncode, run.stdout), (2, ""), run.stderr)
            for args in [["texas-source"], ["site", "--state", "TX"], ["contradictions"]]:
                run = self.cli(*args, *read)
                self.assertEqual(run.returncode, 5, run.stderr)
                event = json.loads(run.stdout)
                self.assertEqual(event["refusals"][0]["code"], "FWASTE-REF-253")
                self.assertIn("mirror", event["refusals"][0]["why"])
                self.assertNotIn("result", event)
            self.assertEqual(list(root.iterdir()), [])

    def test_a_native_ranking_cannot_be_backdated_or_written_over_the_evidence(self):
        scenario = Path(__file__).resolve().parents[2] / "tests/e2e/bd-234/scenario.json"
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            for at, folder, status, code in [
                (federal_mirror.HH_CUT, base / "queue", 5, 253),
                ("2026-12-02T00:00:00Z", base / "store/queue", 8, 531),
                ("2026-12-02T00:00:00Z", base / "pages", 8, 531),
                ("2026-12-02T00:00:00Z", base, 8, 531),
            ]:
                run = self.cli("contradictions", "--hh-store", base / "store", "--pages", base / "pages",
                               "--as-of", at, "--scenario", scenario, "--rank-in", folder)
                self.assertEqual(run.returncode, status, run.stderr)
                env = json.loads(run.stdout)
                self.assertEqual(env["refusals"][0]["code"], f"FWASTE-REF-{code}")
                self.assertTrue(env["next_actions"][0]["why"])
                if code == 253:
                    self.assertIn("2026-12-02", env["next_actions"][0]["why"])
                else:
                    self.assertIn("--rank-in", env["next_actions"][0]["why"])
            self.assertEqual(list(base.iterdir()), [])

    def test_only_the_national_workbook_can_sit_beside_a_complete_filing_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            entry = {"payload_sha256": "a" * 64}
            (root / national.lmop.XLSX).touch()
            with self.assertRaises(national.ghgrp.Refusal) as missing:
                federal_mirror.check_saved_pages(root, [entry], filings_only=True)
            self.assertEqual(missing.exception.code, 253)
            (root / entry["payload_sha256"]).touch()
            federal_mirror.check_saved_pages(root, [entry], filings_only=True)
            with self.assertRaises(national.ghgrp.Refusal) as extra:
                federal_mirror.check_saved_pages(root, [entry])
            self.assertEqual(extra.exception.code, 531)
            (root / "unexpected").touch()
            with self.assertRaises(national.ghgrp.Refusal) as wrong:
                federal_mirror.check_saved_pages(root, [entry], filings_only=True)
            self.assertEqual(wrong.exception.code, 531)

    def test_incompatible_arguments_and_invalid_cuts(self):
        for args in (["site", "--state", "PA"], ["site", "--state", "TX", "--stage", "."],
                     ["texas", "--lmop-warc", "."], ["national", "--state", "P1"],
                     ["national", "--threshold-st", "1"], ["national", "--as-of", "2023"],
                     ["national", "--all-sites", "--state", "TX"], ["national", "--swis-warc", "."],
                     ["national", "--compare-states"], ["site", "--state", "CA", "--compare-states"],
                     ["national", "--history"], ["site", "--state", "TX", "--history"],
                     ["national", "--compare-states", "--state", "TX", "--swis-warc", "."],
                     ["national", "--compare-states", "--all-sites", "--threshold-st", "-1"],
                     ["national", "--lmop-id", "1e9"], ["site", "--lmop-id", "1234"],
                     ["site", "--near", "41", "-74", "1000"], ["national", "--near", "41", "190", "2"],
                     ["national", "--near", "41", "-74", "10", "--name", "Test"],
                     ["national", "--facility-id", "1000001", "--facility-id", "1000001"]):
            self.assertEqual(self.cli(*args).returncode, 2, args)

    def test_refuse_bad_sources_without_disclosing_paths_or_promoting_a_point(self):
        here = Path(__file__)
        for path, status, code, args in (
                (here, 8, 530, []), (here.with_name("private.warc"), 5, 253, []), (here.parent, 8, 531, []),
                (here, 5, 253, ["--check-frs", "--as-of", "2026-12-01T05:48:38Z"])):
            run = self.cli("national", "--point", "--warc", path, *args)
            self.assertEqual(run.returncode, status, run.stderr)
            self.assertNotIn(path.name, run.stdout + run.stderr)
            try:
                event = json.loads(run.stdout)
            except json.JSONDecodeError as exc:
                self.fail(f"expected a JSON refusal at line {exc.lineno}, column {exc.colno}")
            self.assertNotIn("result", event)
            self.assertEqual(event["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertTrue(event["next_actions"][0]["why"])

    def test_mirror_requires_one_source_and_a_complete_dated_request(self):
        cut = ["--as-of", "2026-12-01T05:46:24Z"]
        store = ["--from-mirror", "absent-bd001-store"]
        pages = ["--pages", "absent-bd001-pages"]
        for args in (["site", "--state", "TX", *store, *pages, *cut],
                     ["national", "--frs-pages", "registry", *cut],
                     ["national", *store, *pages, *cut, "--frs-pages", "registry", "--check-frs"],
                     ["national", *store, *pages, *cut, "--frs-pages", "registry", "--echo-warc", "other"],
                     ["national", *store, *cut], ["national", *pages, *cut],
                     ["national", *store, *pages], ["national", "--mirror-binary", "unused"],
                     ["national", *store, *pages, "--as-of", "2026-12-01"],
                     *(["national", *store, *pages, *cut, flag, "unused"]
                       for flag in ("--warc", "--lmop-warc", "--stage", "--rank-in", "--scenario"))):
            with self.subTest(args=args):
                run = self.cli(*args)
                self.assertEqual((run.returncode, run.stdout), (2, ""), run.stderr)

    def test_registry_needs_its_own_directory_and_later_admission_even_on_reuse(self):
        store = Path(__file__).with_name("private-no-store")
        base = store.with_name("private-no-pages")
        for pages, at, status, code, remedy in (
                (base, national.frs.CAPTURED, 8, 531, "--frs-pages"),
                (base / "echo", national.frs.CAPTURED, 8, 531, "--frs-pages"),
                (base.parent, national.frs.CAPTURED, 8, 531, "--frs-pages"),
                (store / "echo", national.frs.CAPTURED, 8, 531, "--frs-pages"),
                (base.with_name("frs"), "2026-12-01T05:48:38Z", 5, 253, national.frs.CAPTURED),
                (base.with_name("frs"), national.frs.CAPTURED, 5, 253, "store")):
            with self.subTest(output=pages, cut=at):
                run = self.cli("national", "--facility-id", "1001766", "--from-mirror", store, "--pages", base,
                               "--frs-pages", pages, "--mirror-binary", "unused", "--as-of", at)
                self.assertEqual(run.returncode, status, run.stderr)
                self.assertNotIn(store.name, run.stdout + run.stderr)
                self.assertFalse(base.exists())
                event = json.loads(run.stdout)
                self.assertNotIn("result", event)
                self.assertEqual(event["refusals"][0]["code"], f"FWASTE-REF-{code}")
                self.assertIn(remedy, event["next_actions"][0]["why"])

    def test_mirror_refuses_missing_or_unsafe_inputs_without_fallback(self):
        store = Path(__file__).with_name("private-no-store")
        for pages, status, code in ((store / "pages", 8, 531), (store.with_name("private-no-pages"), 5, 253)):
            run = self.cli("national", "--facility-id", "1000090", "--history", "--point",
                           "--from-mirror", store, "--pages", pages, "--mirror-binary", "unused",
                           "--as-of", "2026-12-01T05:46:24Z")
            self.assertEqual(run.returncode, status, run.stderr)
            self.assertNotIn(store.name, run.stdout + run.stderr)
            self.assertFalse(pages.exists())
            event = json.loads(run.stdout)
            self.assertNotIn("result", event)
            self.assertEqual(event["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertIn("store" if status == 8 else "mirror", event["refusals"][0]["why"])
            self.assertTrue(event["next_actions"][0]["why"])
