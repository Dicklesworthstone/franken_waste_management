"""Wget response framing must be complete before the report sees a successful fetch."""
import gzip
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import warcread
import report


def record(block, *, kind=b"response", extra=b"", size=None):
    size = str(len(block)).encode() if size is None else size
    return (b"WARC/1.0\r\nWARC-Type: " + kind + b"\r\nWARC-Target-URI: <https://example.org/>\r\n"
            + extra + b"Content-Length: " + size + b"\r\n\r\n" + block)


OK = b"HTTP/1.1 200 OK\r\n"
CHUNKED = OK + b"Transfer-Encoding: chunked\r\n\r\n"
SIZED = OK + b"Content-Length: 4\r\n\r\ndata"


class Framing(unittest.TestCase):
    def rejected(self, raw):
        with self.assertRaises(ValueError):
            next(warcread.responses(io.BytesIO(raw)))

    def test_truncated_blocks_even_when_unread_or_not_retained(self):
        for kind in (b"response", b"request"):
            raw = record(SIZED, kind=kind)
            for missing in range(1, len(SIZED) + 1):
                with self.subTest(kind=kind, missing=missing), self.assertRaises(ValueError):
                    list(warcread.responses(io.BytesIO(raw[:-missing]), keep_limit=0))
        self.rejected(record(SIZED, extra=b"WARC-Truncated: length\r\n"))

    def test_headers_and_nonchunked_lengths(self):
        for size in (b"-1", b"+1", b"1_0", b"", b"0x11"):
            self.rejected(record(SIZED, size=size))
        self.rejected(record(SIZED, extra=b"Content-Length: 2\r\n"))
        self.rejected(b"WARC/1.0\r\nWARC-Type: response\r\n\r\n")
        for bad in (b"", OK, b"broken 200 OK\r\n\r\ndata", OK + b"bad header\r\n\r\ndata",
                    OK + b"Content-Length: 0\r\n", SIZED[:-1], SIZED + b"x",
                    OK + b"Content-Length: 4\r\n" + SIZED[len(OK):],
                    OK + b"Content-Length: -3\r\n\r\ndata",
                    OK + b"Content-Length: 4\r\n" + CHUNKED[len(OK):] + b"4\r\ndata\r\n0\r\n\r\n"):
            with self.subTest(block=bad):
                self.rejected(record(bad))

    def test_chunk_body_size_terminators_and_trailers(self):
        valid = b"2;id=1\r\nda\r\n2\r\nta\r\n0\r\nX-Done: yes\r\n\r\n"
        for length in range(len(valid)):
            with self.subTest(cut=length):
                self.rejected(record(CHUNKED + valid[:length]))
        for broken in (b"0\r\n\r\nextra", b"+4\r\ndata\r\n0\r\n\r\n", b"4\r\ndataX\r\n0\r\n\r\n",
                       b" \r\n\r\n", b"-1\r\n\r\n", b"1_0\r\n", b"G\r\n", b"4\r\ndat"):
            self.rejected(record(CHUNKED + broken))
        raw = b"\r\n\r\n".join([record(CHUNKED + valid), record(SIZED), record(OK + b"\r\ndata")])
        with gzip.GzipFile(fileobj=io.BytesIO(gzip.compress(raw))) as stream:
            rows = list(warcread.responses(stream))
        self.assertEqual([r["body"] for r in rows], [b"data"] * 3)
        self.assertEqual(len({r["sha256"] for r in rows}), 1)

    def test_empty_204_and_not_modified_are_not_payloads(self):
        for response in (b"HTTP/1.1 204 No Content\r\n\r\n",
                         b"HTTP/1.1 304 Not Modified\r\nContent-Length: 123\r\n\r\n"):
            row, = warcread.responses(io.BytesIO(record(response)))
            self.assertEqual(row["bytes"], 0)
            self.rejected(record(response + b"x"))


def response(obj):
    data = json.dumps(obj).encode()
    return dict(status=200, bytes=len(data), body=data)


class Inventory(unittest.TestCase):
    def test_retained_archive_names_do_not_depend_on_the_mount(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            expected = []
            for dirname in ("one", "second root"):
                source = base / dirname
                run = source / "data/week1/same-run"
                for folder in ("warc", "warc-t3-isolated"):
                    archive = run / folder / "part.warc.gz"
                    archive.parent.mkdir(parents=True)
                    data = record(SIZED, extra=b"WARC-Date: 2026-12-01T00:00:00Z\r\n")
                    archive.write_bytes(gzip.compress(data))
                inventory, attempts, files = report.load_run(str(run), str(source))
                self.assertEqual(attempts["https://example.org/"], 2)
                row = inventory["https://example.org/"]
                self.assertEqual(row["warc"], "data/week1/same-run/warc-t3-isolated/part.warc.gz")
                self.assertEqual(row["bytes"], 4)
                self.assertEqual(len(files), 2)
                expected.append((inventory, attempts))
            self.assertEqual(*expected)

    def test_reject_a_path_in_place_of_the_run_name_before_reading(self):
        for name in ("../outside", "a/b", "/absolute", "."):
            result = subprocess.run(
                [sys.executable, "-I", "-B", report.__file__, name],
                capture_output=True, timeout=30, check=False,
            )
            self.assertEqual(result.returncode, 2, result)
            self.assertIn(b"run_id", result.stderr)

    def test_invalid_archive_names_the_source_without_its_body(self):
        with self.assertRaises(report.InvalidArchive) as exc:
            list(report.checked_responses(Path(__file__)))
        self.assertEqual(str(exc.exception), Path(__file__).name)

    def test_envirofacts_page_substitution_cannot_preserve_coverage(self):
        fam = dict(base="https://example.org", tables=["test"], page_rows=2)
        prefix = fam["base"] + "/test/"
        def check(pages, count=3):
            by_url = {prefix + "COUNT/JSON": response([dict(TOTALQUERYRESULTS=count)])}
            by_url.update({prefix + "ROWS/" + key + "/JSON": response([dict(a=x) for x in values])
                           for key, values in pages.items()})
            result, failures = report.envirofacts(fam, by_url, {})
            self.assertEqual(result["tables"][0]["complete"], not failures)
            return result["tables"][0]
        valid = {"0:1": [1, 1], "2:3": [2]}
        self.assertTrue(check(valid, "3")["complete"])
        self.assertEqual(check(valid)["source_duplicate_rows"], 1)
        self.assertTrue(check({"0:1": []}, 0)["complete"])
        self.assertFalse(check({}, 0)["complete"])
        for pages in ({"0:1": [1, 2], "4:5": [3]}, {"0:1": [1], "2:3": [2, 3]},
                      {"0:1": [1, 2], "2:3": [1]}, {"0:1": [1, 2], "2:4": [3]},
                      {"x:y": [1, 2], "2:3": [3]}):
            self.assertFalse(check(pages)["complete"], pages)
        for bad in (None, False, -1, 3.1, "3e0", "3" * 50):
            self.assertFalse(check(valid, bad)["complete"])

    def test_arcgis_offsets_and_object_ids_both_matter(self):
        fam = dict(service="https://example.org", layers=[1], page_rows=2)
        prefix = fam["service"] + "/1/query?where=1%3D1&"
        def check(pages, count=3):
            by_url = {prefix + "returnCountOnly=true&f=json": response(dict(count=count)),
                      fam["service"] + "/1?f=json": response(dict(objectIdField="OID"))}
            for offset, keys in pages.items():
                url = prefix + f"outFields=*&orderByFields=OID&resultOffset={offset}&resultRecordCount=2&f=geojson"
                by_url[url] = response(dict(features=[dict(properties=dict(OID=k)) for k in keys]))
            result, failures = report.arcgis(fam, by_url, {})
            self.assertEqual(result["layers"][0]["complete"], not failures)
            return result["layers"][0]["complete"]
        self.assertTrue(check({2: [3], 0: [1, 2]}))
        self.assertTrue(check({0: []}, 0))
        self.assertFalse(check({}, 0))
        for bad in (None, "", [], False, "2", 2):
            self.assertFalse(check({0: [1, 2], 2: [bad]}))
        self.assertFalse(check({0: [1, 2], 3: [3]}))
        self.assertFalse(check({0: [1], 2: [2, 3]}))


if __name__ == "__main__":
    unittest.main()
