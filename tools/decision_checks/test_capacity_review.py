"""Private state review. No SWIS archive or user queue required in the unit lane."""

import sys
import unittest
from copy import deepcopy
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import capacity_data
import capacity_review as review
import intake
import texas


class StateReview(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw = texas.SOURCE.read_bytes()
        cls.values = texas.pinned_balances(cls.raw)
        cls.report, cls.pool = review.review(cls.raw, cls.values)
        cls.data = {"texas": cls.report}

    def test_exact_crossing_and_strict_touch(self):
        edge = review.pair("b", "a", {"a": (9, 30), "b": (11, 2)})
        self.assertEqual((edge["higher_federal"], edge["limiting"], edge["ends_at_pct"]), ("a", "state", "10"))
        self.assertEqual(edge["leads_st"], {"0": [[2, 2], [28, 28]], "5": [[1, 1], [26, 27]]})
        self.assertEqual(review.pair("a", "b", {"a": (9, 11), "b": (11, 9)})["limiting"], "both")
        for b in ((9, 3), (8, 1), (10, -2)):
            with self.assertRaises(ValueError):
                review.pair("a", "b", {"a": (9, 11), "b": b})

    def test_fixed_coverage_and_overlap(self):
        ids = ["1002514", "1006465", "1006817"]
        checked = review.evaluate(self.data, ids)["tests"]
        other = review.evaluate(self.data, ids[::-1])["tests"]
        self.assertEqual([x["reached"] for x in checked], [60, 58, 56, 40])
        self.assertEqual(checked[0]["marginal"], [22, 20, 18])
        self.assertNotEqual(checked[0]["marginal"], other[0]["marginal"][::-1])
        for a, b in zip(checked, other, strict=True):
            self.assertEqual(a["reached"], b["reached"])
            self.assertEqual(a["behind"], 0)
            self.assertEqual(a["untouched"] + a["reached"], a["conflicts"])
        self.assertEqual(checked[0]["overlap"], 1)
        self.assertEqual(review.evaluate(self.data, ["1002514"])["tests"][3]["behind"], 3)
        for invalid in ([], ["1007894"], [False], ["1002514", "1002514"], ["1001000"], [*ids, "1000090"]):
            with self.assertRaises(ValueError):
                review.evaluate(self.data, invalid)

    def test_all_172_pair_margins_and_limiting_widths(self):
        for edge in self.report["edges"]:
            i, j = edge["higher_state"], edge["higher_federal"]
            a, b = self.pool[i]
            c, d = self.pool[j]
            threshold = Fraction(edge["ends_at_pct"])
            self.assertEqual(threshold, 100 * min((a - c) / (a + c), (d - b) / (d + b)))
            self.assertEqual(texas.conflicts({i: (a, b), j: (c, d)}, threshold), [])
            for width in review.WIDTHS:
                self.assertEqual(str(width) in edge["leads_st"], width < threshold)
                if width < threshold:
                    state, fed = edge["leads_st"][str(width)]
                    for bounds, high, low in ((state, a, c), (fed, d, b)):
                        exact = high - low - width * (high + low) / 100
                        self.assertGreater(exact, 0)
                        self.assertLessEqual(bounds[0], exact)
                        self.assertGreaterEqual(bounds[1], exact)

    def test_rate_changes_one_endpoint_and_never_the_source(self):
        key = "1002514"
        original = self.pool.copy()
        for rate in review.RATES:
            result = review.rate_experiment(self.pool, key, 10827777, rate)
            altered = {**self.pool, key: (Fraction(10827777 * rate, 2000), self.pool[key][1])}
            for w, changes in result["changes"].items():
                others = {
                    partner
                    for pair in texas.conflicts(altered, int(w))
                    if key in pair
                    for partner in pair
                    if partner != key
                }
                self.assertEqual(sorted(others), sorted(changes["gained"] + changes["retained"]))
        self.assertEqual(self.pool, original)
        self.assertEqual(len(review.rate_experiment(self.pool, key, 10827777, 1200)["changes"]["0"]["lost"]), 16)
        for bad in (70, -100, True, 1200.0):
            with self.assertRaises(ValueError):
                review.rate_experiment(self.pool, key, 10827777, bad)

    def test_report_only_exists_on_exact_replay(self):
        with self.assertRaises(TimeoutError):
            review.review(self.raw, self.values, 0)
        with self.assertRaises(texas.SourceMismatch):
            review.review(self.raw + b" ", self.values)
        with self.assertRaises(ValueError):
            review.review(self.raw, dict(self.values, **{"1002514": (100, -1)}))

    def test_edition_parent_and_claim_checks(self):
        us = dict(
            format=intake.FORMAT, pins={"national": "b", "airspace": "c"}, known_from="now", **intake.CLAIMS
        )
        state = dict(format=review.FORMAT, intake_pin=capacity_data.pin(us), known_from="now", **review.CLAIMS)
        records = {"intake": us, "capacity": state}
        views = dict(
            national={"pin": "b"},
            airspace={"pin": "c"},
            **{name: {"pin": capacity_data.pin(value), "known_from": "now"} for name, value in records.items()},
        )
        capacity_data.validate(records, views)
        for study, name, bad in (
            ("intake", "export_authorized", 0),
            ("capacity", "intake_pin", "bad"),
            ("capacity", "ranking_changed", True),
            ("intake", "format", "bad"),
            ("capacity", "known_from", "later"),
        ):
            changed, metadata = deepcopy(records), deepcopy(views)
            changed[study][name] = bad
            metadata[study]["pin"] = capacity_data.pin(changed[study])
            if study == "intake":
                changed["capacity"]["intake_pin"] = metadata["intake"]["pin"]
                metadata["capacity"]["pin"] = capacity_data.pin(changed["capacity"])
            with self.assertRaises(ValueError):
                capacity_data.validate(changed, metadata)
