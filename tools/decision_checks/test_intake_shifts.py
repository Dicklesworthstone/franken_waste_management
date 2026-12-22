"""Independent clocks, finite capacity bounds and adversarial day books. All quantities are synthetic."""

import itertools
import sys
import unittest
from copy import deepcopy
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intake_book
import intake_fleets
import intake_flow
import intake_shifts as shifts

A, B, G, H = "1000001", "1000002", "1000003", "1000004"
BASIC = {"payload_t": 12, "trucks": 1, "loaders": 1, "bays": 1, "hours": 8, "week": 7}


def toy(q=12_000, other=None, metres=0, second=None, **opts):
    def site(rate):
        return {"annual_t": str(Fraction(rate * 365, 1000)), "balance_t": "3000000", "peak_t": "2000000"}

    sites = {A: site(q), G: site(5_000_000 if second is None else q // 2)}
    ids = [A]
    if other:
        ids.append(B)
        sites[B] = site(other)
    neighbors = {k: [[metres, G]] for k in ids}
    if second is not None:
        sites[H] = site(5_000_000)
        for k in ids:
            neighbors[k] = sorted(neighbors[k] + [[second, H]])
    return intake_flow.compare(
        {"sites": sites, "neighbors": neighbors}, ids, days=7, surge=100, mode="pace", radius=150, **opts
    )


class TruckTests(unittest.TestCase):
    def test_full_trip_ledger_keeps_the_selected_day(self):
        plan = toy(15000, 41000, second=222)
        args = {"closed": H, "lost_day": 2, "response": "cancel", "trucks": 4, "hold": 2}
        archive = shifts.schedule(plan, ledger=True, day=2, **args)
        self.assertEqual(archive["detail"], archive["ledger"][1])
        for i, row in enumerate(archive["ledger"], 1):
            small = shifts.schedule(plan, day=i, **args)
            self.assertNotIn("ledger", small)
            self.assertEqual(row, small["detail"])
        self.assertEqual(len(archive["ledger"]), 7)
        with self.assertRaises(ValueError):
            shifts.schedule(plan, ledger="yes")

    def test_exact_last_return_and_overflow(self):
        book = shifts.schedule(toy(192_001), **BASIC)
        jobs = book["detail"]["trips"]
        self.assertEqual([r["start"] for r in jobs], list(range(0, 480, 30)))
        self.assertEqual([r["return"] for r in jobs], list(range(30, 481, 30)))
        self.assertEqual(book["summary"]["delivered_kg"], 192_000 * 7)
        self.assertEqual(book["summary"]["pending_kg"], 7)
        self.assertEqual(book["bounds"]["origins"][0]["at_least_trucks"], 2)
        self.assertEqual(book["bounds"]["receivers"][G]["slots_per_bay"], 31 * 7)
        self.assertEqual(book["summary"]["unavoidable_kg"], 7)
        self.assertEqual(book["summary"]["gate_wait_min"], 0)

    def test_calendar_backlog_carries_while_truck_returns_daily(self):
        opts = dict(BASIC, week=5, weekday="Fri")
        sun = shifts.schedule(toy(), day=3, **opts)
        mon = shifts.schedule(toy(), day=4, **opts)
        self.assertFalse(sun["shifts"][2]["open"])
        self.assertEqual(sun["detail"]["trips"], [])
        self.assertEqual([r["pending_kg"] for r in sun["shifts"]], [0, 12000, 24000, 0, 0, 0, 0])
        self.assertEqual([j["since"] for j in mon["detail"]["trips"]], [2, 3, 4])
        self.assertEqual(sun["summary"], mon["summary"])
        self.assertEqual(mon["summary"]["total_gap_kg"], 0)
        closed = shifts.schedule(toy(1), **dict(BASIC, week=5))
        self.assertEqual(closed["summary"]["unavoidable_kg"], 2)
        self.assertEqual(closed["summary"]["partial"], 5)
        self.assertEqual(closed["bounds"]["receivers"][G]["shared"]["after_day"], 5)

    def test_receiver_is_shared_and_booking_ties_rotate(self):
        plan = toy(12_000, 12_000)
        for d, i in [(1, 0), (2, 1)]:
            book = shifts.schedule(plan, day=d, **BASIC)
            first, second = book["detail"]["trips"]
            self.assertEqual(first["lane"], i)
            self.assertEqual((first["start"], second["start"]), (0, 0))
            self.assertEqual((first["unload"], second["unload"]), (15, 30))
            self.assertEqual(book["summary"]["gate_wait_min"], 105)
            self.assertEqual(book["summary"]["vehicle_min"], (30 + 45) * 7)
        free = shifts.schedule(plan, **dict(BASIC, bays=2))
        self.assertEqual([j["bay"] for j in free["detail"]["trips"]], [1, 2])
        self.assertEqual(free["summary"]["gate_wait_min"], 0)

    def test_closure_does_not_reassign_or_erase_work(self):
        case = toy(23_000, second=1000)
        closed = shifts.schedule(case, day=7, closed=G, lost_day=7, **BASIC)
        self.assertEqual(closed["shifts"][-1]["closed"], G)
        self.assertEqual([j["lane"] for j in closed["detail"]["trips"]], [1])
        self.assertEqual(closed["summary"]["unavoidable_kg"], 11_500)
        self.assertEqual(closed["summary"]["pending_kg"], 11_500)
        recovered = shifts.schedule(case, closed=G, lost_day=6, **BASIC)
        self.assertEqual(recovered["summary"]["pending_kg"], 0)
        self.assertEqual(recovered["summary"]["assigned_kg"], closed["summary"]["assigned_kg"])

    def test_unreachable_gate_and_absent_receivers(self):
        case = shifts.schedule(toy(metres=149_999), speed=35, detour=200, **BASIC)
        self.assertEqual(case["lanes"][0]["drive_min"], 515)
        self.assertEqual(case["bounds"]["upper_kg"], 0)
        self.assertIsNone(case["bounds"]["receivers"][G]["at_least_bays"])
        self.assertEqual(case["summary"]["unavoidable_kg"], 84_000)
        none = shifts.schedule(toy(excluded=[G]), trucks=4, hold=2)
        self.assertEqual(none["summary"]["allocation_gap_kg"], 84_000)
        self.assertEqual(none["summary"]["pending_kg"], 0)
        self.assertEqual(none["lanes"], [])
        self.assertEqual(none["withheld"], [G])
        for k in shifts.CLAIMS:
            self.assertIs(none[k], False)

    def test_road_and_clock_round_up_independently(self):
        book = shifts.schedule(toy(100, metres=1001), speed=75, **BASIC)
        self.assertEqual(book["lanes"][0]["one_way_m"], 1302)
        trip = book["detail"]["trips"][0]
        self.assertEqual([trip[k] for k in ("arrive", "unload", "return")], [17, 30, 47])
        self.assertEqual(book["summary"]["drive_m"], 2 * 1302 * 7)
        self.assertEqual(book["summary"]["gate_wait_min"], 13 * 7)

    def test_validation_rejects_unintended_cosmetic_or_silent_defaults(self):
        for opts in (
            {"trucks": True},
            {"load_min": 15.0},
            {"bogus": 1},
            {"weekday": 1},
            {"day": 8},
            {"day": True},
            {"hold": 16},
            {"hold": False},
            {"hold": 3},
            {"lost_day": 1},
            {"closed": G},
            {"closed": G, "lost_day": 7},
            {"closed": B, "lost_day": 3},
            {"closed": G, "lost_day": True},
        ):
            with self.subTest(opts=opts), self.assertRaises(ValueError):
                shifts.schedule(toy(), **opts)
        plan = toy()
        plan["allocation_kg"][G][0] -= 1
        with self.assertRaises(ValueError):
            shifts.schedule(plan)
        plan = toy()
        plan["kg_m"] = "1"
        with self.assertRaises(ValueError):
            shifts.schedule(plan)

    def test_audit_rejects_invented_appointments_even_with_matching_kg(self):
        book = shifts.schedule(toy(24_000, 12_000), **dict(BASIC, loaders=2, trucks=2))
        jobs = book["detail"]["trips"]

        def audit(entries, open_day=True, block=None, before=(0, 0), after=(24000, 12000)):
            return intake_book.audit(
                1, 7, open_day, block, book["settings"], book["lanes"], entries, before, list(after)
            )

        self.assertEqual(audit(jobs), book["shifts"][0])
        self.assertEqual([j["lane"] for j in jobs], [0, 0, 1])
        for field, value in {
            "return": 31,
            "arrive": 14,
            "unload": 16,
            "start": -1,
            "bay": 0,
            "loader": 0,
            "since": 0,
            "lane": -1,
            "truck": True,
            "kg": 12001,
            "extra": 1,
        }.items():
            altered = deepcopy(jobs)
            altered[0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                audit(altered)
        for change in [{"truck": 1}, {"loader": 1}, {"unload": 15, "return": 30}]:
            altered = deepcopy(jobs)
            altered[1].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                audit(altered)
        for opts in ({"block": G}, {"open_day": False}, {"before": (1, 0)}, {"after": (24000, 0)}):
            with self.assertRaises(ValueError):
                audit(jobs, **opts)
        changed = deepcopy(jobs)
        changed[2]["lane"] = 0
        changed[2].update(truck=1, loader=1, start=30, arrive=45, unload=45)
        changed[2]["return"] = 60
        with self.assertRaises(ValueError):
            audit(changed, after=(36000, 0))

    def test_future_reservations_cannot_consume_the_same_release_twice(self):
        lanes = [{"assigned_kg": 350_000, "origin": 0, "receiver": G, "drive_min": 0, "one_way_m": 0}]
        p = shifts.settings(**dict(BASIC, week=5, weekday="Fri"))
        baseline, free = shifts.commitments(7, [1, 4, 5, 6, 7], p, lanes, 1, None, None)
        self.assertEqual(baseline, [[50000], [50000], [50000], [200000], [250000], [300000], [350000]])
        self.assertEqual(free, [[0] * 7])
        # The remaining 18 t on Monday will be carried on Tuesday by the smaller fleet.
        lanes[0]["assigned_kg"] = 70_000 * 7
        baseline, free = shifts.commitments(7, [1, 4, 5, 6, 7], p, lanes, 1, None, None)
        self.assertEqual(baseline[3][0], 262_000)
        self.assertEqual(free, [[0] * 7])

    def test_protection_locks_truck_lane_mass_and_bay_on_every_day(self):
        case = toy(510_011, 304_013, metres=7003, second=34001)
        for strategy in shifts.CHOICES["strategy"]:
            opts = {
                "strategy": strategy,
                "loaders": 2,
                "unload_min": 25,
                "load_min": 10,
                "closed": H,
                "lost_day": 4,
            }
            added = 0
            for day in range(1, 8):
                small = shifts.schedule(case, day=day, trucks=2, **opts)
                larger = shifts.schedule(case, day=day, trucks=8, hold=2, **opts)

                def promises(book):
                    return [
                        {k: v for k, v in j.items() if k != "since"}
                        for j in book["detail"]["trips"]
                        if j["truck"] <= 2
                    ]

                self.assertEqual(promises(larger), promises(small))
                self.assertTrue(
                    all(
                        r["delivered_kg"] <= s["delivered_kg"]
                        for r, s in zip(small["lanes"], larger["lanes"], strict=True)
                    )
                )
                added += len(larger["detail"]["trips"]) - len(small["detail"]["trips"])
            self.assertGreater(added, 0)

    def test_upper_bounds_hold_across_calendars_and_priorities(self):
        for week, load, policy, route in itertools.product(
            [5, 7], [10, 40], intake_flow.POLICIES, shifts.CHOICES["strategy"]
        ):
            plan = toy(620_091, 110_005, metres=341, second=39_508, priority=policy)
            book = shifts.schedule(
                plan,
                trucks=8,
                hold=1,
                week=week,
                weekday="Sat",
                strategy=route,
                load_min=load,
                unload_min=25,
                closed=H,
                lost_day=5,
            )
            bounds = book["bounds"]
            for gate, cap in bounds["receivers"].items():
                self.assertLessEqual(
                    sum(r["delivered_kg"] for r in book["lanes"] if r["receiver"] == gate), cap["upper_kg"]
                )
            self.assertLessEqual(book["summary"]["delivered_kg"], bounds["upper_kg"])
            self.assertLessEqual(bounds["upper_kg"], min(bounds["fleet_kg"], bounds["gate_kg"]))
            self.assertEqual(
                book["summary"]["total_gap_kg"],
                book["summary"]["pending_kg"] + book["summary"]["allocation_gap_kg"],
            )

    def test_compare_origins_keeps_gains_and_losses_separate(self):
        def row(base, fresh, held):
            def scenario(values):
                delivered = sum(values)
                return {
                    "by_origin_kg": values,
                    "delivered_kg": delivered,
                    "total_gap_kg": 24 - delivered,
                    "pending_kg": 24 - delivered,
                    "unavoidable_kg": 0,
                }

            return {
                "origins": [A, B],
                "assigned_kg": 24,
                "demand_kg": 24,
                "loss_kg": intake_fleets.harm(scenario(base), scenario(fresh)),
                "base": scenario(base),
                "fresh": scenario(fresh),
                "protected": scenario(held),
            }

        rows = [row([7, 7], [13, 5], [8, 8]), row([8, 10], [10, 8], [12, 12])]
        stats = intake_fleets.summary(rows)["pairs"]
        self.assertEqual((stats["loses_service"], stats["loses_despite_gain"]), (2, 1))
        self.assertEqual((stats["protect_more"], stats["protect_less"]), (1, 1))
        self.assertEqual(stats["protected"]["all_displaced"], 1)
        self.assertEqual(stats["base"]["unsettled"], 2)
