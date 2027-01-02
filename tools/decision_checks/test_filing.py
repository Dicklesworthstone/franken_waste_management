"""A report supplies addresses, never the authority for a read or the value of an observation."""
from copy import deepcopy
import io
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import filing
from filing import ghgrp, payload


FACILITY = "1002655"


def page(table):
    url = next(u for u, (name, _) in ghgrp.page_inventory().items() if name == table)
    return dict(url=url, captured_at="2026-12-01T05:33:05Z", sha256="a" * 64)


def snapshot(p):
    return dict(id="snap:" + "0" * 24, url=p["url"], status="admitted", http_status=200, byte_len=1234,
                provenance="warc:example#<urn:uuid:original>", retrieval_time=p["captured_at"],
                payload_sha256=p["sha256"])


class Citation(unittest.TestCase):
    def setUp(self):
        self.page = page(ghgrp.HIST)
        self.snap = snapshot(self.page)
        self.ref = dict(row=7, page=1, table="historic", method="OTHER", reported_t="0.000000000000000001")
        self.row = dict(facility_id=FACILITY, reporting_year="2023", hist_waste_disposal_year="1968",
                        histyr_ann_wste_disposal_qty=".000000000000000001", histyr_ann_wste_qty_mthd_used="OTHER")

    def locate(self, ref, *, citation=None, snapshots=None, year=1968):
        site = dict(pages=[citation or self.page])
        return filing.resolve(site, [ref], snapshots or [self.snap], year, None)

    def test_resolve_identifies_the_exact_response_before_decoding_any_rows(self):
        self.assertEqual(self.locate(self.ref), {1: (self.snap, [self.ref])})
        identified = dict(self.page, record_id="<urn:uuid:original>")
        self.assertEqual(self.locate(self.ref, citation=identified), self.locate(self.ref))
        for change, code in [({"record_id": "other"}, 253), ({"sha256": "b" * 64}, 530),
                             ({"captured_at": "2026-12-01T05:33:04Z"}, 531)]:
            with self.assertRaises(payload.Refusal) as got:
                self.locate(self.ref, citation=self.page | change)
            self.assertEqual(got.exception.code, code)
        for data in [[self.snap, self.snap], [dict(self.snap, http_status=301)], [dict(self.snap, byte_len=0)]]:
            with self.assertRaises(payload.Refusal):
                self.locate(self.ref, snapshots=data)

    def test_one_based_citations_are_typed_and_cannot_be_repeated_or_reinterpreted(self):
        for key, wrong in [("page", 0), ("page", 2), ("page", True), ("row", -1), ("row", 0), ("row", 10001),
                           ("row", "7"), ("row", True), ("row", 7.0), ("table", "annual")]:
            with self.subTest(key=key, value=wrong), self.assertRaises(payload.Refusal):
                self.locate(self.ref | {key: wrong})
        with self.assertRaises(payload.Refusal):
            self.locate(self.ref, year=None)
        with self.assertRaisesRegex(payload.Refusal, "repeated citation"):
            filing.resolve(dict(pages=[self.page]), [self.ref, self.ref], [self.snap], 1968, None)

    def test_decimal_method_and_reporter_have_to_come_from_the_original_row(self):
        def read(row):
            return filing.evidence(ghgrp.HIST, row, FACILITY, self.ref, "8", 1968, None)

        got = read(self.row)
        self.assertEqual(got["reported_t"], "0.000000000000000001")
        self.assertEqual(got["source_value"], ".000000000000000001")
        self.assertEqual(got["method"], "OTHER")
        for key, wrong in [("facility_id", "1000090"), ("reporting_year", "2022"),
                           ("hist_waste_disposal_year", "1969"), ("histyr_ann_wste_disposal_qty", "0"),
                           ("histyr_ann_wste_qty_mthd_used", "SCALE")]:
            with self.subTest(key=key), self.assertRaises(payload.Refusal):
                read(self.row | {key: wrong})

    def test_zero_blank_and_capacity_are_different_observations(self):
        zero = dict(self.row, histyr_ann_wste_disposal_qty="0")
        blank = dict(zero, hist_waste_disposal_year=None, histyr_ann_wste_disposal_qty=None)
        ref = dict(self.ref, reported_t="0")
        measured = filing.evidence(ghgrp.HIST, zero, FACILITY, ref, "8", 1968, None)
        self.assertEqual((measured["reported_t"], measured["empty_table"]), ("0", False))
        empty = filing.evidence(ghgrp.HIST, blank, FACILITY, self.ref, "8", None, "historic")
        self.assertEqual((empty["reported_t"], empty["empty_table"]), (None, True))
        with self.assertRaises(payload.Refusal):
            filing.evidence(ghgrp.HIST, blank, FACILITY, ref, "8", 1968, None)
        with self.assertRaises(payload.Refusal):
            filing.evidence(ghgrp.HIST, zero, FACILITY, ref, "8", None, "historic")
        info = dict(facility_id=FACILITY, reporting_year="2023", landfill_capacity="8.102")
        self.assertEqual(filing.evidence(ghgrp.INFO, info, FACILITY, ref, "8.102", None, None)["reported_t"], "8.102")
        with self.assertRaises(payload.Refusal):
            filing.evidence(ghgrp.INFO, info, FACILITY, ref, "8", None, None)

    def test_no_result_for_a_missing_year_or_wrong_release(self):
        years = [dict(year=1968, rows=[self.ref]), dict(year=1969, rows=[])]
        site = dict(disposal=dict(history=dict(years=years, empty_tables=[])))
        result = dict(reporting_year=2023, ghgrp_warc_sha256=ghgrp.DIGEST, unit="metric_tons", sites={FACILITY: site})
        report = dict(case="national", diagnostic_only=True, result=result)
        self.assertEqual(filing.select(report, FACILITY, 1968, None), (site, [self.ref]))
        for year in (1967, 1969):
            with self.assertRaises(payload.Refusal) as got:
                filing.select(report, FACILITY, year, None)
            self.assertEqual(got.exception.code, 253)
        changed = deepcopy(report)
        changed["result"]["ghgrp_warc_sha256"] = "0" * 64
        with self.assertRaises(payload.Refusal):
            filing.select(changed, FACILITY, 1968, None)
        years.append(years[0])
        with self.assertRaises(payload.Refusal):
            filing.select(report, FACILITY, 1968, None)
        with self.assertRaises(ValueError):
            filing.read_report(io.BytesIO(b'{"case":"national","case":"site"}'))
