"""Pressure on holding space and the difference between cancelling and replanning."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intake_book
import intake_shifts as shifts
import intake_timing as timing
from test_intake_shifts import BASIC, G, H, toy


class ClosureTests(unittest.TestCase):
    def test_preserve_all_unaffected_appointments_and_recalculate_age(self):
        z = toy(100_003, 110_005, metres=10_000, second=15_023)
        for hold in (0, 2):
            args = {"trucks": 8, "hold": hold, "week": 7}
            baseline = shifts.schedule(z, day=3, **args)
            original = baseline["detail"]["trips"]

            def lost(t, baseline=baseline):
                return baseline["lanes"][t["lane"]]["receiver"] == G

            denied = list(filter(lost, original))
            self.assertGreater(len(denied), 0)
            for d in (2, 3, 4, 7):
                planned = shifts.schedule(z, day=d, **args)
                actual = shifts.schedule(z, day=d, closed=G, lost_day=3, response="cancel", **args)
                released = actual["summary"]["cancelled_kg"]
                self.assertEqual(released, sum(t["kg"] for t in denied))
                self.assertEqual(actual["detail"]["cancelled"], denied if d == 3 else [])
                self.assertEqual(actual["summary"]["delivered_kg"] + released, planned["summary"]["delivered_kg"])

                def identity(trips):
                    return [{k: v for k, v in t.items() if k != "since"} for t in trips]

                kept = [t for t in planned["detail"]["trips"] if d != 3 or not lost(t)]
                self.assertEqual(identity(actual["detail"]["trips"]), identity(kept))
                if d == 4:
                    self.assertTrue(any(t["since"] == 3 for t in actual["detail"]["trips"] if lost(t)))

    def test_date_sweep_equals_complete_replay(self):
        plan = toy(252_000, 81_355, metres=88, second=7600)
        for gate in (G, H):
            opts = {"week": 5, "weekday": "Sat", "trucks": 4, "bays": 1}
            result = timing.compare(plan, gate, **opts)
            self.assertEqual(result["open_days"], [3, 4, 5, 6, 7])
            for rule, record in result["strategies"].items():
                base = shifts.schedule(plan, strategy=rule, **opts)
                self.assertEqual(record["open_kg"], base["summary"]["delivered_kg"])
                self.assertEqual([row["day"] for row in record["rows"]], result["open_days"])
                for row in record["rows"]:
                    for response in ("cancel", "rebook"):
                        alt = shifts.schedule(
                            plan, strategy=rule, response=response, closed=gate, lost_day=row["day"], **opts
                        )
                        self.assertEqual(alt["summary"]["delivered_kg"], row[response + "_kg"])
                        for i in (0, 1):
                            qty = sum(r["delivered_kg"] for r in alt["lanes"] if r["origin"] == i)
                            self.assertEqual(qty, row[response + "_by_origin_kg"][i])
                        if response == "cancel":
                            self.assertEqual(alt["summary"]["cancelled_trips"], row["cancelled_trips"])

    def test_date_comparison_may_rejoin_before_the_end(self):
        report = timing.compare(toy(12000), G, **BASIC)
        for row in report["strategies"].values():
            self.assertEqual(row["rebook_better"], 6)
            self.assertEqual(row["cancel_better"], 0)
            self.assertEqual([r["rejoined"] for r in row["rows"]], [2, 3, 4, 5, 6, 7, None])
            self.assertEqual([r["lost_kg"] for r in row["rows"]], [0] * 6 + [12_000])

    def test_no_work_no_spurious_gate_and_no_implicit_closure(self):
        for gate in [G, H, None]:
            with self.assertRaises(ValueError):
                timing.compare(toy(excluded=[G]), gate)
        with self.assertRaises(ValueError):
            timing.compare(toy(), G, strategy="far")
        for opts in ({"response": "cancel"}, {"response": "optimistic", "closed": G, "lost_day": 2}):
            with self.assertRaises(ValueError):
                shifts.schedule(toy(), **opts)

    def test_pressure_at_open_and_maximum_age_are_separate(self):
        book = shifts.schedule(toy(), **dict(BASIC, weekday="Fri", week=5))
        hold = book["holding"][0]
        self.assertEqual(hold["peak"]["day"], 4)
        self.assertEqual(hold["peak"]["before_kg"], 36_000)
        self.assertEqual(hold["peak"]["after_kg"], 0)
        self.assertEqual(hold["kg_nights"], 12_000 + 24_000)
        self.assertEqual([r["oldest_day"] for r in hold["days"]], [None, 2, 2, None, None, None, None])
        self.assertEqual(hold["limits"][0], {"days": 1, "kg": 12_000, "first_over": 3, "days_over": 2})
        self.assertIsNone(hold["limits"][1]["first_over"])
        self.assertEqual(hold["peak_with_unassigned"], hold["peak"])

    def test_first_released_kg_can_be_late(self):
        fixed = {"demand_kg": [21, 0], "quota_kg": [2, 0]}
        report = intake_book.holding(
            [{"assigned_kg": 2, "origin": 0}], 7, fixed, 1, [[0], [0], [0], [0], [1], [1], [1]]
        )[0]
        self.assertEqual([r["oldest_day"] for r in report["days"]], [None, None, None, 4, None, None, 7])
        self.assertEqual(report["peak"]["before_kg"], 1)
        self.assertEqual(report["peak"]["day"], 4)
        self.assertEqual(report["peak_with_unassigned"]["combined_before_kg"], 20)
        self.assertEqual(report["days"][-1]["unassigned_to_date_kg"], 19)
        self.assertEqual(report["kg_nights"], 1)

    def test_unassigned_never_takes_space_in_the_delivery_queue(self):
        hold = shifts.schedule(toy(excluded=[G]))["holding"][0]
        self.assertEqual(hold["peak"]["before_kg"], 0)
        self.assertEqual(hold["kg_nights"], 0)
        self.assertEqual(hold["peak_with_unassigned"]["combined_before_kg"], 84_000)
        self.assertTrue(all(v["days_over"] == 0 for v in hold["limits"]))
