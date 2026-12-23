"""Independent small enumerations and regression cases for the decision diagnostics."""
import json
import subprocess
import sys
import unittest
from collections import Counter
from fractions import Fraction
from itertools import combinations, permutations, product
from pathlib import Path
from time import monotonic

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/e2e"))
import bootstrap
import bootstrap_reference
import measurement
import texas
from decision_replay import decision_python


class Bootstrap(unittest.TestCase):
    def test_reject_extra_pairs_without_consuming_an_unbounded_stream(self):
        def overfull():
            yield (0, 1)
            yield (0, 1)
            self.fail("read beyond the maximum pair count plus one")

        with self.assertRaises(ValueError):
            bootstrap.distribution(2, overfull())

    def test_every_bin_against_ordered_draws(self):
        for n in range(2, 7):
            cases = [{(i, i+1) for i in range(0, 2*k, 2)} for k in range(n//2+1)]
            cases += [{(0, i) for i in range(1, k+1)} for k in range(1, n)]
            observed = [Counter() for _ in cases]
            for sample in product(range(n), repeat=n):
                pairs = Counter((min(i, j), max(i, j)) for i, j in combinations(sample, 2) if i != j)
                den = sum(pairs.values())
                for edges, bins in zip(cases, observed):
                    bins[den, sum(pairs[e] for e in edges)] += 1
            for edges, counts in zip(cases, observed):
                self.assertEqual(bootstrap.distribution(n, edges), counts)
                if len(edges) <= 4:
                    shape = "star" if len(edges) > 1 and all(i == 0 for i, _ in edges) else "matching"
                    self.assertEqual(bootstrap_reference.histogram(
                        n, shape, len(edges), deadline=monotonic() + 5), counts)

    def test_verify_whole_distribution_and_declared_errors(self):
        ranks = [2, 1, 4, 3, 6, 5, 8, 7, *range(9, 21)]
        for count in (3, 5, 4.0, True):
            with self.assertRaises(ValueError):
                bootstrap.exact_tail(ranks, expected_errors=count)
        with self.assertRaises(ValueError):
            bootstrap.exact_tail(ranks, pattern="star", expected_errors=4)
        for key in ("matching", "star"):
            with self.assertRaises(TimeoutError):
                bootstrap_reference.histogram(20, key, 4, deadline=monotonic())
        with self.assertRaises(ValueError):
            bootstrap_reference.histogram(6, "cycle", 3, deadline=monotonic() + 5)
        # Moving one string between zero-error bins preserves every quantile.
        # A comparison that only checks the reported tail would miss this.
        law = bootstrap.distribution(4, {(0, 1), (2, 3)})
        law[0, 0] -= 1
        law[3, 0] += 1
        with self.assertRaisesRegex(ArithmeticError, "bin.*0, 0"):
            bootstrap_reference.check(law, 4, "matching", 2, deadline=monotonic() + 5)

    def test_ordered_rank_stream_is_bounded(self):
        def extra():
            yield from range(1, 22)
            self.fail("read beyond the first impossible rank count")

        for bad in (extra(), {1, 2}, {1: None, 2: None}, bytes([1, 2])):
            with self.assertRaises(ValueError):
                bootstrap.exact_tail(bad)
        self.assertEqual(bootstrap.exact_tail(iter([1, 2]), expected_errors=0)["q95"], "0")

    def test_matching_and_star(self):
        result = bootstrap.challenge()
        for case, expected in [("matching", "1/20"), ("star", "1/15")]:
            self.assertEqual(result[case]["q95"], expected)
            self.assertEqual(result[case]["pairs"], 190)
            self.assertEqual(result[case]["wrong"], 4)
            self.assertEqual(int(result[case]["strings"]), 20**20)
        self.assertLess(20 * int(result["matching"]["above_five_percent"]), 20**20)
        self.assertGreater(20 * int(result["star"]["above_five_percent"]), 20**20)

    def test_unsupported_and_exhausted(self):
        for bad in ([1, 1], [None, 2], [3, 2, 1], [1], [True, 2], [1.0, 2]):
            with self.assertRaises(ValueError):
                bootstrap.exact_tail(bad)
        for bad in ([(0, 1), (0, 1)], [(0, 1), (0, 2), (0, 1)], [(0, True)], [None], [(0,)]):
            with self.assertRaises(ValueError):
                bootstrap.distribution(4, bad)
        for budget in ({"seconds": float("nan")}, {"max_states": float("inf")}, {"max_states": True}):
            with self.assertRaises(ValueError):
                bootstrap.distribution(4, [(0, 1)], **budget)
        for budget in ({"seconds": 0}, {"max_states": 1}):
            with self.assertRaises(TimeoutError):
                bootstrap.distribution(20, {(0, 1)}, **budget)
        self.assertEqual(bootstrap.exact_tail([1, 2, 3])["q95"], "0")


class Texas(unittest.TestCase):
    def test_mandatory_reviews_are_still_eligible_sites(self):
        values = {i: (i + 1, -1 if i < 2 else i) for i in range(65)}
        self.assertIn("unavailable", texas.compare(values, picks=1))
        with self.assertRaises(ValueError):
            texas.cover_witness(values)
        del values[64]
        self.assertEqual(texas.cover_witness(values)["cover"], [])

    def test_exact_gap_and_certificate_types(self):
        cohort = {1: (1, 1), 2: (10**19, 10**19 + 1)}
        result = texas.compare(cohort, picks=1)
        self.assertEqual(result["alternatives"][0]["gap"]["ids"], [2])
        pool = {1: (2, 4), 2: (3, 1)}
        for alias in (True, 1.0, "1", [], None):
            self.assertFalse(texas.check_cover(pool, [(alias, 2)], [1], [[1, 2]]))
            self.assertFalse(texas.check_cover(pool, [(1, 2)], [alias], [[1, 2]]))
            self.assertFalse(texas.check_cover(pool, [(1, 2)], [1], [[alias, 2]]))
        for bad in ((0, 4), (2, float("nan")), (True, 4), (2,)):
            self.assertFalse(texas.check_cover({**pool, 1: bad}, [(1, 2)], [1], [[1, 2]]))
            with self.assertRaises(ValueError):
                texas.compare({**pool, 1: bad}, picks=1)
        for bad in ({"seconds": float("nan")}, {"subset_cap": float("inf")}, {"picks": True}):
            with self.assertRaises(ValueError):
                texas.compare(pool, **bad)

    def test_source_relation_cannot_be_replaced_by_an_easier_graph(self):
        pool = {1: (2, 4), 2: (3, 1), 3: (5, 6)}
        self.assertTrue(texas.check_cover(pool, [(1, 2)], [1], [[1, 2], [3]]))
        self.assertFalse(texas.check_cover(pool, [], [], [[1], [2], [3]]))
        self.assertFalse(texas.check_cover(pool, [(1, 3)], [1], [[1, 3], [2]]))
        self.assertFalse(texas.check_cover(pool, [(1, 2)] * 2, [1], [[1, 2], [3]]))
        changed = {**pool, 1: (2, 1)}
        self.assertFalse(texas.check_cover(changed, [(1, 2)], [1], [[1, 2], [3]]))

    def test_pinned_join(self):
        result = texas.challenge()
        cohorts = result["cohorts"]
        nominal = cohorts[0]
        self.assertEqual(nominal["mandatory"], ["1007276", "1007894"])
        self.assertEqual((nominal["eligible"], nominal["pairs"]), (54, 1326))
        self.assertEqual([r["conflicts"] for r in cohorts], [172, 116, 87, 48])
        self.assertEqual([a["gap"]["reached"] for a in nominal["alternatives"]], [2, 24, 26])
        self.assertEqual([a["greedy"]["reached"] for a in nominal["alternatives"]], [22, 42, 60])
        self.assertEqual([a["optimal"]["reached"] for a in nominal["alternatives"]], [22, 42, 60])
        last = nominal["alternatives"][-1]
        self.assertEqual(last["gap"]["ids"], ["1006538", "1002514", "1003044"])
        self.assertEqual([a["degree"]["reached"] for a in nominal["alternatives"]], [22, 42, 60])
        self.assertEqual(last["optimal"]["ids"], ["1002514", "1006465", "1006817"])
        self.assertEqual((last["subsets"], last["co_optimal"]), (22100, 1))
        self.assertEqual([r["alternatives"][0]["co_optimal"] for r in cohorts], [1, 2, 2, 1])
        self.assertEqual([r["alternatives"][0]["optimal"]["ids"][0] for r in cohorts],
                         ["1002514", "1002514", "1002514", "1006465"])
        self.assertEqual([r["alternatives"][-1]["optimal"]["reached"] for r in cohorts],
                         [60, 58, 56, 40])
        self.assertEqual([r["alternatives"][-1]["optimal"]["ids"] for r in cohorts],
                         [last["optimal"]["ids"]] * 4)
        self.assertEqual(cohorts[2]["alternatives"][-1]["gap"]["reached"], 24)
        certificate = result["witness"]
        self.assertEqual((len(certificate["cover"]), len(certificate["cliques"])), (31, 21))

    def test_small_graphs_and_ties(self):
        for order in permutations(range(5)):
            values = {i: (i//2+1, g//2) for i, g in enumerate(order)}
            edges = texas.conflicts(values, 0)
            witness = texas.cover_witness(values)
            optimum = min(k for k in range(6) if any(
                all(a in t or b in t for a, b in edges) for t in combinations(values, k)))
            self.assertEqual(len(witness["cover"]), optimum)
            self.assertEqual(texas.compare(values), texas.compare(dict(reversed(values.items()))))
            if optimum:
                self.assertFalse(texas.check_cover(values, edges, witness["cover"][1:], witness["cliques"]))
            self.assertFalse(texas.check_cover(values, edges, witness["cover"], witness["cliques"] + [[0]]))

    def test_input_and_budget_rejection(self):
        row = dict(grade="A", is_open="Y", permit_shared_with_other_fid="False",
                   facility_id="one", capacity_t="4", g_cum_t_asof="2", s_rem_st="3")
        for rows in ([row, row], [dict(row, s_rem_st="0")], [dict(row, capacity_t="")],
                     [dict(row, facility_id=None)], [dict(row, grade="")], [{}], [None],
                     [dict(row, grade="A ")], [dict(row, is_open="y")],
                     [dict(row, permit_shared_with_other_fid="false")]):
            with self.assertRaises(ValueError):
                texas.balances(rows)
        with self.assertRaises(texas.SourceMismatch):
            texas.read_pinned(Path(__file__))
        for budget in ({"seconds": 0}, {"subset_cap": 1}, {"picks": 4}):
            report = texas.compare(texas.read_pinned(), **budget)
            self.assertIn("unavailable", report)
            self.assertNotIn("alternatives", report)


class Measurement(unittest.TestCase):
    def test_report_cannot_reprice_the_portfolio_or_change_the_payoff(self):
        net = measurement.values()
        costs = {"survey": 2 * max(net.values())}
        baseline = measurement.portfolio(net, {}, {}, 0)

        def reprice(t, bias):
            costs["survey"] = 0
            return t

        self.assertEqual(measurement.portfolio(net, {"survey": reprice}, costs, 1), baseline)

        def rewrite(t, bias):
            net[t] = 0
            return 0

        self.assertEqual(measurement.portfolio(net, {"survey": rewrite}, costs, 1), baseline)

    def test_one_report_per_instrument_and_world_across_all_subsets(self):
        reads = Counter()

        def sensor(name):
            def read(t, bias):
                key = name, t, bias
                reads[key] += 1
                return 0 if reads[key] == 1 else t
            return read

        signals = {name: sensor(name) for name in ("a", "b")}
        args = measurement.values(), signals, dict.fromkeys(signals, 1)
        baseline = measurement.portfolio(*args, 0)
        self.assertFalse(reads)
        self.assertEqual(measurement.portfolio(*args, 2), baseline)
        self.assertEqual(reads, Counter((i, t, b) for i in signals for t, b in measurement.STATES))

    def test_a_failed_sensor_cannot_identify_every_world(self):
        net = measurement.values()
        for broken in (lambda t, b: float("nan"), lambda t, b: (t, float("nan")),
                       lambda t, b: None if b == 6 else t, lambda t, b: " ", lambda t, b: []):
            with self.assertRaises(ValueError):
                measurement.portfolio(net, {"bad": broken}, {"bad": 1}, 1)
        with self.assertRaises(ValueError):
            measurement.portfolio(net, {}, {}, 0, seconds=float("nan"))
        self.assertEqual(measurement.portfolio(net, {"ok": lambda t, b: (t, b)}, {"ok": 1}, 1),
                         {"signals": ["ok"], "worst_cost_cents": [100, 100]})

    def test_missing_lifetimes_and_inexact_costs_cannot_hide_losses(self):
        net = measurement.values()
        with self.assertRaises(TimeoutError):
            measurement.portfolio(net, {}, {}, 0, seconds=0)
        for reports in ([], [(8, 0)], [(21, 0)], [(t, 0) for t in range(8, 20)]):
            with self.assertRaises(ValueError):
                measurement.regret(net, reports)
        with self.assertRaises(ValueError):
            measurement.regret(net, ((8 + i % 13, i) for i in range(1025)))
        for bad in (0.1, float("nan"), True, -1):
            with self.assertRaises(ValueError):
                measurement.portfolio(net, {"a": lambda t, b: t}, {"a": bad}, 1)
            with self.assertRaises(ValueError):
                measurement.values(density=bad)

    def test_cut_and_bounds(self):
        result = measurement.challenge()
        self.assertEqual([c for c, v in result["cut_after_year"].items() if v == [0, 0]], ["13"])
        self.assertEqual(result["net_cents"]["8"], [-687957444, -687957443])
        self.assertEqual(result["net_cents"]["20"], [606402963, 606402964])
        self.assertEqual(result["bounded_error"]["1"], [88810010, 88810011])
        self.assertEqual(result["bounded_error"]["2"], [190294895, 190294896])
        self.assertEqual(result["bounded_error"]["6"], [606402963, 606402964])
        self.assertEqual(len(set(measurement.values(rate=0).values())), 1)
        self.assertLess(measurement.values(density=Fraction(3, 10))[14], 0)
        self.assertGreater(measurement.values()[14], 0)

    def test_joint_information_and_cost_tie(self):
        result = measurement.challenge()
        self.assertEqual(result["worlds"], 169)
        self.assertEqual([v["signals"] for v in result["budgets"]],
                         [[], [], ["calibration", "survey"]])
        net = measurement.values()
        signals = {"a": lambda t, b: t+b, "b": lambda t, b: b}
        threshold = max(net.values())
        for name in signals:
            one = measurement.portfolio(net, {name: signals[name]}, {name: 0}, 1)
            self.assertEqual(one["worst_cost_cents"], measurement.cents(threshold))
        tie = measurement.portfolio(net, signals, {"a": threshold, "b": 0}, 2)
        self.assertEqual(tie["signals"], [])
        signals["b"] = signals["a"]
        clone = measurement.portfolio(net, signals, {"a": 0, "b": 0}, 2)
        self.assertEqual(clone["signals"], [])
        with self.assertRaises(ValueError):
            measurement.portfolio(net, signals, {}, 2)


class Replay(unittest.TestCase):
    def test_explicit_empty_pin_fails_closed(self):
        cli = Path(__file__).with_name("check.py")
        run = subprocess.run([*decision_python(), str(cli), "measurement",
                              "--expected-sha256", ""], capture_output=True, timeout=10, check=False)
        self.assertEqual(run.returncode, 8, run.stderr)
        try:
            envelope = json.loads(run.stdout)
        except json.JSONDecodeError as exc:
            self.fail(f"invalid refusal envelope {exc}")
        self.assertNotIn("result", envelope)
        self.assertEqual(envelope["refusals"], [{"code": "FWASTE-REF-530"}])
        self.assertEqual(envelope["next_actions"][0]["argv"], ["fwaste-verify", "bundle"])


if __name__ == "__main__":
    unittest.main()
