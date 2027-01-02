"""Independent checks of the registered 200 draws, fallback and separate exact law."""

import json
import subprocess
import sys
import unittest
from contextlib import redirect_stdout
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from io import StringIO
from itertools import combinations
from pathlib import Path
from random import Random

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import check
import f3
from ghgrp import Refusal

EXAMPLE = HERE.parents[1] / "tests/e2e/bd-227"
INPUT = EXAMPLE / "markets.json"
OUTPUT = EXAMPLE / "mirror.json"


def fixture(path):
    raw = path.read_bytes()
    try:
        return raw, json.loads(raw)
    except (json.JSONDecodeError, UnicodeDecodeError) as exc:
        raise AssertionError(f"invalid BD-227 fixture at {path}") from exc


MARKETS, ROWS = fixture(INPUT)
REPORT, ENVELOPE = fixture(OUTPUT)


def data(obj):
    return json.dumps(obj).encode()


def life(i):
    return {"lo": str(4 + 3 * i), "hi": str(6 + 3 * i), "unit": "yr", "basis": "regional_life"}


def evaluate(rows):
    return f3.evaluate(f3.roster(data(rows)))


class Registered(unittest.TestCase):
    def test_native_example_keeps_registered_kill_at_exact_boundary(self):
        self.assertEqual(
            sha256(REPORT).hexdigest(), "917fb41a92f0980a6db84516e6f4cc6d737cf3edcb455172bd4d91de8db782a5"
        )
        self.assertEqual(
            sha256(bytes(i for sample in f3.schedule() for i in sample)).hexdigest(),
            "803454df96b1542216e538a1535179cf4ae95725d72686394745dfe51049fb2f",
        )
        actual = f3.check(MARKETS, REPORT, exact=True)
        extra = actual.pop("exact_diagnostic")
        self.assertEqual(actual, f3.check(MARKETS, REPORT))
        self.assertEqual((extra["q95"], extra["pattern"], extra["strings"]), ("1/20", "matching", str(20**20)))
        self.assertEqual((actual["agreement_lb95"], actual["wrong_robust_ub95"]), ("55/58", "3/58"))
        self.assertEqual(actual["registered_draws"], 200)
        self.assertEqual(actual["wrong_pairs"], [["01", "02"], ["03", "04"], ["05", "06"], ["07", "08"]])
        self.assertEqual(actual["gate_outcome"]["outcome"], "kill_twin_cap_triggered")
        self.assertEqual(actual["gate_outcome"]["fallback"]["sandboxed_ghgrp_markets"], ["11", "12", "13", "14"])
        self.assertEqual(
            [(p["pairs"], p["wrong"]) for p in actual["risk_thresholds"]], [(55, 0), (105, 0), (153, 0), (190, 4)]
        )
        for field in ("execution_authorized", "publication_authorized", "holdout_provenance_verified"):
            self.assertIs(actual[field], False)

    def test_20_rotations_190_swaps_and_shuffles_keep_the_same_roster(self):
        raw = deepcopy(ROWS)
        expected = f3.roster(MARKETS)
        for k in range(20):
            self.assertEqual(f3.roster(data(raw[k:] + raw[:k])), expected)
        for i, j in combinations(range(20), 2):
            moved = raw.copy()
            moved[i], moved[j] = moved[j], moved[i]
            self.assertEqual(f3.roster(data(moved)), expected)
        rng = Random(227)
        original = f3.check(MARKETS, REPORT)
        for _ in range(10):
            rng.shuffle(raw)
            check = f3.check(data(raw), REPORT)
            self.assertNotEqual(check["markets_sha256"], original["markets_sha256"])
            self.assertEqual(check, dict(original, markets_sha256=check["markets_sha256"]))

    def test_shared_reversals_have_their_own_law_but_can_share_a_fallback(self):
        rows = deepcopy(ROWS)
        for i, row in enumerate(rows):
            row["twin_life"] = life(4 if i == 0 else i - 1 if i < 5 else i)
            row["holdout_scarcity_rank"] *= 100
        got, details = evaluate(rows)
        self.assertEqual((got["correct_ordered_pairs"], got["wrong_robust_pairs"]), (186, 4))
        self.assertEqual(got["gate_outcome"], ENVELOPE["result"]["gate_outcome"])
        self.assertEqual(details["wrong_pairs"], [["01", k] for k in ("02", "03", "04", "05")])
        law = f3.exact_diagnostic(f3.roster(data(rows)), got)
        self.assertEqual((law["pattern"], law["q95"]), ("star", "1/15"))
        with self.assertRaises(Refusal):
            f3.check(data(rows), REPORT)

    def test_a_tied_margin_cannot_select_by_correctness(self):
        rows = deepcopy(ROWS)
        for i, row in enumerate(rows):
            row["twin_life"] = life(10 * (i // 10))
            row["holdout_scarcity_rank"] = 1 + (i + 5 if 5 <= i < 10 else i - 5 if 10 <= i < 15 else i)
        report, details = evaluate(rows)
        self.assertEqual((details["agreement_lb95"], details["wrong_robust_ub95"]), ("19/33", "2/9"))
        self.assertEqual(
            report["risk_coverage_curve"],
            [{"coverage_pct": "52.63", "pairs_included": 100, "selective_risk_pct": "25.00"}],
        )
        self.assertEqual(details["risk_thresholds"], [{"at_least_years": "28", "pairs": 100, "wrong": 25}])
        before = f3.pairs(f3.roster(data(rows)), "twin_life")
        for i, row in enumerate(rows):
            row["holdout_scarcity_rank"] = i + 1
        after = f3.pairs(f3.roster(data(rows)), "twin_life")
        self.assertEqual({k: v[1] for k, v in before.items()}, {k: v[1] for k, v in after.items()})
        passed, changed = evaluate(rows)
        self.assertEqual(passed["gate_outcome"], {"outcome": "passed"})
        self.assertEqual(changed["risk_thresholds"], [{"at_least_years": "28", "pairs": 100, "wrong": 0}])

    def test_touching_empty_or_equal_markets_keep_the_frozen_denominator(self):
        for kind, determined, wrong, lower, upper in (
            ("touch", 189, 3, "172/180", "8/181"),
            ("missing", 105, 1, "59/62", "4/181"),
            ("equal", 145, 18, "99/139", "36/179"),
            ("empty", 0, 0, "0", "0"),
        ):
            rows = deepcopy(ROWS)
            for i, row in enumerate(rows):
                if kind == "touch" and i == 0:
                    row["twin_life"]["lo"] = "6"
                if kind == "empty" or (kind == "missing" and 1 <= i <= 5):
                    row.pop("twin_life")
                if kind == "equal" and 3 <= i <= 11:
                    row["holdout_scarcity_rank"] = 1
            with self.subTest(kind=kind):
                got, details = evaluate(rows)
                self.assertEqual(
                    (got["frozen_pair_denominator"], got["determinate_pairs"], got["wrong_robust_pairs"]),
                    (190, determined, wrong),
                )
                self.assertEqual(Fraction(details["agreement_lb95"]), Fraction(lower))
                self.assertEqual(Fraction(details["wrong_robust_ub95"]), Fraction(upper))
                self.assertIn("unavailable", f3.exact_diagnostic(f3.roster(data(rows)), got))
                if kind == "empty":
                    self.assertEqual(got["risk_coverage_curve"], [])
                if kind == "missing":
                    self.assertEqual(got["gate_outcome"]["reasons"], ["empty-set rate 5/20 > 20%"])

    def test_abstaining_baseline_is_not_a_win(self):
        rows = deepcopy(ROWS)
        for i, row in enumerate(rows):
            row["twin_life"] = life(i)
            row["ghgrp_only_life"] = dict(row["ghgrp_only_life"], lo="0", hi="200")
        report, details = evaluate(rows)
        self.assertEqual(details["baseline_determinate_pairs"], 0)
        self.assertIs(report["beats_ghgrp_only"], False)
        self.assertEqual(report["gate_outcome"]["reasons"], ["GHGRP-only C-W baseline has no determinate pairs"])

    def test_exact_calculation_may_be_unsupported_without_losing_the_decision(self):
        for order in ([2, 1, 0, *range(3, 20)], list(range(19, -1, -1))):
            rows = deepcopy(ROWS)
            for row, index in zip(rows, order, strict=True):
                row["twin_life"] = life(index)
            got, _ = evaluate(rows)
            self.assertIn("unavailable", f3.exact_diagnostic(f3.roster(data(rows)), got))
            self.assertEqual(got["gate_outcome"]["outcome"], "kill_twin_cap_triggered")

    def test_pinning_the_unavailability_notice_cannot_verify_an_exact_tail(self):
        def emit(result, pin):
            buf = StringIO()
            with redirect_stdout(buf):
                status = check.emit("f3", result, expected=pin)
            return status, json.loads(buf.getvalue())

        for order in ([0, 0, *range(2, 20)], [2, 1, 0, *range(3, 20)], list(range(19, -1, -1))):
            rows = deepcopy(ROWS)
            for row, index in zip(rows, order, strict=True):
                row["twin_life"] = life(index)
            report, _ = evaluate(rows)
            wire = data(f3.wire.success("twin-f3-eval", report))
            basic = f3.check(data(rows), wire)
            extra = f3.check(data(rows), wire, exact=True)
            reason = extra["exact_diagnostic"]["unavailable"]
            self.assertEqual(extra, dict(basic, exact_diagnostic={"unavailable": reason}))
            self.assertEqual(basic["gate_outcome"], report["gate_outcome"])
            self.assertEqual(basic["registered_draws"], 200)
            with self.subTest(reason=reason):
                read, notice = emit(extra, None)
                self.assertEqual(read, 0)
                pin = sha256((json.dumps(notice, sort_keys=True) + "\n").encode()).hexdigest()
                for supplied in (pin, "0" * 64):
                    status, refused = emit(extra, supplied)
                    self.assertEqual(status, 8)
                    self.assertEqual(refused["result"], extra)
                    self.assertIs(refused["diagnostic_only"], True)
                    self.assertEqual([r["code"] for r in refused["refusals"]], ["FWASTE-REF-531"])
                    self.assertIn(reason, refused["refusals"][0]["why"])
                    self.assertIn("--exact-tail", refused["next_actions"][0]["why"])
                # A separate approval of the original 200 draws still works.
                raw = check.payload("f3", basic) + "\n"
                self.assertEqual(emit(basic, sha256(raw.encode()).hexdigest()), (0, json.loads(raw)))


class Integrity(unittest.TestCase):
    def reject(self, market_bytes=MARKETS, report_bytes=REPORT):
        with self.assertRaises(Refusal) as raised:
            f3.check(market_bytes, report_bytes)
        err = raised.exception
        self.assertEqual((err.code, err.status), (531, 8))
        self.assertTrue(err.remedy)

    def test_reject_changed_contract_and_unsafe_integer_aliases(self):
        for key, value in [
            ("market_id", "02"),
            ("market_id", "   "),
            ("market_id", "e\u0301"),
            ("market_id", "\ud801"),
            ("state", "TX "),
            ("state", "mi"),
            ("is_publishing_state", 0),
            ("is_publishing_state", False),
            ("is_holdout_state", True),
            ("is_holdout_state", 0),
            ("holdout_scarcity_rank", True),
            ("holdout_scarcity_rank", 2**32),
            ("unmatched_sites_retained", 2**64),
            ("unmatched_sites_retained", -1),
            ("other", False),
        ]:
            rows = deepcopy(ROWS)
            rows[0][key] = value
            with self.subTest(key=key, value=value):
                self.reject(data(rows))
        rows = deepcopy(ROWS)
        self.reject(data(rows[:-1]))
        self.reject(data(rows + [rows[0]]))
        for r in rows:
            r["is_holdout_state"] = False
        self.reject(data(rows))
        rows[-1]["is_holdout_state"] = True
        self.reject(data(rows))
        rows = deepcopy(ROWS)
        rows[0]["market_id"] = rows[1]["market_id"] = "e\u0301"
        self.reject(data(rows))

    def test_reject_wrong_basis_inexact_or_unrepresentable_margin(self):
        for key, value in [
            ("unit", "st"),
            ("basis", "ghgrp_c_minus_w"),
            ("lo", "-1"),
            ("hi", "0"),
            ("hi", "99.0000000000000000001"),
            ("hi", 9),
            ("lo", "-0"),
            ("lo", "1e-1"),
        ]:
            rows = deepcopy(ROWS)
            rows[0]["twin_life"][key] = value
            with self.subTest(key=key, value=value):
                self.reject(data(rows))
        rows = deepcopy(ROWS)
        rows[0]["twin_life"].update(lo="0.1", hi="0.1")
        rows[1]["twin_life"].update(lo=str(2**127 - 1), hi=str(2**127 - 1))
        with self.assertRaisesRegex(ValueError, "separation"):
            evaluate(rows)

    def test_current_result_matches_the_archived_calculation_without_accepting_mixed_versions(self):
        current = dict(ENVELOPE, verb="mirror.twin-f3-eval", as_of="2026-12-02T00:00:00Z",
                       result=dict(ENVELOPE["result"], kind="report"))
        archived = f3.check(MARKETS, REPORT)
        self.assertEqual(archived["report_sha256"], sha256(REPORT).hexdigest())
        raw = data(current)
        self.assertEqual(f3.check(MARKETS, raw), dict(archived, report_sha256=sha256(raw).hexdigest()))
        self.reject(MARKETS, REPORT + b" ")
        for key in ("verb", "as_of", "result"):
            self.reject(MARKETS, data(current | {key: ENVELOPE[key]}))
        for change in (dict(kind="set"), dict(wrong_robust_ub95="0.0500"), dict(frozen_pair_denominator=189)):
            self.reject(MARKETS, data(current | {"result": current["result"] | change}))

    def test_fields_are_checked_even_when_the_fallback_digest_is_unchanged(self):
        original = ENVELOPE
        for path, value in (
            (("ok",), 1),
            (("exit",), False),
            (("as_of",), "2026-12-01"),
            (("world",), "real"),
            (("verb",), "mirror twin-tasks"),
            (("no_claim", "execution_authorized"), True),
            (("no_claim", "engineering_signoff"), 0),
            (("receipts",), [{}]),
            (("result", "agreement_lb95"), "0.9484"),
            (("result", "wrong_robust_ub95"), "0.0500"),
            (("result", "frozen_pair_denominator"), 189),
            (("result", "bootstrap_replicates"), 201),
            (("result", "beats_ghgrp_only"), 1),
            (("result", "risk_coverage_curve", 0, "pairs_included"), 48),
            (("result", "gate_outcome", "outcome"), "passed"),
            (("result", "gate_outcome", "fallback", "fallback_digest"), "sha256:" + "0" * 64),
            (("result", "gate_outcome", "fallback", "withdrawn_outputs"), []),
            (("result", "gate_outcome", "fallback", "sandboxed_ghgrp_markets", 0), "01"),
        ):
            doc = deepcopy(original)
            parent = doc
            for key in path[:-1]:
                parent = parent[key]
            parent[path[-1]] = value
            with self.subTest(path=path):
                self.reject(MARKETS, data(doc))
        doc = deepcopy(original)
        doc["result"].pop("empty_set_count")
        self.reject(MARKETS, data(doc))
        self.assertEqual(f3.check(MARKETS, REPORT)["registered_draws"], 200)

    def test_duplicate_or_unbounded_json_fails_closed(self):
        for bad in (
            b"{",
            b"\xff",
            b"NaN",
            b"1.0",
            b"-0",
            b'{"a":1,"a":1}',
            b"[]" + b" " * f3.wire.LIMIT,
            b"[" * 15 + b"]" * 15,
            b"[" * 5000 + b"]" * 5000,
        ):
            self.reject(bad)
            self.reject(MARKETS, bad)
        self.reject(MARKETS.replace(b'"market_id":', b'"market_id":"01","market_id":', 1))
        self.reject(MARKETS, REPORT.replace(b'"ok":true', b'"ok":true,"ok":true', 1))

    def test_aggregate_agreement_does_not_authenticate_a_holdout(self):
        rows = deepcopy(ROWS)
        rows[0]["unmatched_sites_retained"] = 120
        other = f3.check(data(rows), REPORT)
        self.assertNotEqual(other["markets_sha256"], sha256(MARKETS).hexdigest())
        self.assertIs(other["holdout_provenance_verified"], False)

    def test_cli_stdin_mismatch_and_recovery(self):
        def invoke(status, args, raw=b""):
            proc = subprocess.run(
                [sys.executable, "-I", "-B", HERE / "check.py", *args],
                input=raw,
                capture_output=True,
                timeout=20,
                check=False,
            )
            self.assertEqual(proc.returncode, status, proc.stderr)
            if status == 2:
                self.assertEqual(proc.stdout, b"")
                return None
            try:
                answer = json.loads(proc.stdout)
            except (json.JSONDecodeError, UnicodeDecodeError) as exc:
                self.fail(f"invalid F3 command response at exit {status}. {exc}")
            if status:
                self.assertTrue(answer["next_actions"])
                self.assertNotIn("result", answer)
            return answer

        args = ["f3", "--markets", INPUT, "--report", "-"]
        first = invoke(0, args, REPORT)
        self.assertIs(first["diagnostic_only"], True)
        bad = invoke(8, args, REPORT.replace(b'"0.0517"', b'"0.0500"'))
        self.assertEqual(bad["refusals"][0]["code"], "FWASTE-REF-531")
        self.assertIn("wrong_robust_ub95", bad["refusals"][0]["why"])
        self.assertEqual(first, invoke(0, ["f3", "--markets", "-", "--report", OUTPUT], MARKETS))
        missing = invoke(5, ["f3", "--markets", EXAMPLE / "absent.json", "--report", OUTPUT])
        self.assertEqual(missing["refusals"][0]["code"], "FWASTE-REF-253")
        for invalid in (
            ["f3"],
            ["f3", "--report", OUTPUT],
            ["f3", "--markets", INPUT],
            ["f3", "--markets", "-", "--report", "-"],
            [*args, "--reviews", "1"],
            [*args, "--queue", INPUT],
            ["bootstrap", "--exact-tail"],
            ["contradictions", "--markets", INPUT],
            ["texas-review", "--report", OUTPUT, "--exact-tail"],
        ):
            with self.subTest(args=invalid):
                invoke(2, invalid)
