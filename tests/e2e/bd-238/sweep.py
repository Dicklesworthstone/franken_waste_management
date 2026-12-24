"""Additional BD-238 diagnostic for the built site engine. Run with python3 -I -B tests/e2e/bd-238/sweep.py."""
from decimal import Decimal
from fractions import Fraction
import json
from math import ceil, floor
from pathlib import Path
from random import Random
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from replay import ROOT, WASM, canonical, check, e124, rounded_life


def families():
    for term in (1, 2, 3, 5, 12, 30, 99, 200):
        for rate in ("0", "0.01", "0.03", "0.07", "0.125", "0.25", "0.6"):
            for low, high in ((0, 200), (term, term), (8, 20)):
                yield term, low, high, rate, "0.40", "0.40", "5", "32", "100000"

    rng = Random(124)
    for _ in range(126):
        term = rng.randint(1, 200)
        low, high = sorted(rng.choices(range(201), k=2))
        a, b = sorted(rng.choices(range(1, 501), k=2))
        yield (term, low, high, e124.money(rng.randint(0, 60)), e124.money(a), e124.money(b),
               e124.money(rng.randint(0, 2000)), e124.money(rng.randint(1, 6000)),
               str(rng.choice([1, 10, 1070, 100000, 1245152])))


def probes(base, cases):
    for n, low, high, r, a, b, cost, value, tons in cases:
        factor = 1 + Fraction(r)
        annuity = sum(factor**-k for k in range(1, n+1))

        def root(life, density):
            displaced = Fraction(value) * n / (Fraction(density) * factor**life)
            return 100 * (Fraction(cost) + displaced / annuity)

        worst, best = root(low, a), root(high, b)
        first, strict, loss = ceil(worst), floor(worst) + 1, ceil(best) - 1
        prices = dict(first_nonnegative_price_cents_per_st=first,
                      first_strictly_positive_price_cents_per_st=strict)
        for price in sorted({first-1, first, strict, loss, loss+1}):
            if price <= 0:
                continue
            p = dict(base, years=str(n), tons_per_year=tons, life_years=dict(lo=str(low), hi=str(high)),
                     rate=r, auf_st_per_cy=dict(lo=a, hi=b), variable_cost_per_st=cost,
                     displaced_contribution_per_cy=value, price_per_st=e124.money(price))
            pv_per_cent = Fraction(tons) * annuity / 100
            yield p, (price-worst) * pv_per_cent, (price-best) * pv_per_cent, prices, loss+1


class CentSweep(unittest.TestCase):
    def setUp(self):
        self.base = json.loads((ROOT / "tests/e2e/gate-decide-01-m0-arm/e124.json").read_bytes())

    def quotes(self, cases):
        for start in range(0, len(cases), 42):
            batch = cases[start:start+42]
            result = subprocess.run([*WASM, "quotes"], cwd=ROOT, check=True, timeout=120,
                                    input=canonical(batch), capture_output=True)
            self.assertEqual(result.stderr, b"")
            envelopes = json.loads(result.stdout)
            self.assertEqual(len(envelopes), len(batch))
            yield from zip(batch, envelopes, strict=True)

    def test_discount_denominators_cancel_at_nonzero_cents(self):
        # Make tonnage divisible by every discount denominator. Each
        # discounted payment and the displaced amount land on exact cents.
        cases = [dict(self.base, price_per_st=price, years=str(n), rate=e124.money(rate),
                      tons_per_year=str((100+rate)**max(n, t)), life_years=dict(lo=str(t), hi=str(t)))
                 for rate in (1, 3, 7, 13, 15, 20, 25, 50)
                 for n, t in ((1, 0), (1, 1), (1, 2), (1, 3), (2, 1), (3, 3), (5, 2))
                 for price in ("84.99", "85", "85.01", "121.50")]
        self.assertEqual(len(cases), 224)
        for p, env in self.quotes(cases):
            with self.subTest(profile=p):
                card = check("cent", p, 0, canonical(env))["result"]
                _, q, *_, pv_tons = e124.valuation(canonical(p))
                cents = (q["price_per_st"] - q["variable_cost_per_st"]) * pv_tons * 100
                self.assertEqual(cents.denominator, 1)
                amount = e124.money(cents.numerator)
                self.assertEqual(card["offer_pv"], {"lo": amount, "hi": amount})
                for edge in ("worst", "best"):
                    bounds = card["net_pv"][edge]
                    self.assertEqual(bounds["lo"], bounds["hi"])

    def test_exact_half_hundredths_and_their_neighbours(self):
        one = dict(self.base, years="1", tons_per_year="1", life_years={"lo": "0", "hi": "1"},
                   variable_cost_per_st="0", displaced_contribution_per_cy="1",
                   auf_st_per_cy={"lo": "1", "hi": "1"})
        cases = []
        # For b = f^8 and price f^(8-k), T* = k/8 exactly.
        for f in map(Decimal, ("1.01", "1.05", "1.1", "1.2", "1.25", "1.5", "2", "3", "5", "10")):
            for k in (1, 3, 5, 7):
                price = f**(8-k)
                mid = dict(one, rate=format(f**8-1, "f"), price_per_st=format(price, "f"))
                cases.append(mid)
                if f == Decimal("1.1"):
                    for delta in (Decimal("-1e-18"), Decimal("1e-18")):
                        cases.append(dict(mid, price_per_st=format(price + delta, "f")))
                    # Two payments. The factor (1 + b) cancels, leaving T* = 1 + k/8.
                    cases.append(dict(one, years="2", life_years={"lo": "1", "hi": "2"},
                                      rate=format(f**8-1, "f"), price_per_st=format(2*price, "f"),
                                      displaced_contribution_per_cy=format(1+f**8, "f")))
        # A reduced fortieth root. T* = 1/40 at b = 2^40.
        cases.append(dict(one, rate=str(2**40-1), displaced_contribution_per_cy="0.0000000001",
                          price_per_st=format(Decimal(2**39).scaleb(-10), "f")))
        self.assertEqual(len(cases), 53)
        self.check_interior_measurements(cases)

    def test_near_zero_rates_keep_the_exact_interior_measurement(self):
        cases = [dict(self.base, years=str(n), life_years={"lo": "0", "hi": str(n+1)},
                      price_per_st="85", rate="0." + "0" * (k-1) + "1")
                 for n in (1, 2, 3, 5) for k in (10, 14, 15, 16, 17, 18)]
        cases += [dict(cases[0], rate="0.0000000000000001", price_per_st=price)
                  for price in ("84.999999999999996", "85.000000000000004")]
        self.assertEqual(len(cases), 26)
        self.check_interior_measurements(cases)

    def check_interior_measurements(self, cases):
        for p, env in self.quotes(cases):
            with self.subTest(profile=p):
                _, q, densities, life, low, high, pv_tons = e124.valuation(canonical(p))
                self.assertLess(low[life[0]], 0)
                self.assertGreater(high[life[-1]], 0)
                expected = rounded_life(q, densities[0], life[-1], pv_tons)
                card = check("interior", p, 0, canonical(env))["result"]
                self.assertEqual(card["flips"][0]["t_star_years"], expected)
                self.assertIs(card["flips"][0]["inside_life_set"], True)

    def test_longest_contract_on_either_side_of_the_mean_payment_time(self):
        cases = [dict(self.base, years=str(n), life_years={"lo": str(t), "hi": str(t)},
                      price_per_st="85", rate="0.000000000000000001")
                 for n, t in [(1, 1), (3, 2), (5, 3), (199, 100), (200, 100), (200, 101), (200, 200)]]
        for p, env in self.quotes(cases):
            with self.subTest(profile=p):
                check("near-zero-long", p, 0, canonical(env))

    def test_site_batch_against_unrounded_corner_values(self):
        cases = list(families())
        self.assertEqual(len(cases), 294)
        checks = list(probes(self.base, cases))
        self.assertEqual(len(checks), 927)
        for expected, (p, env) in zip(checks, self.quotes([c[0] for c in checks]), strict=True):
            with self.subTest(profile=p):
                self.assertIn("first_profitable_price_per_st", env.get("result") or {}, env)
                e124.compare_quote(canonical(env), *expected)


if __name__ == "__main__":
    unittest.main()
