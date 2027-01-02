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

        newest = "2026-12-02T10:00:02Z"
        current = manifest("echo", "epa.echo", newest)
        for sequence in ([echo, current], [current, current], [echo, echo, current]):
            with self.assertRaises(frs.ghgrp.Refusal) as caught:
                changes.compare(*sequence[0], newest, False, prior_echo=sequence[1:])
            self.assertEqual((caught.exception.code, caught.exception.status), (208, 3))
            self.assertTrue(caught.exception.remedy)
        with self.assertRaises(frs.ghgrp.Refusal) as caught:
            changes.compare(*current, first, True, swis, prior_echo=[echo])
        self.assertEqual((caught.exception.code, caught.exception.status), (253, 5))
        self.assertIn(newest, caught.exception.remedy)
        with self.assertRaises(frs.ghgrp.Refusal) as caught:
            changes.compare(*current, newest, True, swis, prior_swis=[swis], prior_echo=[echo])
        self.assertEqual((caught.exception.code, caught.exception.status), (208, 3))
        with self.assertRaises(frs.ghgrp.Refusal) as caught:
            changes.compare(*current, newest, False, prior_echo=[(echo[0], current[1])])
        self.assertEqual((caught.exception.code, caught.exception.status), (530, 8))

    def test_reporter_returns_to_filing_key_after_two_different_assignments(self):
        def data(link):
            body = export([["E-GGRT", "1000001", link]], self.points)
            return changes.registry(self.sites, body)[0]

        baseline = dict(sites=data(self.a), digest_sha256={}, captured_at=frs.CAPTURED, comparisons={"same": 1})
        times = [f"2026-12-0{i}T10:20:00Z" for i in (2, 3, 4, 5)]
        releases = [(dict(known_from=stamp), data(key))
                    for stamp, key in zip(times, (self.b, self.c, self.c, self.a), strict=True)]
        result = changes.compare_releases(self.sites, baseline, iter(releases), times[-1], False)
        self.assertEqual(result["changed_ids"], {})
        self.assertEqual(result["transitions"], {"same_to_same": 1})
        self.assertFalse(result["export_authorized"])
        self.assertNotIn("local_review", result)
        history = result["history"]
        self.assertEqual(history["reporters_changed"], 1)
        self.assertEqual(history["changed_again"], ["1000001"])
        self.assertEqual(history["returned_to_baseline"], ["1000001"])
        steps = history["steps"]
        self.assertEqual([s["previous_known_from"] for s in steps], [frs.CAPTURED, *times[:-1]])
        self.assertEqual([s["known_from"] for s in steps], times)
        self.assertEqual([s["changed_by_state"] for s in steps], [{"TX": 1}, {"TX": 1}, {}, {"TX": 1}])
        self.assertEqual(steps[1]["transitions"], {"different_to_different": 1})
        self.assertEqual(steps[1]["changed_ids"]["1000001"]["after"]["frs_id"], self.c)
        self.assertEqual(steps[2]["transitions"], {"different_to_different": 1})
        self.assertEqual(steps[2]["changed_ids"], {})
        self.assertEqual(steps[-1]["changed_ids"]["1000001"]["before"]["frs_id"], self.c)
        self.assertEqual(steps[-1]["changed_ids"]["1000001"]["after"]["frs_id"], self.a)

        prior = changes.compare_releases(self.sites, baseline, releases[:2], times[1], False)
        self.assertEqual(prior["history"]["steps"], steps[:2])
        self.assertEqual(prior["history"]["returned_to_baseline"], [])
        self.assertEqual(prior["changed_ids"]["1000001"]["before"]["frs_id"], self.a)
        self.assertEqual(prior["changed_ids"]["1000001"]["after"]["frs_id"], self.c)
        self.assertNotIn("history", changes.compare_releases(self.sites, baseline, releases[:1], times[0], False))
        with self.assertRaises(frs.ghgrp.Refusal) as caught:
            changes.compare_releases(self.sites, baseline, [], times[0], False)
        self.assertEqual((caught.exception.code, caught.exception.status), (256, 5))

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
