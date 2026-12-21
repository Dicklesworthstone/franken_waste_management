"""Boundary tests for checking locally retained evidence. No substitute worker."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run


class Evidence(unittest.TestCase):
    def test_response_has_an_integer_revision_and_exact_strings(self):
        for raw in [b'{"a":0,"a":1}', b'{"i":-0}', b'{"x":NaN}', b'[0.1]', b'[1e12]']:
            with self.assertRaises(ValueError):
                run.decode(raw)
        self.assertEqual(run.decode(b'{"a":"0.1"}'), {"a": "0.1"})

    def test_requested_and_selected_denominators_must_agree_in_order(self):
        cases = [dict(id=key, revision=2 if key == "KA-WST-76" else 1,
                      inputs={"x": "2"}, expected={"y": "3"}) for key in run.MATRIX]
        run.validate_selection(cases, run.MATRIX)
        for faulty in (cases[::-1], cases[:-1], cases + cases[-1:],
                       cases[:5] + [dict(cases[5], revision=1)] + cases[6:],
                       [dict(cases[0], revision=True)] + cases[1:]):
            with self.assertRaises(ValueError):
                run.validate_selection(faulty, run.MATRIX)

    def test_exact_check_precedes_rounding_and_cannot_drop_an_outlier(self):
        wanted = dict(id="KA-WST-92", revision=1, expected=dict(p50="1.015", negatives="2"))
        exact = dict(p50="20291/20000", negatives="2")
        report = dict(id=wanted["id"], revision=1, values=exact, refusals=[], next_actions=[])
        self.assertEqual(run.compare(wanted, 0, report, exact), wanted["expected"])
        for changed in (dict(exact, p50="20293/20000"), dict(exact, negatives="0")):
            with self.assertRaisesRegex(ValueError, "arithmetic differs"):
                run.compare(wanted, 0, dict(report, values=changed), exact)
        with self.assertRaisesRegex(ValueError, "different id"):
            run.compare(wanted, 0, dict(report, revision=True), exact)

    def test_reject_matching_amounts_with_different_evidence(self):
        wanted = dict(id="KA-WST-64c", revision=1,
                      expected=dict(exit="4", refusal="FWASTE-REF-904", state_low_mt="4.5"))
        next_step = dict(kind="cmd", argv=["fwaste", "twin", "conflict", "show", wanted["id"]], why="inspect")
        refusal = dict(code="FWASTE-REF-904", next=next_step, evidence=["federal", "state"])
        report = dict(id=wanted["id"], revision=1, values=dict(wanted["expected"], state_low_mt="9/2"),
                      refusals=[refusal], next_actions=[next_step])
        self.assertEqual(run.compare(wanted, 4, report, None), wanted["expected"])
        for changed in (dict(report, next_actions=[]), dict(report, refusals=[]),
                        dict(report, refusals=[dict(refusal, evidence=["federal"])]),
                        dict(report, refusals=[dict(refusal, code="FWASTE-REF-906")]),
                        dict(report, values=dict(wanted["expected"], state_low_mt="4.51"))):
            with self.assertRaises(ValueError):
                run.compare(wanted, 4, changed, None)
        with self.assertRaises(ValueError):
            run.compare(wanted, 0, report, None)

    def test_half_even_without_binary_floats(self):
        self.assertEqual(run.rounded("157/200", 2), "0.78")
        self.assertEqual(run.rounded("159/200", 2), "0.80")
        self.assertEqual(run.rounded("-1/11", 2), "-0.09")
        self.assertEqual(run.rounded("1500", 0), "1500")
        self.assertEqual(run.rounded("0", 3), "0.000")
