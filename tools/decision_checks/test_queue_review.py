"""Check private task assembly and the separation of Texas review from queue ranking."""

import json
import runpy
import subprocess
import sys
import unittest
from contextlib import redirect_stdout
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from io import StringIO
from itertools import combinations
from math import ceil, floor
from pathlib import Path
from random import Random

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check
import contradictions as audit
import queue_review as bridge
import texas
import texas_review as reader
import texas_source
from test_e124 import PROFILE, RAW, current_vector, vector

SCENARIO = Path(__file__).resolve().parents[2] / "tests/e2e/bd-234/scenario.json"


def wire(obj):
    return json.dumps(obj, sort_keys=True).encode() + b"\n"


class Assembly(unittest.TestCase):
    def test_runner_transmits_exact_empty_and_multi_buffer_streams(self):
        run = runpy.run_path(str(SCENARIO.parents[1] / "harness.py"))["run"]
        for payload in (b"", bytes(range(256)) * 1024):
            code, out, err, expired = run(["cat"], 15, input_bytes=payload)
            self.assertEqual((code, err, expired), (0, b"", False))
            self.assertEqual(out, payload)

    def setUp(self):
        self.spec = audit.parse(SCENARIO.read_bytes())
        self.source = {"digest_sha256": self.spec["digest_sha256"].copy(), "findings": []}
        for key in self.spec["source_tasks"]:
            _, kind, site = key.split("-")
            self.source["findings"].append(
                {"id": key, "sites": ["site:ghgrp-" + site], "kind": kind, "resolver": "Use the original filing."}
            )
        self.key = self.source["findings"][0]["id"]

    def test_only_assumptions_come_from_the_scenario(self):
        original = deepcopy(self.source)
        queue = bridge.scenario_queue(self.source, wire(self.spec))
        items, _ = audit.queue_items(queue)
        self.assertEqual(len(items), 24)
        for row, finding in zip(items[:10], self.source["findings"], strict=True):
            inputs = self.spec["source_tasks"][finding["id"]]
            self.assertEqual(row, dict(inputs, task={**inputs["task"], **finding}))
        self.assertEqual(items[10:], self.spec["other_tasks"])
        self.assertEqual(self.source, original)

    def test_reject_changed_source_set_aliases_and_overrides(self):
        s = self.spec
        entries = s["source_tasks"]
        one = entries[self.key]
        with self.assertRaises(bridge.Refusal) as mismatch:
            bridge.scenario_queue(self.source, wire(dict(s, digest_sha256={})))
        self.assertEqual((mismatch.exception.code, mismatch.exception.status), (530, 8))
        for bad in (
            dict(s, source_tasks={}),
            dict(s, source_tasks={**entries, "foreign": one}),
            dict(s, source_tasks={**entries, self.key: None}),
            dict(s, other_tasks={}),
            dict(s, extra=True),
        ):
            with self.assertRaises(ValueError):
                bridge.scenario_queue(self.source, wire(bad))
        for field in ("id", "kind", "sites", "resolver"):
            forged = dict(one, task=dict(one["task"], **{field: "foreign"}))
            with self.assertRaises(ValueError):
                bridge.scenario_queue(self.source, wire(dict(s, source_tasks={**entries, self.key: forged})))
        for raw in (b'{"source_tasks":{}, "source_tasks":{}}', b'{"score":0.1}', b"null"):
            with self.assertRaises(ValueError):
                bridge.scenario_queue(self.source, raw)
        s["other_tasks"][0]["task"]["id"] = self.key
        with self.assertRaisesRegex(ValueError, "duplicate"):
            audit.queue_items(bridge.scenario_queue(self.source, wire(s)))

    def test_bad_inputs_never_start_a_native_run(self):
        # Use an existing directory. A write would be an error even if the mirror were missing.
        args = {"directory": SCENARIO.parent, "binary": "fwaste-mirror", "scenario": wire(self.spec)}
        with self.assertRaisesRegex(bridge.Refusal, "new private queue"):
            bridge.rank(self.source, None, **args)
        with self.assertRaisesRegex(ValueError, "one queue input"):
            bridge.rank(self.source, b"[]", **args)
        self.spec["other_tasks"][0]["task"]["cost_lo_usd"] = "251"
        with self.assertRaisesRegex(ValueError, "economics"):
            bridge.rank(self.source, None, **{**args, "scenario": wire(self.spec)})

    def test_a_quote_later_on_the_mirror_date_cannot_move_an_earlier_review(self):
        at = "2026-12-02T00:00:01Z"
        args = RAW, wire(dict(vector(), as_of=at)), "task:example-e124", 1
        with self.assertRaises(bridge.Refusal) as refused:
            bridge.lifetime_measurement(*args, cut="2026-12-02T00:00:00Z")
        self.assertEqual((refused.exception.code, refused.exception.status), (253, 5))
        self.assertIn(at, refused.exception.remedy)
        self.assertEqual(bridge.lifetime_measurement(*args, cut=at), bridge.lifetime_measurement(*args))

    def test_lifetime_only_fills_the_named_unpriced_scenario_task(self):
        # These quote vectors exercise arithmetic. The e2e script uses the real binary.
        quote = wire(dict(vector(), as_of="2026-12-02T00:00:00Z"))
        task_id = "task:example-e124"
        price = bridge.lifetime_measurement(RAW, quote, task_id, 1)
        self.assertEqual(price["residual_regret_cents"], [88810010, 88810011])
        self.assertEqual(price["max_fee_cents"], 517592952)
        self.assertEqual(price["quote_sha256"], sha256(quote).hexdigest())
        self.assertEqual(price["profile_sha256"], sha256(RAW).hexdigest())
        self.assertFalse(price["execution_authorized"] or price["lambda_certified"])
        self.assertIsNone(price["action"])
        priced = bridge.scenario_queue(self.source, wire(self.spec))
        self.assertEqual(bridge.scenario_queue(self.source, wire(self.spec), measurement=price), priced)
        items = self.spec["other_tasks"]
        row = next(i for i in items if i["task"]["id"] == task_id)
        expected = row["task"].pop("value")
        self.assertEqual(price["value"], expected)
        with self.assertRaises(bridge.Refusal):
            bridge.bind_measurement(items, price)
        self.assertNotIn("value", row["task"])
        self.assertEqual(bridge.scenario_queue(self.source, wire(self.spec), measurement=price), priced)
        self.assertNotIn("value", row["task"])
        no_benefit = bridge.lifetime_measurement(RAW, quote, task_id, 6)
        self.assertIsNone(no_benefit["max_fee_cents"])
        self.assertEqual(no_benefit["value"], {"kind": "regret_reduction", "lo_usd": "0.00", "hi_usd": "0.00"})

    def test_stated_costs_are_subtracted_once_before_rounding_and_never_change_rank(self):
        key = "task:example-e124"
        quote = wire(dict(vector(), as_of="2026-12-02T00:00:00Z"))
        # Enumerate the feasible reports directly, independently of the two-corner calculation.
        discount = Fraction(100, 107)
        offer = 4_000_000 * sum(discount**i for i in range(1, 6))
        worlds = {year: offer - 40_000_000 * discount**year for year in range(8, 21)}

        def loss(values):
            return min(max(max(-v, 0) for v in values), max(max(v, 0) for v in values))

        for radius in range(7):
            residual = max(
                loss([v for t, v in worlds.items() if abs(t - report) <= radius])
                for report in range(8 - radius, 21 + radius)
            )
            gross = loss(worlds.values()) - residual
            for lo, hi in (
                ("0", "0"),
                ("10000", "10000"),
                ("5175929.528", "5175929.528"),
                ("5175929.528", "5175929.529"),
                ("5175929.529", "5175929.529"),
                ("0.000000000000000001", "7000000.004"),
            ):
                with self.subTest(error=radius, cost=(lo, hi)):
                    spec = deepcopy(self.spec)
                    task = next(r["task"] for r in spec["other_tasks"] if r["task"]["id"] == key)
                    task.pop("value")
                    task.update(cost_lo_usd=lo, cost_hi_usd=hi)
                    draft = wire(spec)
                    priced = bridge.lifetime_measurement(RAW, quote, key, radius, scenario=draft)
                    net = priced["stated_cost_check"]
                    self.assertEqual((net["cost_lo_usd"], net["cost_hi_usd"], net["delay_days"]), (lo, hi, 3))
                    self.assertEqual(
                        net["net_reduction_cents"],
                        [floor(100 * (gross - Fraction(hi))), ceil(100 * (gross - Fraction(lo)))],
                    )
                    self.assertIs(net["strict_improvement_at_low_cost"], gross > Fraction(lo))
                    self.assertIs(net["strict_improvement_at_high_cost"], gross > Fraction(hi))
                    self.assertIs(net["purchase_authorized"], False)
                    self.assertIs(net["cost_completeness_verified"], False)
                    self.assertIsNone(priced["action"])
                    self.assertNotIn("value", task)
                    queue = bridge.scenario_queue(self.source, draft, measurement=priced)
                    supplied = bridge.lifetime_measurement(RAW, quote, key, radius, queue=queue)
                    self.assertEqual(priced, supplied)
                    item = next(r for r in audit.parse(queue) if r["task"]["id"] == key)
                    self.assertEqual(item["task"]["value"], priced["value"])
                    self.assertNotIn("stated_cost_check", item["task"])
                    self.assertEqual(Fraction(item["task"]["value"]["lo_usd"]), Fraction(floor(100 * gross), 100))

    def test_stated_costs_fail_closed_on_invalid_or_unbound_prices(self):
        key = "task:example-e124"
        quote = wire(dict(vector(), as_of="2026-12-02T00:00:00Z"))
        for lo, hi in (("2", "1"), ("-0.01", "10"), (True, "1"), ("0.0000000000000000001", "1")):
            spec = deepcopy(self.spec)
            task = next(r["task"] for r in spec["other_tasks"] if r["task"]["id"] == key)
            task.update(cost_lo_usd=lo, cost_hi_usd=hi)
            with self.subTest(cost=(lo, hi)):
                with self.assertRaises(bridge.Refusal) as mismatch:
                    bridge.lifetime_measurement(RAW, quote, key, 1, scenario=wire(spec))
                self.assertEqual((mismatch.exception.status, mismatch.exception.code), (8, 531))
        with self.assertRaises(ValueError):
            bridge.lifetime_measurement(RAW, quote, key, 1, scenario=wire(self.spec), queue=b"[]")

    def test_lifetime_never_turns_a_heuristic_or_a_wrong_quote_into_evidence(self):
        key = "task:example-e124"
        planned = dict(current_vector(), as_of="2026-12-01T00:00:00Z")
        planned["next_actions"][-1]["why"] = "Counter at $61.77/st for a guaranteed gain."
        with self.assertRaisesRegex(bridge.e124.QuoteMismatch, "counter"):
            bridge.lifetime_measurement(RAW, wire(planned), key, 1)
        with self.assertRaisesRegex(bridge.e124.QuoteMismatch, "postdates"):
            bridge.lifetime_measurement(RAW, wire(vector()), key, 1)
        quote = dict(vector(), as_of="2026-12-01T00:00:00Z")
        price = bridge.lifetime_measurement(RAW, wire(quote), key, 1)
        for radius in (-1, True, 7, 1.0):
            with self.assertRaises(ValueError):
                bridge.lifetime_measurement(RAW, wire(quote), key, radius)
        quote["result"]["robust_accept_price_per_st"] = "61.77"
        with self.assertRaisesRegex(bridge.e124.QuoteMismatch, "first cent"):
            bridge.lifetime_measurement(RAW, wire(quote), key, 1)
        items = audit.parse(bridge.scenario_queue(self.source, wire(self.spec)))
        row = next(i for i in items if i["task"]["id"] == key)
        for altered in (
            [],
            [row, row],
            [dict(row, affected_decisions=[])],
            [dict(row, decision_impact="none")],
            [dict(row, task=dict(row["task"], value={"kind": "procurement_priority", "score": "1"}))],
            [dict(row, task=dict(row["task"], value=dict(price["value"], lo_usd="5175929.51")))],
        ):
            before = wire(altered)
            with self.assertRaises(bridge.Refusal):
                bridge.bind_measurement(altered, price, fill=True)
            self.assertEqual(wire(altered), before)
        row["task"]["id"] = self.key
        with self.assertRaises(bridge.Refusal):
            bridge.bind_measurement([row], dict(price, task_id=self.key), fill=True)

    def test_malformed_queue_with_measurement_is_failed_evidence(self):
        # The quote is a unit vector. Supply an actual non-JSON file as the queue.
        command = [
            sys.executable,
            "-I",
            "-B",
            Path(__file__).with_name("check.py"),
            "contradictions",
            "--queue",
            Path(__file__),
            "--report",
            SCENARIO,
            "--profile",
            PROFILE,
            "--quote",
            "-",
            "--lifetime-task",
            "task:example-e124",
            "--error-years",
            "1",
        ]
        quote = wire(dict(vector(), as_of="2026-12-02T00:00:00Z"))
        proc = subprocess.run(command, input=quote, capture_output=True, check=False, timeout=15)
        self.assertEqual(proc.returncode, 8, proc.stderr)
        try:
            failure = json.loads(proc.stdout, object_pairs_hook=reader.unique)
        except ValueError as exc:
            self.fail(f"invalid refusal envelope from the queue checker: {exc}")
        self.assertEqual([r["code"] for r in failure["refusals"]], ["FWASTE-REF-531"])
        self.assertIn("queue", failure["next_actions"][0]["why"])
        self.assertNotIn("result", failure)

    def test_cli_usage_constraints(self):
        check = Path(__file__).with_name("check.py")
        pair = ["contradictions", "--queue", "input", "--report", "-", "--reviews", "1"]
        for args in (
            ["contradictions", "--scenario", "-"],
            ["contradictions", "--reviews", "1"],
            ["contradictions", "--mirror-binary", "mirror"],
            ["texas", "--rank-in", "run"],
            ["contradictions", "--queue", "-", "--scenario", "input", "--rank-in", "run"],
            [*pair, "--rank-in", "run"],
            [*pair, "--texas-report", "-"],
            [*pair, "--review-ms", "-1"],
            [*pair, "--review-ms", "101"],
            [*pair[:-2], "--review-costs", "costs"],
            [*pair, "--lifetime-task", "task:1"],
            [*pair, "--profile", "p", "--quote", "q", "--error-years", "1"],
            [*pair, "--lifetime-task", "task:1", "--profile", "p", "--quote", "q"],
            [
                *pair,
                "--lifetime-task",
                "task:1",
                "--profile",
                "p",
                "--quote",
                "q",
                "--error-years",
                "1",
                "--reading-years",
                "2",
            ],
        ):
            with self.subTest(args=args):
                proc = subprocess.run(
                    [sys.executable, "-I", "-B", check, *args], capture_output=True, check=False, timeout=15
                )
                self.assertEqual(proc.returncode, 2, proc.stderr)
                self.assertEqual(proc.stdout, b"")
                self.assertNotIn(b"Traceback", proc.stderr)


class Companion(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.sites = {r["facility_id"]: r for r in audit.ca.saved(audit.P02, audit.P02_SHA)}
        cls.raw = texas.SOURCE.read_bytes()
        cls.prices = dict.fromkeys(reader.read_join(cls.raw)[2], "50")
        cls.saved = wire({"case": "texas", "diagnostic_only": True, "result": texas.comparison(cls.raw)})

    def view(self, **changes):
        args = {"reviews": 3, "stress_pct": 0, "method": "optimal", "saved": self.saved}
        return bridge.annotate(self.sites, [], **{**args, **changes})

    def test_complete_join_and_exact_equal_costs(self):
        prices = {**self.prices, "1002514": "50.00"}
        view = self.view(costs=wire(prices))
        self.assertNotIn("unavailable", view, view.get("unavailable"))
        self.assertEqual(view["comparison_sha256"], sha256(self.saved).hexdigest())
        self.assertEqual(view["costs_sha256"], sha256(wire(prices)).hexdigest())
        self.assertEqual(view["common_cost_usd"], "50")
        self.assertEqual(view["review"]["new_pairs_by_site"], {"1002514": 22, "1006465": 20, "1006817": 18})
        self.assertEqual((view["minimum_cover"], view["independent"]), (31, 21))
        self.assertEqual(view["sites"]["1007276"]["permits"], ["2302", "956C"])
        self.assertEqual(len(view["sites"]), 76)
        self.assertEqual(sum(bool(s["excluded_for"]) for s in view["sites"].values()), 22)
        self.assertEqual(set(view["population"]["TX"]), set(view["sites"]) | set(view["unmatched_tx"]))
        self.assertEqual({k: len(v) for k, v in view["population"].items()}, {"TX": 98, "CA": 93})
        self.assertFalse(view["execution_authorized"] or view["evidence_value_assigned"])
        other = self.view(saved=None, reviews=1, stress_pct=20)
        self.assertNotIn("unavailable", other, other.get("unavailable"))
        self.assertEqual(other["review"]["new_pairs_by_site"], {"1006465": 15})
        self.assertEqual(view["comparison_sha256"], other["comparison_sha256"])

    def test_withdrawal_never_discards_a_reporter_or_leaks_a_partial_best(self):
        for args in (
            {"milliseconds": 0},
            {"saved": None, "milliseconds": 0},
            {"costs": b"{}"},
            {"costs": wire({**self.prices, "1002514": "50.00001"})},
            {"costs": wire({**self.prices, "1007276": "50"})},
            {"costs": wire(dict.fromkeys(self.prices, "-1"))},
        ):
            view = self.view(**args)
            self.assertTrue(view["unavailable"])
            self.assertEqual(view["request"]["limit_ms"], args.get("milliseconds", 100))
            self.assertFalse(view["economics_verified"])
            self.assertEqual(view["mandatory"], ["1007276", "1007894"])
            self.assertEqual(set(view["population"]["TX"] + view["population"]["CA"]), self.sites.keys())
            self.assertEqual(len(view["sites"]), 76)
            self.assertFalse(
                view.keys() & {"review", "minimum_cover", "independent", "stress", "comparison_sha256"}
            )
        for args in (
            {"milliseconds": True},
            {"milliseconds": 101},
            {"costs": b'{"1002514": 50.0}'},
            {"costs": b'{"1002514":"50","1002514":"50"}'},
            {"costs": b"[]"},
        ):
            with self.assertRaises(ValueError):
                self.view(**args)

    def test_identity_substitution_and_changed_cut_require_fresh_evidence(self):
        lines = self.raw.splitlines(keepends=True)
        for changed in (
            self.raw.replace(b"996C", b"996D", 1),
            self.raw.replace(b"2302|956C", b"2302", 1),
            self.raw.replace(b"14001937.0", b"1001937.0", 1),
            b"".join([lines[0], *lines[:0:-1]]),
            self.raw + lines[1],
        ):
            self.assertNotEqual(changed, self.raw)
            with self.assertRaises(texas.SourceMismatch):
                texas.comparison(changed)
            with self.assertRaisesRegex(ValueError, "digest"):
                reader.verify(self.saved, changed, texas.DIGEST)
        for state in ("TX", "CA"):
            sites = self.sites.copy()
            sites["foreign"] = sites.pop(next(k for k, s in sites.items() if s["state"] == state))
            with self.assertRaisesRegex(ValueError, "population"):
                bridge.annotate(sites, [], reviews=3, method="optimal", stress_pct=0)
        for old in (b"22100", texas.DIGEST.encode()):
            with self.assertRaises(bridge.Refusal) as exc:
                self.view(saved=self.saved.replace(old, b"9" * len(old), 1))
            self.assertEqual((exc.exception.code, exc.exception.status), (531, 8))
        self.assertEqual(self.view()["review"]["selected"], ["1002514", "1006465", "1006817"])

    def test_mixed_costs_cannot_hide_a_forged_saved_certificate(self):
        prices = wire({**self.prices, "1002514": "50.01"})
        # Both prices and the optional search can be unusable at once.
        # The submitted certificate still makes a checkable claim.
        stale = audit.parse(self.saved)
        cover = stale["result"]["witness"]["cover"]
        cover[-1] = cover[0]
        for ms in (0, 100):
            with self.subTest(ms=ms):
                with self.assertRaises(bridge.Refusal) as error:
                    self.view(saved=wire(stale), costs=prices, milliseconds=ms)
                self.assertEqual((error.exception.code, error.exception.status), (531, 8))
        for original in (None, self.saved):
            verified = self.view(saved=original, costs=prices, milliseconds=0)
            self.assertIn("one common exact cost", verified["unavailable"])
            self.assertEqual(verified["mandatory"], ["1007276", "1007894"])
            self.assertNotIn("review", verified)

    def test_zero_search_budget_cannot_hide_a_stale_unselected_width(self):
        for field, replacement in (("mandatory", []), ("conflicts", 47), ("pairs", 1325), ("stress_pct", 10)):
            try:
                doc = json.loads(self.saved)
            except json.JSONDecodeError as exc:
                self.fail(f"could not read comparison {exc}")
            doc["result"]["cohorts"][-1][field] = replacement
            with self.subTest(field=field), self.assertRaises(bridge.Refusal) as error:
                self.view(saved=wire(doc), milliseconds=0)
            self.assertEqual((error.exception.code, error.exception.status), (531, 8))

    def test_links_keep_full_scope_order_dates_and_shared_latent(self):
        items = audit.parse(SCENARIO.read_bytes())["other_tasks"]
        ranked = [
            {"rank": i + 1, "tier": -audit.priority(item)[0], "item": item}
            for i, item in enumerate(sorted(items, key=audit.priority))
        ]
        before = wire(ranked)
        matched = bridge.links(ranked, {"site:ghgrp-1002514", "site:ghgrp-1006465", "site:ghgrp-1006817"})
        self.assertEqual([r["rank"] for r in matched], [1, 2, 3, 4, 10])
        self.assertEqual((matched[0]["deadline"], matched[0]["next_state_release"]), ("2026-12-10", "2027-02-10"))
        self.assertEqual(matched[1]["latent_id"], matched[3]["latent_id"])
        self.assertEqual(len(matched[3]["review_sites"]), 2)
        self.assertEqual(matched[4]["review_sites"], ["site:ghgrp-1002514"])
        self.assertEqual(len(matched[4]["sites"]), 2)
        self.assertEqual(wire(ranked), before)

    def test_proposed_queue_links_do_not_change_the_other_choice_or_the_ranking(self):
        items = audit.parse(SCENARIO.read_bytes())["other_tasks"]
        ranked = [
            {"rank": i + 1, "tier": -audit.priority(item)[0], "item": item}
            for i, item in enumerate(sorted(items, key=audit.priority))
        ]
        original = wire(ranked)
        proposal = ["1006538", "1002514", "1003044"]
        args = dict(reviews=3, method="optimal", stress_pct=0, saved=self.saved)
        reference = bridge.annotate(self.sites, ranked, **args)
        with_proposal = bridge.annotate(self.sites, ranked, proposed=proposal, **args)
        self.assertEqual(with_proposal["request"].pop("compare_sites"), sorted(proposal))
        other = with_proposal["review"].pop("proposal")
        self.assertEqual(other["both_count"], 22)
        self.assertEqual(with_proposal["review"].pop("balance_basis"), "retained_cumulative_whole_tonnes")
        self.assertEqual(with_proposal, reference)
        allowed = {"site:ghgrp-" + k for k in proposal + reference["mandatory"]}
        expected = [r["rank"] for r in ranked if allowed.intersection(r["item"]["task"]["sites"])]
        self.assertTrue(expected)
        self.assertEqual([r["rank"] for r in other["linked_tasks"]], expected)
        for options in ({"milliseconds": 0}, {"costs": wire({**self.prices, "1006538": "10"})}):
            withdrawn = bridge.annotate(self.sites, ranked, proposed=proposal, **args, **options)
            self.assertNotIn("review", withdrawn)
            self.assertIn("unavailable", withdrawn)
            self.assertEqual(withdrawn["request"]["compare_sites"], sorted(proposal))
            self.assertEqual(withdrawn["mandatory"], reference["mandatory"])
        self.assertEqual(original, wire(ranked))

    def test_hashing_a_withdrawal_does_not_certify_either_site_review(self):
        source = {}
        balances = texas.read_pinned()
        texas_source.review_balances(source, balances, balances, 3, 0, "optimal", seconds=0)
        for case, result in [
            ("texas-source", source),
            ("contradictions", {"texas_review": self.view(milliseconds=0)}),
            ("contradictions", {"texas_review": self.view(costs=wire({**self.prices, "1002514": "50.01"}))}),
        ]:
            out = StringIO()
            with redirect_stdout(out):
                self.assertEqual(check.emit(case, result), 0)
            pin = sha256(out.getvalue().encode()).hexdigest()
            refused = StringIO()
            with redirect_stdout(refused):
                self.assertEqual(check.emit(case, result, expected=pin), 8)
            event = json.loads(refused.getvalue())
            self.assertEqual(event["refusals"][0]["code"], "FWASTE-REF-531")
            self.assertIn("100 ms", event["next_actions"][0]["why"])
            self.assertEqual(event["result"], json.loads(out.getvalue())["result"])
            self.assertNotIn("observed_sha256", event)

    def test_first_incident_site_receives_each_pair_once(self):
        def reach(pairs, choices="ab"):
            return bridge.marginal_reach(
                {"selected": list(choices), "reached": [{"higher_state": a, "higher_federal": b} for a, b in pairs]}
            )

        self.assertEqual(reach(["ab", "ac", "bd"]), {"a": 2, "b": 1})
        self.assertEqual(reach(["ab", "ac", "bd"], "ba"), {"b": 2, "a": 1})
        for pairs in (["ab", "ab"], ["ab", "ba"], ["cd"], ["aa"]):
            with self.assertRaises(ValueError):
                reach(pairs)


class ExactSearch(unittest.TestCase):
    def test_integer_grid_matches_interval_endpoints_including_exact_contact(self):
        def direct(values, width):
            lo, hi = 100 - width, 100 + width

            def leads(a, b):
                return lo * values[a][0] > hi * values[b][0] and hi * values[a][1] < lo * values[b][1]

            return [(i, j) for i, j in combinations(sorted(values), 2) if leads(i, j) or leads(j, i)]

        rng = Random(232)
        for width in (*reader.WIDTHS, Fraction(1, 2), Fraction(9999, 100)):
            values = {
                i: (
                    Fraction(rng.randrange(1, 50), rng.randrange(1, 13)),
                    Fraction(rng.randrange(50), rng.randrange(1, 13)),
                )
                for i in range(25)
            }
            lo, hi = 100 - width, 100 + width
            values[0] = (lo, hi)
            values[1] = (hi, lo)
            tiny = Fraction(1, 10**32)
            values[2] = (hi + tiny, lo - tiny)
            edges = reader.reversals(values, width)
            self.assertNotIn((0, 1), edges)
            self.assertIn((0, 2), edges)
            # Reference with direct rational endpoints, including equality and
            # a separation too small to survive binary floating-point rounding.
            expected = direct(values, width)
            self.assertEqual(edges, set(expected))
            self.assertEqual(texas.conflicts(values, width), expected)
        for seconds in (float("inf"), float("nan")):
            with self.assertRaises(ValueError):
                reader.choices([1, 2, 3], [1, 2, 3], set(), seconds=seconds)

    def test_masks_against_direct_membership_for_all_budgets(self):
        rng = Random(231)
        for n in range(3, 10):
            for width in reader.WIDTHS:
                values = {i: (rng.randrange(1, 6), rng.randrange(6)) for i in reversed(range(n))}
                edges = reader.reversals(values, width)
                rows = texas.compare(values, width)["alternatives"]
                for k, row in enumerate(rows, 1):
                    scores = {t: sum(a in t or b in t for a, b in edges) for t in combinations(range(n), k)}
                    winners = [t for t, score in scores.items() if score == max(scores.values())]
                    self.assertEqual(row["subsets"], len(scores))
                    self.assertEqual(row["co_optimal"], len(winners))
                    self.assertEqual(row["optimal"], {"ids": list(winners[0]), "reached": max(scores.values())})

    def test_largest_three_pick_cohort_and_first_unsupported_size(self):
        tied = {i: (1, 1) for i in reversed(range(54))}
        row = texas.compare(tied)["alternatives"][-1]
        self.assertEqual((row["subsets"], row["co_optimal"], row["optimal"]["ids"]), (24804, 24804, [0, 1, 2]))
        self.assertNotIn("alternatives", texas.compare({**tied, 54: (1, 1)}))


if __name__ == "__main__":
    unittest.main()
