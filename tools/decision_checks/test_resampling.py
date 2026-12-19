"""Count every sampled copy pair two ways on the row-order counterexample.

This is an offline reference. The production path must still win a native
benchmark before selecting any multiplicity optimization.
"""
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import combinations
import unittest


def schedule():
    mask = 2**64-1
    seed = 0x00F3000120261203
    for _ in range(200):
        sample = []
        for _ in range(20):
            seed = (seed + 0x9E3779B97F4A7C15) & mask
            x = ((seed ^ (seed >> 30)) * 0xBF58476D1CE4E5B9) & mask
            x = ((x ^ (x >> 27)) * 0x94D049BB133111EB) & mask
            sample.append((x ^ (x >> 31)) % 20)
        yield sample


def classify(a, b):
    (x, rank_x), (y, rank_y) = a, b
    if x is None or y is None or x == y or rank_x == rank_y:
        return None
    return (x < y) != (rank_x < rank_y)


def direct(rows, draw):
    den = determined = wrong = 0
    for i, j in combinations(draw, 2):
        if i != j:
            den += 1
            verdict = classify(rows[i], rows[j])
            if verdict is not None:
                determined += 1
                wrong += verdict
    return den, determined, wrong


def weighted(pairs, draw):
    copies = Counter(draw)
    den = (len(draw)**2 - sum(c*c for c in copies.values())) // 2
    determined = wrong = 0
    for i, j in combinations(sorted(copies), 2):
        verdict = pairs[i, j]
        if verdict is not None:
            weight = copies[i] * copies[j]
            determined += weight
            wrong += weight * verdict
    return den, determined, wrong


def cases(*, with_ids=False):
    def tag(rows):
        return [(f"mkt:{i:02}", row) for i, row in enumerate(rows, 1)] if with_ids else rows

    original = [(i ^ 1 if i < 8 else i, i) for i in range(20)]
    ties = [(i//10, i+5 if 5 <= i < 10 else i-5 if 10 <= i < 15 else i) for i in range(20)]
    missing = [(None if 1 <= i <= 5 else x, i) for x, i in original]
    equal = [(x, 0 if 3 <= i < 12 else i) for x, i in original]
    for name, rows in [("order", original), ("ties", ties), ("missing", missing), ("equal", equal),
                       ("empty", [(None, i) for i in range(20)])]:
        rows = tag(rows)
        for offset in range(20):
            yield name, offset, rows[-offset:] + rows[:-offset]
    original = tag(original)
    for i, j in combinations(range(20), 2):
        swapped = original.copy()
        swapped[i], swapped[j] = swapped[j], swapped[i]
        yield "swap", (i, j), swapped


class Resampling(unittest.TestCase):
    def test_canonical_draws_preserve_both_exact_bounds(self):
        # Direct counting sorts the observations. The weighted reader keeps
        # physical input order and looks up each draw by the frozen ID instead.
        roster = [f"mkt:{i:02}" for i in range(1, 21)]
        draws = list(schedule())
        self.assertEqual(sha256(bytes(i for draw in draws for i in draw)).hexdigest(),
                         "803454df96b1542216e538a1535179cf4ae95725d72686394745dfe51049fb2f")
        expected = {
            "order": (190, 4, Fraction(55, 58), Fraction(3, 58)),
            "ties": (100, 25, Fraction(19, 33), Fraction(2, 9)),
            "missing": (105, 1, Fraction(59, 62), Fraction(4, 181)),
            "equal": (145, 18, Fraction(99, 139), Fraction(36, 179)),
            "empty": (0, 0, Fraction(), Fraction()),
        }
        first = {}
        checks = 0
        for name, change, tagged in cases(with_ids=True):
            family = "order" if name == "swap" else name
            positions = {key: i for i, (key, _) in enumerate(tagged)}
            self.assertEqual(sorted(positions), roster)
            ordered = [row for _, row in sorted(tagged)]
            pairs = {(i, j): classify(tagged[i][1], tagged[j][1]) for i, j in combinations(range(20), 2)}
            point = direct(ordered, range(20))
            self.assertEqual(point, weighted(pairs, range(20)))
            self.assertEqual(point[0], 190)
            self.assertEqual(direct(ordered, [9]*20), (0, 0, 0))
            triples = []
            for index, draw in enumerate(draws):
                actual = weighted(pairs, [positions[roster[i]] for i in draw])
                self.assertEqual(actual, direct(ordered, draw), (name, change, index, draw))
                triples.append(actual)
                checks += 1
            self.assertEqual(triples, first.setdefault(family, triples), (name, change))
            agreement = sorted(Fraction(d - w, d) if d else Fraction() for _, d, w in triples)
            wrong = sorted(Fraction(w, n) if n else Fraction() for n, _, w in triples)
            self.assertEqual((*point[1:], agreement[9], wrong[190]), expected[family], (name, change))
        self.assertEqual(set(first), set(expected))
        self.assertEqual(checks, 58_000)

    def test_replicate_parity_and_order_witness(self):
        # Historical control: assigning draws to input positions used to
        # change the cap result even though the market evidence was identical.
        draws = list(schedule())
        checks = 0
        passing_rotations = passing_swaps = 0
        for family, change, rows in cases():
            pairs = {(i, j): classify(rows[i], rows[j]) for i, j in combinations(range(20), 2)}
            observed = []
            for index, draw in enumerate(draws):
                reference = direct(rows, draw)
                self.assertEqual(reference, weighted(pairs, draw), (family, change, index))
                checks += 1
                den, _, errors = reference
                observed.append(Fraction(errors, den) if den else Fraction())
            upper = sorted(observed)[190]
            if family == "order":
                if change in (0, 1):
                    self.assertEqual(upper, [Fraction(3, 58), Fraction(9, 182)][change])
                passing_rotations += upper <= Fraction(1, 20)
            if family == "swap":
                passing_swaps += upper <= Fraction(1, 20)
        self.assertEqual((checks, passing_rotations, passing_swaps), (58_000, 10, 19))
        self.assertEqual(weighted({}, [9]*20), (0, 0, 0))


if __name__ == "__main__":
    unittest.main()
