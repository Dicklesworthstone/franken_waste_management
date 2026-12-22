"""Small constructed systems with explicit answers, separate from the national historical-weather runs."""
import copy
import itertools
from pathlib import Path
import random
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch as study
import dispatch_book as book
import dispatch_fleet as fleet
import dispatch_review as review
import dispatch_timing as timing
import dispatch_years as compare
from storm import payload, weather


def group(points):
    return {k: dict(point=[x, 0.], status="complete", links=[]) for k, x in points.items()}


def example(rain=None, distances=(0, 8000, 12000), *, dedicated=False, **changes):
    p = fleet.settings(dict(dict(start=0, outage="none", moisture=24, trigger=0, outlet=0, sump=12, tank=55),
                            **changes))
    climates = [(v, None) for v in (rain if rain else [[0.]*4]*len(distances))]
    inputs = []
    for i, d in enumerate(distances):
        metres, minutes = fleet.drive(d, p)
        inputs.append(dict(id="hh:"+str(i), radial_m=d, drive_min=minutes, road_m=metres,
                           cell=dict(cell_m2=1000, upslope_m2=0)))
    results = fleet.season(inputs, climates, weather.COEFF, p, trace=True, dedicated=dedicated)
    return dict(settings=p, operation=results, inputs=inputs)


class Groups(unittest.TestCase):
    def test_bad_dispatch_arguments_point_to_controls_and_keep_the_coupled_law_refusal(self):
        for text in ('{"fleet":1,"fleet":2}', '{"fleet":NaN}', '[]', 'null', '{"fleet":true}', 'oops',
                     '{"start":364,"days":2}', '{"loads":3.14}', '{"fleet":5}', '{"trucks":3}'):
            with self.subTest(text=text), self.assertRaises(payload.Refusal) as failure:
                study.controls(text, "2025")
            exc = failure.exception
            self.assertEqual((exc.code, exc.status), (531, 8))
            self.assertNotIn("capture", exc.remedy)
            self.assertTrue("--settings" in exc.remedy or "start" in exc.remedy)
        self.assertEqual(study.controls('{"start":364,"days":2}', "2024"), dict(start=364, days=2))
        with self.assertRaises(payload.Refusal) as refusal:
            study.controls('{"recirculation":true}', "2025")
        self.assertEqual((refusal.exception.code, refusal.exception.status), (804, 3))

    def test_nearest_pair_must_be_mutually_separated_and_not_share_direct_links(self):
        rows = group(dict(a=0, b=.08, c=.09, d=-.1, e=-.11, f=.6))
        rows["b"]["links"] = rows["d"]["links"] = ["echo:shared"]
        rows["a"]["links"] = rows["e"]["links"] = ["echo:other"]
        g = study.grouping(rows)
        self.assertEqual(g["a"]["members"], ["a", "c", "d"])
        self.assertEqual(rows["a"]["neighbours"], 3)
        self.assertEqual(rows["f"]["status"], "no_pair")

    def test_order_is_independent_of_input_iteration_and_dateline(self):
        rows = group(dict(a=179.99, b=-179.9, c=179.88, d=179.75))
        a = study.grouping(copy.deepcopy(rows))
        b = study.grouping(dict(reversed(list(rows.items()))))
        self.assertEqual(a, b)
        self.assertEqual(a["a"]["members"], ["a", "b", "c"])
        self.assertLess(a["a"]["radial_m"][1], 13000)

    def test_bad_year_and_incomplete_terrain_cannot_be_neighbours(self):
        rows = group(dict(a=0, b=.1, c=.2, d=.3))
        rows["b"]["status"] = "missing_terrain"
        rows["c"]["status"] = "missing_rain"
        self.assertEqual(study.grouping(rows), {})
        stats = study.coverage(rows, {})
        self.assertEqual((stats["missing_terrain"], stats["missing_rain"], stats["no_pair"]), (1, 1, 2))

    def test_same_station_minimax_and_no_silent_fallback(self):
        row = dict(rain={"2024": [["A", 10], ["B", 25]], "2025": [["C", 15], ["B", 25]]})
        self.assertEqual(study.common_gauge(row), "B")
        row["rain"]["2025"] = [["A", 30], ["B", 25]]
        self.assertEqual(study.common_gauge(row), "B")
        row["rain"]["2025"] = [["C", 15]]
        self.assertIsNone(study.common_gauge(row))

    def test_ineligible_group_requires_reselection(self):
        with self.assertRaises(payload.Refusal) as caught:
            fleet.inputs(dict(groups={}), "hh:missing", "2025", fleet.DEFAULT)
        self.assertEqual(caught.exception.code, 253)

    def test_scope_and_integer_parameters_are_enforced(self):
        for changes in ([], dict(fleet=True), dict(speed=0), dict(tank=-1), dict(thermal=1), dict(shift=24),
                        dict(policy="prophet"), dict(gauge="fill"), dict(days=31), dict(loads=2.5),
                        dict(fleet=0), dict(trucks=2), dict(price=10), dict(outage="haul")):
            with self.subTest(changes=changes), self.assertRaises(payload.Refusal):
                fleet.settings(changes)
        with self.assertRaises(payload.Refusal) as caught:
            fleet.settings(dict(recirculation=1))
        self.assertEqual(caught.exception.code, 804)


class Clock(unittest.TestCase):
    def test_optimistic_service_ceiling_matches_an_explicit_fastest_route_clock(self):
        for shift, unload, speed, radius in itertools.product((8, 12, 14), (15, 30, 75, 90), (25, 50, 80),
                                                              (0, 11000, 60000)):
            p = fleet.settings(dict(shift=shift, unload=unload, speed=speed, fleet=3, bays=2, loads=13))
            t = fleet.drive(radius, p)[1]
            limit = book.ceiling(p, [dict(drive_min=t)])
            free, gate, trips, bays = 0, None, 0, 0
            for now in range(360, 360+60*shift, 60):
                done = now+t+30
                while done%60:
                    done += 1
                gate = gate or done+t
                if now >= free and done+t+unload <= 360+60*shift:
                    free = done+t+unload
                    trips += 1
            time = gate
            while time+unload <= 360+60*shift:
                time += unload
                bays += 1
            self.assertEqual((limit["first_gate"], limit["by_truck"], limit["by_bay"], limit["upper"]),
                             (gate, 3*trips, 2*bays, min(3*trips, 2*bays, 13)))

    def test_ninth_slot_and_seventh_slot_can_be_unreachable(self):
        points = [dict(drive_min=t) for t in (28, 6, 24)]
        for values in (dict(fleet=3, loads=9, unload=75), dict(loads=7)):
            p = fleet.settings(values)
            r = book.ceiling(p, points)
            self.assertEqual((r["upper"], r["first_gate"]), (p["loads"]-1, 426))
            self.assertEqual(book.ceiling(dict(p, interruption="yard"), points, True)["upper"], 0)
            self.assertEqual(book.ceiling(dict(p, interruption="truck"), points, True)["trucks"], p["fleet"]-1)

    def test_round_drive_up_and_pick_up_on_an_hour(self):
        p = fleet.settings({})
        self.assertEqual(fleet.drive(0, p), (5000, 6))
        self.assertEqual(fleet.drive(1, p), (5002, 7))
        self.assertEqual(fleet.drive(60000, p), (83000, 100))
        reason, slot = fleet.appointment(360, 31, [[]], p)
        self.assertIsNone(reason)
        self.assertEqual(slot, dict(depart=419, arrive=450, pickup=480, gate=511, bay=0, unload=511, finish=541))

    def test_gap_reuse_and_close_inclusive(self):
        p = fleet.settings({})
        self.assertEqual(fleet.appointment(360, 6, [[(456, 510)]], p)[1]["unload"], 426)
        self.assertEqual(fleet.appointment(360, 6, [[(455, 510)]], p)[1]["unload"], 510)
        self.assertEqual(fleet.appointment(960, 30, [[]], p)[1]["finish"], 1080)
        self.assertEqual(fleet.appointment(1020, 6, [[]], p), ("shift", None))
        self.assertEqual(fleet.appointment(960, 30, [[(1040, 1070)]], p), ("bay", None))

    def test_first_free_bay_against_exhaustive_minute_scan(self):
        rnd = random.Random(8192)
        for _ in range(140):
            now, duration, drive = rnd.randrange(6, 18)*60, rnd.randint(15, 90), rnd.randint(4, 141)
            p = fleet.settings(dict(unload=duration))
            calendars = [sorted((x, x+15) for x in rnd.sample(range(360, 1066, 15), 11)) for _ in range(2)]
            pickup = next(t for t in range(now, 1501, 60) if t-now >= drive+30)
            available = next(((minute, i) for minute in range(pickup+drive, 1081-duration)
                              for i, times in enumerate(calendars)
                              if not any(a < minute+duration and minute < b for a, b in times)), None)
            _, booking = fleet.appointment(now, drive, calendars, p)
            self.assertEqual(available, (booking["unload"], booking["bay"]) if booking is not None else None)

    def test_bay_and_truck_are_distinct_resources_and_limits_reset_daily(self):
        p = fleet.settings(dict(fleet=2, loads=2))
        pool = fleet.yard(p, False)
        a, b = (fleet.reserve(pool, p, 360, 6)[1] for _ in range(2))
        self.assertEqual((a["truck"], b["truck"], a["bay"], b["bay"]), (0, 1, 0, 0))
        self.assertEqual(a["finish"], b["unload"])
        self.assertEqual(fleet.reserve(pool, p, 480, 6)[0], "quota")
        self.assertIsNone(fleet.reserve(fleet.yard(p, False), p, 480, 6)[0])

    def test_policy_priorities_and_deterministic_ties(self):
        requests = [(55., 30, 41, "c"), (40., 20, 38, "b"), (33., 50, 3, "a")]
        for policy, expected in zip(fleet.POLICIES, "cba", strict=True):
            self.assertEqual(min(requests, key=lambda x: fleet.priority(policy, *x))[-1], expected)
        self.assertLess(fleet.priority("pressure", 25., 70, 8, "x"),
                        fleet.priority("pressure", 25.00001, 71, 8, "a"))

    def test_protected_slots_release_only_on_the_first_eligible_decision(self):
        for hours in range(8, 15):
            p = fleet.settings(dict(booking="reserve", shift=hours, loads=7))
            first = 6 + (2*hours+2)//3
            pool = dict(fleet.yard(p, False), used=5)
            self.assertEqual(fleet.reserve(pool, p, (first-1)*60, 6)[0], "protected")
            self.assertEqual(pool["used"], 5)
            self.assertIsNone(fleet.reserve(pool, p, first*60, 6)[0])

    def test_minimum_daily_limit_includes_protected_capacity(self):
        run = example(booking="reserve", fleet=3, loads=6)
        jobs = [j for j in run["operation"]["tickets"] if j["day"] == 0 and j["booked"] < 840]
        self.assertEqual(len(jobs), 4)
        # Four early jobs require a five-slot contract, since four would allow only three.
        self.assertEqual(book.check_day(jobs, 0, run["settings"], run["inputs"])["loads"][0], 5)
        with self.assertRaises(payload.Refusal):
            book.check_day(jobs, 0, dict(run["settings"], loads=4), run["inputs"])

    def test_dispatch_inputs_never_mix_old_local_slots_with_a_shared_fleet(self):
        gen = study.cell.sequence([1]*3, None, dict(cell_m2=1000, upslope_m2=0), weather.COEFF,
                                  study.cell.DEFAULT, appointments=range(6, 18))
        with self.assertRaises(payload.Refusal):
            next(gen)


class HourlyBalance(unittest.TestCase):
    def run_hourly(self, depths, **options):
        params = fleet.settings(dict(dict(start=0, moisture=0, outlet=0, trigger=100, pump=0,
                                          cover="active", sump=0), **options))
        sites = [dict(id="hh:a", cell=dict(cell_m2=1000, upslope_m2=4000), drive_min=10, road_m=8000)]
        logs = [[]]
        result = fleet.season(sites, [([24., 0., 0., 0.], [5.]*4)], weather.COEFF, params, trace=True,
                              hourly=depths, hour_logs=logs)
        book.check(dict(settings=params, operation=result, inputs=sites))
        return result, logs[0]

    def test_even_hours_match_daily_and_last_hour_cannot_drain_earlier(self):
        daily, baseline = self.run_hourly(None)
        hourly, flat = self.run_hourly([[1.]*24+[0.]*72])
        last, late = self.run_hourly([[0.]*23+[24.]+[0.]*72])
        self.assertEqual(daily, hourly)
        self.assertEqual(baseline, flat)
        self.assertEqual(len(late), 96)
        self.assertEqual(last["input"], daily["input"])
        self.assertEqual(last["input"], 120)
        self.assertAlmostEqual(last["input_kg"], daily["input_kg"])
        self.assertEqual(last["sites"][0]["first"], 23)
        self.assertTrue(all(h["inlet"] == 0 for h in late[:23]))
        self.assertGreater(late[23]["inlet"], 0)
        self.assertAlmostEqual(sum(h["deficit"] for h in late), last["deficit"])
        self.assertGreater(last["held"], daily["held"])

    def test_missing_misdated_or_mixed_weather_cannot_run(self):
        hourly = [[1.]*24+[0.]*72]
        for depths in ([], [None], [[0.]*95], [[0.]*24+[1.]*24+[0.]*48],
                       [[-1., 25.]+[0.]*94], [[float("nan")]+[0.]*95], [[True]*24+[0.]*72]):
            with self.subTest(days=depths), self.assertRaises(payload.Refusal):
                self.run_hourly(depths)
        for options in (dict(thermal=True), dict(start=-1)):
            with self.assertRaises(payload.Refusal):
                self.run_hourly(hourly, **options)


class Balance(unittest.TestCase):
    def test_first_booking_is_not_a_withdrawal_until_pickup(self):
        r = example(loads=1)
        ticket = r["operation"]["tickets"][0]
        self.assertEqual([ticket[k] for k in ("site", "booked", "pickup", "tank", "m3")], [0, 360, 420, 6., 7.])
        self.assertAlmostEqual(ticket["kg"], 7*.35)
        self.assertEqual(r["operation"]["sites"][0]["rows"][0]["tank"], 17.)
        self.assertEqual(book.check(r)["trips"], 4)

    def test_competing_requests_and_lost_service(self):
        none = example(interruption="yard", days=4)
        one = example(interruption="truck", days=4)
        self.assertEqual(none["operation"], one["operation"])
        o = one["operation"]
        self.assertEqual(o["trips"], 0)
        self.assertEqual(o["deficit"], 3*(96-55-12))
        self.assertAlmostEqual(o["uncontained_kg"], o["deficit"]*.35)
        self.assertEqual(o["delayed"]["closed"], 4*3*12)
        self.assertEqual(book.check(none)["bounds"]["fleet"]["required"], 0)
        restored = example(interruption="truck", days=2, fleet=2)
        self.assertGreater(restored["operation"]["trips"], 0)
        self.assertEqual(book.check(restored)["bounds"]["fleet"]["required"], 2)

    def test_shared_yard_cannot_multiply_one_daily_slot(self):
        pooled = example(loads=1, fleet=3)["operation"]
        own = example(loads=1, fleet=3, dedicated=True)["operation"]
        self.assertEqual((pooled["trips"], own["trips"]), (4, 12))
        self.assertGreater(pooled["deficit"], own["deficit"])
        self.assertEqual(pooled["eligible"], sum(pooled["waiting"])+pooled["trips"])

    def test_dispatch_cannot_know_later_rain_with_calendar_fixed(self):
        a = example([[1., 2., 3., 4.]]*3)
        b = example([[1., 2., 30., 88.]]*3)
        for name in ("tickets", "delays"):
            def early(r):
                return [j for j in r["operation"][name] if j["day"] < 2]
            self.assertEqual(early(a), early(b))
        self.assertNotEqual(a["operation"]["input"], b["operation"]["input"])

    def test_zero_storage_no_service_agrees_with_original_cell_and_carries_no_water(self):
        o = example(tank=0, sump=0)["operation"]
        self.assertEqual((o["trips"], o["deficit"], o["held"]), (0, 288., 0.))
        p = study.cell.options(dict(start=0, tank=0, sump=0, trucks=0, moisture=24, outage="none", outlet=0))
        r = study.cell.solve([0.]*4, None, dict(cell_m2=1000, upslope_m2=0), weather.COEFF, p, detail=True)
        self.assertEqual(o["sites"], [r]*3)

    def test_individual_and_shared_mass_balance_through_concurrent_outages(self):
        rnd = random.Random(400)
        for outage, interruption in itertools.product(("none", "outlet", "pump"), ("none", "truck", "yard")):
            rain = [[rnd.randrange(900)/10 for _ in range(13)] for _ in range(3)]
            r = example(rain, outage=outage, interruption=interruption, fleet=3, days=5,
                        start=3, moisture=8, outlet=12, load=2, unload=75)
            self.assertEqual(book.check(r)["trips"], r["operation"]["trips"])
            for s in r["operation"]["sites"]:
                self.assertLess(s["error_m3"], 1e-7)
                self.assertLess(s["error_kg"], 1e-8)

    def test_recolouring_lower_bound_and_back_to_back_turns(self):
        jobs = [dict(truck=t, start=x, stop=y) for t,x,y in ((0,1,8), (2,4,7), (1,7,10), (4,8,9))]
        self.assertEqual(book.assignment(jobs, "start", "stop", "truck"), (2, 4))
        jobs[1]["truck"] = 0
        with self.assertRaises(payload.Refusal):
            book.assignment(jobs, "start", "stop", "truck")

    def test_book_refuses_bad_receipts_even_when_trip_count_agrees(self):
        run = example(fleet=3)
        book.check(run)
        for patch in (dict(m3=6), dict(kg=0), dict(depart=360), dict(pickup=390), dict(bay=1), dict(day=-1)):
            altered = copy.deepcopy(run)
            altered["operation"]["tickets"][0].update(patch)
            with self.subTest(patch=patch), self.assertRaises(payload.Refusal):
                book.check(altered)

    def test_later_year_is_not_used_to_assign_priorities(self):
        def year(values):
            return {"cases": {k: dict(deficit=v) for k, v in zip(fleet.POLICIES, values, strict=True)}}
        pair = {"2024": year([12, 1, 7]), "2025": year([0, 4, 8])}
        result = compare.transfer({"first": pair})
        self.assertEqual((result["selected"]["oldest"], result["worse"], result["avoidable_shortfall"]), (1, 1, 1))
        pair["2025"] = year([9, 0, 19])
        changed = compare.transfer({"first": pair})
        self.assertEqual((changed["selected"], changed["better"]), (result["selected"], 1))
        self.assertEqual(compare.winner(year([1.0004, 1, 1.2])["cases"]), "pressure")


class Review(unittest.TestCase):
    def test_timing_dates_are_contiguous_and_the_first_equal_peak_wins(self):
        def day(i, a, b):
            def total(x):
                return dict(deficit_l=sum(x), point_l=x)
            return dict(day=i, base=total(a), alternative=total(b), change_l=sum(b)-sum(a))

        rows = [day(0, [0, 0, 0], [0, 0, 0]), day(1, [3, 0, 0], [0, 1, 0]),
                day(2, [3, 0, 0], [0, 0, 0]), day(3, [0, 0, 0], [1, 0, 0])]
        summary = timing.summary(rows)
        self.assertEqual((summary["peak_base"], summary["peak_alternative"], summary["low_change"],
                          summary["high_change"]), (1, 1, 2, 3))
        self.assertEqual((summary["improved"], summary["worse"], summary["equal"],
                          summary["improved_but_point_worse"]), (2, 1, 1, 1))
        self.assertEqual((summary["cleared"], summary["introduced"]), (1, 1))
        for damaged in ([], rows[1:], rows[:2]+rows[3:], rows+[rows[0]], [dict(rows[0], change_l=1)]):
            with self.assertRaises(payload.Refusal):
                timing.summary(damaged)

    def test_no_interruption_is_not_a_calendar_experiment(self):
        for changes in (dict(days=0), dict(interruption="none", outage="none")):
            with self.assertRaisesRegex(payload.Refusal, "no interruption"):
                timing.sweep({}, "hh:a", "2024", changes, "extra_truck")

    def test_overlap_filters_choose_before_the_results_and_geography(self):
        rows, groups = {}, {}
        for name, members, gauges in (("F", "FGH", "zyy"), ("I", "IJK", "xyq"), ("A", "ABC", "xyy"),
                                      ("B", "BCA", "yxy"), ("D", "DAC", "sxy"), ("L", "LMN", "rst")):
            groups[name] = dict(members=list(members))
            rows[name] = {"2025": dict(gauges=list(gauges))}
        samples = review.subsamples(dict(groups=groups), rows, "2025")
        self.assertEqual(list(samples["triples"]), list("ADFIL"))
        self.assertEqual(list(samples["no_shared_points"]), list("AFIL"))
        self.assertEqual(list(samples["no_shared_points_or_gauges"]), list("AL"))

    def test_lower_total_can_hide_a_member_shortfall(self):
        def pair(u, v):
            def run(by_site):
                return dict(deficit=sum(by_site), by_site=by_site)
            return {"2025": dict(cases=dict(base=run(u), change=run(v)))}
        rows = dict(a=pair([5, 0, 0], [2, 1, 0]), b=pair([1, 2, 0], [0, 0, 3]),
                    c=pair([0, .01, 5], [1, 0, 5]), d=pair([0, 0, 0], [0, 0, .0004]))
        e = review.effects(rows, "2025", "base", "change")
        self.assertEqual((e["improved"], e["equal"], e["worse"]), (1, 2, 1))
        self.assertEqual((e["opposite_signs"], e["improved_but_point_worse"], e["equal_but_point_worse"],
                          e["worse_but_point_improved"]), (3, 1, 1, 1))
        self.assertEqual((e["improved_points"], e["same_points"], e["worse_points"]), (4, 5, 3))
        self.assertEqual(e["change_litres"], {"0": -2000, "10": -2000, "50": 0, "90": 990, "100": 990})

    def test_inconsistent_unserved_call_totals_and_wrong_units_refuse(self):
        r = example()["operation"]
        case = dict({k: r[k] for k in compare.METRICS}, delayed=r["delayed"], by_site=[s["deficit"] for s in r["sites"]])
        review.check_case(case)
        for altered in (dict(eligible=case["eligible"]+1), dict(trips=True), dict(by_site=[3, 20]),
                        dict(held=-1), dict(hauled=case["trips"]*20+1), dict(road_m=1.2), dict(treated=float("inf")),
                        dict(deficit=case["deficit"]+2), dict(delayed={})):
            with self.subTest(altered=altered), self.assertRaises(payload.Refusal):
                review.check_case(dict(case, **altered))

    def test_paired_comparison_cannot_exchange_observation_changes_for_priority_changes(self):
        def sample(shift):
            pair = {}
            for year in ("2024", "2025"):
                change = year == "2024" and shift
                values = [3, 4, 5] if change else [3, 1, 2]
                pair[year] = dict(gauges=["A", "B", "D" if change else "C"], start=3 if change else 8,
                                  cases={k: dict(deficit=v) for k, v in zip(fleet.POLICIES, values, strict=True)})
            return pair
        fixed, moved = dict(results=dict(a=sample(False))), dict(results=dict(a=sample(True), b=sample(False)))
        result = review.pair_transfer(moved, fixed)
        self.assertEqual((result["groups"], result["different_prior_choice"], result["2024_different_start"]),
                         (1, 1, 1))
        moved["results"]["a"]["2025"]["cases"]["oldest"]["deficit"] = 100
        with self.assertRaises(payload.Refusal):
            review.pair_transfer(moved, fixed)


if __name__ == "__main__":
    unittest.main()
