"""Exercise the review boundary without executing an installed mirror in the unit tests."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[2] / "tools/decision_checks")]
import archives
import f3_audit as audit
import f3_commitment as reg
import predictions as data
import reference


def encoded(value):
    return data.encode(value) + b"\n"


def admitted(state):
    return reg.join(encoded(data.predictions(state)), encoded(archives.receipt(state)),
                    lambda: encoded(archives.labels(state)),
                    receipt_pin=archives.PINS[state][2], registered_by=archives.ARCHIVE_CUT,
                    labels_pin=archives.PINS[state][3], as_of=archives.REVIEW_CUT)


class Review(unittest.TestCase):
    def test_every_disposition_and_draw_against_ordinal_positions(self):
        for state in ("MI", "NC"):
            _, _, binding = admitted(state)
            original = binding["markets"]
            report, counts, details = audit.decisions(original)
            answer = reference.decision(state)
            expected = [[r["distinct_pairs"], r["determinate"], r["wrong"]] for r in answer["draws"]]
            self.assertEqual(counts, expected)
            self.assertEqual(data.encode(dict(report=report, **details)), data.encode(answer))
            self.assertEqual(len(details["pairs"]), 190)
            self.assertEqual(len(details["draws"]), 200)
            self.assertEqual(report["gate_outcome"]["outcome"],
                             "passed" if state == "MI" else "kill_twin_cap_triggered")
            self.assertEqual(audit.decisions(original[::-1]), (report, counts, details))

    def test_ties_touching_overlap_and_empty_estimates_remain_visible(self):
        _, _, binding = admitted("MI")
        rows = binding["markets"]
        rows[1]["holdout_scarcity_rank"] = rows[0]["holdout_scarcity_rank"]
        rows[2]["twin_life"]["lo"] = rows[0]["twin_life"]["hi"]
        rows[3]["twin_life"]["lo"] = rows[0]["twin_life"]["lo"]
        report, _, details = audit.decisions(rows)
        self.assertEqual(report["frozen_pair_denominator"], 190)
        self.assertEqual([p["twin"]["outcome"] for p in details["pairs"][:3]],
                         ["tied_rank", "touching", "overlap"])
        self.assertEqual(sum(p["twin"]["outcome"] == "typed_empty" for p in details["pairs"]), 19)
        self.assertEqual(details["pairs"][0]["baseline"]["outcome"], "tied_rank")

    def test_archived_decision_is_checked_structurally_and_by_type(self):
        answer = reference.decision("NC")
        audit.check_copy(encoded(answer), answer)
        for section in ("pairs", "draws", "fallback", "thresholds", "wrong", "bool"):
            changed = deepcopy(answer)
            if section in ("pairs", "draws"):
                changed[section].reverse()
            elif section == "fallback":
                changed["report"]["gate_outcome"]["fallback"]["withdrawn_outputs"].pop()
            elif section == "thresholds":
                changed["exact"]["risk_thresholds"][0]["pairs"] += 1
            elif section == "wrong":
                changed["draws"][17]["wrong"] += 1
            else:
                changed["pairs"][0]["left"] = False
            with self.assertRaises(reg.Refusal) as error:
                audit.check_copy(encoded(changed), answer)
            self.assertEqual(error.exception.code, 531)
        audit.check_copy(encoded(answer), answer)


class PolicyReview(unittest.TestCase):
    def test_narrow_trigger_uses_exact_bounds_and_strict_inequalities(self):
        markets = admitted("NC")[2]["markets"]
        report, _, details = audit.decisions(markets)
        original = deepcopy(report)
        for low, high, trigger in [
            ("2/5", "1/5", False),
            ("39999/100000", "1/5", True),
            ("2/5", "20001/100000", True),
            ("40001/100000", "19999/100000", False),
        ]:
            with self.subTest(low=low, high=high):
                exact = dict(details["exact"], agreement_lb95=low, wrong_robust_ub95=high)
                effects = audit.policy_effects(markets, report, exact)
                outcome = effects["sensitivity_outcome"]
                if trigger:
                    self.assertEqual(outcome, original["gate_outcome"])
                else:
                    self.assertEqual(outcome, dict(outcome="failed_cap_no_kill",
                                                   reasons=original["gate_outcome"]["reasons"]))
                self.assertEqual(effects["supported_outputs"]["11"], ["catalogue", "state_one_method_sets"])
                self.assertEqual(report, original)
        report["gate_outcome"]["outcome"] = "failed_cap_no_kill"
        with self.assertRaises(reg.Refusal):
            audit.policy_effects(markets, report, details["exact"])

    def test_registered_policy_controls_each_market_after_a_narrow_miss(self):
        for state in ("NC", "MI"):
            binding = admitted(state)[2]
            report, _, details = audit.decisions(binding["markets"])
            effects = audit.policy_effects(binding["markets"], report, details["exact"])
            narrow = "passed" if state == "MI" else "failed_cap_no_kill"
            self.assertEqual(effects["sensitivity_outcome"]["outcome"], narrow)
            self.assertEqual(len(effects["supported_outputs"]), 20)
            record = dict(format="fwaste.f3_policy_review.v1", report=report, binding=binding,
                          decision_digest=data.token("unit-decision"), **effects)
            pin = data.token("unit-review")
            for i in range(1, 21):
                market = f"{i:02}"
                for output in audit.OUTPUTS:
                    code = None
                    if state == "NC" and output == "ghgrp_c_minus_w_scarcity_ranking":
                        code = 901
                    if state == "NC" and 11 <= i <= 14 and output == "scarcity_ranking":
                        code = 907
                    with self.subTest(state=state, market=market, output=output):
                        if code:
                            with self.assertRaises(reg.Refusal) as err:
                                audit.query(record, market, output, pin)
                            self.assertEqual((err.exception.code, err.exception.status), (code, 3))
                            self.assertTrue(err.exception.remedy)
                            continue
                        answer = audit.query(record, market, output, pin)
                        self.assertEqual((answer["market_id"], answer["output"]), (market, output))
                        self.assertIs(answer["supported"], True)
                        self.assertIs(answer["publication_authorized"], False)
                        self.assertIs(answer["execution_authorized"], False)
                        self.assertEqual(answer["review_sha256"], pin)
                        self.assertEqual(answer["outcome"], report["gate_outcome"]["outcome"])
                        self.assertEqual(answer["fallback_digest"] is None, state == "MI")
            for market, output in [("1", "catalogue"), ("11 ", "scarcity_ranking"), ("03", "bogus")]:
                with self.assertRaises(reg.Refusal) as err:
                    audit.query(record, market, output, pin)
                self.assertEqual((err.exception.code, err.exception.status), (531, 8))

    def test_invalid_policy_evidence_cannot_use_pair_only_reader(self):
        doc, request, binding = admitted("NC")
        rows = binding["markets"]
        altered = deepcopy(rows)
        altered[10]["is_publishing_state"] = True
        for submitted in (rows[:-1], altered, rows + [rows[0]], rows[::-1], [None] * 20):
            with self.assertRaises(reg.Refusal) as err:
                audit.review(doc, request, binding, b"{}", policy_markets=encoded(submitted))
            self.assertEqual((err.exception.code, err.exception.status), (531, 8))
            if submitted == altered:
                self.assertIn("frozen join", str(err.exception))


class PermutationReview(unittest.TestCase):
    def test_scope_mismatch_precedes_labels(self):
        with self.assertRaises(reg.Refusal) as err:
            reg.join(encoded(data.predictions("MI")), encoded(archives.receipt("MI")),
                     lambda: self.fail("opened the wrong class of labels"), scope="pilot",
                     receipt_pin=archives.PINS["MI"][2], registered_by=archives.ARCHIVE_CUT,
                     labels_pin=archives.PINS["MI"][3], as_of=archives.REVIEW_CUT)
        self.assertEqual((err.exception.code, err.exception.status), (250, 7))

    def test_normalization_drops_only_the_two_file_pins(self):
        # Pure comparison of ordinal evidence. The integration challenge
        # separately requires the actual responses from both mirror calls.
        binding = admitted("NC")[2]
        rows = binding["markets"]
        result = reference.decision("NC")
        effects = audit.policy_effects(rows, result["report"], result["exact"])
        record = dict(format="fwaste.f3_policy_review.v1", binding=binding, **effects, **result)
        record["decision_digest"] = reg.commitment("decision", record)

        def files(markets):
            return dict(record, markets_sha256=reg.digest(markets),
                        mirror_sha256=reg.digest(b"ordinal-unit-test/" + markets))

        raw, permuted = encoded(rows), encoded(rows[::-1])
        first, second = files(raw), files(permuted)
        pin = reg.digest(encoded(first))
        result = audit.compare(first, second, raw, permuted, pin)
        self.assertEqual(result["outcome"], "kill_twin_cap_triggered")
        self.assertEqual(result["sensitivity_outcome"], "failed_cap_no_kill")
        self.assertEqual(result["scope"], "synthetic")
        self.assertEqual(result["fallback_digest"], first["report"]["gate_outcome"]["fallback"]["fallback_digest"])
        self.assertIs(result["publication_authorized"], False)
        self.assertIs(result["execution_authorized"], False)
        for changed in (raw, raw + b" ", encoded(rows[:-1])):
            with self.assertRaises(reg.Refusal):
                audit.compare(first, files(changed), raw, changed, pin)
        for field in ("markets_sha256", "mirror_sha256", "report", "supported_outputs", "draws", "sensitivity"):
            edited = deepcopy(second)
            if field.endswith("sha256"):
                edited[field] = first[field]
            elif field == "report":
                edited["report"]["gate_outcome"]["outcome"] = "passed"
            elif field == "supported_outputs":
                edited["supported_outputs"]["11"].append("scarcity_ranking")
            elif field == "draws":
                edited["draws"].reverse()
            else:
                edited["sensitivity_outcome"] = first["report"]["gate_outcome"]
            with self.assertRaises(reg.Refusal) as err:
                audit.compare(first, edited, raw, permuted, pin)
            self.assertEqual((err.exception.code, err.exception.status), (531, 8))


if __name__ == "__main__":
    unittest.main()
