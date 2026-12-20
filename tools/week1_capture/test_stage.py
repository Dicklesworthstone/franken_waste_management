"""Exercise the staging writer on real files and small gzip records. No local captures required."""
import gzip
import hashlib
import os
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import payload
import stage


def put(path, body):
    with path.open("xb") as f:
        f.write(body)
    return path, hashlib.sha256(body).hexdigest()


class Stage(unittest.TestCase):
    def setUp(self):
        self.work = Path(tempfile.mkdtemp(prefix="fwaste-stage-"))
        self.root = self.work / "mirror"
        self.objects = self.root / "cas" / "objects"
        self.archives = self.write_archive("sample", [0, 1, 2])
        self.sample = self.objects / "7f" / "780c475e693f0eb7054e687347774126d629fa2effff5daea05a663d636c1b"
        self.empty = self.objects / "10" / "ea162f1d5a65619cffedef3012b84076c498eb4d49d3dbac9c3dbbce450de2"

    def write_archive(self, name, pages, bodies=(b"sample", b"sample", b"")):
        warc = bytearray()
        cdx = bytearray(b" CDX a b a m s k r M V g u\n")
        for i, status in enumerate([200, 200, 302]):
            url = f"https://example.org/{pages[i]}"
            cdx.extend(f"{url} 20261201010203 {url} text/plain {status} key{i} - - {len(warc)} "
                       f"{name}.warc.gz <urn:uuid:{i}>\n".encode())
            body = bodies[i]
            block = (f"HTTP/1.1 {status} Test\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body)
            headers = (f"WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: <{url}>\r\n"
                       f"WARC-Date: 2026-12-01T01:02:03Z\r\nWARC-Record-ID: <urn:uuid:{i}>\r\n"
                       f"WARC-Payload-Digest: sha1:key{i}\r\nContent-Length: {len(block)}\r\n\r\n")
            warc.extend(gzip.compress(headers.encode() + block + b"\r\n\r\n"))
        return {name: (*put(self.work / f"{name}.warc.gz", warc), *put(self.work / f"{name}.cdx", cdx))}

    def test_repeated_uri_preserves_all_records_and_deduplicates_only_the_bytes(self):
        archives = self.write_archive("repeated", [1, 1, 1])
        rows = list(stage.responses("repeated", archives["repeated"]))
        self.assertEqual([r["record_id"] for r in rows], [f"<urn:uuid:{i}>" for i in range(3)])
        self.assertEqual([r["status"] for r in rows], [200, 200, 302])
        receipt = stage.materialize(self.root, archives)
        self.assertEqual((receipt["responses"], receipt["objects"]), (3, 2))
        self.assertEqual(stage.materialize(self.root, archives, check=True), receipt)
        distinct = stage.materialize(self.root, self.archives, check=True)
        self.assertNotEqual(receipt["archives"]["repeated"]["inventory_sha256"],
                            distinct["archives"]["sample"]["inventory_sha256"])

    def test_qualified_vintages_keep_both_inventories_and_share_identical_objects(self):
        both = {prefix + "/sample": self.archives["sample"] for prefix in ("baseline", "later")}
        receipt = stage.materialize(self.root, both)
        self.assertEqual(receipt["archives"].keys(), both.keys())
        self.assertEqual((receipt["responses"], receipt["objects"]), (6, 2))
        self.assertEqual(receipt, stage.materialize(self.root, both, check=True))
        with self.assertRaises(ValueError):
            stage.materialize(self.root, {"later/wrong": self.archives["sample"]}, check=True)

    def test_equal_counts_and_object_sets_cannot_hide_swapped_record_bodies(self):
        left = self.write_archive("left", [1, 1, 1], (b"one", b"two", b""))
        right = self.write_archive("right", [1, 1, 1], (b"two", b"one", b""))
        first = stage.materialize(self.root, left)
        swapped = stage.materialize(self.root, right, check=True)
        for key in ("responses", "objects", "object_bytes"):
            self.assertEqual(first[key], swapped[key])
        self.assertNotEqual(first["archives"]["left"]["inventory_sha256"],
                            swapped["archives"]["right"]["inventory_sha256"])

    def test_reopened_store_is_exact_and_immutable(self):
        receipt = stage.materialize(self.root, self.archives)
        self.assertEqual(receipt["archives"]["sample"]["http"], {200: 2, 302: 1})
        self.assertEqual((receipt["responses"], receipt["objects"], receipt["object_bytes"]), (3, 2, 6))
        self.assertEqual(self.sample.read_bytes(), b"sample")
        self.assertEqual(self.empty.read_bytes(), b"")
        self.assertEqual(self.root.stat().st_mode & 0o077, 0)
        before = self.sample.stat()
        for check in (False, True):
            self.assertEqual(stage.materialize(self.root, self.archives, check=check), receipt)
            after = self.sample.stat()
            self.assertEqual((before.st_ino, before.st_mtime_ns), (after.st_ino, after.st_mtime_ns))
        put(self.sample.with_name("0" * 62), b"unrelated")
        self.refused(530)

    def refused(self, code, *, check=False):
        with self.assertRaises(payload.Refusal) as caught:
            stage.materialize(self.root, self.archives, check=check)
        self.assertEqual(caught.exception.code, code)
        self.assertTrue(caught.exception.remedy)

    def test_missing_is_not_an_empty_store_or_an_invitation_to_repair(self):
        self.refused(253, check=True)
        self.assertFalse(self.root.exists())
        self.sample.parent.mkdir(parents=True)
        (self.root / "cas" / "tmp").mkdir()
        self.refused(530)
        self.assertFalse(self.sample.exists())

    def test_short_changed_and_linked_objects_are_never_used_or_replaced(self):
        other, _ = put(self.work / "outside", b"sample")
        for kind in ("short", "altered", "symlink", "hardlink", "directory"):
            self.root = self.work / kind
            obj = self.root / self.sample.relative_to(self.work / "mirror")
            (self.root / "cas" / "tmp").mkdir(parents=True)
            empty = self.root / self.empty.relative_to(self.work / "mirror")
            empty.parent.mkdir(parents=True)
            put(empty, b"")
            if kind == "directory":
                other_dir = self.work / "elsewhere"
                other_dir.mkdir()
                put(other_dir / obj.name, b"sample")
                obj.parent.symlink_to(other_dir)
            else:
                obj.parent.mkdir(parents=True)
                if kind == "symlink":
                    obj.symlink_to(other)
                elif kind == "hardlink":
                    os.link(other, obj)
                else:
                    put(obj, b"sampl" if kind == "short" else b"samplX")
            with self.subTest(kind=kind):
                before = obj.lstat()
                self.refused(530)
                self.assertEqual(obj.lstat().st_ino, before.st_ino)
        self.assertEqual(other.read_bytes(), b"sample")

    def test_bad_capture_does_not_publish_and_native_metadata_blocks_access(self):
        warc, _, cdx, pin = self.archives["sample"]
        self.archives["sample"] = (warc, "0" * 64, cdx, pin)
        self.refused(530)
        self.assertFalse(self.objects.exists())
        self.refused(531)
        self.root = self.work / "live"
        self.root.mkdir()
        put(self.root / "mirror.db", b"")
        self.refused(531)
        self.assertFalse((self.root / "cas").exists())

    def test_t3_is_refused_before_creating_any_store(self):
        for name in ("ca.swis-fetch", "tx.msw_facilities-fetch", "eip.ghgrp_ry2024-fetch"):
            with self.assertRaises(payload.Refusal) as caught:
                stage.stage(self.root, name)
            self.assertEqual((caught.exception.status, caught.exception.code), (7, 252))
            self.assertFalse(self.root.exists())
