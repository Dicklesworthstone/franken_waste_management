"""The transport proof must reach the actual stage using only its registered files."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
HERE = "tests/e2e/bd-001"


class Transport(unittest.TestCase):
    def test_locked_inputs_reach_missing_archive_without_derived_readers(self):
        def invoke(root, program, *args):
            return subprocess.run(
                [sys.executable, "-I", "-B", HERE + "/" + program, *args], cwd=root,
                env=dict(os.environ, FWASTE_WEEK1_SOURCE=str(root / "empty")),
                capture_output=True, check=False, timeout=45)

        plan = invoke(ROOT, "registered.py", "--registration")
        self.assertEqual(plan.returncode, 0, plan.stderr)
        root = Path(tempfile.mkdtemp(prefix="fwaste-transport-"))
        for name in json.loads(plan.stdout)["inputs"]:
            if name == "bin/fwaste-mirror":
                continue
            path = Path(name)
            self.assertFalse(path.is_absolute() or ".." in path.parts)
            target = root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / path, target)

        self.assertEqual(invoke(root, "registered.py", "--registration").stdout, plan.stdout)
        (root / "empty").mkdir()
        result = invoke(root, "admission.py", "trial", "--transport-only")
        self.assertEqual(result.returncode, 5, (result.stdout, result.stderr))
        refusal = json.loads(result.stdout)
        self.assertEqual([r["code"] for r in refusal["refusals"]], ["FWASTE-REF-253"])
        self.assertTrue(refusal["next_actions"][0]["why"].strip())
        self.assertFalse((root / "trial" / "import" / "receipt.json").exists())
        self.assertFalse((root / "trial" / "import" / "store" / "snapshots.jsonl").exists())


if __name__ == "__main__":
    unittest.main()
