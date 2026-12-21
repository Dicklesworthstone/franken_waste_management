"""Controls for permit-year comparisons. All rows here are manufactured unit-test inputs."""
from decimal import Decimal as D
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from georgia import payload, tables, trends


def capacity(y, n, **edits):
    fields = dict(permit="07-L", name="Test", type="Example", year=str(y), gross="110",
                  years="4", net="100", annual="25", daily="10", days="210")
    return tables.report_row("capacity", y, 1, n, fields | edits)


def build(rows, units=True):
    books = {}
    for year in {r["year"] for r in rows.values() if r["kind"] == "capacity"}:
        caps = {k: r for k, r in rows.items() if r["year"] == year and r["kind"] == "capacity"}
        tables.capacity_groups(caps)
        labels = dict(net="Net Remaining (yd3)", annual="Net Volume Per Year (yd3)")
        if not units:
            labels["annual"] = "Net Volume PerYear"
        books[f"ga-cap-{year}"] = dict(labels=labels)
    return trends.history(rows, books)


def span(rows, **options):
    return build(rows, **options)["spans"]["2021-2022"]


class PermitComparisons(unittest.TestCase):
    def test_roll_down_and_perfect_mass_stock_controls(self):
        rows = dict(a=capacity(2021, 2), b=capacity(2022, 9, permit=" 07 -l", years="3", net="75"))
        tons = dict(name="Test", permit="07-L", q1="500", q2="500", q3="500", q4="600", total="2100")
        rows["t"] = tables.report_row("tonnage", 2021, 1, 4, tons)
        results = build(rows)
        pair = results["spans"]["2021-2022"]["cases"]["07-L"]
        self.assertEqual((pair["expected"], pair["error"], pair["shift"], pair["winner"]), ("3", "0", "0", "countdown"))
        self.assertEqual(pair["volume"]["expected"], "75")
        self.assertTrue(pair["labels"] and pair["continuous"] and pair["near"] and pair["bounded"])
        self.assertEqual(results["mass"]["counts"], {"compared": 1, "missing report": 1})
        self.assertEqual((results["mass"]["within_one_percent"], results["mass"]["median_gap"]), (1, "0"))

    def test_absent_key_reappearing_and_changed_label(self):
        rows = dict(a=capacity(2021, 2), b=capacity(2022, 3, permit="7-L"),
                    c=capacity(2023, 4, name="Changed", years="4"))
        h = build(rows)
        self.assertEqual(h["spans"]["2021-2022"]["cases"]["07-L"]["check"], "absent")
        self.assertEqual(h["spans"]["2021-2022"]["added"], ["7-L"])
        s = h["spans"]["2021-2023"]
        pair = s["cases"]["07-L"]
        self.assertEqual(pair["winner"], "unchanged")
        self.assertEqual((pair["continuous"], pair["labels"], pair["shift"]), (False, False, "2"))
        self.assertEqual((s["scores"]["labels"]["n"], s["scores"]["continuous"]["n"]), (0, 0))
        self.assertEqual(h["horizons"]["1"]["all"]["checks"], {"absent": 2})
        self.assertIsNone(h["horizons"]["1"]["all"]["median_error"])
        with self.assertRaises(payload.Refusal):
            build({k: rows[k] for k in ("a", "c")})

    def test_ambiguous_range_includes_all_pairs_and_never_uses_point(self):
        rows = dict(a=capacity(2021, 3, years="7"), b=capacity(2021, 2, years="2"),
                    c=capacity(2022, 8, years="5"), d=capacity(2022, 9, years="9"))
        h = build(rows)
        pair = h["spans"]["2021-2022"]["cases"]["07-L"]
        self.assertEqual((pair["check"], pair["shift_range"]), ("conflict", ["-1", "8"]))
        self.assertFalse(pair["near"])
        self.assertFalse({"earlier", "expected", "winner", "volume", "error"} & pair.keys())
        obs = h["series"]["2021"]["07-L"]
        self.assertEqual(obs["rows"], ["b", "a"])
        self.assertNotIn("product", obs["schedule"])
        self.assertEqual(h["horizons"]["1"]["all"]["n"], 0)
        rows["a"]["values"]["years"] = None
        self.assertNotIn("shift_range", span(rows)["cases"]["07-L"])

    def test_identical_quantities_count_once_even_when_labels_differ(self):
        rows = dict(a=capacity(2021, 2), b=capacity(2021, 3, name="Example"), c=capacity(2022, 2))
        h = build(rows)
        self.assertEqual(h["mass"]["n"], 2)
        self.assertEqual(h["horizons"]["1"]["all"]["n"], 1)
        self.assertEqual(h["horizons"]["1"]["labels"]["total"], 0)
        rows["b"]["values"]["daily"] = "99"
        with self.assertRaises(payload.Refusal):
            trends.observations(rows, {"ga-cap-2021": dict(labels={}), "ga-cap-2022": dict(labels={})})
        pair = span(rows)["cases"]["07-L"]
        self.assertEqual((pair["check"], pair["shift_range"]), ("conflict", ["1", "1"]))
        self.assertNotIn("winner", pair)

    def test_wrong_year_and_missing_key_omitted_before_matching(self):
        rows = dict(a=capacity(2021, 2), b=capacity(2022, 2, year="2021"), c=capacity(2022, 3, permit=""))
        h = build(rows)
        self.assertEqual(h["omitted"], {"wrong year": 1, "no permit": 1})
        self.assertEqual(h["series"]["2022"], {})
        self.assertEqual(h["horizons"]["1"]["all"]["checks"], {"absent": 1})

    def test_elapsed_and_bounds_do_not_clip_source_or_mark_a_closure(self):
        rows = dict(a=capacity(2021, 2, years="0.2", net="4"), b=capacity(2022, 2, years="1000000"))
        s = span(rows)
        pair = s["cases"]["07-L"]
        self.assertEqual((pair["expected"], pair["later"], pair["shift"]), ("0", "1000000", "1000000.8"))
        self.assertEqual(pair["volume"]["expected"], "0")
        self.assertEqual(s["scores"]["near"]["positive_after_elapsed"], 1)
        self.assertEqual(s["scores"]["bounded"]["total"], 0)
        self.assertIsNone(s["scores"]["bounded"]["median_error"])
        for amount, included in [("178", True), ("178.00000000001", False)]:
            rows["b"]["values"]["years"] = amount
            self.assertEqual(span(rows)["cases"]["07-L"]["bounded"], included)

    def test_eligibility_ties_and_missing_units(self):
        rows = dict(a=capacity(2021, 2, years="5"), b=capacity(2022, 2, years="4.5"))
        pair = span(rows, units=False)["cases"]["07-L"]
        self.assertEqual((pair["near"], pair["winner"], pair["volume"]), (True, "tie", None))
        rows["b"]["values"]["years"] = None
        self.assertEqual(span(rows)["cases"]["07-L"]["check"], "no years")
        rows["b"] = capacity(2022, 2, annual="0")
        self.assertIsNone(span(rows)["cases"]["07-L"]["volume"]["split"])
        rows["a"]["values"]["net"] = None
        self.assertIsNone(span(rows)["cases"]["07-L"]["volume"])

    def test_decomposition_is_symmetric_and_keeps_source_residual(self):
        a = trends.decomposition(D(100), D(120), D(25), D(10), D("8.1"))
        b = trends.decomposition(D(120), D(100), D(10), D(25), D("-8.1"))
        self.assertEqual((a["held_rate"], a["held_stock"], a["stock"], a["rate"], a["remainder"]),
                         ("4.8", "10", "1.4", "6.6", "0.1"))
        for field in ("stock", "rate", "remainder"):
            self.assertEqual(D(a[field]), -D(b[field]))
        self.assertIsNone(trends.decomposition(D(1), D(2), D(0), D(1), D(2)))

    def test_mass_denominators_and_decimal_boundary(self):
        r = capacity(2021, 2, daily="1.01", days="100")
        def check(values):
            return trends.schedule(r, values, False)
        self.assertIs(check({"t": "100"})["within_one_percent"], True)
        self.assertIs(check({"t": "99.99999"})["within_one_percent"], False)
        self.assertIsNone(check({"t": "0"})["within_one_percent"])
        self.assertEqual(check({"t": None})["check"], "unreconciled")
        self.assertEqual(check({"t": None, "u": "10"})["check"], "several reports")
        r["values"]["days"] = None
        self.assertNotIn("product", check({"t": "1"}))

    def test_start_only_prediction_ignores_future_changes(self):
        rows = dict(a=capacity(2021, 2), b=capacity(2022, 3), c=capacity(2023, 3, net="10"))
        def point():
            return build(rows)["spans"]["2021-2023"]["cases"]["07-L"]
        a = point()
        rows["b"] = capacity(2022, 3, permit="different")
        rows["c"] = capacity(2023, 3, net="8000", annual="10", years="800")
        b = point()
        self.assertEqual((a["expected"], a["volume"]["expected"]), (b["expected"], b["volume"]["expected"]))
        self.assertNotEqual(a["continuous"], b["continuous"])
        self.assertNotEqual(a["volume"]["delta"], b["volume"]["delta"])

    def test_interval_and_absent_key_refusals(self):
        data = dict(comparisons=build(dict(a=capacity(2021, 2), b=capacity(2022, 2))))
        for start, end, key in [(2022, 2021, None), (2021, 2021, None), (2021, 2022, " "), (2021, 2022, "7-L")]:
            with self.assertRaises(payload.Refusal) as err:
                trends.compare(data, start, end, key)
            self.assertEqual((err.exception.code, err.exception.status), (253, 5))
        self.assertEqual(trends.compare(data, 2021, 2022, "07-l")["items"][0]["end"]["rows"], ["b"])

    def test_short_screen_uses_both_populations_and_exact_threshold(self):
        rows = dict(a=capacity(2021, 2, years="5"), b=capacity(2022, 2, years="5"),
                    c=capacity(2021, 3, permit="C", years="5.0000000000000001"),
                    d=capacity(2022, 3, permit="C", years="1"),
                    e=capacity(2022, 4, permit="E", years="4"),
                    f=capacity(2021, 4, permit="F", years="1"),
                    g=capacity(2022, 5, permit="F", years="5.0000000000000001"),
                    h=capacity(2021, 5, permit="H", years="30"), i=capacity(2022, 6, permit="H", years="28"))
        result = trends.followup(build(rows), 1)
        self.assertEqual(result["at_start"], {"long": 1, "short": 1, "absent": 1})
        self.assertEqual(result["at_end"], {"long": 1, "short": 1})
        self.assertEqual(result["repeated_bounds"], [1, 1])
        self.assertEqual(result["margin_bounds"], [-2, -2])
        self.assertEqual((result["start_keys"], result["end_keys"], len(result["items"])), (2, 3, 4))
        self.assertEqual(result["gaps"], {})
        with self.assertRaises(payload.Refusal):
            trends.followup(build(rows), 2)

    def test_recovery_requires_two_complete_follow_up_years(self):
        rows = dict(a=capacity(2019, 2), b=capacity(2020, 2, permit="B", years="6"),
                    c=capacity(2021, 2, years="5"), d=capacity(2022, 2, permit="D", years="6"),
                    e=capacity(2023, 2, years="6"))
        h = build(rows)
        gap = trends.followup(h, 1)
        self.assertEqual(gap["gaps"], {"returned": 1, "censored": 1})
        self.assertEqual((gap["starts"], gap["start_keys"]), (2, 1))
        self.assertEqual(gap["items"][0]["return_year"], 2021)
        self.assertNotIn("return_year", gap["items"][-1])
        self.assertEqual(gap["at_end"], {"absent": 2})
        self.assertEqual(gap["repeated_bounds"], [0, 2])
        self.assertEqual(gap["margin_bounds"], [-2, 2])
        self.assertEqual(gap["countdown_bounds"], ["0", None])
        rows["c"]["values"]["years"] = None
        self.assertEqual(trends.followup(build(rows), 1)["gaps"], {"unresolved": 1})

    def test_review_thresholds_keep_exact_decimals_and_identical_pairs(self):
        rows = dict(a=capacity(2021, 2, years="6"), b=capacity(2021, 3, years="6"),
                    c=capacity(2021, 4, permit="C", years="6.0000000000000001"),
                    d=capacity(2021, 5, permit="D", years="5"), e=capacity(2022, 2, years="5"),
                    f=capacity(2022, 3, permit="F", years="5"), g=capacity(2022, 4, permit="D", years=None))
        review = build(rows)
        result = trends.followup(review, 1)
        w = trends.workload(review, result)
        groups = w["groups"]
        self.assertEqual(groups, w["windows"]["2021"])
        self.assertEqual(groups["listed"]["missing"], 1)
        self.assertEqual(groups["countdown"]["short"], 1)
        self.assertEqual(groups["above"]["absent"], 1)
        self.assertEqual(groups["unseen"]["short"], 1)
        self.assertEqual(len(w["cases"]), 4)
        self.assertEqual(w["cases"][0]["source"], ["a", "b"])
        self.assertEqual(w["cases"][-1]["source"], [])
        self.assertIsNone(w["cases"][-1]["seen"])
        with self.assertRaises(payload.Refusal):
            trends.workload(review, dict(result, ends=3))

    def test_last_observation_blocks_reusing_a_value_before_a_conflict(self):
        rows = dict(a=capacity(2019, 2), b=capacity(2020, 3, years="2"), c=capacity(2020, 4, years="9"),
                    d=capacity(2021, 2, permit="D", years=None), e=capacity(2022, 2),
                    f=capacity(2019, 3, permit="F", years="8"), g=capacity(2020, 5, permit="G", years="7"),
                    h=capacity(2019, 4, permit="H", years="9"))
        review = build(rows)
        w = trends.workload(review, trends.followup(review, 1))
        last = {r["key"]: r for r in w["cases"] if r["start"] == 2021}
        self.assertEqual(last["07-L"]["source"], ["b", "c"])
        self.assertIsNone(last["07-L"]["estimate"])
        self.assertEqual(last["07-L"]["outcome"], "short")
        self.assertEqual({k: r["group"] for k, r in last.items()},
                         {"07-L": "unusable", "D": "unusable", "F": "older", "G": "one_gap", "H": "older_above"})
        self.assertEqual(w["windows"]["2021"]["unusable"]["total"], 2)
        self.assertEqual(w["windows"]["2021"]["unusable"]["short"], 1)

    def test_intermediate_and_target_reports_never_decide_prior_review(self):
        def decisions(estimate):
            rows = dict(a=capacity(2020, 2, years="7"), b=capacity(2021, 2, years=estimate),
                        c=capacity(2021, 3, permit="C", years=estimate),
                        d=capacity(2022, 2, years=estimate), e=capacity(2022, 3, permit="C", years="1"))
            review = build(rows)
            w = trends.workload(review, trends.followup(review, 2))
            return [(r["group"], r["source"], r["seen"]) for r in w["cases"]]

        expected = [("countdown", ["a"], 2020), ("unseen", [], None)]
        for value in (None, "0", "1000"):
            self.assertEqual(decisions(value), expected)

    def test_gaps_do_not_get_imputed_or_break_mandatory_ties(self):
        rows = dict(a=capacity(2021, 2, years="0"), b=capacity(2022, 2, years="2"),
                    c=capacity(2022, 3, years="2", daily="13"), d=capacity(2021, 3, permit="X", years="2"),
                    e=capacity(2022, 4, permit="X", years=None))
        result = trends.followup(build(rows), 1)
        self.assertEqual(result["at_end"], {"conflict": 1, "missing": 1})
        self.assertEqual(result["fixed_ties"], 1)
        self.assertEqual((result["margin"], result["margin_bounds"]), (0, [-1, 1]))
        self.assertEqual((result["unknown"], result["ends"]), (2, 0))
        rows = dict(a=capacity(2021, 2, years="8"), b=capacity(2022, 2, years="0"))
        result = trends.followup(build(rows), 1)
        self.assertEqual((result["starts"], result["ends"]), (0, 1))
        self.assertIsNone(result["unchanged_bounds"])

    def test_median_extrema_for_even_and_odd_denominators(self):
        samples = list(map(D, ("-2", "5", "4")))
        for missing, expected in enumerate([["4", "4"], ["3", "4.5"], ["2", "5"], ["1", None], ["0", None]]):
            self.assertEqual(trends.median_bounds(samples, missing), expected)
        self.assertEqual(trends.median_bounds([D(0)], 1), ["0", None])
        self.assertIsNone(trends.median_bounds([], 0))


if __name__ == "__main__":
    unittest.main()
