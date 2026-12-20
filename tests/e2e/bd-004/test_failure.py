"""Synthetic failures, with no operator data or network access."""
import argparse
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import failure
from failure import admission, payload, refresh
from test_refresh import capture


class Failure(unittest.TestCase):
    def setUp(self):
        item = refresh.family("ghgrp")
        self.count = refresh.count_urls(item)[0]
        self.page = next(iter(refresh.pages(item, [12])))

    def test_failed_transport_takes_precedence_over_body_and_schema(self):
        for part, url in (("counts", self.count), ("rows", self.page)):
            for body in (b"", b"Bad Gateway", b'[{"TOTALQUERYRESULTS":0}]'):
                row = dict(url=url, status=502, body=body)
                self.assertEqual(failure.classify(part, row), ("fetch_failed", "HTTP 502"))
            self.assertEqual(failure.classify(part, dict(url=url, status=200, body=b""))[0], "incomplete_export")

    def test_schema_drift_and_observed_zero_are_distinct(self):
        for body in (b'[{"RENAMED":0}]', b'[{"TOTALQUERYRESULTS":false}]', b"<html>"):
            row = dict(url=self.count, status=200, body=body)
            self.assertEqual(failure.classify("counts", row)[0], "parser_incompatible")
        for part, url, body in (("counts", self.count, b'[{"TOTALQUERYRESULTS":0}]'), ("rows", self.page, b"[]")):
            with self.assertRaises(payload.Refusal):
                failure.classify(part, dict(url=url, status=200, body=body))

    def test_diagnostic_does_not_accept_foreign_or_misaligned_pages(self):
        for url in (self.page.replace("data.epa.gov", "example.org"), self.page.replace("0:9999", "1:10000"),
                    self.page.removesuffix("JSON"), self.count):
            with self.assertRaises(payload.Refusal):
                failure.classify("rows", dict(url=url, status=500, body=b""))

    def test_wrong_pin_record_or_success_never_creates_a_store(self):
        root, pin = capture(first_body=b'[{"RENAMED":0}]')
        _, paths = refresh.inputs(root, "counts", pin)
        _, warc, _, index = paths[admission.COUNTS]
        work = root / "diagnosis"
        for pins, number, code in (((warc, "0" * 64), 0, 530), (("0" * 64, index), 0, 530),
                                   ((warc, index), 99, 253), ((warc, index), 1, 531)):
            with self.assertRaises(payload.Refusal) as caught:
                failure.replay("counts", root, pins, f"<urn:uuid:{number}>", work, "fwaste-mirror")
            self.assertEqual(caught.exception.code, code)
            self.assertFalse(work.exists())
        with self.assertRaises(payload.Refusal) as caught:
            refresh.checked(root, "counts", pin)
        self.assertEqual(caught.exception.code, 254)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Run a planted count failure against the native mirror.")
    parser.add_argument("case", choices=["schema", "empty"])
    parser.add_argument("work", type=Path, help="new private directory")
    parser.add_argument("--binary", default="fwaste-mirror")
    options = parser.parse_args()
    body, status = {"schema": (b'[{"RENAMED":0}]', "parser_incompatible"),
                    "empty": (b"", "incomplete_export")}[options.case]
    try:
        root, pin = capture(first_body=body)
        _, paths = refresh.inputs(root, "counts", pin)
        _, warc, _, index = paths[admission.COUNTS]
        failure.replay("counts", root, (warc, index), "<urn:uuid:0>", options.work, options.binary)
        receipt = json.loads((options.work / "receipt.json").read_bytes(), object_pairs_hook=refresh.distinct)
        admission.require(receipt["task"]["status"] == status, "wrong failure classification")
    except FileExistsError:
        parser.error("use a fresh diagnostic directory")
    except (ValueError, OSError, KeyError, TypeError) as exc:
        print(f"FWASTE-REF-531 {exc}. Check the synthetic replay and its receipt.", file=sys.stderr)
        sys.exit(8)
