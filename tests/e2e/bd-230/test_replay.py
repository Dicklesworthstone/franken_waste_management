"""Check the actual pinned diagnostic and its three captured FMT-ENV-1 replies."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[3]
RUN = ["bash", "tests/e2e/bd-230/run.sh"]
CHECK = [sys.executable, "-I", "-B", "tools/decision_checks/check.py"]
PIN = "5cb78c14eedf571b971cb5c17bea223f1c7a6572384d3e052d8b064866f1fac1"


class RegisteredBootstrap(unittest.TestCase):
    def test_real_counts_refusal_and_recovery(self):
        proposal = subprocess.run([*RUN, "--registration"], cwd=ROOT, capture_output=True, check=True, timeout=15)
        command = json.loads(proposal.stdout)
        self.assertEqual(command["argv"], [*RUN, "--registered"])
        self.assertEqual(command["gate"], "GATE-TWIN-01")
        self.assertEqual(len(command["inputs"]), len(set(command["inputs"])))
        self.assertTrue(all((ROOT / f).is_file() for f in command["inputs"]))
        with TemporaryDirectory(dir=os.environ.get("CARGO_TARGET_TMPDIR")) as folder:
            path = Path(folder).resolve()
            env = dict(os.environ, FWASTE_E2E_CAPTURE=str(path), FWASTE_E2E_RUN_ID="counted-market-law")
            run = subprocess.run(command["argv"], cwd=ROOT, env=env, capture_output=True, timeout=95)
            self.assertEqual(run.returncode, 0, run.stderr)
            rows = run.stdout.splitlines(keepends=True)
            self.assertEqual(len(rows), 3)
            self.assertEqual(len(list(path.iterdir())), 3)
            replies = []
            for line, name, spec in zip(rows, ("reproduce", "wrong-digest", "recover"), command["steps"], strict=True):
                step = json.loads(line)
                self.assertEqual(step["step"], name)
                self.assertEqual(step["run_id"], "counted-market-law")
                self.assertEqual(step["bead"], "BD-230")
                for key in ("command", "exit_code", "next_actions", "refusal_codes"):
                    self.assertEqual(step[key], spec[key])
                frame = (path / sha256(name.encode()).hexdigest()).read_bytes()
                self.assertTrue(frame.startswith(line))
                raw = frame[len(line):]
                self.assertEqual(step["envelope_digest"], "sha256:" + sha256(raw).hexdigest())
                if name != "recover":
                    # Both entry points must issue precisely the same bytes, even for the refusal.
                    pin = PIN if name == "reproduce" else "0" * 64
                    full = subprocess.run([*CHECK, "bootstrap", "--wire", "--expected-sha256", pin],
                                          cwd=ROOT, capture_output=True, timeout=20)
                    self.assertEqual((full.returncode, full.stdout), (step["exit_code"], raw))
                replies.append(json.loads(raw))
        first, denial, restored = replies
        self.assertEqual(first, restored)
        for reply in replies:
            self.assertEqual((reply["verb"], reply["world"]), ("reference.bootstrap", "sim"))
            self.assertIs(reply["result"]["diagnostic_only"], True)
            self.assertEqual(reply["result"]["observed_sha256"], PIN)
            self.assertEqual(reply["receipts"], [])
            self.assertTrue(all(v is False for v in reply["no_claim"].values()))
        self.assertEqual(first["exit"], 0)
        self.assertEqual(denial["exit"], 8)
        self.assertEqual([r["code"] for r in denial["refusals"]], ["FWASTE-REF-530"])
        self.assertEqual(denial["next_actions"], [denial["refusals"][0]["next"]])
        self.assertNotIn("result", denial["result"])
        law = first["result"]["result"]
        for shape, rate, above in [("matching", "1/20", 5141701347388081503609512),
                                   ("star", "1/15", 11454132461735029858545248)]:
            self.assertEqual(law[shape], dict(pairs=190, wrong=4, q95=rate,
                                              strings=str(20**20), above_five_percent=str(above)))
        original = subprocess.run([*CHECK, "bootstrap"], cwd=ROOT, capture_output=True, check=True, timeout=20)
        self.assertEqual(sha256(original.stdout).hexdigest(), PIN)
        self.assertEqual(json.loads(original.stdout)["result"], law)

    def test_wire_is_only_for_the_pinned_comparison(self):
        for extra in (["bootstrap", "--wire"], ["measurement", "--wire", "--expected-sha256", PIN]):
            with self.subTest(extra=extra):
                result = subprocess.run([*CHECK, *extra], cwd=ROOT, capture_output=True, timeout=15)
                self.assertEqual((result.returncode, result.stdout), (2, b""))
                self.assertIn(b"--wire requires bootstrap and --expected-sha256", result.stderr)


if __name__ == "__main__":
    unittest.main()
