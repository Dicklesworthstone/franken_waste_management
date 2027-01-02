"""Real Texas comparison and replay. Requires the tracked join in a local checkout."""
import json
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from replay import PIN, SUMMARY, original
from decision_replay import decision_python

ROOT = Path(__file__).resolve().parents[3]


def invoke(case, *args, stdin=None, status=0):
    command = [*decision_python(), "tools/decision_checks/check.py", case, *args]
    p = subprocess.run(command, input=stdin, capture_output=True, cwd=ROOT, timeout=20, check=False)
    if p.returncode != status or p.stderr:
        raise AssertionError(f"unexpected {case} exit or stderr ({p.returncode})")
    return p.stdout


class TexasReplies(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = invoke("texas")
        if sha256(cls.report).hexdigest() != PIN:
            raise ValueError("original comparison changed")

    def response(self, case, pin, *args, stdin=None, status=0):
        raw = invoke(case, "--wire", "--expected-sha256", pin, *args, stdin=stdin, status=status)
        env = json.loads(raw)
        self.assertEqual((env["fmt"], env["world"], env["exit"], env["verb"]),
                         ("FMT-ENV-1", "sim", status, "reference." + case))
        self.assertIs(env["ok"], status == 0)
        self.assertEqual(len(env["no_claim"]), 8)
        self.assertTrue(all(flag is False for flag in env["no_claim"].values()))
        report = env["result"]
        self.assertIs(report["diagnostic_only"], True)
        self.assertEqual(report["mandatory"], ["1007276", "1007894"])
        if status:
            self.assertNotIn("result", report)
            self.assertEqual(env["next_actions"], [env["refusals"][0]["next"]])
        else:
            self.assertEqual(env["refusals"], [])
            self.assertEqual(report["observed_sha256"], pin)
        return env

    def test_full_reader_and_stressed_site_share_the_original_bytes(self):
        checked = self.response("texas", PIN)
        self.assertEqual(original(dict(case="texas", diagnostic_only=True, result=checked["result"]["result"])),
                         self.report)
        for args, winner in [((), None), (("--reviews", "1", "--stress-pct", "20"), ["1006465"])]:
            params = ["--report", "-", *args]
            plain = invoke("texas-review", *params, stdin=self.report)
            pin = sha256(plain).hexdigest()
            wire = self.response("texas-review", pin, *params, stdin=self.report)["result"]
            self.assertEqual(wire["report_sha256"], PIN)
            self.assertEqual(wire["result"], json.loads(plain)["result"])
            if winner:
                self.assertEqual(wire["result"]["review"]["selected"], winner)
            else:
                self.assertEqual(pin, SUMMARY)

    def test_changed_input_fails_before_an_optional_timeout(self):
        doc = json.loads(self.report)
        doc["result"]["witness"]["cover"].pop()
        altered = original(doc)
        for submitted in (altered, self.report, b'{"case":"texas","case":"texas"}'):
            failed = self.response("texas-review", SUMMARY, "--report", "-", "--review-ms", "0",
                                   stdin=submitted, status=8)
            self.assertEqual(failed["result"]["report_sha256"], sha256(submitted).hexdigest())
            self.assertNotIn("observed_sha256", failed["result"])
            refusal, = failed["refusals"]
            self.assertEqual(refusal["code"], "FWASTE-REF-531")
            self.assertEqual("timed out" in refusal["cause"], submitted == self.report)
        restored = self.response("texas-review", SUMMARY, "--report", "-", stdin=self.report)
        self.assertEqual(restored["result"]["result"]["minimum_cover"], 31)

    def test_report_identity_is_distinct_from_its_claims_and_the_expected_summary(self):
        same = self.report + b"\n"
        wire = self.response("texas-review", SUMMARY, "--report", "-", stdin=same)
        self.assertEqual(wire["result"]["report_sha256"], sha256(same).hexdigest())
        self.assertNotEqual(wire["result"]["report_sha256"], PIN)
        stale = self.response("texas-review", PIN, "--report", "-", stdin=self.report, status=8)
        self.assertEqual(stale["refusals"][0]["code"], "FWASTE-REF-530")
        self.assertEqual(stale["result"]["observed_sha256"], SUMMARY)
        large = self.response("texas-review", SUMMARY, "--report", "-", stdin=b" " * 65537, status=8)
        self.assertNotIn("report_sha256", large["result"])
        missing = self.response("texas-review", SUMMARY, "--report", "tests/e2e/bd-231/run.sh/missing", status=5)
        self.assertEqual(missing["refusals"][0]["code"], "FWASTE-REF-253")
        self.assertNotIn("missing", json.dumps(missing))


if __name__ == "__main__":
    unittest.main()
