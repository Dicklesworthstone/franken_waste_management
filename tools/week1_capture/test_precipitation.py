"""Tiny, real WARC/CDX pairs exercise receipt creation separately from the live NOAA replay."""
import gzip
import hashlib
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import precipitation as archive
from precipitation import payload


class Network(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="fwaste-gauge-"))
        url = "https://example.org/meters.csv"
        body = b"meter,reading\nexample,0\n"
        block = f"HTTP/1.1 200 OK\r\nContent-Length: {len(body)}\r\n\r\n".encode()+body
        header = (f"WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: <{url}>\r\n"
                  "WARC-Date: 2026-01-02T01:02:03Z\r\nWARC-Record-ID: <urn:uuid:0>\r\n"
                  f"WARC-Payload-Digest: sha1:key\r\nContent-Length: {len(block)}\r\n\r\n")
        index = (" CDX a b a m s k r M V g u\n"
                 f"{url} 20260102010203 {url} text/plain 200 key - - 0 station.warc.gz <urn:uuid:0>\n")
        (self.folder/"station.warc.gz").write_bytes(gzip.compress(header.encode()+block+b"\r\n\r\n"))
        (self.folder/"station.cdx").write_text(index)
        self.product = archive.Product("sample", "https://example.org/",
                                       {"station": ("meters.csv", hashlib.sha256(body).hexdigest())})

    def test_receipt_cannot_cross_products_or_cuts(self):
        receipt = archive.seal(self.folder, self.product)
        self.assertEqual(receipt["pages"], 1)
        self.assertFalse(receipt["export_authorized"])
        files, cut = archive.read(self.folder, receipt["pin"], self.product)
        page, = archive.pages(self.folder, files, cut, self.product)
        self.assertEqual(page[1]["body"], b"meter,reading\nexample,0\n")
        for product in (archive.DAILY, archive.HOURLY):
            with self.assertRaises(payload.Refusal):
                archive.read(self.folder, receipt["pin"], product)
        with self.assertRaises(payload.Refusal):
            list(archive.pages(self.folder, files, "2026-01-02T01:02:02Z", self.product))
        with self.assertRaises(FileExistsError):
            archive.seal(self.folder, self.product)
        with self.assertRaises(payload.Refusal):
            archive.read(self.folder, "0"*64, self.product)

    def test_drift_and_retargeting_do_not_seal(self):
        for target, root, code in (("0"*64, self.product.root, 254),
                                   (self.product.release["station"][1], "https://example.net/", 531)):
            changed = archive.Product("sample", root, {"station": ("meters.csv", target)})
            with self.assertRaises(payload.Refusal) as refused:
                archive.seal(self.folder, changed)
            self.assertEqual(refused.exception.code, code)
            self.assertFalse((self.folder/"observation.json").exists())

    def test_daily_manifest_remains_byte_identical_and_networks_are_disjoint(self):
        self.assertEqual(archive.manifest({}, "t"),
                         archive.canonical(dict(format="fwaste-ghcn-daily-v1", files={}, received_at="t",
                                                export_authorized=False)))
        self.assertTrue(set(archive.HOURLY.files).isdisjoint(archive.DAILY.files))
        self.assertEqual(len(archive.HOURLY.files), 6)
        self.assertEqual(len(archive.DAILY.files), 10)
