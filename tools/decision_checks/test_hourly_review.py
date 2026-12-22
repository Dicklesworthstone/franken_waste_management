"""Constructed calendar records to test evidence checks. Real date replay lives in tests/e2e/bd-140."""
import copy
from datetime import date
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hourly_review as review
from hourly_review import hourly, model, payload, timing
from test_hourly import small


class Checksums(unittest.TestCase):
    def test_distinguish_review_code_from_calendar_calculation(self):
        self.assertTrue(review.same_reviewer(review.reviewer_pin()))
        for other in (None, False, [], "é"*64, "0"*64, timing.method(), model.pin()):
            self.assertFalse(review.same_reviewer(other))

    def test_exact_names_without_using_paths_in_a_manifest(self):
        support = {"2024": {"hh:1": "missing", "hh:2": "complete"}, "2025": {"hh:1": "complete"}}
        first = b"a"*64+b"  my private folder/2024-2.json\n"
        last = b"b"*64+b"  2025-1.json\n"
        self.assertEqual(review.index(last+first, support), [
            ("2024-2.json", "a"*64, "hh:2", "2024"), ("2025-1.json", "b"*64, "hh:1", "2025")])
        for content in (first, first+last+first, first.replace(b"2024-2", b"2024-1")+last,
                        first.replace(b"my private folder", b"..")+last, first+last.replace(b"b", b"B"),
                        first+last+b"\n", b""):
            with self.assertRaises(payload.Refusal):
                review.index(content, support)


class Reconcile(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = small()
        cls.method = timing.method()
        cls.pin = "a"*64
        cls.refs = {("a", "2025", n, o): model.compare(cls.data, "a", "2025", n, o)
                    for n in (1, 2) for o in ("none", "outlet")}
        # Repeat the simulated wet-window case to construct a calendar-shaped validation input.
        first = timing.experiment(cls.data, "a", "2025", date(2025,1,1))
        rows = [dict(copy.deepcopy(first["rows"][0]), day=d) for d in range(362)]
        cls.doc = dict(format=timing.FORMAT, study=cls.pin, method=cls.method, model=model.pin(),
                       probability_model=False, **hourly.CLAIMS, **first)
        cls.doc.update(full_year=True, rows=rows, counts=timing.summarize(rows))

    def check(self, doc):
        return review.check_calendar(self.data, self.pin, self.method, "a", "2025", doc, self.refs)

    def test_paired_report_requires_every_reference_once_and_agreeing_totals(self):
        data = dict(self.data, receipt="b"*64, dispatch_pin="c"*64, known_from="2026-12-20T00:00:00Z")
        rows, totals = model.population(data)
        report = dict(pin=self.pin, model=model.pin(), receipt=data["receipt"], dispatch_pin=data["dispatch_pin"],
                      known_from=data["known_from"], summary=data["summary"], rows=rows, counts=totals, **hourly.CLAIMS)
        self.assertEqual(len(review.references(data, self.pin, report)), 8)
        for changes in (dict(rows=rows[:-1]), dict(rows=rows+[rows[1]]), dict(counts={}),
                        dict(measured_leachate=True), dict(known_from="2026-12-19T00:00:00Z"),
                        dict(rows=[dict(rows[0], change={}), *rows[1:]])):
            with self.assertRaises(payload.Refusal):
                review.references(data, self.pin, dict(report, **changes))

    def test_calendar_checks_every_slot_and_preserves_the_boundary(self):
        self.assertEqual(len(self.check(self.doc)), 362)
        for change in (dict(trace=True), dict(study="b"*64), dict(method="c"*64), dict(probability_model=True),
                       dict(export_authorized=True), dict(calibrated=True), dict(full_year=False), dict(wettest=True),
                       dict(settings=dict(self.doc["settings"], loads=5)), dict(counts={}),
                       dict(rows=self.doc["rows"][1:])):
            with self.assertRaises(payload.Refusal):
                self.check(dict(self.doc, **change))

    def test_missing_repeated_and_malformed_rows(self):
        for mutate in (lambda r: r.update(day=False), lambda r: r.update(day=1),
                       lambda r: r["uniform"].pop(), lambda r: r["measured"][1].update(trips=True),
                       lambda r: r["uniform"][1].update(queue_min=-1), lambda r: r["uniform"][0].update(trips=2200),
                       lambda r: r["measured"][0].update(by_site_l=[3, 2]), lambda r: r["measured"][0].update(
                           by_site_l=[200, 200, 0], deficit_l=401, feasible=True)):
            first = copy.deepcopy(self.doc["rows"][0])
            mutate(first)
            with self.assertRaises(payload.Refusal):
                self.check(dict(self.doc, rows=[first, *self.doc["rows"][1:]]))

    def test_wet_window_must_reproduce_trips_even_with_new_counts(self):
        altered = copy.deepcopy(self.doc)
        altered["rows"][0]["measured"][1]["trips"] += 1
        altered["counts"] = timing.summarize(altered["rows"])
        with self.assertRaisesRegex(payload.Refusal, "wet window replay changed"):
            self.check(altered)

    def test_other_open_control_must_match_stations_service_and_fleet(self):
        for change in (lambda c: c["inputs"][0].update(station="unrelated"),
                       lambda c: c["settings"].update(loads=5),
                       lambda c: c["settings"].update(fleet=1),
                       lambda c: c["settings"].update(outage="outlet"),
                       lambda c: c.update(wettest=True),
                       lambda c: c["uniform"].update(queue_min=-1),
                       lambda c: c["measured"].update(by_site_l=[8, 0, 0], deficit_l=0)):
            refs = copy.deepcopy(self.refs)
            change(refs["a", "2025", 2, "none"])
            with self.assertRaises(payload.Refusal):
                review.check_calendar(self.data, self.pin, self.method, "a", "2025", self.doc, refs)

    def test_closure_disagreements_exclude_an_existing_shortfall_and_retain_sub_litre_failures(self):
        ok = dict(feasible=True, deficit_l=0)
        small_loss = dict(feasible=False, deficit_l=0)
        loss = dict(feasible=False, deficit_l=5)
        refs = {("a", "2024", 1, "none"): dict(uniform=ok, measured=small_loss),
                ("a", "2024", 2, "none"): dict(uniform=ok, measured=ok)}
        rows = [dict(day=0, uniform=[ok, ok], measured=[loss, ok]),
                dict(day=59, uniform=[ok, small_loss], measured=[ok, ok]),
                dict(day=60, uniform=[loss, ok], measured=[loss, loss])]
        doc = dict(anchor="a", year="2024", rows=rows, settings=dict(start=59),
                   inputs=[dict(id=k, station="same") for k in "abc"])
        s = review.open_outlet([doc], refs)
        self.assertEqual(s["controls"], dict(both=1, uniform_only=1, measured_only=0, neither=0))
        self.assertEqual(s["matrix"]["uniform_only"], dict(both=1, uniform_only=1, measured_only=0, neither=1))
        self.assertEqual(s["matrix"]["both"], dict(both=1, uniform_only=1, measured_only=1, neither=0))
        self.assertEqual(s["disagreements_after_both_fit"], dict(group_years=1, point_sets=1, gauges=1, dates=[
            dict(anchor="a", start="2024-02-29", trucks=2, wet_window=True, fits="measured_only",
                 uniform_l=0, measured_l=0),
            dict(anchor="a", start="2024-03-01", trucks=2, wet_window=False, fits="uniform_only",
                 uniform_l=0, measured_l=5)]))

    def test_all_sixteen_continuous_to_interrupted_outcomes_stay_distinct(self):
        states = ("neither", "measured_only", "uniform_only", "both")
        choices = [dict(uniform=dict(feasible=u, deficit_l=int(not u)), measured=dict(feasible=m, deficit_l=int(not m)))
                   for u in (False, True) for m in (False, True)]
        days = [dict(day=i, uniform=[c["uniform"]]*2, measured=[c["measured"]]*2) for i, c in enumerate(choices)]
        refs = {(key, "2025", n, "none"): choices[2*i+n-1] for i, key in enumerate("ab") for n in (1, 2)}
        docs = [dict(anchor=k, year="2025", rows=days, settings=dict(start=0), inputs=self.doc["inputs"]) for k in "ab"]
        results = review.open_outlet(docs, refs)
        self.assertEqual(results["matrix"], {x: {y: 1 for y in states} for x in states})
        self.assertEqual(len(results["disagreements_after_both_fit"]["dates"]), 2)

    def test_tied_litres_can_have_distinct_feasibility(self):
        case = dict(deficit_l=0, by_site_l=[0]*3, trips=0, deferred=0, queue_min=0, feasible=True)
        unresolved = dict(case, feasible=False)
        review.check_case(unresolved, 1, 365, self.doc["settings"])
        rows = [dict(day=0, uniform=[case, case], measured=[unresolved, case])]
        totals = review.summary([dict(self.doc, rows=rows, counts=timing.summarize(rows))])
        self.assertEqual(totals["matrix"]["tied"]["tied"], 1)
        self.assertEqual(totals["counts"]["measured_newly_fits"], 1)
        self.assertEqual(totals["changed_feasibility_sets"], 1)
        self.assertEqual(totals["timing_by_fleet"]["1"]["uniform_only_feasible"], 1)
        self.assertEqual(totals["timing_by_fleet"]["2"]["uniform_only_feasible"], 0)
        self.assertEqual(totals["wet_window"]["uniform-1"]["counts"]["all_tied"], 1)
        self.assertEqual(totals["wet_window"]["uniform-1"]["counts"]["wet_only_max"], 0)

    def test_strict_reversals_count_ordered_effect_and_local_day(self):
        one = dict(deficit_l=1, feasible=False, trips=1, deferred=1)
        two = dict(deficit_l=2, feasible=False, trips=1, deferred=0)
        rows = [dict(day=0, uniform=[one, two], measured=[two, one]),
                dict(day=1, uniform=[one, one], measured=[two, one]),
                dict(day=2, uniform=[two, one], measured=[one, two])]
        results = review.summary([dict(self.doc, rows=rows, counts=timing.summarize(rows))])
        self.assertEqual(results["matrix"]["higher"]["lower"], 1)
        self.assertEqual(results["matrix"]["tied"]["lower"], 1)
        self.assertEqual(results["matrix"]["lower"]["higher"], 1)
        self.assertEqual([r["start"] for r in results["reversals"]], ["2025-01-01", "2025-01-03"])
        self.assertEqual(results["reversal_anchors"], 1)
        self.assertEqual(results["timing_by_fleet"]["1"]["higher_l"], 2)
        self.assertEqual(results["timing_by_fleet"]["2"]["deferred_changed"], 2)
        self.assertTrue(results["reversals"][0]["wet_window"])
        self.assertFalse(results["reversals"][1]["wet_window"])


class SharedInputs(unittest.TestCase):
    def test_maximum_is_not_assumed_at_the_wet_window_and_all_ties_survive(self):
        def case(key, wet, depths):
            rows = []
            for d in depths:
                result = dict(deficit_l=d, feasible=d==0)
                rows.append(dict(uniform=[result, result], measured=[result, result]))
            return dict(anchor=key, year="2024", settings=dict(start=wet), rows=rows)

        cases = [case("a", 1, [0,0,0]), case("b", 0, [0,8,8]), case("c", 0, [1,0,0]),
                 case("d", 1, [1,2,2]), case("e", 2, [1,3,2])]
        s = review.extremes(cases)["measured-1"]
        self.assertEqual(s["counts"], dict(calendar_count=5, all_tied=1, wet_below_max=2, wet_only_max=1,
                                          wet_joint_max=1, wet_fits=2, wet_fits_some_dont=1, all_fit=1,
                                          none_fit=2, fit_starts=6, starts=15, starts_above_wet=3))
        self.assertEqual(s["largest_gap"]["maximum_days"], [1,2])
        self.assertEqual(s["largest_gap"]["gap_l"], 8)
        self.assertEqual(s["largest_gap"]["anchor"], "b")

    def test_reduced_sets_are_deterministic_and_exclude_repeated_points_and_gauges(self):
        def rec(key, ids, gauges):
            return dict(anchor=key, inputs=[dict(id=i, station=g) for i,g in zip(ids, gauges, strict=True)])

        rows = [rec("e","xyz","679"), rec("d","ghi","345"), rec("c","ade","456"),
                rec("b","bac","122"), rec("a","abc","123")]
        sets = review.subsets(rows)
        self.assertEqual([d["anchor"] for d in sets["first_per_set"]], list("acde"))
        self.assertEqual([d["anchor"] for d in sets["no_reused_points_or_gauges"]], list("ae"))
        self.assertEqual(sets["all"], rows)
