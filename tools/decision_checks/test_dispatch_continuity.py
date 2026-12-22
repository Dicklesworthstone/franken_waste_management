"""Analytic New Year cases and failure paths. Historical rows are checked separately in the browser replay."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch as study
import dispatch_continuity as span
import dispatch_continuity_review as review
from dispatch import payload
from storm import weather


def forcing(rain, temperatures=None, area=1000):
    sites = []
    for i in range(3):
        radial = i*4000
        road, drive = span.fleet.drive(radial, span.fleet.DEFAULT)
        sites.append(dict(id="hh:"+str(i), radial_m=radial, road_m=road, drive_min=drive,
                          cell=dict(cell_m2=area, upslope_m2=0)))
    def series(start, end):
        return [(rain[start:end], temperatures[start:end] if temperatures else None) for _ in sites]
    return sites, (series(0, 366), series(366, 731), series(0, 731))


def experiment(series, settings):
    return span.pair(*series, weather.COEFF, settings)


class Continuity(unittest.TestCase):
    def test_one_day_and_three_days_make_one_four_day_interruption(self):
        for event in (True, False):
            for n in (1, 2):
                a, b, c = span.schedule(n, True, event)
                def cut(p, day):
                    return p["outage"] == "outlet" and p["start"] <= day < p["start"]+p["days"]
                self.assertEqual([i for i in range(731) if cut(c, i)], [365, 366, 367, 368] if event else [])
                self.assertEqual([cut(c, i) for i in range(731)],
                                 [cut(a, i) for i in range(366)] + [cut(b, i) for i in range(365)])
                for field in ("fleet", "bays", "loads", "policy", "thermal", "gauge"):
                    self.assertEqual((a[field], b[field]), (c[field], c[field]))
        for values in [(True, False, False), (3, True, True), (1, 0, True), (1, False, [])]:
            with self.assertRaises(payload.Refusal):
                span.schedule(*values)

    def test_snow_water_from_december_can_melt_without_new_precipitation(self):
        rain = [0.]*731
        rain[365] = 10.
        settings = [dict(p, moisture=0) for p in span.schedule(1, True, True)]
        result = experiment(forcing(rain, [-4.]*366 + [4.]*365), settings)
        self.assertEqual([x["snow_m3"] for x in result["opening"]], [10.]*3)
        self.assertEqual([x["held"] for x in result["opening"]], [10.]*3)
        self.assertEqual([x["residual_kg"] for x in result["opening"]], [0.]*3)
        a, b = result["reset"], result["continued"]
        review.check_result(result, True)
        with self.assertRaises(payload.Refusal):
            review.check_result(result, False)
        self.assertEqual((a["input"], a["held"], a["input_kg"], a["treated"]), (0.,)*4)
        self.assertEqual(b["input"], 0.)
        self.assertAlmostEqual(b["input_kg"], 30*.169*.020)
        self.assertAlmostEqual(b["treated"]+b["held"]+b["surface"], 30.)
        self.assertGreater(b["treated"], 5)
        self.assertEqual(b["month_l"], [0]*12)
        self.assertEqual(result["changes"]["pickups"], dict(first=None, last=None, count=0))

    def test_january_keeps_the_queue_but_reopens_the_receiving_yard(self):
        rain = [0.]*731
        rain[363:366] = [50.]*3
        settings = [dict(p, moisture=0, outlet=0, tank=45, sump=20) for p in span.schedule(1, False, False)]
        result = experiment(forcing(rain, area=100000), settings)
        self.assertEqual(result["reset"]["trips"], 0)
        carried = result["continued"]
        review.check_result(result, False)
        self.assertGreater(carried["prior_calls"], 0)
        self.assertGreater(carried["deficit_l"], 0)
        self.assertEqual(carried["month_l"][0], carried["deficit_l"])
        self.assertEqual(carried["later_l"], 0)
        self.assertEqual(result["changes"]["pickups"]["first"], 0)
        self.assertEqual(result["changes"]["unmet"]["first"], 0)
        self.assertTrue(all(x["tank"] > 0 and x["residual_kg"] > 0 for x in result["opening"]))
        for key in ("later_l", "point_l", "month_l", "deficit_l", "prior_calls", "residual_kg"):
            changed = copy.deepcopy(result)
            if key in ("point_l", "month_l"):
                changed["continued"][key][0] += 10
            else:
                changed["continued"][key] += 10
            with self.subTest(field=key), self.assertRaises(payload.Refusal):
                review.check_result(changed, False)
        changed = copy.deepcopy(result)
        changed["changes"]["pickups"]["first"] = 366
        with self.assertRaises(payload.Refusal):
            review.check_result(changed, False)

    def test_reject_tampered_prefix_dates_balances_and_daily_totals(self):
        sites, series = forcing([0.]*731)
        settings = span.schedule(1, False, True)
        a, b, c = [span.fleet.season(sites, r, weather.COEFF, p, trace=True)
                   for r, p in zip(series, settings, strict=True)]
        span.same_history(a, c)
        for k in ("tickets", "delays"):
            before = dict(a, **{k: [*a[k], dict(day=365)]})
            with self.assertRaises(payload.Refusal):
                span.same_history(before, c)
        poisoned = copy.deepcopy(a)
        poisoned["sites"][0]["rows"][59]["tank"] += 1.
        with self.assertRaises(payload.Refusal):
            span.same_history(poisoned, c)
        for k in ("held", "input", "trips", "input_kg", "residual_kg"):
            with self.subTest(field=k), self.assertRaises(payload.Refusal):
                span.second_year(dict(c, **{k: c[k]+1}), a)
        b["sites"][0]["rows"][364]["deficit"] += 2
        with self.assertRaises(payload.Refusal):
            span.second_year(b)
        c["sites"][2]["held"] += 10
        c["sites"][1]["held"] -= 10
        with self.assertRaises(payload.Refusal):
            span.second_year(c, a)

    def test_unmatched_stations_are_not_substituted(self):
        data = dict(groups={"a": dict(members=["a", "b", "c"])}, records={
            k: dict(common=k, temp={y: [k, 1200] for y in span.YEARS}) for k in "abc"})
        self.assertEqual(span.supported(data, "a"), ("liquid", "snow"))
        self.assertEqual(span.supported(data, "missing"), ())
        data["records"]["b"]["temp"]["2025"][0] = "other"
        self.assertEqual(span.supported(data, "a"), ("liquid",))
        with self.assertRaises(payload.Refusal) as err:
            span.forcing(data, "a", "snow")
        self.assertEqual(err.exception.code, 253)
        data["records"]["b"]["common"] = None
        self.assertEqual(span.supported(data, "a"), ())
        for k in ("a", "missing"):
            with self.assertRaises(payload.Refusal) as err:
                span.report(data, k)
            self.assertEqual(err.exception.code, 253)

    def test_overlap_passes_include_temperature_ids_only_when_matching_thermometers(self):
        data = dict(groups={k: dict(members=list(group)) for k, group in zip("abcd", ["123", "321", "456", "789"])})
        rows = {k: dict(liquid=dict(gauges=["a"+k]), snow=dict(thermometers=["z"])) for k in "cbd"}
        rows["a"] = dict(liquid=dict(gauges=["ad"]))
        self.assertEqual(review.selections(data, rows, False), dict(all=list("abcd"), triples=list("acd"),
                                                                  separate=list("ac")))
        self.assertEqual(review.selections(data, rows, True), dict(all=list("bcd"), triples=list("bcd"),
                                                                 separate=["b"]))

    def test_treatment_follow_up_filters_ties_and_replays_the_selected_control(self):
        # A dry second year after 150 mm over the last three days of the first.
        rows = {"hh:"+str(i): dict(point=[.05*i, 0], status="complete", links=[], common="s", temp={},
                                  rain={y: [["s", 1000]] for y in span.YEARS},
                                  cell=dict(cell_m2=100000, upslope_m2=0)) for i in range(3)}
        data = dict(records=rows, groups=study.grouping(rows), radius_m=study.RADIUS_M,
                    stations={"s": dict(years={"2024": dict(rain=weather.pack([0]*363+[500]*3)),
                                               "2025": dict(rain=weather.pack([0]*365))})},
                    response=dict(coefficients=weather.COEFF))
        key = "hh:0"
        base = span.pair(*span.forcing(data, key, "liquid"), weather.COEFF, span.schedule(1, False, False))
        cases = {key: dict(liquid=dict(normal=dict(one=base)))}
        self.assertEqual(base["reset"]["deficit_l"], 0)
        self.assertGreater(base["continued"]["deficit_l"], 0)
        cases["tied"] = dict(liquid=dict(normal=dict(one=dict(reset=base["reset"], continued=base["reset"]))))
        report = review.treatment(data, cases)
        self.assertEqual((report["eligible"], report["comparisons"], list(report["cases"])), (2, 4, [key]))
        self.assertEqual({(v["concentration_mg_l"], v["load_kg_day"]) for v in report["limits"].values()},
                         {(175, 8), (175, 100), (1000, 8), (1000, 100)})
        outcomes = report["cases"][key]
        self.assertEqual(outcomes["default"]["change_l"], base["continued"]["deficit_l"])
        self.assertEqual(outcomes["both_relaxed"], outcomes["concentration_relaxed"])
        self.assertLess(outcomes["concentration_relaxed"]["change_l"], outcomes["load_relaxed"]["change_l"])
        self.assertLess(outcomes["load_relaxed"]["change_l"], outcomes["default"]["change_l"])
        base["continued"]["trips"] += 1
        with self.assertRaises(payload.Refusal):
            review.treatment(data, cases)

    def test_zero_annual_change_can_hide_both_a_service_change_and_opposite_point_effects(self):
        def case(points, jan, trips):
            return dict(deficit_l=sum(points), point_l=points, month_l=[jan]+[0]*10+[sum(points)-jan],
                        later_l=sum(points)-jan, trips=trips)
        a, b = case([1, 3, 0], 0, 2), case([0, 3, 1], 2, 1)
        result = review.change([(a, b)])
        self.assertEqual(result["annual"]["same"], 1)
        self.assertEqual(result["january"]["higher"], 1)
        self.assertEqual(result["later"]["lower"], 1)
        self.assertEqual(result["trips_changed_on_tie"], 1)
        self.assertEqual(result["opposite_point_changes"], 1)


if __name__ == "__main__":
    unittest.main()
