"""Follow selected comparisons back to the retained source, including both ends of every pair."""
import csv
import json
import socket
import subprocess
import sys
import unittest
from fractions import Fraction
from math import ceil, floor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/e2e"))
import texas
import texas_review
from decision_replay import decision_python


def bounds(x):
    return [floor(x), ceil(x)]


class Sites(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = texas.SOURCE.read_bytes()
        cls.comparison = texas.challenge()
        cls.saved = json.dumps(dict(case="texas", diagnostic_only=True, result=cls.comparison)).encode()

    def test_all_site_identities_and_signed_balances(self):
        result = texas_review.verify(self.saved, self.source, texas.DIGEST, reviews=3)
        self.assertEqual(result["mandatory"], ["1007276", "1007894"])
        sites = result["review"]["sites"]
        with texas.SOURCE.open(encoding="utf-8", newline="") as f:
            rows = {r["facility_id"]: r for r in csv.DictReader(f)}
        values = texas.read_pinned()
        self.assertEqual(sites.keys(), rows.keys())
        self.assertEqual(len(sites), 76)
        self.assertEqual(sites["1007276"]["permits"], ["2302", "956C"])
        self.assertEqual(sites["1007276"]["federal_st"], [-5267930, -5267929])
        for i, site in sites.items():
            row = rows[i]
            self.assertEqual(site["name"], row["ghgrp_name"])
            self.assertEqual("|".join(site["permits"]), row["permits"])
            if i in values:
                state, federal = values[i]
                self.assertFalse(site["excluded_for"])
                self.assertEqual(Fraction(site["state_st"]), state)
                self.assertEqual(site["capacity_t"], row["capacity_t"])
                self.assertEqual(site["cumulative_t"], row["g_cum_t_asof"])
                self.assertEqual(site["federal_st"], bounds(federal))
                self.assertEqual(site["federal_minus_state_st"], bounds(federal - state))
            else:
                self.assertNotIn("federal_st", site)
                reasons = site["excluded_for"]
                self.assertTrue(reasons)
                self.assertEqual("not_open" in reasons, row["is_open"] == "N")
                self.assertEqual("shared_permit" in reasons, row["permit_shared_with_other_fid"] == "True")
                self.assertEqual("outside_grades_A_B" in reasons, row["grade"] == "R")

    def test_every_strategy_budget_and_width(self):
        pool = {i: p for i, p in texas.read_pinned().items() if p[1] >= 0}
        overlap = False
        for original in self.comparison["cohorts"]:
            width = original["stress_pct"]
            edges = texas.conflicts(pool, width)
            for row in original["alternatives"]:
                for method in ("gap", "greedy", "degree", "optimal"):
                    result = texas_review.verify(self.saved, self.source, texas.DIGEST,
                                                 reviews=row["k"], method=method, stress_pct=width)
                    review = result["review"]
                    self.assertEqual(review["selected"], row[method]["ids"])
                    self.assertEqual(review["optimal_sets"], row["co_optimal"])
                    selected = set(review["selected"])
                    expected = {e for e in edges if selected.intersection(e)}
                    overlap |= any(selected.issuperset(e) for e in expected)
                    self.assertEqual(len(review["reached"]), row[method]["reached"])
                    self.assertEqual(review["untouched"], len(edges) - len(expected))
                    for item in review["reached"]:
                        s, g = item["higher_state"], item["higher_federal"]
                        expected.remove(tuple(sorted((s, g))))
                        for label, lead, other in (("state", pool[s][0], pool[g][0]),
                                                   ("federal", pool[g][1], pool[s][1])):
                            distance = lead - other - (lead + other) * width / 100
                            self.assertGreater(distance, 0)
                            self.assertEqual(item[f"min_{label}_lead_st"], bounds(distance))
                    self.assertFalse(expected)
        self.assertTrue(overlap)

    def test_saved_choices_cli_checks_unselected_width_and_recovers(self):
        def invoke(args, **source):
            return subprocess.run([*decision_python(), str(Path(__file__).with_name("check.py")), *args],
                                  **source, capture_output=True, check=False, timeout=15)

        base = ["texas-review", "--report", "-"]
        for bad in (["texas", "--reviews", "3"], [*base, "--method", "gap"],
                    [*base, "--reviews", "0"], [*base, "--reviews", "2", "--stress-pct", "1"]):
            # argparse writes the usage error before reading stdin. Queue the
            # entire saved report first, so neither process waits for a write
            # while the other is reporting the error on a second pipe.
            writer, reader = socket.socketpair()
            with writer, reader:
                writer.settimeout(3)
                writer.sendall(self.saved)
                writer.shutdown(socket.SHUT_WR)
                p = invoke(bad, stdin=reader)
            self.assertEqual((p.returncode, p.stdout), (2, b""))
        cohorts = self.comparison["cohorts"]
        altered = dict(self.comparison, cohorts=[*cohorts[:-1], dict(cohorts[-1], mandatory=[])])
        tampered = json.dumps(dict(case="texas", diagnostic_only=True, result=altered)).encode()
        for code, data in ((8, tampered), (0, self.saved)):
            p = invoke([*base, "--reviews", "3", "--method", "gap", "--stress-pct", "0"], input=data)
            self.assertEqual(p.returncode, code, p.stderr)
            try:
                output = json.loads(p.stdout)
            except json.JSONDecodeError as exc:
                self.fail(f"invalid review output {exc}")
            if code:
                self.assertNotIn("result", output)
                self.assertEqual(output["refusals"], [{"code": "FWASTE-REF-531"}])
            else:
                self.assertIs(output["diagnostic_only"], True)
                self.assertEqual(len(output["result"]["review"]["reached"]), 26)
