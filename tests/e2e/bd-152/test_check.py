"""Check the filing validator with in-memory controls that cannot become evidence."""

import hashlib
import re
import runpy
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
        # The positive control is the body exactly as filed.
        self.body = BODY
        self.first_ask = next(line for line in self.body.splitlines() if line.startswith("| UA-FA-WM-01 |"))

    def test_complete_control(self):
        self.assertEqual(filing_errors(record(self.body)), [])

    def test_missing_ask(self):
        self.assertIn("Missing ask UA-FA-WM-01", filing_errors(record(self.body.replace(self.first_ask, ""))))

    def test_duplicate_ask(self):
        self.assertIn("Duplicate ask UA-FA-WM-01", filing_errors(record(self.body + self.first_ask + "\n")))

    def test_unreferenced_ask(self):
        errors = filing_errors(record(self.body.replace("| FD-FA-06 |", "| UA-FA-n (see above) |")))
        self.assertIn("Missing upstream cross-reference (or a reasoned 'none') for UA-FA-WM-12", errors)

    def test_a_bare_none_is_not_a_reason(self):
        body = self.body.replace("none (mining computes AROs in its pack)", "none")
        self.assertIn("Missing upstream cross-reference (or a reasoned 'none') for UA-FA-WM-03", filing_errors(record(body)))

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


if __name__ == "__main__":
    unittest.main()
