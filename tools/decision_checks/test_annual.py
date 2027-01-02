"""Independent capacity and discount checks for saved E124 timing answers."""
from fractions import Fraction as Q
from itertools import product
from math import ceil, floor
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import annual
import e124

EXAMPLE = Path(__file__).resolve().parents[2] / "tests/e2e/gate-decide-01-m0-arm/e124.json"
RAW = EXAMPLE.read_bytes()
CUT = "2026-03-31T23:59:59Z"


class Timing(unittest.TestCase):
    def test_cumulative_schedule_matches_stepwise_admission_or_disallows_the_whole_offer(self):
        _, terms, _, _ = e124.profile(RAW)
        feasible = impossible = 0
        for life, duration, flow, tons, density in product(range(7), range(1, 7), (1, 2, 7), (1, 2, 5),
                                                           (Q(1, 2), Q(1), Q(3, 2))):
            q = dict(terms, years=duration, tons_per_year=Q(tons))
            remaining = life * flow
            rows = []
            for year in range(1, max(life, duration) + 1):
                delivery = tons / density if year <= duration else Q()
                if delivery > remaining:
                    impossible += 1
                    with self.assertRaises(e124.QuoteMismatch):
                        list(annual.schedule(q, flow, life, density))
                    break
                remaining -= delivery
                keep = min(remaining, flow)
                remaining -= keep
                rows.append((year, delivery, keep, flow - keep, remaining))
            else:
                feasible += 1
                schedule = list(annual.schedule(q, flow, life, density))
                self.assertEqual([(y["year"], y["offer"], y["retained"], y["displaced"], y["remaining"])
                                  for y in schedule], rows)
                self.assertEqual(sum(y["displaced"] for y in schedule), duration * tons / density)
        self.assertEqual(feasible + impossible, 1134)
        self.assertGreater(min(feasible, impossible), 200)

    def test_the_last_two_years_and_the_reported_crossing(self):
        _, terms, (density, _), _ = e124.profile(RAW)
        years = list(annual.schedule(terms, Q(1000000), 10, density))
        self.assertEqual([y["displaced_contribution"] for y in years], [0]*8 + [8000000, 32000000])
        payments = [y["offer_contribution"] - y["displaced_contribution"] for y in years]
        _, exact = annual.present(payments, Q("1.07"))
        self.assertEqual((floor(exact*100), ceil(exact*100)), (-421785755, -421785754))
        for rate, sign in (("0.1058", "loss"), ("0.105801", "loss"), ("0.105802", "gain")):
            shown, value = annual.present(payments, 1 + Q(rate))
            self.assertEqual(shown["sign"], sign)
            self.assertEqual(value > 0, sign == "gain")
            one_date = payments[:5] + [Q()]*4 + [Q(-40000000)]
            self.assertEqual(annual.present(one_date, 1 + Q(rate))[0]["sign"], "gain")

    def test_the_long_horizon_enclosure_does_not_hide_a_negative_cash_flow(self):
        for amount in (Q(-1, 3), Q(1, 3), Q(-100001), Q(1, 10**14)):
            cash = [Q()]*199 + [amount]
            for rate in (Q("0.07"), Q("0.6")):
                result, exact = annual.present(cash, 1 + rate)
                wire = result["representation"]
                self.assertEqual(wire["kind"], "interval")
                self.assertEqual(exact, amount/(1+rate)**200)
                self.assertEqual(wire["hi"]["quantum"], "0.000001")
                self.assertLessEqual(Q(wire["lo"]["amount"]), exact)
                self.assertGreaterEqual(Q(wire["hi"]["amount"]), exact)
                if rate == Q("0.6"):
                    self.assertEqual(result["sign"], "unresolved")
        result, exact = annual.present([Q("0.004"), Q("-0.004")], Q(1))
        self.assertEqual((result["sign"], exact), ("tie", 0))
        self.assertEqual(annual.quantity(Q(-1, 3), annual.USD)["lo"]["amount"], "-0.333333333334")

    def test_only_the_answer_limit_increases(self):
        large = b" " * e124.LIMIT + RAW
        with self.assertRaises(ValueError):
            e124.profile(large)
        with self.assertRaises(e124.QuoteMismatch):
            e124.read_quote(large)
        for data in (b'{"exit":0,"exit":0}', b'{"amount":3.5}', b"{} {}", b"[]"):
            with self.assertRaises(ValueError):
                e124.document(data, limit=annual.ANSWER_LIMIT)

    def test_cli_requires_an_explicit_volume_cut_and_successful_answer(self):
        command = [sys.executable, "-I", "-B", str(Path(__file__).with_name("check.py")),
                   "measurement", "--profile", str(EXAMPLE), "--annual-cy", "1000000"]
        common = ["--quote", "-", "--as-of", CUT]
        for args, expected in [([], 2), (common[:2], 2), (common[2:], 2), (common + ["--reading-years", "1",
                                  "--error-years", "0"], 2), (common, 8)]:
            call = subprocess.run([*command, *args], input=b"{}", capture_output=True, timeout=45)
            self.assertEqual(call.returncode, expected, call.stderr)
            if expected == 8:
                self.assertIn(b"FWASTE-REF-531", call.stdout)
                self.assertIn(b"--annual-cy", call.stdout)


if __name__ == "__main__":
    unittest.main()
