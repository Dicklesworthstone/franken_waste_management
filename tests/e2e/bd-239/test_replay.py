"""Mutation tests on the actual six-step reference run."""
import json
import os
import unittest

from replay import check, custody, digest, exercise, registration, worker


class Transcript(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "read-only-test"
        cls.lines, cls.reports = exercise(cls.run_id)

    def test_exact_inventory(self):
        self.assertEqual(len(self.lines), 6)
        self.assertEqual([json.loads(s)["step"] for s in self.lines],
                         ["fit", "detour", "volume", "transfer", "early", "heavy"])
        self.assertEqual(json.loads(self.reports[4])["result"]["decision"], "decline")
        self.assertEqual(json.loads(self.reports[5])["result"]["delta_usd"], "-188/3")
        with self.assertRaises(ValueError):
            check(self.lines, self.run_id, native=True)

    def test_original_reports_and_ledger_totals(self):
        expected = registration()
        self.assertEqual(expected["id"], "e2e:bd-239")
        self.assertEqual(len(expected["steps"]), 7)
        self.assertEqual(expected["steps"][-1]["step"], "custody")
        for line, raw, step in zip(self.lines, self.reports, expected["steps"][:-1], strict=True):
            row, env = json.loads(line), json.loads(raw)
            self.assertEqual(row["envelope_digest"], digest(raw.encode()))
            self.assertEqual(row["step"], step["step"])
            self.assertEqual((env["verb"], env["world"]), ("reference.paid-stop", "sim"))
            self.assertEqual(env["exit"], step["exit_code"])
            self.assertEqual(env["ok"], step["exit_code"] == 0)
            self.assertEqual(len(env["no_claim"]), 8)
            self.assertTrue(all(value is False for value in env["no_claim"].values()))
            self.assertEqual(env["next_actions"], step["next_actions"])
            self.assertEqual([r["code"] for r in env["refusals"]], step["refusal_codes"])
            for refusal in env["refusals"]:
                self.assertEqual(refusal["next"], env["next_actions"][0])
        rows = json.loads(custody([s.encode() for s in self.reports]))["routes"]
        self.assertEqual(len(rows), 20)
        self.assertEqual([sum(r[k] for r in rows) for k in ("debits", "services", "entries")],
                         [28, 14, 104])
        self.assertEqual([r["route"] for r in rows if r["case"] == "early"], [0])
        self.assertEqual([r["debits"] for r in rows if r["case"] == "heavy"], [1, 2, 2])
        for row in rows:
            self.assertEqual(row["debits"], len(row["loads_ug"]))
            self.assertEqual(row["placed_ug"], sum(row["loads_ug"]))
        # The two feasible insertions weigh the same in total, but unload in opposite orders.
        mandatory, lift = 8851 * 907_184_740, 150 * 907_184_740
        self.assertEqual([r["loads_ug"] for r in rows if r["case"] == "heavy"],
                         [[mandatory], [mandatory, lift], [lift, mandatory]])

    def test_reports_cannot_certify_a_journal(self):
        outputs = [f"BD239-OUTPUT {json.loads(s)['step']} {raw.encode().hex()}"
                   for s, raw in zip(self.lines, self.reports, strict=True)]
        with self.assertRaisesRegex(ValueError, "missing step custody"):
            worker(self.lines + outputs, self.run_id)
        for extra in (outputs[0], outputs[0] + "z", "BD239-OUTPUT unrelated 00"):
            with self.assertRaisesRegex(ValueError, "invalid or duplicate"):
                worker(self.lines + outputs + [extra], self.run_id)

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
