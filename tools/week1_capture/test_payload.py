"""Indexed response identity and byte comparison, independent of the private archive directory."""
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import payload


def response(index, *, url=None):
    data = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n%d\r\n0\r\n\r\n" % index
    url = url or f"https://example.org/{index}"
    record = (f"WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: <{url}>\r\n"
              f"WARC-Date: 2026-12-01T01:02:03Z\r\nWARC-Record-ID: <urn:uuid:{index}>\r\n"
              f"WARC-Payload-Digest: sha1:abc{index}\r\nContent-Length: {len(data)}\r\n\r\n")
    return gzip.compress(record.encode() + data + b"\r\n\r\n")


class Indexed(unittest.TestCase):
    def decoded(self, raw):
        try:
            return json.loads(raw)
        except json.JSONDecodeError as exc:
            self.fail(f"expected JSON at line {exc.lineno}, column {exc.colno}")

    def setUp(self):
        self.keys = [f"https://example.org/{i}" for i in range(3)]
        self.warc = b""
        self.cdx = b" CDX a b a m s k r M V g u\n"
        for i, url in enumerate(self.keys):
            self.cdx += (f"{url} 20261201010203 {url} text/plain 200 abc{i} - - {len(self.warc)} "
                         f"/nonexistent/source.warc.gz <urn:uuid:{i}>\n").encode()
            self.warc += response(i)
        self.digest = hashlib.sha256(self.warc).hexdigest()

    def select(self, *, cdx=None, warc=None, wanted=None):
        index = payload.entries(self.cdx if cdx is None else cdx, "source")
        stream = io.BytesIO(self.warc if warc is None else warc)
        return payload.members(stream, index, {self.keys[1]} if wanted is None else wanted,
                               self.digest, "source")

    def test_skips_gzip_members_and_recovers_dechunked_entities_in_archive_order(self):
        self.assertEqual([r["body"] for r in self.select()], [b"1"])
        rows = self.select(wanted=self.keys[::-2])
        self.assertEqual([(r["url"], r["body"]) for r in rows], [(self.keys[0], b"0"), (self.keys[2], b"2")])

    def test_verifies_skipped_bytes_and_tail_before_yielding_anything(self):
        for raw in (b"", b"X" + self.warc[1:], self.warc[:-1], self.warc + b"x"):
            with self.assertRaises(payload.Refusal) as exc:
                next(self.select(warc=raw))
            self.assertEqual((exc.exception.status, exc.exception.code), (8, 530))

    def test_two_records_at_one_uri_and_time_require_an_exact_id(self):
        url = self.keys[1]
        cdx = self.cdx + (f"{url} 20261201010203 {url} text/plain 200 abc3 - - {len(self.warc)} "
                          "source.warc.gz <urn:uuid:3>\n").encode()
        warc = self.warc + response(3, url=url)
        digest = hashlib.sha256(warc).hexdigest()
        index = payload.entries(cdx, "source")
        for i in (1, 3):
            record_id = f"<urn:uuid:{i}>"
            row, = payload.members(io.BytesIO(warc), index, {url}, digest, "source", record_id=record_id)
            self.assertEqual((row["record_id"], row["url"], row["body"]), (record_id, url, str(i).encode()))
        for wrong in (None, "<urn:uuid:0>", "<urn:uuid:4>"):
            with self.subTest(record=wrong), self.assertRaises(payload.Refusal) as exc:
                next(payload.members(io.BytesIO(warc), index, {url}, digest, "source", record_id=wrong))
            self.assertEqual((exc.exception.status, exc.exception.code), (8, 531))
        with self.assertRaises(ValueError):
            payload.entries(cdx.replace(b"uuid:3", b"uuid:1"), "source")
        with self.assertRaises(payload.Refusal) as exc:
            next(payload.members(io.BytesIO(warc[:-1]), index, {url}, digest, "source", record_id="<urn:uuid:1>"))
        self.assertEqual(exc.exception.code, 530)

    def test_every_record_key_matters(self):
        for old, new in ((b"010203", b"010204"), (b"200", b"302"), (b"abc1", b"abc2"),
                         (b"<urn:uuid:1>", b"<urn:uuid:0>"), (b"source.warc.gz", b"other.warc.gz"),
                         (b"CDX a", b"CDX b"), (b"example.org/1", b"example.org/0")):
            with self.subTest(field=old), self.assertRaises(ValueError):
                next(self.select(cdx=self.cdx.replace(old, new)))
        index = payload.entries(self.cdx, "source")
        offset = str(index["<urn:uuid:1>"].offset).encode()
        with self.assertRaises(ValueError):
            next(self.select(cdx=self.cdx.replace(b" - " + offset + b" ", b" - 0 ")))
        with self.assertRaises(payload.Refusal) as exc:
            next(self.select(wanted={"absent"}))
        self.assertEqual((exc.exception.status, exc.exception.code), (5, 253))

    def test_compare_checks_every_byte_including_eof(self):
        data = b"a" * payload.warcread.CHUNK + b"b"
        self.assertTrue(payload.compare(io.BytesIO(data), data))
        for damaged in (data[:-1], data + b"x", b"x" + data[1:], data[:-1] + b"x"):
            self.assertFalse(payload.compare(io.BytesIO(damaged), data))

    def test_staged_selection_checks_tier_then_stage_before_opening_a_custom_archive(self):
        here = Path(__file__)
        for name, stage, code in (("ca.swis-fetch", here, 252),
                                  ("epa.lmop-fetch", here, 531),
                                  ("epa.ghgrp_hh_tt-rows", here.with_name("absent-stage"), 253)):
            with self.subTest(name=name), self.assertRaises(payload.Refusal) as caught:
                next(payload.selected(name, {"https://example.org"}, path=here, stage=stage))
            self.assertEqual(caught.exception.code, code)
            self.assertTrue(caught.exception.remedy)
            self.assertNotIn(here.name, str(caught.exception))

    def test_reference_is_one_bounded_unambiguous_object(self):
        for record in (None, [], 5, "", "   "):
            raw = json.dumps(dict(url="u", captured_at="t", sha256="s", record_id=record)).encode()
            with self.assertRaises(ValueError):
                payload.read_page(io.BytesIO(raw))
        for raw in (b'{"url":"a","u\\u0072l":"b"}', b"{} {}", b"{}" + b" " * 16383,
                    b"[" * 1500 + b"]" * 1500, b"\xff"):
            with self.assertRaises(ValueError):
                payload.read_page(io.BytesIO(raw))

    def test_all_anchors_and_tier_isolation_without_local_captures(self):
        pins = (payload.BUNDLE / "MANIFEST.sha256").read_text().splitlines()
        self.assertIn(payload.MANIFEST + "  WARC.sha256", pins)
        self.assertIn(payload.REPORT + "  report.json", pins)
        paths = self.decoded((payload.BUNDLE / "report.json").read_text())["warcs"]
        self.assertEqual(len(paths), 12)
        for path in paths:
            name = Path(path).name.removesuffix(".warc.gz")
            if name in ("ca.swis-fetch", "tx.msw_facilities-fetch", "eip.ghgrp_ry2024-fetch"):
                self.check_refusal(name, 7, 252)
            else:
                warc, digest, cdx, checksum = payload.archive(name)
                self.assertEqual(warc, payload.ROOT / path)
                self.assertEqual(cdx.name, name + ".cdx")
                self.assertEqual((len(digest), len(checksum)), (64, 64))
        self.check_refusal("../epa.echo-fetch", 5, 253)

    def test_external_root_changes_location_only_and_cannot_expand_access(self):
        key = "FWASTE_WEEK1_SOURCE"
        old = os.environ.pop(key, None)
        try:
            archive = "epa.ghgrp_hh_tt-counts"
            warc, digest, index, pin = payload.archive(archive)
            os.environ[key] = "relative"
            for name, code in ((archive, 253), ("ca.swis-fetch", 252),
                               ("tx.msw_facilities-fetch", 252), ("eip.ghgrp_ry2024-fetch", 252)):
                with self.subTest(name=name), self.assertRaises(payload.Refusal) as exc:
                    payload.archive(name)
                self.assertEqual(exc.exception.code, code)
                self.assertTrue(exc.exception.remedy)
            with tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp).resolve()
                os.environ[key] = str(root)
                new = root / warc.relative_to(payload.ROOT)
                cdx = root / index.relative_to(payload.ROOT)
                self.assertEqual(payload.archive(archive), (new, digest, cdx, pin))
                new.parent.mkdir(parents=True)
                new.write_bytes(b"wrong archive")
                with self.assertRaises(payload.Refusal) as exc:
                    payload.verified(new, digest, 1 << 20)
                self.assertEqual(exc.exception.code, 530)
                cdx.symlink_to(new)
                with self.assertRaises(payload.Refusal) as exc:
                    payload.archive(archive)
                self.assertEqual(exc.exception.code, 530)
        finally:
            if old is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = old

    def check_refusal(self, name, status, code):
        reference = dict(url="private-query", captured_at="date", sha256="hash")
        result = subprocess.run([sys.executable, "-I", "-B", payload.__file__, "--archive", name],
                                input=json.dumps(reference), capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, status)
        self.assertNotIn(reference["url"], result.stdout + result.stderr)
        obj = self.decoded(result.stdout)
        self.assertEqual(obj["refusals"][0]["code"], f"FWASTE-REF-{code}")
        self.assertTrue(obj["next_actions"][0]["why"])
