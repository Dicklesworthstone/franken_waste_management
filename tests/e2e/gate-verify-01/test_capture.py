"""BD-028. Exercise the runner's private stdout capture through the real step harness."""

import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest

HARNESS = Path(__file__).resolve().parents[1] / "harness.py"


class Capture(unittest.TestCase):
    def setUp(self):
        self.folder = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()

    def run_step(self, name, *argv, expect=0, folder=None):
        env = dict(os.environ, FWASTE_E2E_RUN_ID="capture-controls",
                   FWASTE_E2E_CAPTURE=str(folder or self.folder))
        return subprocess.run(
            [sys.executable, "-I", "-B", HARNESS, "step", "--bead", "BD-028",
             "--gate", "GATE-VERIFY-01", "--step", name, "--expect", str(expect),
             "--timeout", "15", "--", *argv], env=env, capture_output=True, timeout=30)

    def saved(self, name, result):
        receipt = self.folder / hashlib.sha256(name.encode("utf-8")).hexdigest()
        self.assertEqual(stat.S_IMODE(receipt.stat().st_mode) & 0o077, 0)
        line, stdout = receipt.read_bytes().split(b"\n", 1)
        self.assertEqual(line + b"\n", result.stdout)
        self.assertEqual(json.loads(line)["envelope_digest"],
                         "sha256:" + hashlib.sha256(stdout).hexdigest())
        return stdout

    def test_bytes_and_duplicate_before_start(self):
        name = "../not-a-path/\N{SNOWMAN}"
        result = self.run_step(name, sys.executable, "-I", "-c",
                               "import os; assert 'FWASTE_E2E_CAPTURE' not in os.environ; "
                               "os.write(1, bytes(range(256)))")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.saved(name, result), bytes(range(256)))
        marker = self.folder / "ran"
        other = self.run_step(name, sys.executable, "-I", "-c",
                              "import pathlib,sys; pathlib.Path(sys.argv[1]).touch()", marker)
        self.assertEqual(other.returncode, 8)
        self.assertFalse(marker.exists())
        self.assertEqual(self.saved(name, result), bytes(range(256)))
        self.assertEqual(len(list(self.folder.iterdir())), 1)

    def test_requires_runner_directory(self):
        link = self.folder / "alias"
        link.symlink_to(self.folder, target_is_directory=True)
        for folder in [self.folder / "absent", link, Path(".")]:
            with self.subTest(folder=folder):
                result = self.run_step("absent", sys.executable, "-V", folder=folder)
                self.assertEqual(result.returncode, 5)
                self.assertFalse(result.stdout)

    @unittest.skipUnless(os.environ.get("FWASTE_BIN"), "set FWASTE_BIN to the real CLI")
    def test_expected_and_masked_usage_refusal(self):
        argv = [os.environ["FWASTE_BIN"], "gym", "baselines", "--as-of", "2026-12-01T00:00:00Z"]
        refusal = self.run_step("refused", *argv, expect=2)
        self.assertEqual(refusal.returncode, 0, refusal.stderr)
        original = self.saved("refused", refusal)
        row = json.loads(refusal.stdout)
        self.assertEqual(row["exit_code"], 2)
        self.assertEqual(row["refusal_codes"], ["FWASTE-REF-535"])
        self.assertEqual(row["next_actions"], json.loads(original)["next_actions"])
        self.assertTrue(row["next_actions"])
        masked = self.run_step("pipeline", "sh", "-c", '"$@" | cat', "pipeline", *argv)
        self.assertEqual(masked.returncode, 8, masked.stderr)
        self.assertEqual(json.loads(masked.stdout)["exit_code"], 0)
        self.assertEqual(self.saved("pipeline", masked), original)


if __name__ == "__main__":
    unittest.main()
