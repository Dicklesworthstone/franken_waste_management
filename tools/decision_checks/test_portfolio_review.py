"""BD-236. Check saved comparisons and reverse the observation model on real input bytes."""
import json
import subprocess
import sys
import unittest
from fractions import Fraction
from hashlib import sha256
from itertools import combinations, product
from math import ceil, floor
from pathlib import Path
from random import Random

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/e2e"))
import e124
import portfolio
import portfolio_review as review
from decision_replay import decision_python
from test_e124 import PROFILE, RAW, changed, encode, vector
from test_portfolio import SCENARIO, band, scenario


def saved(profile, spec, quote=None):
    result = portfolio.analyze(profile, spec, quote)
    return encode({"case": "measurement", "diagnostic_only": True, "result": result})


class Measurements(unittest.TestCase):
    def test_scaled_cents_match_direct_payoffs_through_year_200(self):
        # Compare every integer to the direct discounted sum, before rounding.
        for first, rate, years, price in ((0, "0", "200", "5"), (0, "0.07", "5", "45"),
                                          (131, "0.000000000000000001", "35", "48.000000000000000001"),
                                          (200, "1", "1", "2")):
            with self.subTest(first=first, rate=rate):
                profile = changed(life_years={"lo": str(first), "hi": "200"}, rate=rate, years=years,
                                  price_per_st=price, tons_per_year="300.73", displaced_contribution_per_cy="5.41",
                                  auf_st_per_cy={"lo": "0.25", "hi": "0.65"})
                _, q, (lo, hi), lives = e124.profile(profile)
                densities = (lo, Fraction(2, 5), hi) if first else (lo, hi)
                columns, scale = review.scaled_payoffs(q, lives, densities)
                self.assertGreater(scale, 0)
                for column, density in zip(columns, densities, strict=True):
                    direct = e124.payoffs(q, lives, density)
                    self.assertEqual(column.keys(), direct.keys())
                    for year, amount in column.items():
                        self.assertIs(type(amount), int)
                        exact = 100 * direct[year]
                        self.assertEqual(Fraction(amount, scale), exact)
                        self.assertEqual(review.bounds(amount, scale), [floor(exact), ceil(exact)])

    def test_every_report_matches_the_forward_worlds(self):
        # Explicitly expand each year, bias and band, including the limiting
        # density just above the cut. The reader works in the other direction.
        names = {"survey": "survey", "scale": "calibration", "audit": "composition_band"}
        years = range(8, 21)
        for shift, radius in ((None, 6), (0, 0), (-4, 2), (3, 6)):
            bands = [(40, 40)] if shift is None else [(35, 40), (40, 45)]
            for size in range(3):
                for ids in combinations(sorted(names), size):
                    models = [names[k] for k in ids]
                    expected = {}
                    for k, t, b in product(range(len(bands)), years, range(-radius, radius+1)):
                        reads = {"survey": t+b+k*(shift or 0), "scale": b, "audit": k}
                        key = tuple(reads[i] for i in ids)
                        expected.setdefault((key, k), []).append((t, b))
                    seen = {}
                    for k in range(len(bands)):
                        for key, first, last, low, high, count in review.intersections(
                                models, years, radius, k, shift or 0):
                            self.assertNotIn((key, k), seen)
                            seen[key, k] = first, last, low, high, count
                    full = {}
                    for key, rows in expected.items():
                        t, b = zip(*rows, strict=True)
                        full[key] = min(t), max(t), min(b), max(b), len(rows)
                    self.assertEqual(seen, full)

    def test_exact_agreement_for_changed_profiles_and_instrument_costs(self):
        rng = Random(8236)
        for i in range(48):
            first = rng.randint(0, 190)
            profile = changed(life_years={"lo": str(first), "hi": str(first + rng.randint(0, 10))},
                              auf_st_per_cy={"lo": "0.25", "hi": "0.65"}, years=str(rng.randint(1, 35)),
                              rate=rng.choice(["0", "0.01", "0.07", "0.000000000000000001", "1"]),
                              price_per_st=rng.choice(["5", "45", "48.000000000000000001", "83", "230"]))
            spec = scenario(profile, auf_band=band(rng.randint(-6, 6)), bias_radius_years=str(rng.randint(0, 4)))
            # Cover every eligibility combination six times, including no
            # eligible signals and the complete three-instrument portfolio.
            for bit, item in enumerate(spec["instruments"]):
                item["authorized"] = bool(i & (1 << bit))
                for fee in ("acquisition_cents", "delay_cents", "disruption_cents"):
                    item[fee] = str(rng.randrange(120000))
            raw = encode(spec)
            with self.subTest(index=i):
                report = saved(profile, raw)
                self.assertNotIn("unavailable", json.loads(report)["result"]["measurements"])
                replay = review.verify(profile, raw, report)["measurement_review"]
                self.assertNotIn("unavailable", replay)
                self.assertEqual(replay["report_sha256"], sha256(report).hexdigest())

    def test_two_readings_fix_the_life_without_granting_authority(self):
        raw = SCENARIO.read_bytes()
        quote = encode(vector())
        report = saved(RAW, raw, quote)
        result = review.verify(RAW, raw, report, quote, observed=["survey=15", "scale=1"])
        check = result.pop("measurement_review")
        self.assertEqual(result, e124.analyze(RAW, quote))
        self.assertEqual(check["report_sha256"], sha256(report).hexdigest())
        self.assertEqual(check["scenario_sha256"], sha256(raw).hexdigest())
        self.assertEqual((check["states"], check["subsets"], check["cells"]), (169, 7, 247))
        self.assertEqual([row["signals"] for row in check["budgets"]], [[], [], ["scale", "survey"]])
        self.assertFalse(check["purchase_authorized"])
        self.assertFalse(result["execution_authorized"])
        self.assertIsNone(result["action"])
        reading = check["conditional"]
        self.assertEqual(reading["states"], 1)
        self.assertEqual(reading["ranges"][0]["life_years"], [14, 14])
        self.assertEqual(reading["ranges"][0]["bias_years"], [1, 1])
        self.assertEqual(reading["net_pv_cents"], result["net_pv_cents"]["14"])
        self.assertEqual(reading["sign"], "positive")
        self.assertEqual(reading["minimax_regret_cents"], [0, 0])
        self.assertEqual(reading["selected_for_budgets"], [2])
        self.assertEqual(reading["last_strictly_negative_price_cents_per_st"], 4283)
        self.assertEqual(reading["first_nonnegative_price_cents_per_st"], 4284)
        self.assertEqual(reading["first_strictly_positive_price_cents_per_st"], 4284)
        self.assertFalse(reading["tie_possible_at_first_nonnegative_price"])
        self.assertEqual(result["first_strictly_positive_price_cents_per_st"], 6178)

    def test_shift_preserves_disjoint_lifetimes_and_open_density_boundary(self):
        profile = changed(auf_st_per_cy={"lo": "0.35", "hi": "0.45"})
        raw = encode(scenario(profile, auf_band=band(3)))
        report = saved(profile, raw)
        value = review.verify(profile, raw, report, observed=["scale=1", "survey=15"])
        cell = value["measurement_review"]["conditional"]
        self.assertEqual([r["life_years"] for r in cell["ranges"]], [[14, 14], [11, 11]])
        self.assertEqual(cell["states"], 2)
        self.assertEqual([r["life_plus_bias_years"] for r in cell["ranges"]], [15, 12])
        self.assertEqual([r["lower_inclusive"] for r in cell["ranges"]], [True, False])
        discount = Fraction(100, 107)
        offer = 400_000_000 * (1 - discount**5) / Fraction(7, 100)
        net = [offer - Fraction(1_600_000_000 * 100, density) * discount**t
               for t, densities in [(14, (35, 40)), (11, (40, 45))] for density in densities]
        self.assertEqual(cell["net_pv_cents"], [floor(min(net)), ceil(max(net))])
        self.assertEqual(cell["sign"], "unresolved")
        self.assertEqual(cell["accept_regret_cents"], [floor(-min(net)), ceil(-min(net))])
        self.assertEqual(cell["reject_regret_cents"], [floor(max(net)), ceil(max(net))])
        # Reprice the actual joint corners. There is no 11-year, 0.35 st/cy case.
        tons = 100_000 * sum(discount**t for t in range(1, 6))

        def at(cents):
            return [amount + (cents - 4500) * tons for amount in net]

        loss = cell["last_strictly_negative_price_cents_per_st"]
        even = cell["first_nonnegative_price_cents_per_st"]
        profitable = cell["first_strictly_positive_price_cents_per_st"]
        self.assertLess(max(at(loss)), 0)
        self.assertGreaterEqual(max(at(loss + 1)), 0)
        self.assertLess(min(at(even - 1)), 0)
        self.assertGreaterEqual(min(at(even)), 0)
        self.assertLessEqual(min(at(profitable - 1)), 0)
        self.assertGreater(min(at(profitable)), 0)

    def test_conflicting_readings_do_not_disclose_a_spurious_result(self):
        raw = SCENARIO.read_bytes()
        report = saved(RAW, raw)
        for observed in (["scale=1", "survey=8"], ["scale=7"], ["audit=1"]):
            with self.assertRaises(review.Conflict) as ctx:
                review.verify(RAW, raw, report, observed=observed)
            self.assertNotIn(ctx.exception.observed, ctx.exception.possible)
            self.assertTrue(ctx.exception.possible)
        for observed in (["scale=0", "scale=0"], ["absent=0"], ["scale=1.0"], ["scale=-0"],
                         ["scale=+1"], ["survey=014"], ["audit=0", "survey=15", "scale=1"]):
            with self.subTest(observed=observed), self.assertRaises(ValueError):
                review.verify(RAW, raw, report, observed=observed)

    def test_zero_at_an_excluded_density_is_a_limit_only(self):
        profile = changed(auf_st_per_cy={"lo": "0.35", "hi": "0.45"}, price_per_st="85", rate="0")
        raw = encode(scenario(profile, auf_band=band(0)))
        report = saved(profile, raw)
        for reading, sign, attained in (("audit=1", "positive", False), ("audit=0", "unresolved", True)):
            cell = review.verify(profile, raw, report, observed=[reading])["measurement_review"]["conditional"]
            self.assertEqual(cell["sign"], sign)
            self.assertEqual(cell["infimum_attained"], attained)
            self.assertIn(0, cell["net_pv_cents"])
            self.assertEqual(cell["minimax_regret_cents"], [0, 0])
        # At $85 every state above 0.40 earns something, but there is no
        # strictly positive lower bound on earnings until $85.01.
        upper = review.verify(profile, raw, report, observed=["audit=1"])["measurement_review"]["conditional"]
        self.assertEqual(upper["first_nonnegative_price_cents_per_st"], 8500)
        self.assertEqual(upper["first_strictly_positive_price_cents_per_st"], 8501)
        self.assertFalse(upper["tie_possible_at_first_nonnegative_price"])
        self.assertEqual(upper["last_strictly_negative_price_cents_per_st"], 7611)

    def test_single_cent_and_subcent_break_even_prices_survive_outward_rounding(self):
        # The three costs straddle a one-cent break-even price. At the
        # offered cent their displayed net intervals all contain zero.
        for cost, even, profit, last, tie in (
                ("0.003999999999999999", 1, 1, None, False),
                ("0.004", 1, 2, None, True),
                ("0.004000000000000001", 2, 2, 1, False)):
            profile = changed(price_per_st="0.01", variable_cost_per_st="0", rate="0",
                              displaced_contribution_per_cy=cost)
            raw = encode(scenario(profile))
            report = saved(profile, raw)
            result = review.verify(profile, raw, report, observed=["scale=0", "survey=9"])
            cell = result["measurement_review"]["conditional"]
            self.assertIn(0, cell["net_pv_cents"])
            self.assertEqual(cell["first_nonnegative_price_cents_per_st"], even)
            self.assertEqual(cell["first_strictly_positive_price_cents_per_st"], profit)
            self.assertEqual(cell["last_strictly_negative_price_cents_per_st"], last)
            self.assertIs(cell["tie_possible_at_first_nonnegative_price"], tie)

    def test_identical_surveys_share_a_bias_and_never_create_a_second_fact(self):
        spec = scenario()
        survey, scale, audit = spec["instruments"]
        spec["instruments"].append({**survey, "id": "clone"})
        scale["expires_at"] = spec["as_of"]
        audit["authorized"] = False
        raw = encode(spec)
        report = saved(RAW, raw)
        result = review.verify(RAW, raw, report, observed=["survey=14", "clone=14"])["measurement_review"]
        self.assertEqual(result["excluded"], {"scale": "expired", "audit": "unauthorized"})
        self.assertEqual(result["conditional"]["ranges"][0]["life_years"], [8, 20])
        self.assertEqual(result["conditional"]["states"], 13)
        self.assertEqual(result["conditional"]["selected_for_budgets"], [])
        self.assertEqual([row["signals"] for row in result["budgets"]], [[], [], []])
        with self.assertRaises(review.Conflict):
            review.verify(RAW, raw, report, observed=["survey=14", "clone=13"])
        for invalid in ("scale=0", "audit=1"):
            with self.assertRaisesRegex(ValueError, "eligible"):
                review.verify(RAW, raw, report, observed=[invalid])

    def test_missing_option_and_zero_deadline_do_not_authorize_anything(self):
        raw = encode(scenario(instruments=[]))
        report = saved(RAW, raw)
        checked = review.verify(RAW, raw, report)["measurement_review"]
        self.assertEqual((checked["subsets"], checked["cells"]), (1, 1))
        self.assertEqual([row["signals"] for row in checked["budgets"]], [[], [], []])
        fallback = review.verify(RAW, raw, report, seconds=0)
        unavailable = fallback.pop("measurement_review")
        self.assertEqual(fallback, e124.analyze(RAW))
        self.assertIn("time", unavailable["unavailable"])
        self.assertFalse(unavailable["purchase_authorized"])
        for field in ("conditional", "budgets", "report_sha256"):
            self.assertNotIn(field, unavailable)
        with self.assertRaises(ValueError):
            review.verify(RAW, raw, report, seconds=float("nan"))
        partial = portfolio.analyze(RAW, raw, seconds=0)
        with self.assertRaisesRegex(e124.QuoteMismatch, "complete"):
            review.verify(RAW, raw, encode({"case": "measurement", "diagnostic_only": True, "result": partial}))

    def test_changed_input_or_altered_report_is_rejected_before_conditioning(self):
        raw = SCENARIO.read_bytes()
        original = saved(RAW, raw)
        for path, value in (("diagnostic_only", 1), ("result.execution_authorized", 0),
                            ("result.quote_sha256", "0"*64), ("result.no_information_cents.0", 0),
                            ("result.measurements.states", 170), ("result.measurements.purchase_authorized", True),
                            ("result.measurements.alternatives.0.cells", True),
                            ("result.measurements.alternatives.1.cost_cents", 1),
                            ("result.measurements.alternatives.3.worst_report.survey", 999),
                            ("result.measurements.alternatives.4.net_reduction_cents.0", 7),
                            ("result.measurements.budgets.2.signals", ["survey", "scale"])):
            obj = review.document(original)
            parts = path.split(".")
            node = obj
            for key in parts[:-1]:
                node = node[int(key) if key.isdigit() else key]
            last = parts[-1]
            node[int(last) if last.isdigit() else last] = value
            with self.subTest(path=path), self.assertRaises(e124.QuoteMismatch) as ctx:
                review.verify(RAW, raw, encode(obj), observed=["scale=99"])
            self.assertIn(path, str(ctx.exception))
        for bad in (b"[]", b" "*(review.REPORT_LIMIT+1), original[:-3], b'{"case":"measurement",'+original[1:],
                    original.replace(b'"cells": 1,', b'"cells": 1.0,', 1),
                    original.replace(b'"states": 169', b'"states": NaN'),
                    original.replace(b'"budget": 0', b'"budget": -0', 1)):
            with self.assertRaises(e124.QuoteMismatch):
                review.verify(RAW, raw, bad)
        with self.assertRaises(e124.QuoteMismatch):
            review.verify(RAW, raw+b" ", original)
        with self.assertRaises(e124.QuoteMismatch):
            review.verify(RAW, raw, original, encode(vector()))
        self.assertNotIn("conditional", review.verify(RAW, raw, original)["measurement_review"])


class Command(unittest.TestCase):
    def run_check(self, status, *words, data=None):
        proc = subprocess.run([*decision_python(), Path(__file__).with_name("check.py"), *words],
                              input=data, capture_output=True, timeout=15, check=False)
        self.assertEqual(proc.returncode, status, proc.stdout + proc.stderr)
        if status == 2:
            self.assertFalse(proc.stdout)
            return None
        try:
            return proc.stdout, json.loads(proc.stdout)
        except json.JSONDecodeError as exc:
            self.fail(f"invalid comparison output at {exc.colno}")

    def test_replay_condition_conflict_tamper_and_recovery(self):
        args = ["measurement", "--profile", PROFILE, "--measurements", SCENARIO]
        report, first = self.run_check(0, *args)
        replay = [*args, "--report", "-"]
        words = [*replay, "--observed", "survey=15", "--observed", "scale=1"]
        raw, checked = self.run_check(0, *words, data=report)
        detail = checked["result"]["measurement_review"]
        self.assertEqual(detail["report_sha256"], sha256(report).hexdigest())
        self.assertEqual(detail["budgets"], first["result"]["measurements"]["budgets"])
        self.assertEqual(detail["conditional"]["ranges"][0]["life_years"], [14, 14])
        self.assertEqual(detail["conditional"]["first_strictly_positive_price_cents_per_st"], 4284)
        self.assertEqual(checked["result"]["first_strictly_positive_price_cents_per_st"], 6178)
        self.assertEqual(checked["result"]["worst_cents"], first["result"]["worst_cents"])
        _, conflict = self.run_check(4, *replay, "--observed", "scale=9", data=report)
        self.assertEqual(conflict["refusals"][0]["code"], "FWASTE-REF-904")
        self.assertEqual(conflict["observed"], {"scale": 9})
        self.assertEqual(conflict["possible"], [{"scale": i} for i in range(-6, 7)])
        self.assertNotIn("result", conflict)
        first["result"]["measurements"]["budgets"][1]["cost_cents"] += 1
        _, bad = self.run_check(8, *words, data=encode(first))
        self.assertEqual(bad["refusals"][0]["code"], "FWASTE-REF-531")
        self.assertIn("budgets.1.cost_cents", bad["unavailable"])
        _, late = self.run_check(8, *words, "--measurement-ms", "0", data=report)
        self.assertEqual(late["refusals"][0]["code"], "FWASTE-REF-531")
        self.assertNotIn("budgets", late["result"]["measurement_review"])
        self.assertNotIn("conditional", late["result"]["measurement_review"])
        self.assertTrue(late["next_actions"])
        _, wrong = self.run_check(8, *words, "--expected-sha256", "0"*64, data=report)
        self.assertEqual(wrong["refusals"][0]["code"], "FWASTE-REF-530")
        again, _ = self.run_check(0, *words, "--expected-sha256", sha256(raw).hexdigest(), data=report)
        self.assertEqual(again, raw)

    def test_readings_require_a_report_and_cannot_be_combined_with_other_modes(self):
        args = ["measurement", "--profile", PROFILE, "--measurements", SCENARIO]
        for words in ([*args, "--observed", "survey=1"], ["measurement", "--profile", PROFILE, "--report", "-"],
                      [*args, "--report", "-", "--quote", "-"], ["texas-review", "--report", "-", "--observed", "a=1"],
                      [*args, "--report", "-", "--reading-years", "15", "--error-years", "2"]):
            with self.subTest(args=words):
                self.run_check(2, *words, data=b"")
