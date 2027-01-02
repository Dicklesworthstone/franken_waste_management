"""Offline checks using synthetic WARC records. No network or private capture required."""
import gzip
import hashlib
import io
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import refresh
from admission import canonical
from payload import Refusal


def record(url, body, status=200):
    return dict(url=url, body=body, status=status, headers={})


class RefreshCase(unittest.TestCase):
    def refused(self, code, status, action, *args):
        with self.assertRaises(Refusal) as caught:
            action(*args)
        error = caught.exception
        self.assertEqual((error.code, error.status), (code, status))
        self.assertTrue(error.remedy.strip())


class Refresh(RefreshCase):
    def setUp(self):
        self.item = dict(base="https://example.org", tables=["a", "b"], page_rows=2,
                         plan_checks=[dict(table="a", where="year=2023")])
        self.values = [3, 0, 2]
        self.counts = [record(url, canonical([dict(TOTALQUERYRESULTS=n)]))
                       for url, n in zip(refresh.count_urls(self.item), self.values, strict=True)]
        self.pages = [record(url, canonical(rows)) for url, rows in zip(
            refresh.pages(self.item, self.values),
            [[dict(year=2023)] * 2, [dict(year=2022)], []], strict=True)]

    def test_count_is_observed_including_zero(self):
        self.assertEqual(refresh.counts(self.item, self.counts), self.values)
        self.assertEqual(refresh.check_pages(self.item, self.values, self.pages), {"a": 2})
        self.assertTrue(self.pages[-1]["url"].endswith("/b/ROWS/0:1/JSON"))
        for records in [self.counts[:-1], self.counts[::-1], self.counts * 2,
                        [self.counts[0] | {"status": 503}, *self.counts[1:]]]:
            self.refused(256, 5, refresh.counts, self.item, records)

    def test_long_inventory_never_splits_a_url_at_the_pipe_boundary(self):
        item = refresh.family("ghgrp")
        urls = list(refresh.pages(item, [120000] * len(item["tables"])))
        self.assertGreater(len("\n".join(urls)), 16384)
        self.assertIn("https://data.epa.gov/efservice/pub_dim_facility/ROWS/70000:79999/JSON", urls)
        argv = refresh.wget_command(item["id"] + "-rows", urls)
        self.assertNotIn("--input-file=-", argv)
        self.assertEqual(argv[argv.index("--") + 1:], urls)

    def test_count_drift_is_not_a_new_size_or_permission_to_fetch(self):
        for body in (b"[]", b"<html>", b'[{"RENAMED":3}]',
                     b'[{"TOTALQUERYRESULTS":0,"TOTALQUERYRESULTS":3}]',
                     *[canonical([dict(TOTALQUERYRESULTS=n)]) for n in (True, -1, 1.5, "3", 9000000)]):
            self.refused(254, 4, refresh.counts, self.item,
                         [self.counts[0] | dict(body=body), *self.counts[1:]])

    def test_page_coverage_rejects_hidden_gaps_with_correct_totals(self):
        a, b, c = self.pages
        for pages in ([b, a, c], [a, b], [a, b, c, c], [a, b, c | dict(body=b"")], [a, b, c | dict(status=503)],
                      [a, b | dict(body=b'[{"year":2023}]'), c], [a, b | dict(body=b"[]"), c],
                      [a, b | dict(body=b'[{"year":2023,"new":1}]'), c]):
            self.refused(256, 5, refresh.check_pages, self.item, self.values, pages)
        for body in (b'[{"other":1}]', b'[{"year":2022,"year":2022}]', b"[null]", b"[NaN]"):
            self.refused(254, 4, refresh.check_pages, self.item, self.values, [a, b | dict(body=body), c])

    def test_downloads_reject_html_errors_and_broken_containers(self):
        for body in (b"<!DOCTYPE html>", b"PK\x03\x04truncated"):
            self.refused(254, 4, refresh.check_download, record("file.zip", body))
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, mode="w") as z:
            z.writestr("table.csv", "name\n")
        refresh.check_download(record("file.zip", buf.getvalue()))
        self.refused(254, 4, refresh.check_download, record("file.xlsx", buf.getvalue()))
        self.refused(254, 4, refresh.check_download, record("landing", b"unexpected"))

    def test_body_comparison_is_by_url_and_never_merges_repeated_urls(self):
        rows = [dict(url=k, payload_sha256=k) for k in "abc"]
        later = [dict(url="d", payload_sha256="c"), rows[1], rows[0] | dict(payload_sha256="z")]
        self.assertEqual(refresh.compare(rows, later), dict(added=1, removed=1, changed=1, unchanged=1))
        self.refused(254, 4, refresh.compare, rows, later * 2)


def capture(*, stamp="20261202110500", status=200, omit=False, first_body=None,
            later=None, short_chunk=False, short_length=False):
    """Construct the real count URL layout with synthetic, small response bodies."""
    root = Path(tempfile.mkdtemp(prefix="fwaste-refresh-"))
    name = "epa.ghgrp_hh_tt-counts"
    cdx = bytearray(b" CDX a b a m s k r M V g u\n")
    warc = bytearray()
    urls = refresh.count_urls(refresh.family("counts"))
    for i, url in enumerate(urls[:-1] if omit else urls):
        instant = later if later and i >= 10 else stamp
        date = f"{instant[:4]}-{instant[4:6]}-{instant[6:8]}T{instant[8:10]}:{instant[10:12]}:{instant[12:]}Z"
        cdx.extend(f"{url} {instant} {url} application/json {status} key{i} - - {len(warc)} "
                   f"{name}.warc.gz <urn:uuid:{i}>\n".encode())
        body = canonical([dict(TOTALQUERYRESULTS=1 + i % 18 if i < 18 else 1)])
        if i == 0 and first_body is not None:
            body = first_body
        block = f"HTTP/1.1 {status} Test\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body
        if i == 20 and short_chunk:
            block = b"HTTP/1.1 200 Test\r\nTransfer-Encoding: chunked\r\n\r\n100\r\n" + body
        if i == 20 and short_length:
            block = block[:-1]
        header = (f"WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: <{url}>\r\n"
                  f"WARC-Date: {date}\r\nWARC-Record-ID: <urn:uuid:{i}>\r\n"
                  f"WARC-Payload-Digest: sha1:key{i}\r\nContent-Length: {len(block)}\r\n\r\n")
        warc.extend(gzip.compress(header.encode() + block + b"\r\n\r\n"))
    for ext, data in [(".warc.gz", warc), (".cdx", cdx)]:
        with (root / (name + ext)).open("xb") as out:
            out.write(data)
    return root, refresh.finish(root, "counts", [name])["capture_sha256"]


class Observations(RefreshCase):
    def test_latest_capture_must_start_after_the_previous_receipt(self):
        first = capture()
        overlap = capture(stamp="20261203121501", later="20261203121502")
        observations = refresh.ordered_observations("counts", [first, overlap])
        self.assertEqual(next(observations), refresh.checked(first[0], "counts", first[1]))
        self.refused(208, 3, next, observations)
        self.refused(256, 5, next, refresh.ordered_observations("counts", []))

    def test_crossing_midnight_keeps_both_days_but_only_one_publication_cut(self):
        first, second = "20261202235959", "20261203000000"
        root, pin = capture(stamp=first, later=second)
        _, batches, summary = refresh.checked(root, "counts", pin)
        rows, = batches.values()
        self.assertEqual([r["valid_from"] for r in rows], ["2026-12-02"] * 10 + ["2026-12-03"] * 11)
        self.assertEqual({r["known_from"] for r in rows}, {summary["known_from"]})
        self.assertEqual({r["retrieval_time"] for r in rows}, {"2026-12-02T23:59:59Z", "2026-12-03T00:00:00Z"})
        self.assertEqual(len(set(r["id"] for r in rows)), 21)
        self.assertEqual(refresh.checked(root, "counts", pin)[1], batches)
        for stamps in ((second, first), (first, "99991231235959")):
            bad, digest = capture(stamp=stamps[0], later=stamps[1])
            self.refused(254, 4, refresh.checked, bad, "counts", digest)

    def test_complete_index_and_pin_do_not_excuse_a_short_last_response(self):
        for how in ({"short_chunk": True}, {"short_length": True}):
            root, pin = capture(**how)
            self.refused(256, 5, refresh.checked, root, "counts", pin)
            self.refused(530, 8, refresh.checked, root, "counts", "0" * 64)

    # Keep the same typed-refusal checks without touching the local mirror.
    def test_late_verification_preserves_the_retrieval_day(self):
        root, pin = capture()
        paths, batches, summary = refresh.checked(root, "counts", pin)
        rows, = batches.values()
        self.assertEqual((len(paths), len(rows), summary["responses"]), (1, 21, 21))
        self.assertEqual({r["known_from"] for r in rows}, {summary["known_from"]})
        self.assertEqual({r["valid_from"] for r in rows}, {"2026-12-02"})
        self.assertTrue(all(not r["baseline_immutable"] and pin in r["rights_ref"] for r in rows))
        self.assertIs(summary["export_authorized"], False)
        self.assertNotIn(b"https:", canonical(summary))
        self.assertEqual(refresh.checked(root, "counts", pin), (paths, batches, summary))
        with self.assertRaises(FileExistsError):
            refresh.capture(root, "counts")

    def test_wrong_scope_wrong_pin_and_tampering_fail_closed(self):
        root, pin = capture()
        self.refused(254, 4, refresh.checked, root, "ghgrp", pin)
        self.refused(530, 8, refresh.checked, root, "counts", "0" * 64)
        with next(root.glob("*.warc.gz")).open("ab") as f:
            f.write(b"extra")
        self.refused(530, 8, refresh.checked, root, "counts", pin)
        self.assertEqual(hashlib.sha256((root / "observation.json").read_bytes()).hexdigest(), pin)

    def test_old_missing_and_failed_inputs_do_not_enter_the_mirror(self):
        self.refused(253, 5, refresh.checked, Path(tempfile.mkdtemp(prefix="fwaste-absent-")),
                     "counts", "0" * 64)
        for options, code, status in ((dict(stamp="20261201050100"), 254, 4),
                                      (dict(omit=True), 256, 5), (dict(status=503), 256, 5)):
            root, pin = capture(**options)
            self.refused(code, status, refresh.checked, root, "counts", pin)

    def test_a_digest_does_not_make_a_bad_manifest_valid(self):
        for raw in (b"{", b'{"scope":"counts","scope":"counts"}', b"NaN", b"[]"):
            root = Path(tempfile.mkdtemp(prefix="fwaste-invalid-manifest-"))
            with (root / "observation.json").open("xb") as stream:
                stream.write(raw)
            self.refused(254, 4, refresh.inputs, root, "counts", hashlib.sha256(raw).hexdigest())
