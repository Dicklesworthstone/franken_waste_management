"""Check the retained command and keep hypothetical drafts in memory only."""

import hashlib
import json
import os
import re
import runpy
import subprocess
import sys
import unittest
from pathlib import Path

CHECK = runpy.run_path(str(Path(__file__).with_name("check.py")))
filing_errors = CHECK["filing_errors"]
HEADER, _, BODY = CHECK["RECORD"].read_text(encoding="utf-8").partition("\n\n")


def record(body: str) -> str:
    digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
    return re.sub(r"(?<=Body SHA-256: )[0-9a-f]{64}", digest, HEADER) + "\n\n" + body


class CheckFiling(unittest.TestCase):
    def setUp(self) -> None:
        # Synthetic reference for the positive control only.
        self.body = BODY.replace("none (mining computes AROs in its pack)", "FD-FA-10")
        self.first_ask = next(line for line in self.body.splitlines() if line.startswith("| UA-FA-WM-01 |"))

    def test_complete_control(self):
        self.assertEqual(filing_errors(record(self.body)), [])

    def test_missing_ask(self):
        self.assertIn("Missing ask UA-FA-WM-01", filing_errors(record(self.body.replace(self.first_ask, ""))))

    def test_duplicate_ask(self):
        self.assertIn("Duplicate ask UA-FA-WM-01", filing_errors(record(self.body + self.first_ask + "\n")))

    def test_unreferenced_ask(self):
        errors = filing_errors(record(self.body.replace("| FD-FA-06 |", "| UA-FA-n (see above) |")))
        self.assertIn("Missing upstream cross-reference for UA-FA-WM-12", errors)

    def test_missing_filing_reference(self):
        missing_reference = record(self.body).replace(f"Issue: {CHECK['ISSUE']}", "Issue:")
        self.assertEqual(filing_errors(missing_reference), ["Missing or malformed issue #19 filing metadata"])

    def test_invalid_filing_date(self):
        invalid_date = re.sub(r"(?<=Filed at: )[0-9-]+", "2026-13-01", record(self.body))
        self.assertEqual(filing_errors(invalid_date), ["Invalid UTC filing timestamp"])

    def test_mutated_body(self):
        self.assertIn("Issue body differs from the retained SHA-256", filing_errors(record(self.body) + "changed\n"))

    def test_missing_suite_reference_family(self):
        body = re.sub(r"UA-AGG-[0-9]+", "#5", self.body)
        self.assertIn("Missing UA-AGG references in the suite", filing_errors(record(body)))

    def test_rehashed_draft_is_not_the_filing(self):
        draft = record(self.body)
        self.assertEqual(filing_errors(draft), [])
        for changed in (
            draft.encode(),
            record(BODY).replace("05:35:14Z", "05:35:13Z").encode(),
            record(BODY).replace("remain pending", "are approved").encode(),
            record(BODY).replace("\n", "\r\n").encode(),
            record(BODY).encode()[:-1],
            b"\xffprivate note",
        ):
            with self.subTest(digest=hashlib.sha256(changed).hexdigest()):
                self.assertEqual(
                    CHECK["retained_errors"](changed),
                    ["The retained filing differs from the archived issue #19 record"],
                )

    def test_actual_command_keeps_the_original_gap(self):
        run_id = "filing-history"
        check = Path(__file__).resolve().with_name("check.py")
        result = subprocess.run(
            [sys.executable, "-I", str(check)],
            cwd=check.parent,
            env={**os.environ, "FWASTE_E2E_RUN_ID": run_id},
            stdin=subprocess.DEVNULL, capture_output=True, timeout=30, check=False,
        )
        self.assertEqual(result.returncode, 8, result.stderr)
        step = json.loads(result.stdout)
        self.assertEqual(step["run_id"], run_id)
        self.assertEqual(step["command"], CHECK["COMMAND"])
        self.assertEqual(step["exit_code"], result.returncode)
        self.assertEqual(step["refusal_codes"], ["FWASTE-REF-536"])
        envelope, remedy = result.stderr.splitlines()
        self.assertEqual(step["envelope_digest"], "sha256:" + hashlib.sha256(envelope).hexdigest())
        report = json.loads(envelope)
        self.assertEqual(report["record_digest"], "sha256:" + CHECK["RETAINED_SHA256"])
        self.assertEqual(report["errors"], ["Missing upstream cross-reference for UA-FA-WM-03"])
        self.assertEqual(step["next_actions"], [{"kind": "human", "argv": [], "why": remedy.decode()}])
        self.assertIn("§0.5", remedy.decode())
        self.assertIn("UA-FA-WM-03", remedy.decode())


if __name__ == "__main__":
    unittest.main()
