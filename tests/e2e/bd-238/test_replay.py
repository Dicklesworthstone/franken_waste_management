"""BD-238 tests for the oracle inputs and rejection of a damaged native transcript."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replay


class ProbeSet(unittest.TestCase):
    def test_unprofiled_needs_one_consistent_review_and_no_admission(self):
        good = dict(exit=3, next_actions=[replay.REVIEW], refusals=[dict(next=replay.REVIEW)],
                    receipts=[], plan_digest=None)
        self.assertEqual(replay.native_expectation(good), dict(good, as_of=replay.CUT))
        absent = dict(kind="cmd", argv=["fwaste", "accept", "screen", "--profile"], why="approval")
        for change in (dict(next_actions=[absent]), dict(refusals=[dict(next=absent)]),
                       dict(next_actions=[replay.REVIEW, absent]), dict(plan_digest="admit"),
                       dict(receipts=["issued"]), dict(next_actions=[dict(replay.REVIEW, why="proceed")])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                replay.native_expectation(dict(good, **change))

    def test_every_counter_and_predecessor_is_exercised(self):
        data = list(replay.cases())
        self.assertEqual(len(data), len({name for name, _, _ in data}))
        self.assertEqual(len(data), 37)
        by_case = {name: profile for name, profile, status in data if not status}
        for name, profile in by_case.items():
            if name in {"e124", "restored"}:
                continue
            family = name.split("-")[0]
            # Reconstruct the boundaries from payoff columns rather than the
            # roots that generated the replay input.
            result, q, _, life, _, high, pv_tons = replay.e124.valuation(replay.canonical(profile))
            possible = replay.e124.price_bounds(q, high[life[-1]], pv_tons)
            for boundary in (result["first_nonnegative_price_cents_per_st"],
                             result["first_strictly_positive_price_cents_per_st"],
                             possible["first_nonnegative_price_cents_per_st"]):
                for price in (boundary-1, boundary):
                    if price > 0:
                        self.assertEqual(by_case[f"{family}-{price}"],
                                         dict(profile, price_per_st=replay.e124.money(price)))
        self.assertEqual(by_case["restored"], by_case["e124"])
        self.assertEqual([status for _, _, status in data[-3:]], [2, 3, 0])


class Transcript(unittest.TestCase):
    # These synthetic rows exercise only the log parser.
    def setUp(self):
        self.rows = [replay.record("cli", f"test-{i}", "test", 0, b"{}", {}, 5) for i in range(3)]
        self.lines = [replay.canonical(row).decode() for row in self.rows]

    def test_complete_rows_in_libtest_output(self):
        log = ["running 1 test", *self.lines, "test result: ok."]
        self.assertEqual(replay.match_native(log, self.rows), self.lines)

    def test_missing_extra_duplicate_reordered_or_truncated(self):
        a, b, c = self.lines
        for lines in ([b, c], [a, a, c], [a, c, b], [a, b, c, a],
                      [a, b[:-1], c], [a, b, c, '{"step":'], [a, '{"bead":"BD-238",' + b[1:], c]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                replay.match_native(lines, self.rows)

    def test_reject_each_changed_claim_even_on_exit_zero(self):
        for key, value in (("step", "other"), ("bead", "BD-239"), ("gate", "GATE-OTHER"),
                           ("run_id", "foreign"), ("exit_code", False), ("duration_ms", -1),
                           ("command", "true"), ("envelope_digest", "sha256:" + "0"*64),
                           ("refusal_codes", ["FWASTE-REF-808"]), ("next_actions", ["try again"])):
            lines = self.lines.copy()
            lines[1] = replay.canonical({**self.rows[1], key: value}).decode()
            with self.subTest(key=key), self.assertRaises(ValueError):
                replay.match_native(lines, self.rows)
