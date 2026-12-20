"""Synthetic WR/GM lines. Archive-scale checks live in tests/e2e/bd-140/flows.py."""
from decimal import Decimal
import io
from pathlib import Path
import sys
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from us_assets import payload, rcra

CODE = "TXD000000001"


def line(n, *, origin="MO", method="H132", quantity="0.1", form="WR", wastewater="N", include="Y"):
    row = [""] * 61
    shipper = origin+"D000000002"
    row[0] = CODE if form == "WR" else shipper
    row[6:10] = form, "ONSITE" if form == "WR" else "OFFSITE", "2025", "TX"
    row[12:18] = "Fixture", "1", "Main Road", "", "Synthetic", "TX"
    row[26:30] = ["Y", include, "Y", include]
    row[34], row[36] = method, wastewater
    row[39:43] = quantity, quantity, CODE, "TX"
    row[45:47] = shipper, origin
    return 0, n, row


def receiver():
    sites, groups, stats = rcra.aggregate([
        line(2, form="GM", quantity="0.6"), line(3, include="N", quantity="5"),
        line(4), line(5, quantity="0.2", wastewater="Y"),
        line(6, origin="FC", method="S132", quantity="1E-7"), line(7, method="H141", quantity="0.3")], 2025)
    return rcra.receiver(CODE, sites[CODE], groups[CODE], 2025, []), stats


class Receipts(unittest.TestCase):
    def test_only_included_receipts_and_distinct_shipment_account(self):
        row, stats = receiver()
        self.assertEqual((stats["rows"], stats["included_wr"], stats["excluded_wr"]), (6, 4, 1))
        self.assertEqual(stats["received_tons"], "0.6000001")
        self.assertEqual(stats["methods"], {"H132": "0.3", "S132": "0.0000001", "H141": "0.3"})
        self.assertEqual(stats["counterparty_pairs"], dict(wr_only=1, gm_only=0, shared=1, equal_tons=1,
                                                        gm_shipped_tons="0.6", shared_absolute_difference_tons="0.0"))
        self.assertEqual(row["receipt_rows"], 4)
        self.assertEqual(row["receipts"][1]["first"], [0, 4])
        self.assertIsNone(row["point"])

    def test_method_and_origin_must_coincide(self):
        row, _ = receiver()
        self.assertIsNone(rcra.select(row, "FC", "H132"))
        self.assertIsNone(rcra.select(row, "FC", kind="landfill"))
        self.assertEqual(rcra.select(row, kind="landfill"), dict(year=2025, received_tons="0.3",
                                                               wastewater_tons="0.2", receipt_rows=2))
        self.assertEqual(rcra.select(row, kind="storage_transfer")["received_tons"], "0.3000001")
        self.assertEqual(rcra.activity("S132"), "storage_transfer")
        self.assertNotEqual(rcra.activity("H130"), "rcra_landfill")

    def test_changed_site_year_identity_or_row_shape_refuses(self):
        for field, value in [(8, "2023"), (12, "Another name"), (17, "MI"), (34, ""), (41, "other"),
                             (42, "NM"), (46, "TX"), (36, "")]:
            bad = line(4)
            bad[2][field] = value
            with self.subTest(field=field), self.assertRaises(payload.Refusal):
                rcra.aggregate([line(2, form="GM"), line(3), bad], 2025)
        with self.assertRaises(payload.Refusal):
            rcra.aggregate([(0, 2, ["WR"])], 2025)
        for text in ("0", "-2", "nan", "inf", "1e99", "1E-99999", " 2"):
            with self.assertRaises(payload.Refusal):
                rcra.amount(text)
        self.assertEqual(rcra.amount("6E-7"), Decimal("0.0000006"))

    def test_unrecognized_csv_or_partial_zip_never_opens(self):
        for count in (1, 2):
            raw = io.BytesIO()
            with zipfile.ZipFile(raw, "w") as z:
                for i in range(count):
                    z.writestr(f"BR_REPORTING_2025_{i}.csv", "wrong,header\n")
            with self.assertRaises(payload.Refusal):
                list(rcra.records(raw.getvalue(), 2025))

    def test_unique_same_state_registry_point_required(self):
        row, _ = receiver()
        key = "110000000001"
        link = 7, ["RCRAINFO", CODE, key]
        facility = 8, ["", "", "", "TX", "", key, "", "", "30", "-90"]
        site = ["Fixture", "", "", "", "", "TX", "", "", ""]
        def locate(links, facilities):
            candidates = rcra.registry({CODE}, links, facilities)[CODE]
            groups = {i: dict(g, tons=Decimal(g["tons"]), wastewater_tons=Decimal(g["wastewater_tons"]))
                      for i, g in enumerate(row["receipts"])}
            return rcra.receiver(CODE, site, groups, 2025, candidates)
        self.assertEqual(locate([link], [facility])["point"], [-90, 30])
        for links, facilities in (([], [facility]), ([link, link], [facility]), ([link], [facility, facility]),
                                  ([link], [])):
            self.assertIsNone(locate(links, facilities)["point"])
        facility[1][3] = "LA"
        conflict = locate([link], [facility])
        self.assertEqual(conflict["frs"], "")
        self.assertIsNone(conflict["point"])
        self.assertIn("No unique same-state FRS facility", conflict["issues"])

    def test_same_id_changes_separate_missing_cycles(self):
        row, _ = receiver()
        old = dict(row, year=2023, address="old", receipts=[dict(row["receipts"][1], tons="1.00")])
        rows = [dict(row, receipt_history=[old, row]), dict(row, id="other", receipt_history=[row])]
        change = rcra.compare(rows, method="H132")
        self.assertEqual((change["matched_change"], change["last_only_tons"], change["change"]),
                         ("-0.70", "0.3", "-0.40"))
        self.assertTrue(change["observations"][0]["address_changed"])
        self.assertIsNone(change["observations"][1]["change"])
        self.assertIsNone(rcra.compare(rows, method="S132")["change"])
        self.assertIsNone(rcra.compare(rows, origin="FC", method="H132")["earlier"])
