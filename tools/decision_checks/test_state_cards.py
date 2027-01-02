"""Run synthetic landfills through the real joins. The Rust CLI tests read the two files this produces."""
from copy import deepcopy
from fractions import Fraction
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_index
import state_cards as sc

E2E = Path(__file__).resolve().parents[2] / "tests/e2e/bd-043"
INDEX, CARDS = E2E / "pilot-index.json", E2E / "pilot-cards.json"
EARLY, LISTED = "2026-12-01T05:44:05Z", "2026-12-01T05:46:21Z"
FIRST, LATER = "2026-12-01T05:46:55Z", "2026-12-20T20:36:25Z"
PAGE = dict(url="https://example.invalid/rows", captured_at=EARLY, sha256="a" * 64)


def reporter(key, state, capacity, series, parent, frs):
    annual = [dict(year=y, tons=t, table="annual", method="weighed", facility_id=key, reporting_vintage=2023,
                   t3_isolated=False) for y, t in series]
    records = [(PAGE["url"], 7, site_index.ghgrp.INFO, None)]
    records += [(PAGE["url"], i, site_index.ghgrp.ANNUAL, row) for i, row in enumerate(annual, 21)]
    return dict(facility_name="Example " + key, frs_id=frs, state=state, county="Test", latitude="42",
                longitude="-74", is_open="Y", parent_company=parent, parent_source=dict(PAGE, row=1), pages=[PAGE],
                capacity_t=capacity, annual=annual, historic=[],
                quantity_sources=site_index.ghgrp.quantity_sources([PAGE], records))


def federal():
    full = [(2021, "100"), (2022, "100"), (2023, "120")]
    one = "EXAMPLE WASTE INC (100%)"
    return {"2000001": reporter("2000001", "TX", "1000", full, one, "F1"),
            "2000002": reporter("2000002", "TX", "1000", full, "EXAMPLE CITY (50%); EXAMPLE COUNTY (50%)", "F2"),
            "2000003": reporter("2000003", "TX", "1000", full, one, "F3"),
            "2000004": reporter("2000004", "CA", "1000", full, "EXAMPLE COUNTY (100%)", "F4"),
            "2000005": reporter("2000005", "CA", "200", full, "Example Waste, Co. (100%)", "F5"),
            "2000006": reporter("2000006", "CA", "1000", full, "EXAMPLE CITY (%)", "F6"),
            "2000007": reporter("2000007", "PA", "1000", full, one, "F7")}


def listings():
    base = dict(county="Test", alias=None, location=site_index.lmop.point("42", "-74"), status="Open")
    return [dict(base, lmop_id="21", workbook_row=2, name="Listed one", state="TX", ghgrp_id="2000001",
                 reported_owner="Example Waste", reported_operator="Example Waste Inc."),
            dict(base, lmop_id="24", workbook_row=3, name="Listed four", state="CA", ghgrp_id="2000004",
                 reported_owner="Example County", reported_operator=None),
            dict(base, lmop_id="29", workbook_row=4, name="Listed alone", state="OH", ghgrp_id=None,
                 reported_owner="EXAMPLE WASTE INC", reported_operator=None)]


def texas_rows():
    def permit(name, number, tons, kind="1"):
        return dict(permit=name, rn=number, type=kind, tons_fy2024_st="1", rem_tons_st=tons, site_name=name,
                    list_lat="", list_lon="", list_name="")
    programs = [dict(facility_id=k, frs_id=f, pgm_sys_acrnm="TX-TCEQ ACR", pgm_sys_id=n)
                for k, f, n in (("2000001", "F1", "RN1"), ("2000002", "F2", "RN2"), ("2000003", "F3", "RN2"))]
    return programs, [permit("11", "RN1", "1000"), permit("12", "RN1", "77", kind="4"), permit("20", "RN2", "500")]


def activity(row, number, frs, cubic_yards, on, **changes):
    return dict(dict(row=row, swis=number, site_name="Example", activity="Solid Waste Landfill", act_status="Active",
                     frs_id=frs, rem_cap=Fraction(cubic_yards), rem_cap_date=on + " 12:00:00 AM",
                     max_permit_cap=Fraction(5000), cap_uom="Cubic Yards", lat=None, lon=None), **changes)


def california(sites, amount, on, owner, started, stamp):
    records = [activity(3, "99-AA-0004", "F4", amount, on), activity(4, "99-AA-0005", "F5", 100, "6/30/2023"),
               activity(5, "99-AA-0004", "F4", 9, on, activity="Closed cell", act_status="Closed")]
    tables = dict(owner={"99-AA-0004": [dict(row=8, name=owner, started_on=started)]},
                  operator={"99-AA-0004": [dict(row=9, name="Example Operator LLC", started_on=None)]})
    names = {k: f"ca.swis.{k}@{stamp[:10]}" for k in ("activity", "owner", "operator")}
    batch = sc.california(sites, records, sc.ca.join(sites, records), tables, names["activity"], names)
    sources = {v: dict(source="ca.swis", url="https://example.invalid/" + k, sha256="e" * 64, captured_at=stamp,
                       digest_of="response body", attribution="Example notice") for k, v in names.items()}
    return batch, sources


def make(*, later=True):
    sites = federal()
    sources = {"tx.as187@fy2024": dict(source="tx.tceq", url="https://example.invalid/tx", sha256="f" * 64,
                                       captured_at="2026-11-30T23:59:59Z", digest_of="parsed table",
                                       attribution="Example notice")}
    history = {}
    sc.revise(history, EARLY, sc.texas(sites, *texas_rows(), "tx.as187@fy2024"))
    captures = [(100, "6/1/2022", "Example County", None, FIRST),
                (900, "11/1/2025", "Example Waste Inc", "2026-12-10", LATER)]
    for amount, on, owner, started, stamp in captures[:2 if later else 1]:
        batch, found = california(sites, amount, on, owner, started, stamp)
        sources.update(found)
        sc.revise(history, stamp, batch)
    return sc.compile_cards(history, sources, scope="synthetic", hh_sha256="b" * 64)


def index():
    return site_index.compile_index(federal(), listings(), EARLY, LISTED, scope="synthetic", hh_sha256="b" * 64,
                                    lmop_sha256="c" * 64, workbook_sha256="d" * 64)


class Handoff(unittest.TestCase):
    def test_the_cli_reads_these_bytes(self):
        self.assertEqual(site_index.encode(index()), INDEX.read_bytes())
        self.assertEqual(site_index.encode(make()), CARDS.read_bytes())

    def test_every_covered_reporter_has_a_card_that_says_why(self):
        cards = make()["sites"]
        self.assertEqual(sorted(cards), [f"200000{i}" for i in range(1, 7)])
        self.assertEqual({k: v[-1]["excluded_for"] for k, v in cards.items()},
                         {"2000001": [], "2000002": ["shared_permit"], "2000003": ["shared_permit"], "2000004": [],
                          "2000005": [], "2000006": ["unmatched"]})
        texas = cards["2000001"][0]
        # 320 t reported through 2023, then 8/12 of the 2023 rate to the end of the state's fiscal year.
        self.assertEqual(texas["disposed"], dict(on="2024-08-31", lo_t="400.000000", hi_t="400.000000",
                                                 extrapolated_t="80.000000"))
        self.assertEqual([(r["record"], r["amount"], r["excluded_for"]) for r in texas["records"]],
                         [("permit 11", "1000", None), ("permit 12", "77", "permit_type")])

    def test_a_later_capture_appends_and_never_edits(self):
        before, after = make(later=False)["sites"], make()["sites"]
        for key in before:
            self.assertEqual(after[key][:1], before[key])
        self.assertEqual([c["records"][0]["amount"] for c in after["2000004"]], ["100", "900"])
        self.assertEqual([c["known_from"] for c in after["2000004"]], [FIRST, LATER])
        self.assertEqual([r["name"] for c in after["2000004"] for r in c["roles"] if r["role"] == "owner"],
                         ["Example County", "Example Waste Inc"])
        self.assertEqual(len(after["2000006"]), 1)  # Still unmatched, so nothing new was learned.
        history = deepcopy(after)
        with self.assertRaisesRegex(ValueError, "in order"):
            sc.revise(history, FIRST, {"2000004": {}})

    def test_amounts_keep_their_digits_and_bounds_enclose(self):
        self.assertEqual([sc.exact(v) for v in ("100", "4900000.0", "0.125")], ["100", "4900000", "0.125"])
        for bad in ("-1", "0.0625", Fraction(1, 3)):
            with self.assertRaises(ValueError):
                sc.exact(bad)
        low, high = sc.outward(Fraction(-1, 3), Fraction(1, 3))
        self.assertEqual((low, high), ("-0.333334", "0.333334"))
        with self.assertRaisesRegex(ValueError, "comparable card"):
            sc.card("A", [])

    def test_damaged_california_records_are_left_out_with_a_reason(self):
        sites = federal()
        def reasons(*records):
            joined = sc.ca.join(sites, list(records))
            return sc.california(sites, records, joined, dict(owner={}, operator={}), "s", {})["2000004"]
        good = activity(3, "99-AA-0004", "F4", 100, "6/1/2022")
        self.assertEqual(reasons(good)["excluded_for"], [])
        undated = reasons(dict(good, rem_cap_date=""))
        self.assertEqual((undated["excluded_for"], undated["records"][0]["excluded_for"]),
                         (["incomplete_state_record"], "missing_date"))
        second = activity(4, "99-AA-0004", "F4", 5, "6/1/2020", activity="Second")
        self.assertEqual(reasons(good, second)["excluded_for"], ["mixed_activity_dates"])
        rate = reasons(dict(good, cap_uom="Tons per day"))
        self.assertEqual((rate["excluded_for"], rate["records"][0]["amount"]), (["incomplete_state_record"], None))

    def test_the_receipt_counts_changed_filings_and_not_repeat_sightings(self):
        cards = make()
        self.assertEqual(sum(len(v) > 1 for v in cards["sites"].values()), 2)
        with TemporaryDirectory() as folder:
            path = Path(folder) / "cards.json"
            receipt = sc.publish(cards, path)
            self.assertEqual(receipt["pin"], "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest())
        # 2000005 was captured twice with the same figures. Only 2000004 changed.
        self.assertEqual((receipt["sites"], receipt["comparable_now"], receipt["revised"]), (6, 3, 1))
        self.assertEqual(receipt["known_from"], LATER)

    def test_no_overwrite(self):
        before = hashlib.sha256(CARDS.read_bytes()).digest()
        with self.assertRaises(FileExistsError):
            sc.publish(make(), CARDS)
        self.assertEqual(hashlib.sha256(CARDS.read_bytes()).digest(), before)


class Revisions(unittest.TestCase):
    def setUp(self):
        self.sites = federal()
        self.first, _ = california(self.sites, 100, "6/1/2022", "Example County", None, FIRST)
        self.later, _ = california(self.sites, 900, "11/1/2025", "Example Waste Inc", "2026-12-10", LATER)

    def compare(self, *batches):
        times = [FIRST, LATER, "2026-12-26T00:00:00Z", "2026-12-28T00:00:00Z"]
        return sc.changes(self.sites, [(times[i], str(i) * 64 if i else None, b) for i, b in enumerate(batches)])

    def test_reordering_release_and_row_numbers_are_not_revisions(self):
        same = deepcopy(self.first)
        for group in ("records", "roles"):
            entries = same["2000004"][group]
            entries.reverse()
            for i, row in enumerate(entries):
                row.update(row=i + 11, source="another-release")
        other = deepcopy(same)
        other["2000004"]["records"].append(deepcopy(other["2000004"]["records"][0]))
        self.assertEqual(sc.filed(same["2000004"]), sc.filed(self.first["2000004"]))
        self.assertNotEqual(sc.filed(same["2000004"]), sc.filed(other["2000004"]))
        clean, changed = self.compare(self.first, same, other)["steps"]
        self.assertEqual(clean["changed_ids"], {})
        self.assertEqual(changed["changed_ids"]["2000004"]["fields"], ["activities"])
        self.assertEqual(changed["previous_known_from"], LATER)

    def test_conflict_can_reopen_after_an_unchanged_observation(self):
        report = self.compare(self.first, self.later, self.later, self.first)
        self.assertEqual((report["state"], report["capacity_band_bps"], report["changed_again"]),
                         ("CA", 0, ["2000004"]))
        second, third, fourth = report["steps"]
        self.assertEqual((second["previous_known_from"], second["known_from"], second["capture_sha256"]),
                         (FIRST, LATER, "1" * 64))
        self.assertEqual(second["changed_ids"], {"2000004": dict(fields=["activities", "roles", "disposal"],
                                                                 before="conflict", after="overlap")})
        self.assertEqual(second["now_overlapping"], ["2000004"])
        self.assertEqual(third["changed_ids"], {})
        self.assertEqual(fourth["newly_flagged"], ["2000004"])
        self.assertEqual(fourth["returned_to_baseline"], ["2000004"])
        for secret in ("Example", "99-AA", "owner", "11/1/2025"):
            self.assertNotIn(secret, json.dumps(report))

    def test_loss_of_a_comparison_is_not_a_resolution(self):
        lost = deepcopy(self.first)
        lost["2000004"] = sc.card(None, ["unmatched"])
        entry, back = self.compare(self.first, lost, self.first)["steps"]
        self.assertEqual(entry["no_longer_comparable"], ["2000004"])
        self.assertEqual(entry["now_overlapping"], [])
        self.assertIn("exclusions", entry["changed_ids"]["2000004"]["fields"])
        self.assertEqual(entry["changed_ids"]["2000004"]["after"], "unavailable")
        self.assertEqual(back["newly_flagged"], ["2000004"])

    def test_role_changes_are_local_to_their_admission(self):
        owner = deepcopy(self.first)
        owner["2000004"]["roles"][0]["started_on"] = "2026-12-02"
        step = self.compare(self.first, owner)["steps"][0]
        self.assertEqual(step["changed_ids"], {"2000004": dict(fields=["roles"], before="conflict",
                                                               after="conflict")})
        self.assertEqual(step["newly_flagged"], [])

    def test_contact_at_one_outward_rounded_ton_is_an_overlap(self):
        card = self.first["2000004"]
        waste = Fraction(card["disposed"]["lo_t"])
        # 100 cy gives [40, 90] st. Federal [90, 91] still intersects at 90.
        for tons, expected in (("90.999", "overlap"), ("91", "conflict"),
                               ("39.001", "overlap"), ("39", "conflict"), ("-1", "conflict")):
            site = dict(capacity_t=waste + Fraction(tons) * sc.tx.TONNES_PER_ST)
            self.assertEqual(sc.comparison(site, card), expected)
        card["records"][0]["unit"] = "st"
        with self.assertRaisesRegex(ValueError, "dated SWIS"):
            sc.comparison(site, card)

    def test_no_skipped_reporters_or_repeated_admissions(self):
        partial = dict(self.first)
        del partial["2000006"]
        with self.assertRaisesRegex(ValueError, "same reporters"):
            self.compare(self.first, partial)
        for stamp in (EARLY, FIRST):
            with self.assertRaisesRegex(ValueError, "successive"):
                sc.changes(self.sites, [(FIRST, None, self.first), (stamp, "a" * 64, self.later)])


class Recovery(unittest.TestCase):
    def test_later_capture_can_cross_midnight_without_backdating(self):
        first, last = "2026-12-20T23:59:59Z", "2026-12-21T00:00:01Z"
        sc.check_swis_times([first, last], last, LATER)
        for received, previous in ((None, None), (last, None), (first, LATER), (last, first)):
            with self.assertRaises(sc.ghgrp.Refusal) as caught:
                sc.check_swis_times([first, last], received, previous)
            self.assertEqual((caught.exception.code, caught.exception.status), (208, 3))

    def test_short_swis_transfer_requires_another_capture_at_both_entry_points(self):
        name = sc.swis_refresh.NAME
        warc, cdx = bytearray(), bytearray(b" CDX a b a m s k r M V g u\n")
        for i, url in enumerate(sc.swis_refresh.urls()):
            cdx.extend(f"{url} 20261202102000 {url} text/plain 200 key{i} - - {len(warc)} "
                       f"{name}.warc.gz <urn:uuid:{i}>\n".encode())
            body = (b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n100\r\nx" if i == 3
                    else b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx")
            header = (f"WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: <{url}>\r\n"
                      f"WARC-Date: 2026-12-02T10:20:00Z\r\nWARC-Record-ID: <urn:uuid:{i}>\r\n"
                      f"WARC-Payload-Digest: sha1:key{i}\r\nContent-Length: {len(body)}\r\n\r\n")
            warc.extend(gzip.compress(header.encode() + body + b"\r\n\r\n"))
        with TemporaryDirectory() as folder:
            root = Path(folder)
            for suffix, raw in ((".warc.gz", warc), (".cdx", cdx)):
                (root / (name + suffix)).write_bytes(raw)
            pin = sc.refresh.finish(root, sc.swis_refresh.SCOPE, [name])["capture_sha256"]
            (received, _, paths), = sc.observations([(root, pin)], None)
            for read in (lambda: sc.swis_refresh.checked(root, pin),
                         lambda: sc.swis(paths, None, federal(), received=received, previous=FIRST)):
                with self.assertRaises(sc.ghgrp.Refusal) as caught:
                    read()
                self.assertEqual((caught.exception.code, caught.exception.status), (256, 5))
                self.assertIn("chunk", str(caught.exception))
                self.assertIn("new directory", caught.exception.remedy)
            with self.assertRaisesRegex(ValueError, "chunk"):
                sc.swis(paths, None, federal())
            out = root / "unused"
            job = self.generate(out, "--from-mirror", root / "missing-store", "--pages", root / "pages",
                                "--as-known-at", FIRST, "--swis", root, pin, "--changes")
            self.assertEqual(job.returncode, 5, job.stderr)
            failure = json.loads(job.stdout)
            self.assertEqual(failure["refusals"][0]["code"], "FWASTE-REF-253")
            self.assertIn(received, failure["next_actions"][0]["why"])
            self.assertFalse((root / "pages").exists() or out.exists())

    def test_receipt_cannot_precede_responses_or_overlap_an_earlier_admission(self):
        activity, last = "2026-12-20T20:36:08Z", "2026-12-20T20:36:18Z"
        sc.check_swis_times([activity, last], LATER, FIRST)
        sc.check_swis_times([activity, last], last, FIRST)
        for times, received, previous in (([activity, last], activity, FIRST),
                                          ([activity, last], LATER, activity),
                                          ([last, activity], LATER, FIRST),
                                          ([FIRST, last], LATER, None)):
            with self.subTest(times=times, received=received, previous=previous):
                with self.assertRaises(sc.ghgrp.Refusal) as caught:
                    sc.check_swis_times(times, received, previous)
                self.assertEqual((caught.exception.code, caught.exception.status), (208, 3))

    def test_accept_the_receipt_second_but_never_a_future_revision(self):
        sc.check_cut(FIRST, FIRST)
        sc.check_cut(FIRST, LATER)
        sc.check_cut(LATER, LATER)
        with self.assertRaises(sc.ghgrp.Refusal) as caught:
            sc.check_cut(LATER, "2026-12-20T20:36:24Z")
        self.assertEqual((caught.exception.code, caught.exception.status), (253, 5))
        self.assertIn("--as-known-at " + LATER, caught.exception.remedy)

    def test_mirror_requires_the_store_pages_and_cut_as_one_source(self):
        with TemporaryDirectory() as folder:
            out = Path(folder) / "state.json"
            store = ["--from-mirror", folder]
            pages = ["--pages", str(Path(folder) / "pages")]
            cut = ["--as-known-at", FIRST]
            for flags in (store, pages, cut, ["--changes"], [*store, *cut], [*store, *pages], [*pages, *cut],
                          ["--mirror-binary", "unused"], [*store, *pages, *cut, "--warc", "ignored"]):
                with self.subTest(flags=flags):
                    p = self.generate(out, *flags)
                    self.assertEqual((p.returncode, p.stdout), (2, ""), p.stderr)
                    self.assertFalse(out.exists())

    def test_refuse_missing_mirror_and_keep_state_out_of_both_federal_locations(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            store, pages = root / "store", root / "pages"
            store.mkdir()
            pages.mkdir()
            for parent, exit_code, code in [(store, 8, 531), (pages, 8, 531), (root, 5, 253)]:
                with self.subTest(parent=parent):
                    out = parent / "state.json"
                    p = self.generate(out, "--from-mirror", store, "--pages", pages, "--as-known-at", LATER,
                                      "--mirror-binary", "unused")
                    self.assertEqual(p.returncode, exit_code, p.stderr)
                    error = json.loads(p.stdout)
                    self.assertEqual(error["refusals"][0]["code"], f"FWASTE-REF-{code}")
                    self.assertTrue(error["next_actions"][0]["why"])
                    self.assertNotIn("pin", error)
                    self.assertFalse(out.exists())
                    self.assertEqual((list(pages.iterdir()), list(store.iterdir())), ([], []))

    @staticmethod
    def generate(out, *flags):
        return subprocess.run([sys.executable, "-I", "-B", sc.__file__, "--out", out, *flags],
                              capture_output=True, text=True, timeout=20)


if __name__ == "__main__":
    unittest.main()
