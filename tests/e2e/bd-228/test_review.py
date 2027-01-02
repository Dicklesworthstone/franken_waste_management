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


if __name__ == "__main__":
    unittest.main()
