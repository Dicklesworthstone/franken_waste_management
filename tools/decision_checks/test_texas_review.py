"""Checks at the boundary between the retained Texas join and a saved comparison."""
import csv
from fractions import Fraction
from itertools import combinations
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import texas
import texas_review


class Population(unittest.TestCase):
    def test_duplicate_cannot_hide_behind_exclusion_or_whitespace(self):
        with texas.SOURCE.open(encoding="utf-8", newline="") as f:
            rows = list(csv.DictReader(f))
        self.assertEqual(len(rows), 76)
        self.assertEqual(texas.balances(reversed(rows)), texas.read_pinned())
        for extra in (dict(rows[0], grade="R"), dict(rows[0], is_open="N"),
                      dict(rows[0], facility_id=" " + rows[0]["facility_id"])):
            with self.subTest(extra=extra["facility_id"]), self.assertRaises(ValueError):
                texas.balances([*rows, extra])

    def test_mixed_incomplete_and_inexact_costs_withdraw_the_whole_search(self):
        values = {1: (4, 1), 2: (3, 9), 3: (2, 8), 4: (1, -1)}
        equal = dict.fromkeys([1, 2, 3], Fraction(3, 2))
        self.assertEqual(texas.compare(values, costs=equal), texas.compare(values))
        for bad in ({}, {1: 1, 2: 1}, {**equal, 4: 1}, {True: 1, 2: 1, 3: 1},
                    {**equal, 1: 2}, {**equal, 1: 1.5}, dict.fromkeys(equal, -1)):
            report = texas.compare(values, costs=bad)
            self.assertIn("unavailable", report)
            self.assertEqual(report["mandatory"], [4])
            self.assertEqual(report["eligible"], 4)
            self.assertNotIn("alternatives", report)


class Review(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = texas.SOURCE.read_bytes()
        cls.report = texas.challenge()

    def verify(self, result):
        doc = json.dumps(dict(case="texas", diagnostic_only=True, result=result)).encode()
        return texas_review.verify(doc, self.raw, texas.DIGEST)

    def test_every_edge_and_first_choice(self):
        total, mandatory, pool = texas_review.read_join(self.raw)
        self.assertEqual((total, len(pool)), (76, 52))
        self.assertEqual(mandatory, ["1007276", "1007894"])
        balances = {i: p for i, p in texas.read_pinned().items() if p[1] >= 0}
        for width in (0, 5, 10, 20):
            self.assertEqual(texas_review.reversals(pool, width), set(texas.conflicts(balances, width)))
        summary = self.verify(self.report)
        self.assertEqual((summary["minimum_cover"], summary["independent"]), (31, 21))
        rows = summary["stress"]
        self.assertEqual([r["original_reach"] for r in rows], [60, 58, 56, 40])
        self.assertEqual([r["best_single_reach"] for r in rows], [22, 21, 20, 15])
        self.assertEqual([r["best_single_ids"] for r in rows], [
            ["1002514"], ["1002514", "1006465"], ["1002514", "1006465"], ["1006465"]])

    def test_degree_correction_against_every_five_site_graph(self):
        ids = list(range(5))
        pairs = list(combinations(ids, 2))
        for mask in range(1 << len(pairs)):
            edges = {e for index, e in enumerate(pairs) if mask & (1 << index)}
            rows, first = texas_review.choices(ids, ids, edges)
            greedy = []
            for k, row in enumerate(rows, 1):
                scores = {s: sum(a in s or b in s for a, b in edges) for s in combinations(ids, k)}
                next_scores = {i: scores[tuple(sorted([*greedy, i]))] for i in ids if i not in greedy}
                greedy.append(max(next_scores, key=next_scores.get))
                self.assertEqual(row["greedy"], dict(ids=greedy, reached=max(next_scores.values())))
                best = max(scores.values())
                winners = [s for s, v in scores.items() if v == best]
                self.assertEqual(row["optimal"], dict(ids=list(winners[0]), reached=best))
                self.assertEqual(row["co_optimal"], len(winners))
                if k == 1:
                    self.assertEqual(first, [s[0] for s in winners])

    def test_subset_boundary_and_all_ties_keep_first_ids(self):
        ids = list(range(54))
        rows, first = texas_review.choices(ids, ids[::-1], set())
        self.assertEqual(first, ids)
        for k, (row, total) in enumerate(zip(rows, [54, 1431, 24804], strict=True), 1):
            self.assertEqual(row["subsets"], total)
            self.assertEqual(row["co_optimal"], total)
            for method in ("greedy", "degree", "optimal"):
                self.assertEqual(row[method], dict(ids=ids[:k], reached=0))
        with self.assertRaisesRegex(TimeoutError, "subset limit"):
            texas_review.choices(list(range(55)), ids, set())

    def test_reject_stale_cut_and_forged_report_then_recover(self):
        original = self.report
        cover = original["witness"]["cover"]
        groups = original["witness"]["cliques"]
        comparisons = original["cohorts"]
        # Preserve both cardinalities and the whole partition while breaking
        # one clique or substituting an uncovered site for a necessary one.
        swapped = [[groups[1][0], *groups[0][1:]], [groups[0][0], *groups[1][1:]], *groups[2:]]
        for change in (dict(equal_cost_review_only=1), dict(source_sha256="0"*64),
                       dict(witness=dict(cover=cover[1:], cliques=groups)),
                       dict(witness=dict(cover=["1000090", *cover[1:]], cliques=groups)),
                       dict(witness=dict(cover=cover, cliques=swapped)),
                       dict(witness=dict(cover=cover, cliques=groups + [groups[0]])),
                       dict(witness=dict(cover=cover, cliques=groups[:-1])),
                       dict(cohorts=comparisons[:-1]),
                       dict(cohorts=[dict(comparisons[0], mandatory=[]), *comparisons[1:]]),
                       dict(cohorts=[dict(comparisons[0], stress_pct=False), *comparisons[1:]]),
                       dict(cohorts=[*comparisons[:-1],
                                     dict(comparisons[-1], alternatives=comparisons[0]["alternatives"])])):
            with self.assertRaises(ValueError):
                self.verify({**original, **change})
        lines = self.raw.splitlines(keepends=True)
        for changed in (self.raw.replace(b"996C", b"996D", 1), b"".join([lines[0], *lines[:0:-1]]),
                        self.raw + lines[1], self.raw.replace(b"1007276", b"1007894", 1)):
            with self.assertRaisesRegex(ValueError, "source digest"):
                texas_review.verify(b"{}", changed, texas.DIGEST)
        for malformed in (b"{", b'{"result":{}, "result":{}}', b"[]" * 40000):
            with self.assertRaises(ValueError):
                texas_review.verify(malformed, self.raw, texas.DIGEST)
        self.assertEqual(self.verify(original)["source_rows"], 76)

    def test_saved_report_cli_round_trip(self):
        script = Path(__file__).with_name("check.py")
        args = [sys.executable, "-I", "-B", str(script)]

        def run(*words, data=None):
            return subprocess.run([*args, *words], input=data, capture_output=True, check=False, timeout=15)

        saved = run("texas")
        self.assertEqual(saved.returncode, 0, saved.stderr)
        for expected, report in ((0, saved.stdout), (8, saved.stdout.replace(b"22100", b"22099")),
                                 (8, saved.stdout[:-3]), (0, saved.stdout)):
            step = run("texas-review", "--report", "-", data=report)
            self.assertEqual(step.returncode, expected, step.stdout + step.stderr)
            try:
                envelope = json.loads(step.stdout)
            except json.JSONDecodeError as exc:
                self.fail(f"invalid review output {exc}")
            if expected:
                self.assertNotIn("result", envelope)
                self.assertEqual(envelope["refusals"], [{"code": "FWASTE-REF-531"}])
                self.assertEqual(envelope["next_actions"][0]["argv"], ["fwaste", "replay", "diff"])
            else:
                self.assertIs(envelope["diagnostic_only"], True)
                self.assertEqual(envelope["result"], self.verify(self.report))


if __name__ == "__main__":
    unittest.main()
