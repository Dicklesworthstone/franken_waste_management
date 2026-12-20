"""Small synthetic exports for the cross-release E-GGRT comparison."""
import hashlib
import io
import sys
import tempfile
from pathlib import Path
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import registry_changes as changes
from registry_changes import frs
from refresh import INVENTORY, admission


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

    def test_later_swis_cut_and_pin_are_checked_before_reading_either_archive(self):
        def manifest(scope, source, second):
            root = Path(tempfile.mkdtemp(prefix="fwaste-registry-"))
            files = {}
            for suffix in (".cdx", ".warc.gz"):
                leaf = source + "-fetch" + suffix
                with (root / leaf).open("xb") as out:
                    out.write(b"invalid archive")
                files[leaf] = hashlib.sha256(b"invalid archive").hexdigest()
            raw = admission.canonical(dict(format="fwaste-refresh-v1", scope=scope, files=files,
                                           inventory_sha256=INVENTORY, received_at=second))
            with (root / "observation.json").open("xb") as out:
                out.write(raw)
            return root, hashlib.sha256(raw).hexdigest()

        first, later = "2026-12-02T10:00:00Z", "2026-12-02T10:00:01Z"
        echo = manifest("echo", "epa.echo", first)
        swis = manifest("swis-isolated", "ca.swis", later)
        for cut, obs, code in ((first, swis, 253), (later, (swis[0], "0" * 64), 530)):
            with self.assertRaises(frs.ghgrp.Refusal) as caught:
                changes.compare(*echo, cut, True, obs)
            self.assertEqual(caught.exception.code, code)
        with self.assertRaisesRegex(ValueError, "requires local state review"):
            changes.compare(*echo, later, False, swis)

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
