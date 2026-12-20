"""Check the actual operator serialization against the synthetic Rust CLI input."""
import hashlib
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_index as index

FIXTURE = Path(__file__).resolve().parents[2] / "tests/e2e/bd-043/federal.json"


def sample():
    early = "2026-12-01T05:44:05Z"
    late = "2026-12-01T05:46:21Z"
    page = dict(url="https://example.invalid/rows", captured_at=early, sha256="a" * 64)

    def reporter(key, state, capacity, values):
        annual = [dict(year=y, tons=t, table="annual", method="weighed", facility_id=key,
                       reporting_vintage=2023, t3_isolated=False) for y, t in values]
        records = [(page["url"], 7, index.ghgrp.INFO, None)]
        records.extend((page["url"], i, index.ghgrp.ANNUAL, row) for i, row in enumerate(annual, 21))
        return dict(facility_name="Example " + state, frs_id=None, state=state, county="Test",
                    latitude="42", longitude="-74", is_open="Y", parent_company="Example parent",
                    parent_source=dict(page, row=1), pages=[page], capacity_t=capacity,
                    annual=annual, historic=[], quantity_sources=index.ghgrp.quantity_sources([page], records))

    sites = {"1000001": reporter("1000001", "TX", "100.50", [(2022, "30"), (2022, "30"), (2023, "66")]),
             "1000002": reporter("1000002", "CA", "1", [(2023, "2")]),
             "1000003": reporter("1000003", "PA", "1", [(2021, "1"), (2023, "0")])}
    base = dict(name="Example listing", state="TX", county="Test", alias=None, ghgrp_id="1000001",
                location=index.lmop.point("42", "-74"), status="Closed", reported_owner="Example owner",
                reported_operator="Example operator")
    rows = [dict(base, lmop_id="7", workbook_row=2),
            dict(base, lmop_id="8", alias="Old Road", workbook_row=3, location=index.lmop.point("41", "-74")),
            dict(base, lmop_id="9", state="CA", workbook_row=4, location=None, ghgrp_id="1999999"),
            dict(base, lmop_id="10", state="CA", workbook_row=5, ghgrp_id="1000002")]
    return sites, rows, early, late


def make(*inputs):
    return index.compile_index(*inputs, scope="synthetic", hh_sha256="b" * 64, lmop_sha256="c" * 64,
                               workbook_sha256="d" * 64)


class Handoff(unittest.TestCase):
    def test_cli_bytes_and_order(self):
        sites, rows, early, late = sample()
        result = make(sites, rows, early, late)
        self.assertEqual(result["hh"]["1000001"]["cumulative_t"], "96")
        self.assertEqual(result["hh"]["1000001"]["repeated_rows"], 1)
        self.assertEqual(result["hh"]["1000002"]["balance"], "negative_remainder")
        self.assertIsNone(result["hh"]["1000003"]["cumulative_t"])
        self.assertEqual(result["hh"]["1000003"]["annual_t"], "0")
        self.assertEqual(result["hh"]["1000003"]["missing_years"], [2022])
        self.assertEqual(index.encode(result), FIXTURE.read_bytes())
        self.assertEqual(index.encode(make(sites, rows[::-1], early, late)), FIXTURE.read_bytes())

    def test_corrupt_inputs(self):
        sites, rows, early, late = sample()
        with self.assertRaisesRegex(ValueError, "duplicate LMOP"):
            make(sites, rows + [rows[0]], early, late)
        sites["1000001"]["annual"][0]["tons"] = "31"
        with self.assertRaisesRegex(ValueError, "citations disagree"):
            make(sites, rows, early, late)

    def test_no_overwrite(self):
        before = hashlib.sha256(FIXTURE.read_bytes()).digest()
        with self.assertRaises(FileExistsError):
            index.publish(make(*sample()), FIXTURE)
        self.assertEqual(hashlib.sha256(FIXTURE.read_bytes()).digest(), before)

    def test_mirror_read_binds_page_status_and_cut(self):
        cut = "2026-12-01T05:46:24Z"
        row = dict(id="snap:example", source="epa.lmop", byte_len=9, known_from=cut,
                   status="admitted", http_status=200)
        result = dict(snapshot=row, byte_len=9, as_known_at=cut, written_to=None)
        env = dict(fmt="FMT-ENV-1", world="sim", verb="mirror read", as_of="2026-12-01", ok=True, exit=0,
                   mandate=None, principal=None, plan_digest=None, determinism="bitwise", receipts=[],
                   no_claim=dict.fromkeys(index.admission.FLAGS, False), refusals=[], next_actions=[], result=result)

        def read(value, code=0, at=cut):
            index.check_read(index.admission.canonical(value) + b"\n", code, row, at)

        read(env)
        early = "2026-12-01T05:46:23Z"
        for diff in (dict(byte_len=9.0), dict(snapshot=row | {"id": "snap:wrong"}), dict(written_to="out"),
                     dict(snapshot=row | {"status": "fetch_failed"}), dict(as_known_at=early)):
            with self.assertRaises(index.ghgrp.Refusal):
                read(env | {"result": result | diff})
        with self.assertRaises(index.ghgrp.Refusal):
            read(env | {"result": result | {"as_known_at": early}}, at=early)
        with self.assertRaises(index.ghgrp.Refusal):
            read(env, code=5)
        action = dict(kind="cmd", argv=["fwaste", "source", "status", row["source"]], why="status <src>")
        refusal = dict(code="FWASTE-REF-253", exit=5, next=action)
        with self.assertRaises(index.ghgrp.Refusal) as caught:
            read(env | dict(ok=False, exit=5, refusals=[refusal], next_actions=[action], result=None), 5, early)
        self.assertEqual((caught.exception.code, caught.exception.status), (253, 5))
        self.assertIn(cut, caught.exception.remedy)
        self.assertIn(row["source"], caught.exception.remedy)
