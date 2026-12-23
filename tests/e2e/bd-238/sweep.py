"""Additional BD-238 diagnostic for the built site engine. Run with python3 -I -B tests/e2e/bd-238/sweep.py."""
from fractions import Fraction
import json
from math import ceil, floor
from pathlib import Path
from random import Random
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from replay import ROOT, WASM, canonical, e124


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
    def test_site_batch_against_unrounded_corner_values(self):
        base = json.loads((ROOT / "tests/e2e/gate-decide-01-m0-arm/e124.json").read_bytes())
        cases = list(families())
        self.assertEqual(len(cases), 294)
        checks = list(probes(base, cases))
        self.assertEqual(len(checks), 927)
        for start in range(0, len(checks), 42):
            chunk = checks[start:start+42]
            result = subprocess.run([*WASM, "quotes"], cwd=ROOT, check=True, timeout=120,
                                    input=canonical([c[0] for c in chunk]), capture_output=True)
            self.assertEqual(result.stderr, b"")
            envelopes = json.loads(result.stdout)
            self.assertEqual(len(envelopes), len(chunk))
            for check, env in zip(chunk, envelopes, strict=True):
                with self.subTest(profile=check[0]):
                    self.assertIn("first_profitable_price_per_st", env.get("result") or {}, env)
                    e124.compare_quote(canonical(env), *check)


if __name__ == "__main__":
    unittest.main()
