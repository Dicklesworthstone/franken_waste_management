"""National ID reconciliation controls. The actual archives run in gate-twin-02/source.sh."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lmop


class Crosswalk(unittest.TestCase):
    def setUp(self):
        self.hh = lmop.facilities({
            "1007615": dict(facility_name="GROWS LDFL WASTE MGMT", state="PA", county="Bucks",
                            frs_id="110000817439", latitude="40.159344", longitude="-74.776695"),
            "1007103": dict(facility_name="Coronado Generating Station", state="AZ", county="Apache",
                            frs_id="110071160859", latitude="34.5778", longitude="-109.2717")})
        self.grows = lmop.landfill(dict(A="1007615", B="1249", C="GROWS Landfill", D="PA", H="Bucks",
                                        J="40.159343999999997", K="-74.776695000000004"))
        self.fairless = lmop.landfill(dict(A="1007615", B="21203", C="Fairless Landfill", D="PA", H="Bucks",
                                           J="40.151865000000001", K="-74.758443"))

    def test_pins_and_encoded_record_shape(self):
        manifest = lmop.ghgrp.ROOT / "evidence/bootstrap/BD-000/WARC.sha256"
        self.assertIn(f"{lmop.DIGEST}  {lmop.WARC.relative_to(lmop.ghgrp.ROOT)}",
                      manifest.read_text().splitlines())
        self.assertEqual(set(self.hh[0]), {"ghgrp_id", "name", "frs_id", "county", "state", "location",
                                          "source_snapshot"})
        self.assertEqual(set(self.grows), (set(self.hh[0]) - {"frs_id"}) | {"lmop_id"})
        self.assertEqual(self.grows["source_snapshot"], "sha256:" + lmop.XLSX)
        self.assertEqual(self.grows["location"], {"lat_e6": 40159344, "lon_e6": -74776695})
        self.assertIsNone(lmop.landfill(dict(B="1", C="Closed", D="AZ"))["ghgrp_id"])

    def test_ambiguous_is_neither_unique_nor_absent(self):
        rows = [self.grows, self.fairless]
        report = lmop.reconcile(self.hh, rows)
        self.assertEqual(report, lmop.reconcile(self.hh[::-1], rows[::-1]))
        self.assertEqual(report["with_program_id"], 1)
        self.assertEqual(report["no_program_match"], ["1007103"])
        self.assertEqual(report["unique_pairs"], {})
        self.assertEqual([r["meters"] for r in report["ambiguous"]["1007615"]], [0, 1760])
        other = dict(self.fairless, location=self.grows["location"])
        tied = lmop.reconcile(self.hh, [self.grows, other])
        self.assertEqual(tied["unique_program_ids"], 0)
        self.assertEqual(len(tied["ambiguous"]["1007615"]), 2)

    def test_distance_flags_and_missing_geometry_preserve_exact_key(self):
        for location in (None, lmop.point("42", "-75")):
            report = lmop.reconcile(self.hh, [dict(self.grows, location=location)])
            self.assertEqual(report["unique_pairs"], {"1007615": "1249"})
            if location is None:
                self.assertEqual(report["missing_location"], ["1007615"])
                self.assertIsNone(report["median_meters"])
            else:
                self.assertGreater(report["over_10km_meters"]["1007615"], 10000)

    def test_admission_moves_the_command_cut_without_changing_the_source_arrays(self):
        at = "2026-12-01T05:46:21Z"
        admitted = "2026-12-01T05:46:24Z"
        site = dict(facility_name="GROWS", state="PA", county="Bucks", frs_id="110000817439",
                    latitude="40.159344", longitude="-74.776695")
        args = ({"1007615": site}, [self.grows, self.fairless], at, "2026-12-01T05:44:05Z")
        with tempfile.TemporaryDirectory() as root:
            a, b = Path(root) / "archive", Path(root) / "restored inputs"
            old = lmop.compile_rows(*args, out=a)
            new = lmop.compile_rows(*args, out=b, known_from=admitted)
            self.assertEqual(old.pop("mirror_argv")[-2:], ["--known-from", at])
            self.assertEqual(new.pop("mirror_argv")[-2:], ["--known-from", admitted])
            self.assertEqual(old, new)
            self.assertEqual(len(new["ambiguous"]["1007615"]), 2)
            for name in ("ghgrp.json", "lmop.json"):
                self.assertEqual((a / name).read_bytes(), (b / name).read_bytes())
            refused = Path(root) / "strict"
            with self.assertRaises(lmop.ghgrp.Refusal):
                lmop.compile_rows(*args, out=refused, known_from=admitted, strict=True)
            self.assertFalse(refused.exists())

    def test_bad_coordinates_and_repeated_primary_keys(self):
        for lat, lon in (("0", "0"), ("91", "-77"), (None, "-77"), ("43", "181")):
            with self.assertRaises(ValueError):
                lmop.point(lat, lon)
        with self.assertRaisesRegex(ValueError, "duplicate GHGRP"):
            lmop.reconcile(self.hh * 2, [self.grows])
        with self.assertRaisesRegex(ValueError, "duplicate LMOP"):
            lmop.reconcile(self.hh, [self.grows, self.grows])
        with self.assertRaisesRegex(ValueError, "invalid landfill"):
            lmop.landfill(dict(A="1007", B="1", C="Invalid", D="PA"))

    def test_presence_is_not_the_unique_target(self):
        report = dict(unique_program_ids=1119, hh_rows=1125, with_program_id=1120,
                      ambiguous={"1007615": []}, no_program_match=[])
        with self.assertRaisesRegex(lmop.ghgrp.Refusal, "1119/1125.*1007615") as exc:
            lmop.check_target(report)
        self.assertEqual((exc.exception.code, exc.exception.status), (531, 8))
        lmop.check_target(dict(report, unique_program_ids=1120, ambiguous={}))
        with self.assertRaises(lmop.ghgrp.Refusal):
            lmop.check_target(dict(report, unique_program_ids=1120, hh_rows=1124))

    def test_wrong_workbook_and_archive_refuse_before_decode(self):
        with self.assertRaises(lmop.ghgrp.Refusal) as exc:
            lmop.workbook(b"not the pinned spreadsheet")
        self.assertEqual(exc.exception.code, 530)
        for path, status, code in ((Path(__file__), 8, 530), (Path(__file__).with_name("missing.warc.gz"), 5, 253)):
            result = subprocess.run([sys.executable, "-I", "-B", lmop.__file__, "--lmop-warc", path],
                                    capture_output=True, timeout=15, check=False)
            self.assertEqual(result.returncode, status, result.stderr)
            try:
                response = json.loads(result.stdout)
            except json.JSONDecodeError as error:
                self.fail(str(error))
            self.assertEqual(response["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertTrue(response["next_actions"][0]["why"])
            self.assertNotIn("unique_pairs", response)
