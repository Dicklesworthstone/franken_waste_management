"""Check the independent decisions on small, hand-enumerated inputs without a CLI."""
from copy import deepcopy
from fractions import Fraction
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision


class Decision(unittest.TestCase):
    def test_display_ceiling_does_not_clear_a_requirement(self):
        sample = dict(federal_st=["4", "5"], state_st=["5", "5"], gap_st="0", contradiction=None,
                      threshold=dict(minimum_st="5", federal="below", state="at_least",
                                     review="source_disagreement"))
        inputs = Fraction(499999, 100000), (5, 5)
        decision.comparison(sample, inputs, 5)
        for field, value in (("federal", "depends"), ("state", "below"), ("minimum_st", 5)):
            changed = deepcopy(sample)
            changed["threshold"][field] = value
            with self.assertRaises(ValueError):
                decision.comparison(changed, inputs, 5)

    def test_a_revision_has_to_keep_the_original_and_change_the_site_decision(self):
        first = dict(known_from="2026-12-01T00:00:00Z", comparison=dict(threshold="below"), earlier=[])
        prior = dict(known_from=first["known_from"], comparison=first["comparison"])
        later = dict(known_from="2026-12-02T00:00:00Z", comparison=dict(threshold="depends"), earlier=[prior])
        self.assertEqual(decision.previous(later["known_from"]), "2026-12-01T23:59:59Z")
        self.assertEqual(decision.history(decision.CA, [first, later]), 2)
        for changed in [dict(later, earlier=[]), dict(later, comparison=first["comparison"]),
                        dict(later, known_from=first["known_from"])]:
            with self.assertRaises(ValueError):
                decision.history(decision.CA, [first, changed])

    def test_an_assignment_cannot_credit_both_sites_even_inside_the_marginal_bounds(self):
        permits = [dict(permit="A", rem_tons_st="5"), dict(permit="B", rem_tons_st="2")]
        links = {"1": dict(counted=["A", "B"]), "2": dict(counted=["A"])}
        cases = dict(source="tx.as187@fy2024", measured_on="2024-08-31",
                     permits={"permit A": dict(row=2, amount_st="5", candidates=["1", "2"]),
                              "permit B": dict(row=3, amount_st="2", candidates=["1"])},
                     fixed_st={"1": "2", "2": "0"}, attributed_bounds_st={"1": ["2", "7"], "2": ["0", "5"]},
                     assignments=[dict(assigned_to={"permit A": k}, attributed_st={"1": a, "2": b}, at_least=met)
                                  for k, a, b, met in ((None, "2", "0", []), ("1", "7", "0", ["1"]),
                                                       ("2", "2", "5", ["2"]))])

        def check(data):
            detail = dict(excluded_for=["shared_permit"], status="not_comparable", permit_cases=data)
            return decision.check_cases(detail, "1", links, permits, 5)

        self.assertEqual(check(cases), 3)
        for mistake in ("double", "missing", "assignment", "row", "omitted", "bounds", "outcome"):
            bad = deepcopy(cases)
            rows = bad["assignments"]
            if mistake == "double":
                rows[1]["attributed_st"]["2"] = "5"
            elif mistake == "missing":
                rows.pop(0)
            elif mistake == "assignment":
                rows[1]["assigned_to"]["permit A"] = "2"
            elif mistake == "row":
                bad["permits"]["permit A"]["row"] = 3
            elif mistake == "omitted":
                del bad["permits"]["permit B"]
            elif mistake == "bounds":
                bad["attributed_bounds_st"]["1"][0] = "0"
            else:
                rows[2]["at_least"] = []
            with self.assertRaises(ValueError, msg=mistake):
                check(bad)

    def test_follow_only_the_exact_pinned_command(self):
        cut = "2026-12-01T00:00:00Z"
        word = "site show hh:2000002 --set"
        flags = ["--index", "one", "--cards", "two"]
        cmd = ["fwaste", *word.split(), *flags, "--as-of", cut]
        self.assertEqual(decision.command([dict(argv=cmd)], word, flags, cut), cmd)
        for actions in ([], [cmd, cmd], [cmd[:-2]], [cmd[:4] + cmd[5:]]):
            with self.assertRaises(ValueError):
                decision.command([dict(argv=a) for a in actions], word, flags, cut)


if __name__ == "__main__":
    unittest.main()
