"""Small synthetic exports for the cross-release E-GGRT comparison."""
import io
import sys
from pathlib import Path
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import registry_changes as changes
from registry_changes import frs


def export(links, facilities):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as archive:
        for member, records in ((frs.LINKS, links), (frs.FACILITIES, facilities)):
            header = frs.HEADERS[member]
            lines = [header] + [r + [""] * (len(header) - len(r)) for r in records]
            archive.writestr(member, "".join(",".join(r) + "\n" for r in lines))
    return buf.getvalue()


class Registry(unittest.TestCase):
    def setUp(self):
        self.a, self.b, self.c = "110000000001", "110000000002", "110000000003"
        self.sites = {"1000001": dict(state="TX", latitude="30", longitude="-100", frs_id=self.a)}
        self.links = [["E-GGRT", "1000001", self.b], ["OTHER", "1000001", self.a]]
        self.points = [[""] * 5 + [key] for key in (self.a, self.b, self.c)]

    def test_reordering_changes_citations_but_not_identity(self):
        first, totals = changes.registry(self.sites, export(self.links, self.points))
        last, _ = changes.registry(self.sites, export(self.links[::-1], self.points[::-1]))
        self.assertEqual(totals, {frs.LINKS: 2, frs.FACILITIES: 3})
        self.assertNotEqual(first, last)
        self.assertEqual(changes.differences(self.sites, first, last)["changed_ids"], {})

    def test_both_different_is_still_a_change(self):
        first, _ = changes.registry(self.sites, export(self.links, self.points))
        last, _ = changes.registry(self.sites, export([["E-GGRT", "1000001", self.c]], self.points))
        result = changes.differences(self.sites, first, last)
        self.assertEqual(result["transitions"], {"different_to_different": 1})
        self.assertEqual(result["changed_by_state"], {"TX": 1})
        self.assertEqual(result["changed_ids"]["1000001"]["after"]["frs_id"], self.c)
        first["1000001"]["echo"]["tx_permit_links"] = {"private": {}}
        last["1000001"]["echo"]["swis_activity_rows"] = {"private": []}
        self.assertNotIn("private", str(result))
        self.assertEqual(result, changes.differences(self.sites, first, last))
        self.assertEqual(set(result["changed_ids"]["1000001"]["after"]),
                         {"frs_id", "facility_record", "distance_m"})
        with self.assertRaises(frs.ghgrp.Refusal):
            changes.differences(self.sites, first, {})

    def test_duplicate_or_missing_rows_are_not_accepted_as_reassignments(self):
        for links, points, code in [(self.links * 2, self.points, 254), ([], self.points, 256),
                                    (self.links, self.points[:1], 256), (self.links, self.points * 2, 254)]:
            with self.assertRaises(frs.ghgrp.Refusal) as caught:
                changes.registry(self.sites, export(links, points))
            self.assertEqual(caught.exception.code, code)
            self.assertTrue(caught.exception.remedy)
