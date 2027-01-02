"""Alternate assignments on the synthetic federal file. No local observations required."""
import copy
from decimal import Decimal
from itertools import product
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import links


class ReportedMass(unittest.TestCase):
    def setUp(self):
        fixture = Path(__file__).resolve().parents[1] / "bd-043" / "federal.json"
        self.index = json.loads(fixture.read_bytes())

    def view(self, state=None):
        rows, _ = links.recount(self.index, state)
        return links.reported_mass(self.index, rows, state)

    def test_assignments_never_repeat_a_filing(self):
        # Move the distant rival next to the reporter. Either listing can now
        # account for its full amount, or neither if the tie cannot be resolved.
        self.index["lmop"]["8"]["place"] = self.index["hh"]["1000001"]["place"]
        self.index["hh"]["1000001"]["annual_t"] = "65.75"
        self.index["hh"]["1000003"]["annual_t"] = "9007199254740993.010"
        amounts = {"1000001": Decimal("65.75"), "1000002": Decimal(2)}
        picked = []
        for a, b in product([None, "7", "8"], ["10"]):
            picked.append(sum(amounts[self.index["lmop"][k]["ghgrp_id"]] for k in (a, b) if k))
        report = self.view()
        self.assertEqual(report["linked"]["lo"]["amount"], f"{min(picked):.3f}")
        self.assertEqual(report["linked"]["hi"]["amount"], f"{max(picked):.3f}")
        self.assertEqual(report["awaiting_review"]["amount"], "65.750")
        self.assertEqual(report["reported"]["amount"], "9007199254741060.760")
        self.assertEqual(report["pending"][0]["edges"], ["lmop:7/hh:1000001", "lmop:8/hh:1000001"])
        self.assertEqual(report["pending"][0]["annual_2023"]["quantum"], "0.01")
        for field in ("reported", "awaiting_review", "without_listing"):
            total = sum(Decimal(self.view(s)[field]["amount"]) for s in ("PA", "CA", "TX"))
            self.assertEqual(total, Decimal(report[field]["amount"]))

    def test_unknown_and_zero_are_distinct(self):
        self.assertEqual(self.view("PA")["reported"]["amount"], "0")
        self.index["hh"]["1000003"]["annual_t"] = None
        missing = self.view("PA")
        self.assertEqual(missing["missing_annual"], ["hh:1000003"])
        self.assertIsNone(missing["linked"])
        self.assertIsNone(missing["reported"])
        self.index["lmop"]["10"]["place"]["state"] = "OR"
        self.assertIsNone(self.view("OR")["linked"])
        self.assertEqual(self.view("CA")["awaiting_review"]["amount"], "2")
        self.index["hh"]["1000002"].update(annual_t=None, cumulative_t=None, balance="missing_annual")
        self.assertIsNone(self.view("CA")["pending"][0]["annual_2023"])

    def test_foreign_totals_and_duplicate_assignments_are_detected(self):
        rows, _ = links.recount(self.index)
        actual = self.view()
        for path, value in [
                (("linked", "hi", "amount"), "134"),
                (("linked", "lo", "amount"), "2.01"),
                (("linked", "hi", "unit"), "st"),
                (("reported", "basis"), "dry"),
                (("pending", 0, "edges"), ["lmop:7/hh:1000001"]),
                (("pending", 0, "annual_2023", "amount"), "132"),
                (("knowledge", "availability"), "estimated"),
                (("evidence", "hh_release"), "0" * 64),
                (("missing_annual",), ["hh:1000003"]),
                (("with_annual",), True)]:
            changed = copy.deepcopy(actual)
            subtree = changed
            for prop in path[:-1]:
                subtree = subtree[prop]
            subtree[path[-1]] = value
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, "annual disposal"):
                links.check_mass(self.index, rows, None, changed)
        links.check_mass(self.index, rows, None, actual)


if __name__ == "__main__":
    unittest.main()
