"""Integer allocation witnesses and exhaustive small transportation comparisons."""

import itertools
import sys
import unittest
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intake_flow as flow


def receiver(a, b, n=1):
    return {"distance_m": [a, b], "accepted_kg": n}


def brute(demand, receivers):
    """Enumerate idle, first and second use of each kg. Keep the cheapest realization of every split."""
    solutions = {(0, 0): 0}
    for r in receivers.values():
        for _ in range(r["accepted_kg"]):
            for (a, b), cost in list(solutions.items()):
                for i, price in enumerate(r["distance_m"]):
                    if price is not None and (a, b)[i] < demand[i]:
                        key = (a + (i == 0), b + (i == 1))
                        solutions[key] = min(cost + price, solutions.get(key, cost + price))
    return solutions


class DiversionTests(unittest.TestCase):
    def test_all_two_plant_networks(self):
        prices = ((None, 2), (1, None), (9, 3), (0, 0), (3, 9))
        for first, second, third in itertools.product(prices, repeat=3):
            rows = {"a": receiver(*first), "b": receiver(*second, 2), "c": receiver(*third)}
            pools = [0, 0, 0]
            for row in rows.values():
                a, b = row["distance_m"]
                pools[0 if b is None else 1 if a is None else 2] += row["accepted_kg"]
            for demand in itertools.product(range(4), repeat=2):
                solutions = brute(demand, rows)
                maximum = max(map(sum, solutions))
                options = sorted(pair for pair in solutions if sum(pair) == maximum)
                nearest = min(options, key=lambda p: (abs(p[0] * sum(demand) - maximum * demand[0]), -p[0]))
                for policy, expected in zip(flow.POLICIES, [nearest, options[-1], options[0]], strict=True):
                    bounds = flow.bounds(demand, pools, policy)
                    self.assertEqual(bounds["moved_kg"], maximum)
                    self.assertEqual(bounds["first_range_kg"], [options[0][0], options[-1][0]])
                    self.assertEqual(bounds["quota_kg"], list(expected))
                    loads, steps = flow.allocate(expected, rows)
                    self.assertEqual(flow.certify(expected, rows, loads), solutions[expected])
                    self.assertEqual(sum(s["delta_m"] * s["kg"] for s in steps), solutions[expected])

    def test_shared_slot_requires_an_exchange(self):
        rows = {"close": receiver(10, 12), "far": receiver(11, None)}
        loads, steps = flow.allocate([1, 1], rows)
        self.assertEqual(loads, {"close": [0, 1], "far": [1, 0]})
        self.assertEqual(steps[1]["reassign_to"], "far")
        self.assertEqual(flow.certify([1, 1], rows, loads), 23)
        self.assertEqual(flow.allocate([1, 1], dict(reversed(rows.items()))), (loads, steps))

    def test_certificates_refuse_impossible_or_nonminimal_flow(self):
        rows = {"x": receiver(1, 8), "y": receiver(4, 6), "z": receiver(None, 2)}
        for loads in [
            {"x": [0, 1], "y": [1, 0], "z": [0, 0]},
            {"x": [1, 0], "y": [0, 1], "z": [0, 0]},
            {"x": [1, 1], "y": [0, 0], "z": [0, 0]},
            {"x": [0, 1], "y": [0, 0], "z": [1, 0]},
            {"x": [0, 1], "y": [0, 0]},
            {"x": [True, 0], "y": [0, 0], "z": [0, 1]},
        ]:
            with self.assertRaises(ValueError):
                flow.certify([1, 1], rows, loads)
        with self.assertRaises(ValueError):
            flow.allocate([10, 0], rows)

    def test_pace_stock_and_history_are_different(self):
        row = {"annual_t": "365", "balance_t": "366.0012", "peak_t": "383.25"}
        caps = flow.limits(row, 7, 25)
        self.assertEqual(caps, {"pace": 1750, "reserve": 1001, "peak": 350})
        self.assertEqual(flow.available(caps, "peak"), 350)
        caps = flow.limits(dict(row, peak_t=None, balance_t="-1"), 7, 25)
        self.assertIsNone(caps["peak"])
        self.assertEqual(flow.available(caps, "reserve"), 0)
        self.assertEqual(flow.available(caps, "pace"), 1750)
        self.assertIsNone(flow.limits(dict(row, balance_t=None), 7, 25)["reserve"])

    def test_joint_screen_excludes_both_origins_and_keeps_boundary(self):
        data = {
            "neighbors": {"1": [[0, "2"], [25000, "3"], [25001, "4"]], "2": [[0, "1"], [1, "3"]]},
            "sites": {k: {"annual_t": "365.00001", "balance_t": "1500", "peak_t": "1100"} for k in "1234"},
        }
        r = flow.compare(data, ["1", "2"], days=7, radius=25, surge=100)
        self.assertEqual(set(r["receivers"]), {"3"})
        self.assertEqual(r["tests"]["peak"]["quota_kg"], [3500, 3500])
        self.assertEqual(r["tests"]["pace"]["missed_kg"], 7002)
        self.assertEqual(r["tests"]["reserve"]["overcount_kg"], 7000)
        self.assertEqual(r["receivers"]["3"]["loss_if_removed_kg"], 7000)
        blocked = flow.compare(data, ["1", "2"], days=7, radius=25, surge=100, excluded=["3"])
        self.assertEqual(blocked["tests"]["peak"]["moved_kg"], 0)
        self.assertTrue(blocked["receivers"]["3"]["excluded"])
        self.assertEqual(blocked["allocation_kg"]["3"], [0, 0])
        for excluded in (["3", "3"], ["4"], ["1"], [3], "3"):
            with self.assertRaises(ValueError):
                flow.compare(data, ["1", "2"], radius=25, excluded=excluded)
        self.assertEqual(r["kg_m"], str(25001 * 3500))
        r = flow.compare(data, ["1"], radius=25, days=7)
        self.assertEqual(r["tests"]["reserve"]["demand_kg"], [7001, 0])
        self.assertEqual(set(r["receivers"]), {"2", "3"})
        for ids in (["1", "1"], ["4"], [], [1], ["1", "2", "3"]):
            with self.assertRaises(ValueError):
                flow.compare(data, ids)

    def test_invalid_settings(self):
        for changes in (
            {"days": 0},
            {"surge": True},
            {"mode": "other"},
            {"priority": None},
            {"days": 30.0},
            {"radius": 250},
            {"extra": 1},
            {"loss": Fraction(25)},
        ):
            with self.assertRaises(ValueError):
                flow.settings(**changes)
