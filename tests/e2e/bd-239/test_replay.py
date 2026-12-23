"""Mutation tests on the actual six-step reference run."""
import json
import os
import unittest

from replay import check, exercise


class Transcript(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "read-only-test"
        cls.lines, cls.reports = exercise(cls.run_id)

    def test_exact_inventory(self):
        self.assertEqual(len(self.lines), 6)
        self.assertEqual([json.loads(s)["step"] for s in self.lines],
                         ["fit", "detour", "volume", "transfer", "early", "heavy"])
        self.assertEqual(json.loads(self.reports[4])["decision"], "decline")
        self.assertEqual(json.loads(self.reports[5])["delta_usd"], "-188/3")
        with self.assertRaises(ValueError):
            check(self.lines, self.run_id, native=True)

    def test_changed_lines(self):
        lines = self.lines
        for bad in (lines[:-1], lines + lines[-1:], lines[::-1], [lines[0][:-1], *lines[1:]],
                    lines[:2] + lines[1:2] + lines[3:]):
            with self.assertRaises(ValueError):
                check(bad, self.run_id, native=False)
        for key, wrong in (("run_id", self.run_id + "-foreign"), ("command", "true"), ("step", "fit"),
                           ("gate", "GATE-OTHER"), ("bead", "BD-000"), ("exit_code", 0),
                           ("envelope_digest", "sha256:" + 64 * "0"), ("duration_ms", -1),
                           ("refusal_codes", []), ("next_actions", [])):
            bad = lines.copy()
            bad[4] = json.dumps({**json.loads(bad[4]), key: wrong})
            with self.subTest(key=key), self.assertRaises(ValueError):
                check(bad, self.run_id, native=False)


if __name__ == "__main__":
    unittest.main()
