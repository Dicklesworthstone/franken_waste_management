"""Check the BD-230 insertion budget against explicit partial draw multisets."""

import sys
import unittest
from collections import Counter
from fractions import Fraction
from itertools import combinations_with_replacement
from math import comb, factorial, prod
from pathlib import Path
from time import monotonic

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap
import bootstrap_reference


def counted_layers(n, edges):
    """Enumerate the possible occupancies after each label is introduced.

    Canonical labels place the hub before its leaves or matched endpoints
    together. Grouping only the completed strings would miss budget failures.
    """
    sizes = []
    hist = Counter()
    for labels in range(1, n + 1):
        unclosed = {a for a, b in edges if a < labels <= b}
        states = set()
        for used in range(n + 1):
            for sample in combinations_with_replacement(range(labels), used):
                counts = Counter(sample)
                duplicates = sum(comb(c, 2) for c in counts.values())
                wrong = sum(counts[i] * counts[j] for i, j in edges)
                copies = sum(counts[i] for i in unclosed)
                states.add((used, duplicates, wrong, copies))
                if used == labels == n:
                    hist[comb(n, 2) - duplicates, wrong] += factorial(n) // prod(map(factorial, counts.values()))
        sizes.append(len(states))
    return sizes, hist


class InsertionLimits(unittest.TestCase):
    def test_grouping_endpoint_copies_preserves_every_partial_layer(self):
        # Unfused insertions carry each first endpoint explicitly. Their
        # largest layer can be wider than the completed histogram.
        separated = ["open", "leaf"] * 4
        budget = 25_000
        opened = bootstrap._insert(20, separated[:-1], budget, monotonic() + 5)
        full = bootstrap._insert(20, separated, budget, monotonic() + 5)
        self.assertGreater(len(opened), len(full))
        together = bootstrap._insert(20, ["pair"] * 4, len(opened), monotonic() + 5)
        self.assertEqual(together, full)
        with self.assertRaisesRegex(TimeoutError, "state budget"):
            bootstrap._insert(20, ["pair"] * 4, len(opened) - 1, monotonic() + 5)
        for labels, layer in ((7, opened), (8, together)):
            totals = Counter()
            for (size, _, _, _), ways in layer.items():
                self.assertGreater(ways, 0)
                totals[size] += ways
            self.assertEqual(totals, {size: labels**size for size in range(21)})

    def test_independent_occupancies_include_zero_and_repeated_counts(self):
        for labels in range(6):
            observed = Counter()
            for size, square, ways in bootstrap_reference.occupancies(7, labels):
                observed[size, square] += ways
            expected = Counter()
            for size in range(8):
                for draw in combinations_with_replacement(range(labels), size):
                    counts = Counter(draw).values()
                    expected[size, sum(c*c for c in counts)] += factorial(size) // prod(map(factorial, counts))
            self.assertEqual(observed, expected)

    def test_each_market_pair_has_the_same_expected_number_of_draws(self):
        for n in (8, 11, 16, 20):
            for shape in ("matching", "star"):
                edges = ([(2*i, 2*i + 1) for i in range(4)] if shape == "matching"
                         else [(0, i) for i in range(1, 5)])
                hist = bootstrap.distribution(n, edges)
                bootstrap_reference.check(hist, n, shape, 4, deadline=monotonic() + 5)
                scale = comb(n, 2) * n**(n-2)
                self.assertEqual(sum(d * m for (d, _), m in hist.items()), scale * n * (n-1))
                self.assertEqual(sum(w * m for (_, w), m in hist.items()), scale * 2 * len(edges))
                self.assertEqual(hist[0, 0], n)

    def test_even_an_extra_zero_bin_is_a_different_histogram(self):
        law = bootstrap.distribution(4, {(0, 1), (2, 3)})
        law[0, 1] = 0
        with self.assertRaisesRegex(ArithmeticError, "bin.*0, 1"):
            bootstrap_reference.check(law, 4, "matching", 2, deadline=monotonic() + 5)

    def test_first_exact_quantile_and_strict_tail_use_all_denominators(self):
        for n, k in ((2, 0), (2, 1), (7, 3), (20, 4)):
            ranks = [i ^ 1 if i < 2*k else i for i in range(n)]
            result = bootstrap.exact_tail([i + 1 for i in ranks])
            hist = bootstrap_reference.histogram(n, "matching", k, deadline=monotonic() + 5)
            rates = [(Fraction(w, d) if d else Fraction(), mass) for (d, w), mass in hist.items()]
            quantile = Fraction(result["q95"])
            below = sum(mass for rate, mass in rates if rate < quantile)
            through = sum(mass for rate, mass in rates if rate <= quantile)
            self.assertLess(20 * below, 19 * n**n)
            self.assertGreaterEqual(20 * through, 19 * n**n)
            above = sum(mass for rate, mass in rates if rate > Fraction(1, 20))
            self.assertEqual(result["above_five_percent"], str(above))

    def test_twenty_slot_insertions_keep_every_shorter_draw_and_endpoint(self):
        # Two IDs, one still open. A string with c copies of the open ID
        # has exactly C(used, c) orders, even if all slots are the same ID.
        layer = bootstrap._insert(20, ["single", "open"], 231, monotonic() + 5)
        self.assertEqual(len(layer), 231)
        for used in range(21):
            for c in range(used + 1):
                duplicates = comb(used - c, 2) + comb(c, 2)
                self.assertEqual(layer[used, duplicates, 0, c], comb(used, c))
        with self.assertRaisesRegex(TimeoutError, "state budget"):
            bootstrap._insert(20, ["single", "open"], 230, monotonic() + 5)

    def test_four_matching_edges_with_equal_pairs_and_free_slots(self):
        # A ninth symbol stands for an unassigned slot. Enumerate labeled
        # counts directly, including four equal (1,1) and four (0,0) pairs.
        expected = Counter()
        for word in combinations_with_replacement(range(9), 8):
            counts = Counter(word)
            free = counts[8]
            square = sum(counts[i]**2 for i in range(8))
            wrong = sum(counts[i] * counts[i + 1] for i in range(0, 8, 2))
            expected[free, square, wrong] += factorial(8) // prod(factorial(c) for c in counts.values())
        actual = Counter()
        for free, square, wrong, ways in bootstrap_reference.matching_slots(8, 4):
            actual[free, square, wrong] += ways
        self.assertEqual(sum(expected.values()), 9**8)
        self.assertEqual(actual, expected)
        self.assertEqual(actual[0, 8, 4], factorial(8))
        self.assertEqual(actual[8, 0, 0], 1)

    def test_last_partial_layer_and_open_endpoint_count_toward_the_cap(self):
        for n in range(2, 8):
            shapes = [[(i, i + 1) for i in range(0, 2 * k, 2)] for k in range(n // 2 + 1)]
            shapes += [[(0, i) for i in range(1, k + 1)] for k in range(2, n)]
            for edges in shapes:
                with self.subTest(n=n, edges=edges):
                    sizes, expected = counted_layers(n, edges)
                    cap = max(sizes)
                    self.assertEqual(sum(expected.values()), n**n)
                    self.assertEqual(bootstrap.distribution(n, edges, max_states=cap), expected)
                    with self.assertRaisesRegex(TimeoutError, "state budget"):
                        bootstrap.distribution(n, edges, max_states=cap - 1)

    def test_isolated_ids_need_not_be_last_in_the_input(self):
        for edges, relabeled in (
            ([(0, 1), (0, 2), (0, 3)], [(3, 5), (5, 6), (1, 5)]),
            ([(0, 1), (2, 3)], [(1, 5), (0, 6)]),
        ):
            sizes, expected = counted_layers(7, edges)
            got = bootstrap.distribution(7, reversed(relabeled), max_states=max(sizes))
            self.assertEqual(got, expected)
            self.assertEqual(list(got.items()), list(bootstrap.distribution(7, edges).items()))

    def test_request_cannot_raise_the_absolute_limit(self):
        # The fifth matched pair needs more than 25,000 open-endpoint states.
        edges = [(2 * i, 2 * i + 1) for i in range(5)]
        with self.assertRaisesRegex(TimeoutError, "state budget"):
            bootstrap.distribution(20, edges, max_states=1_000_000)
        with self.assertRaisesRegex(TimeoutError, "time budget"):
            bootstrap.distribution(20, [(0, 1), (0, 2)], seconds=0)
