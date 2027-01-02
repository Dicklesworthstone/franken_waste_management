"""Exercise the profile consumer. Quote-shaped arithmetic vectors are not native run evidence."""
from collections import defaultdict
from contextlib import nullcontext
from fractions import Fraction
import hashlib
import json
from math import ceil, floor
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import e124
import measurement

PROFILE = Path(__file__).resolve().parents[2] / "tests/e2e/gate-decide-01-m0-arm/e124.json"
RAW = PROFILE.read_bytes()


def encode(value):
    return json.dumps(value).encode()


def changed(**changes):
    return encode(dict(e124.document(RAW), **changes))


def bounds(dollars):
    return [floor(100 * dollars), ceil(100 * dollars)]


def priced(baseline, loss):
    delta = baseline - loss
    fee = floor(delta * 100)
    if Fraction(fee, 100) + loss >= baseline:
        fee -= 1
    return dict(regret_cents=bounds(loss), reduction_cents=bounds(delta),
                max_fee_cents=fee if fee >= 0 else None)


def enumerate_loss(worlds, observations):
    # Independent full incidence table. A repeated report about life reveals
    # nothing further about which of the feasible densities is present.
    cells = defaultdict(list)
    for t, payoffs in worlds.items():
        for report in observations(t):
            cells[report].extend(payoffs)
    losses = []
    for values in cells.values():
        accept = max(max(0, -v) for v in values)
        reject = max(max(0, v) for v in values)
        losses.append(min(accept, reject))
    return max(losses)


class Lifetime(unittest.TestCase):
    def test_compare_original_diagnostic_and_published_answers(self):
        table = e124.analyze(RAW)
        original = measurement.challenge()
        self.assertEqual(table["net_pv_cents"], original["net_cents"])
        for k in ("cut_after_year", "bounded_error"):
            self.assertEqual({i: item["regret_cents"] for i, item in table[k].items()}, original[k])
        self.assertEqual(table["separating_cuts"], [13])
        self.assertEqual(table["first_strictly_positive_price_cents_per_st"], 6178)
        self.assertEqual(table["bounded_error"]["6"]["reduction_cents"], [0, 0])
        self.assertIsNone(table["quote_sha256"])
        self.assertIsNone(table["action"])
        self.assertIs(table["lambda_certified"], False)
        self.assertIs(table["execution_authorized"], False)
        self.assertIs(table["waste_acceptance_determination"], False)
        self.assertEqual(e124.analyze(changed(rate="0"))["worst_cents"], [-2000000000] * 2)
        extended = e124.analyze(changed(life_years=dict(lo="8", hi="40")))
        d = Fraction(100, 107)
        for t, expected in ((8, -6879574), (13, -197788), (20, 6064030), (40, 13729575)):
            exact = 4000000 * (1 - d**5) / Fraction(7, 100) - 40000000 * d**t
            self.assertEqual(round(exact), expected)
            self.assertEqual(extended["net_pv_cents"][str(t)], bounds(exact))
            # quote_special.rs rounds half dollars away from zero. The lower
            # outward endpoint at year 40 is exactly $13,729,574.50.
            for c in extended["net_pv_cents"][str(t)]:
                self.assertEqual((-1 if c < 0 else 1) * ((abs(c) + 50) // 100), expected)

    def test_every_report_at_both_auf_ends_and_an_interior_point(self):
        for price, cost, years, tons, displaced, rate, first, last in (
                (45, 5, 5, 100000, 32, "0.07", 8, 20), (60, 3, 3, 72500, 23, "0.1", 0, 15),
                (1, 7, 1, 1200, 19, "0", 20, 20), (30, 0, 8, 135, 10, "0.035", 5, 10)):
            table = e124.analyze(changed(tons_per_year=str(tons), years=str(years), price_per_st=str(price),
                                         variable_cost_per_st=str(cost), rate=rate,
                                         displaced_contribution_per_cy=str(displaced),
                                         auf_st_per_cy=dict(lo="0.35", hi="0.45"),
                                         life_years=dict(lo=str(first), hi=str(last))))
            rate = Fraction(rate)
            annuity = (1 - (1 + rate)**-years) / rate if rate else years
            pv = (price - cost) * tons * annuity
            worlds = {t: [pv - Fraction(tons * years * displaced * 100, d) / (1 + rate)**t
                          for d in (35, 40, 45)] for t in range(first, last + 1)}
            baseline = enumerate_loss(worlds, lambda t: [None])
            self.assertEqual(table["no_information_cents"], bounds(baseline))
            for cut in range(first - 1, last + 1):
                loss = enumerate_loss(worlds, lambda t: [t <= cut])
                self.assertEqual(loss, enumerate_loss(worlds, lambda t: [(t <= cut, t <= cut)]))
                self.assertEqual(table["cut_after_year"][str(cut)], priced(baseline, loss))
            for radius in range(7):
                loss = enumerate_loss(worlds, lambda t: range(t-radius, t+radius+1))
                self.assertEqual(table["bounded_error"][str(radius)],
                                 dict(priced(baseline, loss), reports=len(worlds) + 2 * radius))
            if price == 45:
                self.assertEqual(table["ambiguous_years"], [12, 13, 14, 15])
                self.assertEqual(table["separating_cuts"], [])
                self.assertEqual(table["first_strictly_positive_price_cents_per_st"], 6989)
                self.assertEqual(table["bounded_error"]["0"]["regret_cents"], [164649826, 164649827])

    def test_cent_tie_is_not_strictly_positive_and_tiny_margins_stay_exact(self):
        for price, interval in (("84.99", [-500000] * 2), ("85", [0, 0]),
                                ("85.000000000000000001", [0, 1]), ("85.01", [500000] * 2)):
            r = e124.analyze(changed(rate="0", price_per_st=price))
            self.assertEqual(r["first_nonnegative_price_cents_per_st"], 8500)
            self.assertEqual(r["first_strictly_positive_price_cents_per_st"], 8501)
            self.assertEqual(r["worst_cents"], interval)
            self.assertEqual(r["ambiguous_years"], list(range(8, 21)) if price == "85" else [])
            self.assertEqual(r["separating_cuts"], [])

    def test_every_feasible_reading_retains_auf_uncertainty_and_the_original_quote(self):
        d = Fraction(100, 107)
        pv_tons = 100000 * (1 - d**5) / Fraction(7, 100)
        for auf in ((40,), (35, 40, 45)):
            raw = changed(auf_st_per_cy=dict(lo=f"0.{auf[0]}", hi=f"0.{auf[-1]}"))
            original = e124.analyze(raw)
            for radius in range(7):
                worst_loss = 0
                for reading in range(8-radius, 21+radius):
                    full = e124.analyze(raw, reading=reading, error=radius)
                    cell = full.pop("observation")
                    self.assertEqual(full, original)
                    feasible = [t for t in range(8, 21) if abs(t-reading) <= radius]
                    costs = [Fraction(500000 * 32 * 100, a) * d**t for a in auf for t in feasible]
                    nets = [40 * pv_tons - cost for cost in costs]
                    accept, reject = max(0, -min(nets)), max(0, max(nets))
                    worst_loss = max(worst_loss, min(accept, reject))
                    self.assertEqual(cell["feasible_life_years"], [min(feasible), max(feasible)])
                    self.assertEqual(cell["net_pv_cents"], [floor(100*min(nets)), ceil(100*max(nets))])
                    self.assertEqual(cell["accept_regret_cents"], bounds(accept))
                    self.assertEqual(cell["reject_regret_cents"], bounds(reject))
                    self.assertEqual(cell["minimax_regret_cents"], bounds(min(accept, reject)))
                    self.assertEqual(cell["sign"], "positive" if min(nets) > 0 else
                                     "negative" if max(nets) < 0 else "unresolved")
                    counter = cell["first_strictly_positive_price_cents_per_st"]
                    self.assertGreater((counter-500) * pv_tons, max(costs)*100)
                    self.assertLessEqual((counter-501) * pv_tons, max(costs)*100)
                self.assertEqual(original["bounded_error"][str(radius)]["regret_cents"], bounds(worst_loss))

    def test_reading_with_no_overlap_and_zero_net(self):
        for reading, error in ((1, 6), (27, 6)):
            with self.assertRaises(e124.ConflictingLife):
                e124.analyze(RAW, reading=reading, error=error)
        for reading, error in ((8, -1), (8, 7), (True, 1), (8, None), (None, 1), (8, False)):
            with self.assertRaises(ValueError):
                e124.analyze(RAW, reading=reading, error=error)
        r = e124.analyze(changed(rate="0", price_per_st="85"), reading=10, error=0)["observation"]
        self.assertEqual(r["sign"], "unresolved")
        self.assertEqual(r["first_nonnegative_price_cents_per_st"], 8500)
        self.assertEqual(r["first_strictly_positive_price_cents_per_st"], 8501)
        long = e124.analyze(changed(years="200", life_years=dict(lo="0", hi="200")))
        self.assertEqual(len(long["net_pv_cents"]), 201)

    def test_fee_must_strictly_improve_the_unrounded_loss(self):
        for amount, fee in ((0, None), (Fraction(1, 200), 0), (1, 99), (Fraction(1001, 1000), 100)):
            net = {0: -amount, 1: amount}
            table = measurement.lifetime_table(net, net)
            self.assertEqual(table["cut_after_year"]["0"]["max_fee_cents"], fee)
            self.assertIsNone(table["bounded_error"]["1"]["max_fee_cents"])
        for bad in ({}, {0: 0.0}, {0: True}, {False: 0}, {1: 0, 3: 1}, {0: 1, 1: 0}):
            with self.assertRaises(ValueError):
                measurement.lifetime_table(bad, bad)

    def test_unsupported_profile_never_falls_back_to_the_example(self):
        for raw in (RAW + RAW, RAW.replace(b'"id":', b'"id":"extra","id":'),
                    b" " * e124.LIMIT + RAW, changed(unknown=True), changed(tons_per_year="0"),
                    changed(auf_st_per_cy=dict(lo="0.5", hi="0.1")), changed(years="201"),
                    changed(life_years=dict(lo="7", hi="6")), changed(years="0"),
                    changed(life_years=dict(lo="01", hi="6")), changed(determination=" "),
                    changed(determination="\ud800")):
            with self.assertRaises(ValueError):
                e124.analyze(raw)
        for bad in (True, 1, 0, None, {}, "00", "-0", "-0.0", "+1", "1e5", "0.0000000000000000001",
                    "1/2", "٠", str(2**127)):
            with self.assertRaises(ValueError):
                e124.analyze(changed(rate=bad))


def vector():
    # Boundary input for testing the comparison, never a substitute for a CLI capture.
    return dict(fmt="FMT-ENV-1", verb="quote.special", ok=True, exit=0, world="sim", determinism="bitwise",
                mandate=None, principal=None, plan_digest=None, as_of="2026-12-19T00:00:00Z", receipts=[],
                refusals=[], no_claim=dict.fromkeys(e124.FLAGS, False),
                next_actions=[dict(kind="human", argv=[], why=s) for s in ("Narrow life", "Review price")],
                result={"card": "special_waste_acceptance", "profile": "prof-0091",
                        "kind": "indeterminate", "action": None, "verdict": "indeterminate",
                        "basis": "ContributionPerCy", "criterion": "UniformlyDominant",
                        "lambda": {"certified": False, "per_cy": "32"},
                        "inputs": dict(tons_per_year="100000", years="5", price_per_st="45",
                                       variable_cost_per_st="5", rate="0.07", life_years=dict(lo="8", hi="20"),
                                       auf_st_per_cy=dict(lo="0.4", hi="0.4")),
                        "net_pv": dict(worst=dict(lo="-6879574.44", hi="-6879574.43"),
                                       best=dict(lo="6064029.63", hi="6064029.64")),
                        "robust_accept_price_per_st": "61.78"})


def human(review, counter):
    return [dict(kind="human", argv=[], why=review),
            dict(kind="human", argv=[], why=f"Counter at ${counter}/st or more for positive net value "
                                            "across every stated life and density.")]


def current_vector():
    # Numeric comparison vector for J2. The end-to-end replay exercises real quotes.
    env = vector()
    env["next_actions"] = human("Check remaining life against T* = 13.18 yr. The displayed threshold is rounded. "
                                "Requote with the supported bounds.", "61.78")
    env["result"].update(
        first_profitable_price_per_st="61.78", never_accept_at_or_below_per_st="30.21",
        airspace_cy=dict(lo="1250000.00", hi="1250000.00"),
        displaced_value=dict(lo="40000000.00", hi="40000000.00"),
        annuity_factor=dict(lo="4.10019743", hi="4.10019744"),
        offer_pv=dict(lo="16400789.74", hi="16400789.75"),
        plan=dict(verbs=["quote.special"], effects=[], admissions=[], commit_supported=False,
                  profile_sha256="sha256:" + hashlib.sha256(RAW).hexdigest()))
    return env


class Quote(unittest.TestCase):
    def test_portable_preview_checks_command_authority_and_human_advice_before_pricing(self):
        # Independent boundary vectors. The installed test also checks real process replies.
        def reviewed(name="offer.json", grant="local grant.json", volume=None):
            env = dict(current_vector(), principal="buyer", mandate="read")
            args = ["fwaste", "--world", "sim", "--principal", "buyer", "--mandate", grant,
                    "quote", "special"]
            flags = {"--profile": name}
            if volume:
                flags["--annual-cy"] = volume
                args.extend(["--annual-cy", volume])
            args.extend(["--profile", name, "--as-of", env["as_of"]])
            fields = ("verb", "world", "principal", "mandate", "result", "next_actions", "as_of", "receipts")
            expected = {k: env[k] for k in fields}
            expected.update(argv=args, args=[], flags=flags)
            encoded = json.dumps(expected, sort_keys=True, separators=(",", ":")).encode()
            pin = "sha256:" + hashlib.sha256(b"fwaste\0read_result\0v1\0" + encoded).hexdigest()
            env["result"]["plan"]["read_pin"] = pin
            args[-2:-2] = ["--read-pin", pin]
            env["next_actions"].insert(0, dict(kind="cmd", argv=args, why=e124.PORTABLE))
            return env

        pair = encode(reviewed())
        original = encode(current_vector())
        expected = e124.analyze(RAW, original)
        self.assertEqual(expected["quote_sha256"], hashlib.sha256(original).hexdigest())
        self.assertNotEqual(expected["quote_sha256"], hashlib.sha256(pair).hexdigest())
        self.assertEqual(e124.analyze(RAW, pair), dict(expected, quote_sha256=hashlib.sha256(pair).hexdigest()))
        for i, word in enumerate(reviewed()["next_actions"][0]["argv"]):
            bad = reviewed()
            bad["next_actions"][0]["argv"][i] += "x"
            with self.subTest(i=i, word=word), self.assertRaises(e124.QuoteMismatch):
                e124.analyze(RAW, encode(bad))
        for name in ["../profile", "/some/offer", "./local", "..", "C:\\profile", "a\nb", "<file>"]:
            for bad in [reviewed(name=name), reviewed(grant=name)]:
                with self.subTest(name=name), self.assertRaises(e124.QuoteMismatch):
                    e124.analyze(RAW, encode(bad))
        for path in [("result", "verdict"), ("result", "plan", "read_pin"),
                     ("next_actions", 1, "why"), ("next_actions", 0, "why"),
                     ("next_actions", 0, "kind"), ("mandate",), ("as_of",)]:
            bad = reviewed()
            target = bad
            for key in path[:-1]:
                target = target[key]
            target[path[-1]] = "changed"
            with self.subTest(path=path), self.assertRaises(e124.QuoteMismatch):
                e124.analyze(RAW, encode(bad))
        annual = encode(reviewed(volume="1000000"))
        self.assertEqual(e124.read_quote(annual, annual_cy="1000000")["next_actions"],
                         current_vector()["next_actions"])
        for volume in (None, "1000001"):
            with self.assertRaises(e124.QuoteMismatch):
                e124.read_quote(annual, annual_cy=volume)
        with self.assertRaises(e124.QuoteMismatch):
            e124.analyze(RAW + b" ", pair)

    def test_plans_and_examples_bind_the_file_not_just_its_amounts(self):
        env = current_vector()
        card = env["result"]
        plan = card["plan"]
        self.assertEqual(e124.analyze(RAW, encode(env))["profile"], "prof-0091")
        for data in (RAW + b" ", changed(determination="another reference")):
            with self.assertRaisesRegex(e124.QuoteMismatch, "profile bytes"):
                e124.analyze(data, encode(env))
        for key, bad in (("verbs", ["quote.special", "commit"]), ("effects", ["accept"]),
                         ("admissions", ["hold"]), ("profile_sha256", "sha256:abc"),
                         ("commit_supported", True), ("commit_supported", 0), ("grant", True)):
            with self.subTest(key=key, value=bad), self.assertRaisesRegex(e124.QuoteMismatch, "read-only"):
                e124.analyze(RAW, encode(dict(env, result=dict(card, plan={**plan, key: bad}))))
        for key in plan:
            without = {k: v for k, v in plan.items() if k != key}
            with self.subTest(missing=key), self.assertRaises(e124.QuoteMismatch):
                e124.analyze(RAW, encode(dict(env, result=dict(card, plan=without))))
        card["example"] = dict(scope="synthetic", name="fwaste:example/e124", profile_sha256=plan["profile_sha256"])
        self.assertIsNone(e124.analyze(RAW, encode(env))["action"])
        del card["plan"]
        self.assertIsNone(e124.analyze(RAW, encode(env))["action"])
        for key, value in (("scope", "pilot"), ("name", "elsewhere"), ("profile_sha256", "")):
            example = {**card["example"], key: value}
            with self.subTest(key=key), self.assertRaisesRegex(e124.QuoteMismatch, "example"):
                e124.analyze(RAW, encode(dict(env, result=dict(card, example=example))))
        data = changed(determination="different authority")
        card["example"]["profile_sha256"] = "sha256:" + hashlib.sha256(data).hexdigest()
        with self.assertRaisesRegex(e124.QuoteMismatch, "example"):
            e124.analyze(data, encode(env))

    def test_human_review_and_supporting_figures_cannot_contradict_the_card(self):
        for field in ("annuity_factor", "airspace_cy", "offer_pv", "displaced_value"):
            for side in ("lo", "hi", None):
                card = current_vector()
                if side:
                    card["result"][field][side] = "0.00"
                else:
                    del card["result"][field]
                with self.subTest(field=field, side=side), self.assertRaises(e124.QuoteMismatch):
                    e124.analyze(RAW, encode(card))
        for i, replacement in ((0, "Survey the lifetime first, it is cheapest."),
                               (0, current_vector()["next_actions"][0]["why"].replace("13.18", "13.19")),
                               (1, "Accept at any price."), (1, human("", "61.77")[1]["why"])):
            env = current_vector()
            env["next_actions"][i]["why"] = replacement
            with self.subTest(replacement=replacement), self.assertRaisesRegex(e124.QuoteMismatch, "human review"):
                e124.analyze(RAW, encode(env))
        env = current_vector()
        for key in ("annuity_factor", "airspace_cy", "offer_pv", "displaced_value"):
            del env["result"][key]
        with self.assertRaisesRegex(e124.QuoteMismatch, "annuity"):
            e124.analyze(RAW, encode(env))
        env = current_vector()
        del env["result"]["first_profitable_price_per_st"]
        with self.assertRaisesRegex(e124.QuoteMismatch, "separate"):
            e124.analyze(RAW, encode(env))

    def test_both_strict_price_boundaries_exclude_a_tie(self):
        raw = changed(rate="0", price_per_st="85")
        env = vector()
        card = env["result"]
        card["inputs"].update(rate="0", price_per_st="85")
        card.update(net_pv={k: dict(lo="0.00", hi="0.00") for k in ("worst", "best")},
                    robust_accept_price_per_st="85.00", first_profitable_price_per_st="85.01",
                    never_accept_at_or_below_per_st="84.99")
        review = "The offer breaks even throughout the stated ranges. Review the price before deciding."
        env["next_actions"] = human(review, "85.01")
        self.assertEqual(e124.analyze(raw, encode(env))["first_nonnegative_price_cents_per_st"], 8500)
        for wrong in (human(review, "85.00"), human("Narrow the remaining life to decide.", "85.01")):
            with self.subTest(actions=wrong), self.assertRaisesRegex(e124.QuoteMismatch, "human review"):
                e124.analyze(raw, encode(dict(env, next_actions=wrong)))
        for key, value in (("robust_accept_price_per_st", "85.01"),
                           ("first_profitable_price_per_st", "85.00"),
                           ("never_accept_at_or_below_per_st", "85.00"),
                           ("never_accept_at_or_below_per_st", None)):
            changed_card = {**card, key: value}
            with self.subTest(field=key, value=value), self.assertRaises(e124.QuoteMismatch):
                e124.analyze(raw, encode({**env, "result": changed_card}))
        for key in ("robust_accept_price_per_st", "first_profitable_price_per_st",
                    "never_accept_at_or_below_per_st"):
            with self.subTest(missing=key), self.assertRaises(e124.QuoteMismatch):
                e124.analyze(raw, encode({**env, "result": {k: v for k, v in card.items() if k != key}}))

    def test_each_price_uses_its_own_corner(self):
        env = current_vector()
        self.assertEqual(e124.analyze(RAW, encode(env))["first_strictly_positive_price_cents_per_st"], 6178)
        env["result"]["never_accept_at_or_below_per_st"] = "61.77"
        with self.assertRaisesRegex(e124.QuoteMismatch, "strictly negative"):
            e124.analyze(RAW, encode(env))

    def test_strict_price_and_both_robust_verdicts_at_zero_rate(self):
        for price, action, net in (("45", "reject", "-20000000.00"), ("85", None, "0.00"),
                                   ("85.01", "accept", "5000.00")):
            raw = changed(rate="0", price_per_st=price)
            env = vector()
            card = env["result"]
            card["inputs"].update(rate="0", price_per_st=price)
            card["net_pv"] = {key: dict(lo=net, hi=net) for key in ("worst", "best")}
            if action:
                card.update(action=action, kind="robust", verdict=f"robust_{action}")
                env["next_actions"] = env["next_actions"][1:] if action == "reject" else []
            card["robust_accept_price_per_st"] = "85.00"
            with self.assertRaisesRegex(e124.QuoteMismatch, "strictly positive"):
                e124.analyze(raw, encode(env))
            card["robust_accept_price_per_st"] = "85.01"
            self.assertIsNone(e124.analyze(raw, encode(env))["action"])

    def test_mismatched_or_unsafe_quote(self):
        for path, value in (("world", "reality"), ("verb", "other"), ("ok", 1), ("exit", False),
                            ("as_of", "2026-02-30T10:00:00Z"), ("no_claim.execution_authorized", 0),
                            ("result.profile", "other"), ("result.inputs.rate", "0.08"),
                            ("result.lambda.certified", True), ("result.lambda.per_cy", "33"),
                            ("result.action", "accept"), ("result.basis", "Gross"), ("next_actions", []),
                            ("result.net_pv.best.lo", "6064029.64"), ("result.net_pv.worst.hi", "0.00"),
                            ("result.robust_accept_price_per_st", "61.77")):
            env = vector()
            node = env
            *parts, key = path.split(".")
            for part in parts:
                node = node[part]
            node[key] = value
            with self.subTest(path=path), self.assertRaises(e124.QuoteMismatch):
                e124.analyze(RAW, encode(env))
        for data in (b"{}", encode(vector()).replace(b'"exit": 0', b'"exit": -0'), encode(vector())[:-1]):
            with self.assertRaises(e124.QuoteMismatch):
                e124.analyze(RAW, data)

    def test_cli_failures_and_recovery(self):
        def cli(data, status, *args):
            with data.open("rb") if isinstance(data, Path) else nullcontext() as stream:
                p = subprocess.run([sys.executable, "-I", "-B", str(Path(__file__).with_name("check.py")),
                                    "measurement", "--profile", *args], stdin=stream,
                                   input=None if stream else data, capture_output=True, check=False, timeout=15)
            self.assertEqual(p.returncode, status, p.stderr)
            if status == 2:
                self.assertFalse(p.stdout)
                return
            try:
                output = json.loads(p.stdout)
            except json.JSONDecodeError as exc:
                self.fail(f"invalid measurement output {exc}")
            self.assertEqual("result" in output, status == 0)
            return output

        no_approval = e124.document(RAW)
        del no_approval["determination"]
        for raw, code in ((encode(no_approval), 808), (changed(displaced_basis="gross"), 122),
                          (changed(objective="internalization_rate"), 174), (changed(objective="local"), 185)):
            output = cli(raw, 3, "-")
            self.assertEqual(output["refusals"], [dict(code=f"FWASTE-REF-{code}")])
            self.assertTrue(output["next_actions"][0]["why"])
        cli(b"[]", 2, "-")
        cli(PROFILE, 2, "-", "--quote", "-")
        cli(PROFILE, 2, "-", "--reading-years", "8")
        cli(PROFILE, 2, "-", "--error-years", "1")
        bad_reading = cli(RAW, 4, "-", "--reading-years", "22", "--error-years", "1")
        self.assertEqual(bad_reading["refusals"][0]["code"], "FWASTE-REF-904")
        self.assertEqual((bad_reading["profile_years"], bad_reading["reported_years"]), ([8, 20], [21, 23]))
        self.assertTrue(bad_reading["next_actions"][0]["why"])
        cli(b"", 5, str(PROFILE.with_name("missing-profile.json")))
        args = str(PROFILE), "--quote", "-"
        bad = cli(b"{}", 8, *args)
        self.assertEqual(bad["refusals"], [dict(code="FWASTE-REF-531")])
        unsafe = current_vector()
        unsafe["result"]["plan"]["commit_supported"] = True
        refused = cli(encode(unsafe), 8, *args)
        self.assertEqual(refused["refusals"], [dict(code="FWASTE-REF-531")])
        self.assertIn("quote special --plan", refused["next_actions"][0]["why"])
        instruments = PROFILE.parents[1] / "bd-236/instruments.json"
        for extra in (("--measurements", str(instruments)),
                      ("--measurements", str(instruments), "--report", str(instruments))):
            result = cli(encode(unsafe), 8, *args, *extra)
            self.assertEqual(result["refusals"], [dict(code="FWASTE-REF-531")])
            self.assertIn("read-only", result["unavailable"])
        self.assertIsNone(cli(encode(current_vector()), 0, *args)["result"]["action"])
        data = encode(vector())
        out = cli(data, 0, *args)
        reading = cli(data, 0, *args, "--reading-years", "14", "--error-years", "1")
        self.assertEqual(reading["result"].pop("observation")["sign"], "unresolved")
        self.assertEqual(out, reading)
        cli(b"{}", 8, *args, "--reading-years", "22", "--error-years", "1")
        self.assertIs(out["diagnostic_only"], True)
        self.assertEqual(out["result"]["quote_sha256"], hashlib.sha256(data).hexdigest())
        self.assertEqual(cli(RAW, 0, "-")["result"], e124.analyze(RAW))
