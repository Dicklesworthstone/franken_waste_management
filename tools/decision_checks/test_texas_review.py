"""Checks at the boundary between the retained Texas join and a saved comparison."""
import csv
import json
import subprocess
import sys
import unittest
from fractions import Fraction
from hashlib import sha256
from itertools import combinations
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/e2e"))
import texas
import texas_review
from decision_replay import check_step, decision_python, step_command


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
        doc = json.dumps({"case": "texas", "diagnostic_only": True, "result": result}).encode()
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

    def test_proposed_sites_partition_strict_pairs_at_each_width(self):
        _, _, pool = texas_review.read_join(self.raw)
        graphs = {width: set(texas.conflicts(pool, width)) for width in texas_review.WIDTHS}
        gaps = ["1006538", "1002514", "1003044"]

        def keys(rows):
            pairs = {tuple(sorted((r["higher_federal"], r["higher_state"]))) for r in rows}
            self.assertEqual(len(pairs), len(rows))
            return pairs

        def touched(selection, edges):
            return {pair for pair in edges if any(i in pair for i in selection)}

        for cohort in self.report["cohorts"]:
            width = cohort["stress_pct"]
            graph = graphs[width]
            for row in cohort["alternatives"]:
                proposed = gaps[:row["k"]]
                for method in texas_review.METHODS:
                    report = texas_review.explain({}, pool, graph, width, row, method, proposed=proposed[::-1])
                    proposal = report["proposal"]
                    selected = row[method]["ids"]
                    left, right = touched(selected, graph), touched(proposed, graph)
                    self.assertEqual(proposal["ids"], sorted(proposed))
                    self.assertEqual(keys(report["reached"]), left)
                    self.assertEqual(keys(proposal["selected_only"]), left - right)
                    self.assertEqual(keys(proposal["proposed_only"]), right - left)
                    self.assertEqual(proposal["both_count"], len(left & right))
                    self.assertEqual(proposal["neither_count"], len(graph - left - right))
                    self.assertEqual(proposal["reached_count"], len(right))
                    self.assertEqual(proposal["shortfall_from_best"], row["optimal"]["reached"] - len(right))
                    for band, (w, edges) in zip(proposal["fixed_sites_by_stress"], graphs.items(), strict=True):
                        a, b = touched(selected, edges), touched(proposed, edges)
                        self.assertEqual(band, dict(stress_pct=w, conflicts=len(edges), selected=len(a),
                                                    proposed=len(b), both=len(a & b)))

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
                self.assertEqual(row["greedy"], {"ids": greedy, "reached": max(next_scores.values())})
                best = max(scores.values())
                winners = [s for s, v in scores.items() if v == best]
                self.assertEqual(row["optimal"], {"ids": list(winners[0]), "reached": best})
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
                self.assertEqual(row[method], {"ids": ids[:k], "reached": 0})
        with self.assertRaisesRegex(TimeoutError, "subset limit"):
            texas_review.choices(list(range(55)), ids, set())

    def test_all_large_subset_scores_match_direct_edge_unions(self):
        # At 54 sites there are 24,804 triples. Dense graphs have scores
        # above 127. Isolates can yield zero next to a high-scoring pair.
        ids = list(range(54))
        pairs = set(combinations(ids, 2))
        for edges in (pairs, {(a, b) for a, b in pairs if (a+3*b) % 17 < 4},
                      {(a, b) for a, b in pairs if a in (0, 26) or b == 53}):
            incident = {i: {e for e in edges if i in e} for i in ids}
            rows, first = texas_review.choices(ids[::-1], ids[::-1], edges)
            for k, row in enumerate(rows, 1):
                scores = {p: len(set().union(*(incident[i] for i in p))) for p in combinations(ids, k)}
                best = max(scores.values())
                winners = [p for p, score in scores.items() if score == best]
                self.assertEqual(row["optimal"], {"ids": list(winners[0]), "reached": best})
                self.assertEqual(row["co_optimal"], len(winners))
                self.assertEqual(row["subsets"], len(scores))
                if k == 1:
                    self.assertEqual(first, [one for one, in winners])

    def test_incidence_requires_a_simple_graph(self):
        for ids, edges in (([1, 1, 2], []), ([1, 2, 3], [(1, 1)]),
                           ([1, 2, 3], [(0, 1)]), ([1, 2, 3], [(1, 2), (2, 1)])):
            with self.subTest(ids=ids, edges=edges), self.assertRaises(ValueError):
                texas_review.choices(ids, ids, edges)

    def test_reject_stale_cut_and_forged_report_then_recover(self):
        original = self.report
        cover = original["witness"]["cover"]
        groups = original["witness"]["cliques"]
        comparisons = original["cohorts"]
        # Preserve both cardinalities and the whole partition while breaking
        # one clique or substituting an uncovered site for a necessary one.
        swapped = [[groups[1][0], *groups[0][1:]], [groups[0][0], *groups[1][1:]], *groups[2:]]
        for change in ({"equal_cost_review_only": 1}, {"source_sha256": "0"*64},
                       {"witness": {"cover": cover[1:], "cliques": groups}},
                       {"witness": {"cover": ["1000090", *cover[1:]], "cliques": groups}},
                       {"witness": {"cover": cover, "cliques": swapped}},
                       {"witness": {"cover": cover, "cliques": groups + [groups[0]]}},
                       {"witness": {"cover": cover, "cliques": groups[:-1]}},
                       {"cohorts": comparisons[:-1]},
                       {"cohorts": [dict(comparisons[0], mandatory=[]), *comparisons[1:]]},
                       {"cohorts": [dict(comparisons[0], stress_pct=False), *comparisons[1:]]},
                       {"cohorts": [*comparisons[:-1],
                                     dict(comparisons[-1], alternatives=comparisons[0]["alternatives"])]}):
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

    def envelope(self, raw):
        try:
            return json.loads(raw)
        except (json.JSONDecodeError, UnicodeDecodeError) as exc:
            self.fail(f"invalid review output {exc}")

    def test_cli_proposal_uses_the_saved_report_and_keeps_a_tied_alternative(self):
        raw = json.dumps({"case": "texas", "diagnostic_only": True, "result": self.report}).encode()
        cli = [*decision_python(), str(Path(__file__).with_name("check.py")), "texas-review", "--report", "-"]

        def read(*args, code=0):
            job = subprocess.run([*cli, *args], input=raw, capture_output=True, timeout=15, check=False)
            self.assertEqual(job.returncode, code, job.stderr + job.stdout[:300])
            return job.stdout

        args = ["--compare-site", "1006465", "--stress-pct", "5"]
        tied = self.envelope(read(*args))["result"]["review"]
        self.assertEqual((tied["selected"], tied["optimal_sets"]), (["1002514"], 2))
        self.assertEqual(tied["proposal"]["shortfall_from_best"], 0)
        self.assertTrue(tied["proposal"]["proposed_only"])
        self.assertEqual(tied["proposal"]["fixed_sites_by_stress"][-1]["proposed"], 15)
        self.assertEqual(tied["balance_basis"], "retained_cumulative_whole_tonnes")
        third = ["--compare-site", "1003044"]
        group = [*args, *third, "--compare-site", "1006538"]
        answer = read(*group)
        pin = sha256(answer).hexdigest()
        self.assertEqual(read(*third, "--compare-site", "1006538", *args, "--expected-sha256", pin), answer)
        bad = self.envelope(read(*args, "--expected-sha256", pin, code=8))
        self.assertEqual(bad["refusals"][0]["code"], "FWASTE-REF-530")

    def test_invalid_shortlists_do_not_open_the_report_or_start_a_ranking(self):
        cli = [*decision_python(), str(Path(__file__).with_name("check.py"))]
        valid = ["--compare-site", "1002514"]
        for args in [
            ["texas", *valid], ["texas-source", "--review-ms", "0"],
            ["texas-source", *valid, *valid], ["texas-source", *valid, "--reviews", "2"],
            ["texas-review", "--report", "absent", "--compare-site", "1004561"],
            ["texas-review", "--report", "absent", "--compare-site", "1007276"],
            ["texas-review", "--report", "absent", "--compare-site", "1000372"],
            ["texas-source", "--compare-site", "invalid"], ["texas-source", "--compare-site", "9999999"],
            ["texas-source", *valid, "--compare-site", "1006465", "--compare-site", "1006817",
             "--compare-site", "1003044"],
            ["contradictions", "--compare-site", "1007894", "--queue", "absent", "--rank-in", "absent"],
        ]:
            with self.subTest(args=args):
                job = subprocess.run([*cli, *args], capture_output=True, timeout=15, check=False)
                self.assertEqual((job.returncode, job.stdout), (2, b""), job.stderr)
                self.assertNotIn(b"Traceback", job.stderr)

    def test_zero_budget_withdraws_both_searches_before_verifying_a_pin(self):
        script = Path(__file__).with_name("check.py")
        report = json.dumps({"case": "texas", "diagnostic_only": True, "result": self.report}).encode()
        for words, raw in ((["texas"], None), (["texas-review", "--report", "-"], report)):
            for pin in ([], ["--expected-sha256", "0" * 64]):
                with self.subTest(words=words, pinned=bool(pin)):
                    step = subprocess.run(
                        [*decision_python(), str(script), *words, "--review-ms", "0", *pin],
                        input=raw, capture_output=True, check=False, timeout=15,
                    )
                    self.assertEqual(step.returncode, 8 if pin else 4, step.stdout + step.stderr)
                    event = self.envelope(step.stdout)
                    self.assertEqual(event["case"], words[0])
                    self.assertIn("timed out", event["unavailable"])
                    self.assertNotIn("result", event)
                    self.assertNotIn("observed_sha256", event)
                    self.assertIn("same cut", event["next_actions"][0]["why"])
                    if pin:
                        self.assertEqual(event["refusals"][0]["code"], "FWASTE-REF-531")

    def test_standalone_search_limit_can_only_be_lowered(self):
        script = Path(__file__).with_name("check.py")
        for words in (["texas", "--review-ms", "-1"], ["texas-review", "--report", "-", "--review-ms", "101"],
                      ["bootstrap", "--review-ms", "0"], ["texas", "--review-costs", "prices"],
                      ["texas", "--texas-report", "saved"]):
            with self.subTest(words=words):
                step = subprocess.run([*decision_python(), str(script), *words],
                                      input=b"", capture_output=True, check=False, timeout=15)
                self.assertEqual(step.returncode, 2, step.stderr)
                self.assertIn(words[-2].encode(), step.stderr.splitlines()[-1])
                self.assertFalse(step.stdout)

    def test_timeout_cannot_stand_in_for_wrong_digest(self):
        root = Path(__file__).resolve().parents[2]
        run = "texas-zero-budget"
        command = step_command("BD-231", 8, "wrong-digest")
        proc = subprocess.run(
            [sys.executable, "-I", "-B", "tests/e2e/harness.py", "step", "--gate", "GATE-TWIN-06",
             "--bead", "BD-231", "--step", "wrong-digest", "--run-id", run, "--expect", "8",
             "--timeout", "15", "--", *command, "--review-ms", "0"],
            cwd=root, text=True, capture_output=True, check=False, timeout=25,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(self.envelope(proc.stdout)["exit_code"], 8)
        with self.assertRaisesRegex(ValueError, "FWASTE-REF-530.*FWASTE-REF-531.*same cut"):
            check_step(proc.stdout, "BD-231", run, "wrong-digest", 8)

    def test_saved_report_cli_round_trip(self):
        script = Path(__file__).with_name("check.py")
        args = [*decision_python(), str(script)]

        def run(*words, data=None):
            return subprocess.run([*args, *words], input=data, capture_output=True, check=False, timeout=15)

        saved = run("texas")
        self.assertEqual(saved.returncode, 0, saved.stdout + saved.stderr)
        for expected, report in ((0, saved.stdout), (8, saved.stdout.replace(b"22100", b"22099")),
                                 (8, saved.stdout[:-3]), (0, saved.stdout)):
            step = run("texas-review", "--report", "-", data=report)
            self.assertEqual(step.returncode, expected, step.stdout + step.stderr)
            envelope = self.envelope(step.stdout)
            if expected:
                self.assertNotIn("result", envelope)
                self.assertEqual(envelope["refusals"], [{"code": "FWASTE-REF-531"}])
                self.assertEqual(envelope["next_actions"][0]["argv"], ["fwaste", "replay", "diff"])
            else:
                self.assertIs(envelope["diagnostic_only"], True)
                self.assertEqual(envelope["result"], self.verify(self.report))


if __name__ == "__main__":
    unittest.main()
