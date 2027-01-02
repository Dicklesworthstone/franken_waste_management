"""Check synthetic archives and the independent ordinal count before running the installed mirror."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[2] / "tools/decision_checks")]
import cases
import f3_audit
import f3_commitment
import ordinal
from predictions import encode, pin, predictions


def raw(doc):
    return encode(doc) + b"\n"


class ChallengeInputs(unittest.TestCase):
    def test_every_dated_release_and_pair(self):
        for case in cases.RANKS:
            with self.subTest(case=case):
                state = cases.state(case)
                archive = cases.archives
                source, commitment, receipt, _ = archive.PINS[state]
                data = raw(predictions(state))
                self.assertEqual(pin(data), source)
                labels = raw(cases.release(case))
                self.assertEqual(pin(labels), cases.PINS[case])
                _, request, binding = f3_commitment.join(
                    data, raw(archive.receipt(state)), lambda: labels,
                    scope="synthetic", receipt_pin=receipt, registered_by=archive.ARCHIVE_CUT,
                    labels_pin=cases.PINS[case], as_of=archive.REVIEW_CUT,
                )
                self.assertEqual(request["commitment"], commitment)
                markets = binding["markets"]
                report, counts, audit = f3_audit.decisions(markets)
                self.assertEqual(len(audit["pairs"]), 190)
                self.assertEqual(len(counts), 200)
                expected = ordinal.ordinal(case)
                self.assertEqual(encode(dict(report=report, **audit)), encode(expected))
                effects = f3_audit.policy_effects(markets, report, audit["exact"])
                self.assertEqual(effects["sensitivity_outcome"]["outcome"], {
                    "pass": "passed", "severe": "kill_twin_cap_triggered",
                }.get(case, "failed_cap_no_kill"))
                observed = (report, counts, audit)
                self.assertEqual(f3_audit.decisions(markets[::-1]), observed)
                if case == "ties":
                    for field in ("twin", "baseline"):
                        self.assertEqual(sum(p[field]["outcome"] == "tied_rank" for p in audit["pairs"]), 120)

    def test_alternate_pins_cannot_change_the_holdout_or_one_id(self):
        archive = cases.archives
        for field in ("identity", "date"):
            labels = raw(cases.changed_release(field))
            self.assertEqual(pin(labels), cases.PINS[field])
            with self.assertRaises(f3_commitment.Refusal) as error:
                f3_commitment.join(
                    raw(predictions("NC")), raw(archive.receipt("NC")), lambda: labels,
                    scope="synthetic", receipt_pin=archive.PINS["NC"][2], registered_by=archive.ARCHIVE_CUT,
                    labels_pin=cases.PINS[field], as_of=archive.REVIEW_CUT,
                )
            self.assertEqual((error.exception.status, error.exception.code), (8, 531))

    def test_same_pairs_count_different_error_graphs(self):
        original = ordinal.ordinal("matching")
        star = ordinal.ordinal("star")
        for result in (original, star):
            self.assertEqual(result["report"]["correct_ordered_pairs"], 186)
            self.assertEqual(result["report"]["wrong_robust_pairs"], 4)
            self.assertEqual(result["report"]["gate_outcome"]["outcome"], "kill_twin_cap_triggered")
        self.assertEqual(original["exact"]["wrong_robust_ub95"], "3/58")
        self.assertEqual(star["exact"]["wrong_robust_ub95"], "12/181")
        self.assertNotEqual(original["draws"], star["draws"])
        for section in ("draws", "report", "exact", "pairs"):
            altered = deepcopy(original)
            altered[section] = star[section]
            with self.assertRaisesRegex(ValueError, "independent " + section):
                ordinal.check("matching", altered)


if __name__ == "__main__":
    unittest.main()
