"""BD-236. Check the joint search with a separate exhaustive report table."""
import json
import subprocess
import sys
import unittest
from collections import defaultdict
from contextlib import nullcontext
from fractions import Fraction
from hashlib import sha256
from itertools import combinations, product
from math import ceil, floor
from pathlib import Path
from random import Random
from time import monotonic

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/e2e"))
import e124
import measurement
import portfolio
from decision_replay import check_step, decision_python, step_command
from test_e124 import PROFILE, RAW, bounds, changed, encode, vector

SCENARIO = PROFILE.parents[1] / "bd-236/instruments.json"


def scenario(profile=RAW, **options):
    return {**e124.document(SCENARIO.read_bytes()), "profile_sha256": sha256(profile).hexdigest(), **options}


def band(shift):
    return dict(cut_st_per_cy="0.40", survey_shift_above_years=str(shift))


def oracle(ids, radius, shift):
    # Independently reprice J2. Sample the endpoints and interiors of both
    # bands, including the one-sided limit from above at 0.40 st/cy.
    d = Fraction(100, 107)
    offer = 4_000_000 * (1-d**5) / Fraction(7, 100)
    groups = defaultdict(list)
    bands = [(40,)] if shift is None else [(35, 37, 40), (40, 43, 45)]
    for t, b, k in product(range(8, 21), range(-radius, radius+1), range(len(bands))):
        readings = {"survey": t+b+k*(shift or 0), "scale": b, "audit": k}
        key = tuple(readings[i] for i in ids)
        for auf in bands[k]:
            groups[key].append(offer - Fraction(500000 * 32 * 100, auf) * d**t)
    return {key: (min(values), max(values)) for key, values in groups.items()}


class Joint(unittest.TestCase):
    def test_payoff_ranks_break_fixed_point_ties_in_both_directions(self):
        tiny = Fraction(1, 2**256)
        worlds = [(-1-2*tiny, 1+tiny), (-1, 1+2*tiny), (-tiny, tiny),
                  (0, Fraction(1)), (Fraction(-1), 0), (-1-2*tiny, 1+tiny)]
        indexed, values = measurement.payoff_ranks(worlds)
        self.assertEqual(indexed, [(-4, 3), (-2, 4), (-1, 1), (0, 2), (-2, 0), (-4, 3)])
        self.assertEqual([(values[lo], values[hi]) for lo, hi in indexed], worlds)
        for i, value in values.items():
            self.assertEqual(values[-i], -value)
        # With unrelated denominators a common scale could grow without
        # bound. All these values have the same leading fixed-point key.
        close = [1 + Fraction(1, 2**256+k) for k in (9, 1, 5, 3, 7)]
        indexed, values = measurement.payoff_ranks([(-x, x) for x in close])
        self.assertEqual(indexed, [(-1, 1), (-5, 5), (-3, 3), (-4, 4), (-2, 2)])
        self.assertEqual([values[i] for i in range(1, 6)], sorted(close))

    def test_reciprocal_cut_matches_direct_discounted_volume(self):
        for rate, years in (("0", "1"), ("0.07", "5"), ("0.456789012345678901", "200")):
            with self.subTest(rate=rate):
                raw = changed(life_years=dict(lo="191", hi="200"), rate=rate, years=years,
                              auf_st_per_cy=dict(lo="0.31", hi="0.67"))
                _, q, auf, lives = e124.profile(raw)
                low, high = (e124.payoffs(q, lives, end) for end in auf)
                for cut in (Fraction("0.310000000000000001"), Fraction(2, 5), Fraction("0.669999999999999999")):
                    middle = portfolio.at_cut(low, high, auf, cut, monotonic()+0.1)
                    self.assertEqual(middle, e124.payoffs(q, lives, cut))
                    with self.assertRaisesRegex(TimeoutError, "time budget"):
                        portfolio.at_cut(low, high, auf, cut, monotonic())

    def test_payoff_order_preserves_exact_losses_costs_and_witnesses(self):
        # Repeat and scramble worlds. Some opposite signs differ by less
        # than a float can resolve, and costs need not share the payoff scale.
        rng = Random(236)
        epsilon = Fraction(1, 10**45)
        amounts = [-10000, -1-epsilon, -1, -epsilon, 0, epsilon, 1, 1+epsilon, 10000]
        costs = {"a": Fraction(1, 3), "b": epsilon, "c": 0}
        for _ in range(80):
            worlds = []
            for _ in range(rng.randint(1, 15)):
                pair = tuple(sorted(rng.choices(amounts, k=2)))
                worlds.extend([pair] * rng.randint(1, 5))
            readings = {name: [rng.randrange(4) for _ in worlds] for name in costs}
            expected = []
            for n in range(3):
                for names in combinations(costs, n):
                    cells = defaultdict(list)
                    for pos, pair in enumerate(worlds):
                        cells[tuple(readings[k][pos] for k in names)].extend(pair)
                    # Either accept in every world of the cell or reject in all of them.
                    loss, witness = max((min(max(0, -min(v)), max(0, max(v))), key)
                                        for key, v in cells.items())
                    net = loss + sum(costs[k] for k in names)
                    expected.append(((net, n, names), loss, len(cells), witness,
                                     (min(cells[witness]), max(cells[witness]))))
            actual = list(measurement.alternatives(worlds, readings, costs, 2, monotonic()+0.1))
            self.assertEqual(actual, expected)

    def test_distinct_report_limit_includes_the_empty_portfolio(self):
        # Identical payoffs still have distinct reports. Indexing amounts
        # cannot reduce the number of observations charged to the search.
        worlds = [(-1, 2)] * 1024
        for n in (1023, 1024):
            with self.subTest(n=n):
                rows = measurement.alternatives(worlds[:n], {"a": range(n)}, {"a": 0}, 1, monotonic()+0.1)
                self.assertEqual(next(rows)[2], 1)
                if n == 1023:
                    self.assertEqual(next(rows)[2:4], (1023, (1022,)))
                else:
                    with self.assertRaisesRegex(TimeoutError, "cell budget"):
                        next(rows)
        for length in (1, 3):
            with self.assertRaises(ValueError):
                measurement.joint_cells(worlds[:2], [range(length)], monotonic()+0.1, 1024)

    def test_every_cell_and_subset(self):
        for shift, radius in ((None, 6), (0, 6), (3, 0), (-4, 1), (6, 2)):
            raw = RAW if shift is None else changed(auf_st_per_cy=dict(lo="0.35", hi="0.45"))
            s = scenario(raw, bias_radius_years=str(radius))
            if shift is not None:
                s["auf_band"] = band(shift)
            result = portfolio.analyze(raw, encode(s))
            report = result.pop("measurements")
            self.assertEqual(result, e124.analyze(raw))
            self.assertFalse(report["purchase_authorized"])
            _, q, auf, lives, lo, hi, _ = e124.valuation(raw)
            bands = [(lo, hi)]
            if shift is not None:
                mid = e124.payoffs(q, lives, Fraction(2, 5))
                bands = [(lo, mid), (mid, hi)]
            values, readings = portfolio.worlds(lives, bands, radius, shift or 0,
                                                 {i["id"]: i["model"] for i in s["instruments"]})
            self.assertEqual(report["states"], 13*(2*radius+1)*len(bands))
            rows = {tuple(row["signals"]): row for row in report["alternatives"]}
            self.assertEqual(len(rows), 7)
            losses = []
            for size in range(3):
                for ids in combinations(("audit", "scale", "survey"), size):
                    cells = oracle(ids, radius, shift)
                    self.assertEqual(measurement.joint_cells(values, [readings[i] for i in ids],
                                                            monotonic()+1, 1024), cells)
                    regret = {key: min(max(0, -a), max(0, b)) for key, (a, b) in cells.items()}
                    loss = max(regret.values())
                    if not ids:
                        baseline = loss
                    fee = sum(750 if i == "audit" else 1000 for i in ids)
                    losses.append((loss+fee, size, ids))
                    row = rows[ids]
                    self.assertEqual(row["cells"], len(cells))
                    self.assertEqual(row["cost_cents"], fee*100)
                    self.assertEqual(row["residual_regret_cents"], bounds(loss))
                    self.assertEqual(row["net_reduction_cents"], bounds(baseline-loss-fee))
                    self.assertEqual(row["worst_cost_cents"], bounds(loss+fee))
                    witness = tuple(row["worst_report"][i] for i in ids)
                    self.assertEqual(regret[witness], loss)
                    a, b = cells[witness]
                    self.assertEqual(row["worst_report_net_pv_cents"], [floor(100*a), ceil(100*b)])
                self.assertEqual(report["budgets"][size], dict(rows[min(losses)[2]], budget=size))

    def test_fixed_and_shared_auf(self):
        output = portfolio.analyze(RAW, SCENARIO.read_bytes(), encode(vector()))
        self.assertIsNone(output["action"])
        self.assertFalse(output["execution_authorized"])
        report = output["measurements"]
        self.assertEqual(report["states"], 169)
        self.assertEqual([b["signals"] for b in report["budgets"]], [[], [], ["scale", "survey"]])
        self.assertEqual(report["budgets"][2]["worst_cost_cents"], [200000, 200000])
        raw = changed(auf_st_per_cy=dict(lo="0.35", hi="0.45"))
        s = scenario(raw, auf_band=band(0))
        pair = portfolio.analyze(raw, encode(s))["measurements"]["budgets"][2]
        self.assertEqual(pair["signals"], ["scale", "survey"])
        self.assertEqual(pair["residual_regret_cents"], [164649826, 164649827])
        s.update(auf_band=band(3), bias_radius_years="0")
        pair = portfolio.analyze(raw, encode(s))["measurements"]["budgets"][2]
        self.assertEqual(pair["signals"], ["audit", "survey"])
        self.assertEqual(pair["residual_regret_cents"], [88810010, 88810011])

    def test_joint_fee_tie_and_one_cent_improvement(self):
        # Exact net is -2000 at life zero, +2000 at life one.
        raw = changed(tons_per_year="100", years="1", rate="1", price_per_st="125",
                      life_years=dict(lo="0", hi="1"))
        s = scenario(raw, bias_radius_years="1")
        for delay, expected in (("15001", []), ("15000", []), ("14999", ["scale", "survey"])):
            s["instruments"][0]["delay_cents"] = delay
            winner = portfolio.analyze(raw, encode(s))["measurements"]["budgets"][2]
            self.assertEqual(winner["signals"], expected)
            self.assertEqual(winner["net_reduction_cents"], [int(bool(expected))]*2)

    def test_duplicate_readings_ties_and_no_flip(self):
        s = scenario()
        extra = dict(s["instruments"][0], id="clone")
        s["instruments"].append(extra)
        first = portfolio.analyze(RAW, encode(s))["measurements"]
        self.assertEqual(first["budgets"][2]["signals"], ["clone", "scale"])
        rows = {tuple(a["signals"]): a for a in first["alternatives"]}
        self.assertEqual(rows["clone", "survey"]["cells"], rows["survey",]["cells"])
        self.assertEqual(rows["clone", "survey"]["residual_regret_cents"], rows["survey",]["residual_regret_cents"])
        s["instruments"].reverse()
        second = portfolio.analyze(RAW, encode(s))["measurements"]
        self.assertNotEqual(first.pop("scenario_sha256"), second.pop("scenario_sha256"))
        self.assertEqual(first, second)
        flat = changed(rate="0")
        report = portfolio.analyze(flat, encode(scenario(flat)))["measurements"]
        self.assertEqual([b["signals"] for b in report["budgets"]], [[], [], []])

    def test_authorization_and_half_open_dates(self):
        for fields, reason in (({"authorized": False}, "unauthorized"),
                               ({"expires_at": "2026-12-19T00:00:00Z"}, "expired"),
                               ({"available_from": "2026-12-19T00:00:01Z"}, "not_yet_available")):
            s = scenario()
            s["instruments"][1].update(fields)
            result = portfolio.analyze(RAW, encode(s))["measurements"]
            self.assertEqual(result["excluded"], {"scale": reason})
            self.assertEqual(result["budgets"][2]["signals"], [])
            self.assertTrue(all("scale" not in a["signals"] for a in result["alternatives"]))
        s = scenario()
        s["instruments"][1]["available_from"] = s["as_of"]
        self.assertEqual(portfolio.analyze(RAW, encode(s))["measurements"]["excluded"], {})

    def test_malformed_unbound_and_future_inputs(self):
        for fields in (dict(id="survey"), dict(id=""), dict(model="precision"), dict(delay_cents="-1"),
                       dict(authorized="true"), dict(acquisition_cents=0), dict(disruption_cents="0.1"),
                       dict(available_from="2027-01-01T00:00:00Z"), dict(expires_at="2026-12-18"),
                       dict(model=""), dict(observed_bias="2")):
            s = scenario()
            s["instruments"][1].update(fields)
            with self.assertRaises(ValueError):
                portfolio.analyze(RAW, encode(s))
        for s in (scenario(auf_band=band(0)), scenario(bias_radius_years="7"), scenario(instruments=None)):
            with self.assertRaises(ValueError):
                portfolio.analyze(RAW, encode(s))
        with self.assertRaises(e124.QuoteMismatch):
            portfolio.analyze(changed(rate="0"), SCENARIO.read_bytes())
        with self.assertRaises(e124.QuoteMismatch):
            portfolio.analyze(RAW, encode(scenario(as_of="2026-12-18T00:00:00Z")), encode(vector()))
        with self.assertRaises(e124.QuoteMismatch):
            portfolio.analyze(RAW, SCENARIO.read_bytes(), b"{}")

    def test_resource_withdrawal_keeps_the_quote(self):
        s = scenario()
        s["instruments"].extend(dict(s["instruments"][0], id=f"copy-{i}") for i in range(5))
        large = changed(life_years=dict(lo="0", hi="200"))
        for raw, spec, seconds, why in ((RAW, scenario(), 0, "time"), (large, scenario(large), 0.1, "states"),
                                        (RAW, s, 0.1, "cell")):
            result = portfolio.analyze(raw, encode(spec), seconds=seconds)
            report = result.pop("measurements")
            self.assertIn(why, report["unavailable"])
            self.assertNotIn("budgets", report)
            self.assertNotIn("alternatives", report)
            self.assertEqual(result, e124.analyze(raw))

    def test_fixture_memory(self):
        # Isolate the peak from memory retained by the calling test runner.
        measure = """
import sys, tracemalloc
sys.path.insert(0, sys.argv[1])
from test_portfolio import changed, encode, scenario, band, portfolio
raw = changed(auf_st_per_cy=dict(lo="0.35", hi="0.45"))
spec = encode(scenario(raw, auf_band=band(4)))
tracemalloc.start()
result = portfolio.analyze(raw, spec)
if "unavailable" in result["measurements"]:
    raise AssertionError(result["measurements"]["unavailable"])
print(len(result["measurements"]["budgets"]), tracemalloc.get_traced_memory()[1])
"""
        proc = subprocess.run([*decision_python(), "-c", measure, Path(__file__).resolve().parent],
                              capture_output=True, timeout=15, check=False)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        budgets, peak = map(int, proc.stdout.split())
        self.assertEqual(budgets, 3)
        self.assertLess(peak, 4 << 20)

    def envelope(self, raw):
        try:
            return json.loads(raw)
        except json.JSONDecodeError as exc:
            self.fail(f"invalid measurement envelope at column {exc.colno}")

    def test_incomplete_measurement_cannot_verify_even_its_own_pin(self):
        script = Path(__file__).with_name("check.py")
        base = [*decision_python(), script, "measurement", "--profile", PROFILE, "--measurements", "-"]

        def run(raw, args, *options):
            return subprocess.run([*base, *args, *options], input=raw, capture_output=True,
                                  timeout=15, check=False)

        spec = scenario()
        spec["instruments"].extend(dict(spec["instruments"][0], id=f"extra-{i}") for i in range(5))
        for raw, args, reason in ((encode(spec), [], "cell"),
                                  (SCENARIO.read_bytes(), ["--measurement-ms", "0"], "time")):
            with self.subTest(reason=reason):
                partial = run(raw, args)
                self.assertEqual(partial.returncode, 0, partial.stderr)
                result = self.envelope(partial.stdout)["result"]
                report = result["measurements"]
                self.assertIn(reason, report["unavailable"])
                self.assertFalse(report["purchase_authorized"])
                self.assertNotIn("budgets", report)
                self.assertNotIn("alternatives", report)
                self.assertEqual({k: v for k, v in result.items() if k != "measurements"}, e124.analyze(RAW))
                for pin in (sha256(partial.stdout).hexdigest(), "0" * 64):
                    rejected = run(raw, args, "--expected-sha256", pin)
                    self.assertEqual(rejected.returncode, 8, rejected.stdout + rejected.stderr)
                    reply = self.envelope(rejected.stdout)
                    self.assertEqual(reply["refusals"][0]["code"], "FWASTE-REF-531")
                    self.assertNotIn("observed_sha256", reply)
                    self.assertEqual(reply["result"], result)
                    self.assertIn("Keep the quote", reply["next_actions"][0]["why"])

    def test_pinned_timeout_is_not_the_wrong_digest_step(self):
        root = Path(__file__).resolve().parents[2]
        run = "withdraw-measurement"
        command = step_command("BD-236", 8, "wrong-digest")
        proc = subprocess.run(
            [sys.executable, "-I", "-B", "tests/e2e/harness.py", "step", "--gate", "GATE-MEASURE-01",
             "--bead", "BD-236", "--step", "wrong-digest", "--run-id", run, "--expect", "8",
             "--timeout", "15", "--", *command, "--measurement-ms", "0"],
            cwd=root, text=True, capture_output=True, check=False, timeout=25,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(self.envelope(proc.stdout)["exit_code"], 8)
        with self.assertRaisesRegex(ValueError, "FWASTE-REF-530.*FWASTE-REF-531.*Keep the quote"):
            check_step(proc.stdout, "BD-236", run, "wrong-digest", 8)

    def test_command_and_recovery(self):
        def invoke(spec, status, *args):
            # Invalid flag combinations must exit before reading stdin. Redirect
            # their real input file so the parent never blocks writing an unread pipe.
            with spec.open("rb") if isinstance(spec, Path) else nullcontext() as stream:
                proc = subprocess.run([*decision_python(), Path(__file__).with_name("check.py"),
                                       "measurement", "--profile", PROFILE, "--measurements", "-", *args],
                                      stdin=stream, input=None if stream else spec,
                                      capture_output=True, timeout=15, check=False)
            self.assertEqual(proc.returncode, status, proc.stderr)
            if status == 2:
                self.assertFalse(proc.stdout)
                return
            return self.envelope(proc.stdout)

        spec = SCENARIO.read_bytes()
        first = invoke(spec, 0)
        self.assertTrue(first["diagnostic_only"])
        self.assertEqual(first["result"]["measurements"]["states"], 169)
        bad = invoke(encode(scenario(profile_sha256="0"*64)), 8)
        self.assertEqual(bad["refusals"][0]["code"], "FWASTE-REF-531")
        self.assertTrue(bad["next_actions"])
        for raw in (b"[]", b" "*65537, b'{"x":0,"x":0}', b'{"n":NaN}'):
            invoke(raw, 2)
        invoke(SCENARIO, 2, "--reading-years", "14", "--error-years", "1")
        invoke(SCENARIO, 2, "--quote", "-")
        for limit in ("-1", "101"):
            invoke(SCENARIO, 2, "--measurement-ms", limit)
        no_scenario = subprocess.run([*decision_python(), Path(__file__).with_name("check.py"),
                                      "measurement", "--profile", PROFILE, "--measurement-ms", "1"],
                                     capture_output=True, check=False, timeout=15)
        self.assertEqual((no_scenario.returncode, no_scenario.stdout), (2, b""))
        self.assertIn(b"--measurement-ms requires --measurements", no_scenario.stderr)
        self.assertEqual(invoke(spec, 0, "--measurement-ms", "100"), first)
        self.assertEqual(invoke(spec, 0), first)
