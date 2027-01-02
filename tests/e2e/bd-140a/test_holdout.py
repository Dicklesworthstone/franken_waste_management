"""Synthetic boundary checks for the isolated Michigan Table 4 reviewer."""
import unittest
from pathlib import Path
from hashlib import sha256
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check
import mi_capacity as mi


class Holdout(unittest.TestCase):
    def test_control_and_two_independent_year_columns(self):
        table = mi.read_table(check.TABLE)
        self.assertEqual(table["rows_sha256"], "f27ea12af626cfa26b7cd9ea625a734bdc9adff8a87a95e2cbd5032c0a5fdd4b")
        self.assertEqual(table["total_used_cy"], 205)
        self.assertEqual(table["total_remaining_cy"], 1308)
        self.assertEqual(table["differing_projections"], 1)
        self.assertEqual(table["records"][1]["egle_years"], 0)
        self.assertEqual(table["records"][1]["facility_years"], 0)
        self.assertEqual(table["input_sha256"], sha256(check.TABLE).hexdigest())
        rows = check.TABLE.splitlines()
        reordered = mi.read_table(b"\r\n".join([rows[0], *reversed(rows[1:-1]), rows[-1]]))
        self.assertNotEqual(table["input_sha256"], reordered["input_sha256"])
        self.assertEqual(table["rows_sha256"], reordered["rows_sha256"])
        changed = mi.read_table(check.TABLE.replace(b"100,8,13", b"100,7,13"))
        self.assertNotEqual(table["rows_sha256"], changed["rows_sha256"])
        self.assertEqual(table["total_remaining_cy"], changed["total_remaining_cy"])

    def test_units_quotes_and_additions_under_the_same_heading(self):
        for old, new in [
            (b"100,8,13", b"100,8,14"), (b"10,101,0,0", b"10,0,0,0"),
            (b"1,308", b"1,309"), (b"TOTAL,", b"total,"), (b"205,,", b"205,1,2"),
            (b"B,10", b"C,10"), (b"10,101", b"10,101,22"), (b"_cy", b"_tons"),
            (b"1,250", b"12,50"), (b"C,48", b"C,$48"), (b"C,48", b"C,4.8"),
            (b"101", b"-101"), (b"101", b"18446744073709551616"),
        ]:
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                mi.read_table(check.TABLE.replace(old, new))
        with self.assertRaises(ValueError):
            mi.read_table(check.TABLE + b"D,4,1,4,4\n")

    def test_an_arithmetically_consistent_fixture_cannot_claim_the_release(self):
        with self.assertRaisesRegex(ValueError, "reviewed FY2025"):
            mi.review(check.TABLE)
        entry = Path(mi.__file__).resolve()
        result = subprocess.run([sys.executable, "-I", "-B", str(entry), "-"],
                                input=check.TABLE, capture_output=True, timeout=35)
        self.assertEqual(result.returncode, 8, result.stderr)
        reply = check.wire.parse(result.stdout)
        self.assertEqual(reply["refusals"][0]["code"], "FWASTE-REF-531")
        self.assertTrue(reply["next_actions"][0]["why"])
        self.assertNotIn("result", reply)
        self.assertNotIn(b"North", result.stdout)

    def test_inventory_checks_usage_stale_and_recovery(self):
        required = list(check.cases())
        self.assertEqual(len(required), 14)
        self.assertEqual(len({k for k, _, _ in required}), 14)
        rows = {k: r for k, _, r in required[3:]}
        self.assertEqual(rows["mi-recovered"], rows["mi-table"])
        self.assertEqual(rows["nc-recovered"], rows["nc-survey"])
        self.assertEqual(rows["mi-changed"]["refusals"][0]["code"], "FWASTE-REF-257")
        self.assertEqual(rows["nc-stale"]["refusals"][0]["code"], "FWASTE-REF-231")
        self.assertEqual(rows["nc-wrong-unit"]["refusals"][0]["code"], "FWASTE-REF-254")
        self.assertEqual(sum(r["exit"] == 2 for r in rows.values()), 4)
        with self.assertRaises(ValueError):
            check.check([], "absent")

    def test_missing_input_is_distinct_from_a_bad_comparison(self):
        entry = Path(mi.__file__).resolve()
        result = subprocess.run([sys.executable, "-I", "-B", str(entry), str(entry / "absent.csv")],
                                capture_output=True, timeout=35)
        self.assertEqual(result.returncode, 5)
        env = check.wire.parse(result.stdout)
        self.assertEqual(env["refusals"][0]["code"], "FWASTE-REF-253")
        self.assertTrue(env["next_actions"][0]["why"])
        self.assertNotIn(str(entry), result.stdout.decode())


if __name__ == "__main__":
    unittest.main()
