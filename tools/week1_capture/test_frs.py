"""Small source counterexamples. The complete release runs through bd-001/source.sh."""
import csv
import gzip
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import frs


class Archive(unittest.TestCase):
    def read_report(self, raw):
        try:
            return json.loads(raw)
        except json.JSONDecodeError as exc:
            self.fail(f"invalid archive report at line {exc.lineno}, column {exc.colno}")

    def test_pins_belong_to_bd000(self):
        root = frs.ghgrp.ROOT / "evidence/bootstrap/BD-000"
        path = str(frs.WARC.relative_to(frs.ghgrp.ROOT))
        self.assertIn(f"{frs.DIGEST}  {path}", (root / "WARC.sha256").read_text().splitlines())
        sources = self.read_report((root / "report.json").read_text())["families"]
        [family] = [r for r in sources if r["id"] == "epa.echo"]
        self.assertEqual(family["tier"], "T1")
        [entry] = [r for r in family["files"] if r["url"] == frs.URL]
        self.assertEqual((entry["warc"], entry["sha256"], entry["captured_at"], entry["status"]),
                         (path, frs.ZIP_SHA, frs.CAPTURED, 200))

    def test_recovered_zip_must_be_pinned_before_opening_and_cannot_mask_an_archive(self):
        with self.assertRaises(frs.ghgrp.Refusal) as failed:
            frs.compare({}, None, downloaded=b"the wrong FRS response")
        self.assertEqual((failed.exception.code, failed.exception.status), (530, 8))
        for path, stage in ((frs.WARC, None), (None, Path(__file__))):
            with self.assertRaisesRegex(ValueError, "either"):
                frs.compare({}, path, stage=stage, downloaded=b"")

    def test_tail_checks_skipped_members_and_rejects_truncation_and_append(self):
        prefix = b"earlier" * 200_000
        body = b"FRS"
        full = prefix + body
        def read(data):
            return frs.verified_tail(io.BytesIO(data), len(prefix), len(full), hashlib.sha256(full).hexdigest())
        self.assertEqual(read(full), body)
        for damaged in (b"", prefix[:-1], full[:-1], full + b"!", b"X" + full[1:], prefix + b"FR5"):
            with self.assertRaises(frs.ghgrp.Refusal) as exc:
                read(damaged)
            self.assertEqual((exc.exception.code, exc.exception.status), (530, 8))

    def test_capture_reader_drops_over_limit_body_but_hashes_every_piece(self):
        response = b"HTTP/1.1 200 OK\r\n\r\n"
        def member(payload):
            block = response + payload
            return gzip.compress(b"WARC/1.0\r\nWARC-Type: response\r\nContent-Length: %d\r\n\r\n%s\r\n\r\n"
                                 % (len(block), block))
        limit = frs.warcread.CHUNK
        data = b"X" * limit
        archive = member(data + b"!") + member(data) + member(b"")
        with gzip.GzipFile(fileobj=io.BytesIO(archive)) as stream:
            over, equal, empty = frs.warcread.responses(stream, keep_limit=limit)
        self.assertIsNone(over["body"])
        self.assertEqual(over["sha256"], hashlib.sha256(data + b"!").hexdigest())
        self.assertEqual(equal["body"], data)
        self.assertEqual(empty["body"], b"")

    def test_logical_record_numbers_after_embedded_newline(self):
        fields = frs.HEADERS[frs.LINKS]
        first = ["EIS", "1000001", "110000000000", "a\nb"] + [""] * 9
        second = ["E-GGRT", "1000001", "110000000001"] + [""] * 10
        def parse(rows):
            buf = io.StringIO()
            csv.writer(buf).writerows(rows)
            buf.seek(0)
            return list(frs.records(buf, frs.LINKS))
        self.assertEqual(parse([fields, first, second]), [(2, first), (3, second)])
        for rows in ([], [fields[::-1]], [fields, first[:-1]], [fields, first + [""]]):
            with self.assertRaises(ValueError):
                parse(rows)

    def test_cli_damaged_archive_gives_recovery(self):
        here = Path(__file__)
        run = subprocess.run([sys.executable, "-I", "-B", frs.__file__, "--ghgrp-warc", here],
                             capture_output=True, text=True, timeout=10, check=False)
        self.assertEqual(run.returncode, 8, run.stderr)
        report = self.read_report(run.stdout)
        self.assertEqual(report["refusals"][0]["code"], "FWASTE-REF-530")
        self.assertTrue(report["next_actions"][0]["why"])


class Crosswalk(unittest.TestCase):
    def setUp(self):
        self.a, self.b, self.c = "110000000001", "110000000002", "110000000003"
        self.sites = {k: dict(frs_id=r, latitude="32", longitude="-101")
                      for k, r in (("1000001", self.a), ("1000002", self.b), ("1000003", None))}
        self.links = [(3, ["EIS", "1000001", self.a]), (6, ["E-GGRT", "1000001", self.b]),
                      (8, ["E-GGRT", "1000002", self.b]), (9, ["E-GGRT", "1000003", self.c])]
        self.points = [(4, [""] * 5 + [self.a, "", "", "32", "-101"]),
                       (5, [""] * 5 + [self.b, "", "", "32", "-100"])]

    def test_only_exact_program_key_and_no_nearest_or_one_to_one_override(self):
        rows = frs.reconcile(self.sites, self.links, self.points)
        self.assertEqual(rows, frs.reconcile(self.sites, self.links[::-1], self.points[::-1]))
        a, b, c = rows.values()
        self.assertEqual(a["comparison"], "different")
        self.assertEqual(a["hh"]["distance_m"], 0)
        self.assertGreater(a["echo"]["distance_m"], 90000)
        self.assertEqual((a["program_record"], a["echo"]["facility_record"]), (6, 5))
        self.assertEqual(a["other_hh_reporters"], ["1000002"])
        self.assertEqual(b["other_hh_reporters"], ["1000001"])
        self.assertEqual(b["comparison"], "same")
        self.assertEqual(c["comparison"], "missing_hh_id")
        self.assertIsNone(c["hh"]["frs_id"])
        self.assertEqual(c["echo"], dict(frs_id=self.c, facility_record=None, distance_m=None))

    def test_duplicate_missing_or_malformed_id_never_wins_by_order(self):
        for links in (self.links[:-1], self.links + [self.links[1]],
                      self.links + [(10, ["E-GGRT", "1000001", self.a])],
                      self.links[:-1] + [(9, ["E-GGRT", "1000003", "1e11"])]):
            with self.assertRaises(ValueError):
                frs.reconcile(self.sites, links, self.points)
        with self.assertRaisesRegex(ValueError, "duplicate FRS"):
            frs.reconcile(self.sites, self.links, self.points * 2)


if __name__ == "__main__":
    unittest.main()
