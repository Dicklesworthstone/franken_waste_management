"""Public archive adapter unit tests. No local captures required."""
import gzip
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ghgrp
import warcread


class Extraction(unittest.TestCase):
    def test_cite_original_rows_after_filtering_and_sorting(self):
        pages = [dict(url=u) for u in ["annual", "dimension", "historic", "info"]]
        records = [("info", 940, ghgrp.INFO, None), ("historic", 53, ghgrp.HIST, None),
                   ("annual", 10000, ghgrp.ANNUAL, dict(table="annual", method="A", tons="1", year=2023)),
                   ("annual", 1, ghgrp.ANNUAL, dict(table="annual", method="B", tons="1.00", year=2023))]
        expected = dict(capacity_source=dict(page=4, row=940), empty_tables=[
            dict(page=3, row=53, table="historic")], years={2023: [
                dict(page=1, row=1, table="annual", reported_t="1.00", method="B"),
                dict(page=1, row=10000, table="annual", reported_t="1", method="A")]})
        for order in (records, records[::-1]):
            self.assertEqual(ghgrp.quantity_sources(pages, order), expected)
        with self.assertRaisesRegex(ValueError, "capacity citation"):
            ghgrp.quantity_sources(pages, records[1:])

    def test_pin_belongs_to_committed_capture(self):
        manifest = ghgrp.ROOT / "evidence/bootstrap/BD-000/WARC.sha256"
        self.assertIn(f"{ghgrp.DIGEST}  {ghgrp.WARC.relative_to(ghgrp.ROOT)}",
                      manifest.read_text(encoding="utf-8").splitlines())

    def test_verified_bytes_stream_and_entity_digest(self):
        payload = b'[{"reporting_year":2023}]'
        block = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n%x\r\n%s\r\n0\r\n\r\n" % (
            len(payload), payload)
        record = (b"WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: <https://example.org/>\r\n"
                  b"Content-Length: %d\r\n\r\n%s\r\n\r\n" % (len(block), block))
        archive = gzip.compress(record) + gzip.compress(record)
        with gzip.GzipFile(fileobj=io.BytesIO(archive), mode="rb") as stream:
            result = list(warcread.responses(stream))
            self.assertFalse(stream.closed)
        self.assertEqual(len(result), 2)
        for row in result:
            self.assertEqual(row["body"], payload)
            self.assertEqual(row["sha256"], hashlib.sha256(payload).hexdigest())

    def test_incomplete_and_repeated_pages_are_not_support(self):
        page = dict(url="https://data.epa.gov/efservice/hh_landfill_info/ROWS/10000:19999/JSON",
                    body=json.dumps([{}] * 6444).encode(), status=200, date="2026-12-01", sha256="unused")
        for pages, reason in (([], "missing"), ([page], "missing"), ([page, page], "repeated"),
                              ([dict(page, body=b"[]")], "6444"), ([dict(page, status=404)], "failed")):
            with self.assertRaisesRegex(ValueError, reason):
                list(ghgrp.pages(pages))

    def test_totals_never_substitute_method_components_or_empty_rows(self):
        row = dict(facility_id="1005392", reporting_year="2023", waste_disp_reporting_year="2023",
                   total_waste_disposal_qty_ry="118853", waste_disposal_qty_ry_by_mthd="1",
                   method_used_to_find_qty="OTHER")
        self.assertEqual(ghgrp.disposal(ghgrp.ANNUAL, row),
                         dict(facility_id="1005392", year=2023, tons="118853", method="OTHER",
                              table="annual", reporting_vintage=2023, t3_isolated=False))
        row.update(waste_disp_reporting_year=None, total_waste_disposal_qty_ry=None,
                   waste_disposal_qty_ry_by_mthd=None)
        self.assertIsNone(ghgrp.disposal(ghgrp.ANNUAL, row))
        for partial in (dict(row, waste_disp_reporting_year="2023"), dict(row, total_waste_disposal_qty_ry="0")):
            with self.assertRaises(ValueError):
                ghgrp.disposal(ghgrp.ANNUAL, partial)
        self.assertEqual(ghgrp.decimal(".907184749"), "0.907184749")
        self.assertEqual(ghgrp.decimal("25527375\n\t"), "25527375")
        for value in (None, "01", ".", "-1", "1e8", "NaN", "1 2", "1." + "1"*19, str(2**127)):
            with self.assertRaises(ValueError):
                ghgrp.decimal(value)

    def test_extracted_command_binds_both_arrays_and_public_release(self):
        key = "1005392"
        annual = dict(facility_id=key, year=2023, tons="118853", method="OTHER",
                      table="annual", reporting_vintage=2023, t3_isolated=False)
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root) / "one filing"
            result = ghgrp.extract({key: dict(historic=[], annual=[annual])}, key, folder)
            hist, yearly = folder / "historic.json", folder / "annual.json"
            self.assertEqual(hist.read_bytes(), b"[]")
            self.assertEqual(yearly.read_bytes(), json.dumps([annual], sort_keys=True).encode("utf-8"))
            pair = hashlib.sha256(hist.read_bytes() + b"\0" + yearly.read_bytes()).hexdigest()
            self.assertEqual(result["rows_sha256"], pair)
            self.assertEqual(result["mirror_argv"], [
                "fwaste-mirror", "twin-cumulative", "--site", "site:ghgrp-1005392",
                "--require-through", "2023", "--hist", str(hist), "--annual", str(yearly),
                "--rows-sha256", pair])

    def test_missing_annual_or_site_refuses(self):
        for key, code in (("A", 260), ("B", 253)):
            with self.assertRaises(ghgrp.Refusal) as exc:
                ghgrp.extract({"A": {"annual": []}}, key)
            self.assertEqual(exc.exception.code, code)

    def test_twin_adapters_do_not_mix_archives_and_native_bytes_or_write_into_inputs(self):
        with tempfile.TemporaryDirectory() as root:
            store, pages, out = (Path(root) / name for name in ("store", "private pages", "rows"))
            cut = ["--as-known-at", "2026-12-01T05:46:24Z"]
            native = ["--from-mirror", store, "--pages", pages]
            for tool, flags, warc in [
                ("lmop.py", [], "--lmop-warc"),
                ("ghgrp.py", ["--facility-id", "1005392"], "--warc"),
            ]:
                command = [sys.executable, "-I", "-B", Path(__file__).with_name(tool), *flags]
                for options, dest, status, code in [
                    (native, out, 2, None), (cut, out, 2, None),
                    ([*native, *cut, warc, "ignored"], out, 2, None),
                    ([*native, *cut], store / "rows", 8, 531),
                    ([*native, *cut], pages / "rows", 8, 531),
                    ([*native, *cut], out, 5, 253),
                ]:
                    with self.subTest(tool=tool, options=options, dest=dest):
                        result = subprocess.run([*command, *options, "--out", dest], capture_output=True, timeout=30)
                        self.assertEqual(result.returncode, status, result.stderr)
                        if code:
                            env = json.loads(result.stdout)
                            self.assertEqual(env["refusals"][0]["code"], f"FWASTE-REF-{code}")
                            self.assertTrue(env["next_actions"][0]["why"])
                        else:
                            self.assertEqual(result.stdout, b"")
                        self.assertEqual(list(Path(root).iterdir()), [])

    def test_missing_and_wrong_archive_through_cli(self):
        for path, status, code in ((Path(__file__).with_name("absent.warc.gz"), 5, 253),
                                   (Path(__file__), 8, 530)):
            p = subprocess.run([sys.executable, "-I", "-B", ghgrp.__file__, "--facility-id", "1005392",
                                "--warc", path], capture_output=True, check=False, timeout=15)
            self.assertEqual(p.returncode, status, p.stderr)
            try:
                refusal = json.loads(p.stdout)
            except json.JSONDecodeError as exc:
                self.fail(str(exc))
            self.assertEqual(refusal["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertTrue(refusal["next_actions"][0]["why"])
            self.assertNotIn("annual", refusal)
