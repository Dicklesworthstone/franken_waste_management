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
