"""Public controls only. No permission record, private table or mirror is required."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import installed as bench


class Installed(unittest.TestCase):
    def test_selected_plan_requires_the_retained_release_and_all_recoveries(self):
        spec = bench.registration()
        self.assertEqual(spec["id"], "e2e:bd-140a")
        self.assertEqual(spec["inputs"][-3:], ["retained/mi.rswl/" + part
                                             for part in ("rights.json", "known-from.txt", "table4.csv")])
        self.assertEqual(len(spec["inputs"]), len(set(spec["inputs"])))
        self.assertEqual([row["step"] for row in spec["steps"]],
                         ["table", "reordered", "backdated", "changed", "stale", "recover"])
        self.assertEqual([row["exit_code"] for row in spec["steps"]], [0, 0, 3, 4, 4, 0])
        for row in spec["steps"]:
            self.assertTrue(row["command"].endswith("--known-from <known-from>"))

    def test_reject_extra_private_evidence_even_with_the_expected_refusal(self):
        known = "2026-12-03T16:09:59Z"
        for spec in bench.steps(known):
            if spec["exit_code"] == 0:
                continue
            if spec["step"] == "changed":
                value = bench.check.refusal(spec["verb"], 257, "Michigan Table 4 differs from the reviewed facility rows",
                                            clock=known)
            elif spec["step"] == "stale":
                value = bench.check.stale(spec["verb"], "mi.rswl", "2026-03-11", "2026-03-13", 1, known)
            else:
                value = bench.check.refusal(spec["verb"], 208, "mi.rswl cannot be known before its 2026-03-11 release",
                                            action=spec["next_actions"][0], clock=bench.EARLY, status=3)
            raw = bench.mi.canonical(value) + b"\n"
            bench.check_refusal(spec, raw, known)
            for mutate in ("evidence", "result", "time", "trailing"):
                fault = json.loads(raw)
                if mutate == "evidence":
                    fault["refusals"][0]["evidence"].append("private-marker")
                elif mutate == "result":
                    fault["result"] = {"records": ["private-marker"]}
                elif mutate == "time":
                    fault["as_of"] = "2026-12-03T16:10:00Z"
                bad = bench.mi.canonical(fault) + (b"\n\n" if mutate == "trailing" else b"\n")
                with self.assertRaises(ValueError) as caught:
                    bench.check_refusal(spec, bad, known)
                self.assertNotIn("private-marker", str(caught.exception))

    def test_an_unapproved_copy_never_starts_the_steps_or_exposes_its_content(self):
        marker = b"private-marker"
        probe = bench.check.TABLE.replace(b"North", marker)
        with tempfile.TemporaryDirectory(dir=os.environ.get("CARGO_TARGET_TMPDIR")) as folder:
            for data, expected in [(probe, probe), (probe, b""), (marker + b'\xff', marker + b'\xff')]:
                env = dict(os.environ, FWASTE_E2E_CAPTURE=folder, FWASTE_E2E_RUN_ID="no-release",
                           FWASTE_MI_KNOWN_FROM="2026-12-02T00:00:00Z",
                           FWASTE_MI_SHA256=sha256(expected).hexdigest())
                env.pop("FWASTE_MIRROR", None)
                result = subprocess.run([sys.executable, "-I", "-B", str(HERE / "installed.py"), "--registered"],
                                        env=env, capture_output=True, input=data, timeout=20)
                self.assertEqual(result.returncode, 8)
                self.assertEqual(result.stdout, b"")
                self.assertIn(b"Restore the approved release", result.stderr)
                self.assertNotIn(marker, result.stderr)
                self.assertFalse(list(Path(folder).iterdir()))


if __name__ == "__main__":
    unittest.main()
