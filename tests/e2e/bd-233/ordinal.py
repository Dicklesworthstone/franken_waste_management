"""Independently count the ordinal outcomes for BD-233. No imports from the decision reader."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cases
import reference
from predictions import encode

# (determinate, wrong, maximum incident errors, agreement LB, wrong UB, risk endpoints)
EXPECTED = {
    "matching": (190, 4, 1, "55/58", "3/58", [55, 105, 153, 190]),
    "star": (190, 4, 4, "169/181", "12/181", [55, 105, 153, 190]),
    "ties": (70, 0, 0, "1", "0", [18, 38, 54, 70]),
    "severe": (190, 190, 19, "0", "1", [55, 105, 153, 190]),
    "pass": (171, 0, 0, "1", "0", [45, 96, 138, 171]),
}


def ordinal(case):
    if case == "pass":
        return reference.decision("MI")
    return reference.score([2, 1, 4, 3, 6, 5, 8, 7, *range(9, 21)], cases.RANKS[case])


def check(case, review):
    answer = ordinal(case)
    for field, expected in answer.items():
        if encode(review[field]) != encode(expected):
            raise ValueError(f"{case} differs from the independent {field}")
    if case in ("matching", "pass"):
        reference.compare(cases.state(case), review)

    report, exact = answer["report"], answer["exact"]
    degree = Counter(market for pair in exact["wrong_pairs"] for market in pair)
    observed = (report["determinate_pairs"], report["wrong_robust_pairs"], max(degree.values(), default=0),
                exact["agreement_lb95"], exact["wrong_robust_ub95"],
                [cut["pairs"] for cut in exact["risk_thresholds"]])
    if observed != EXPECTED[case]:
        raise ValueError(f"{case} changed the predeclared ordinal example")

    primary = report["gate_outcome"]
    expected = primary if case in ("pass", "severe") else dict(outcome="failed_cap_no_kill", reasons=primary["reasons"])
    if review["sensitivity_outcome"] != expected:
        raise ValueError(f"{case} changed the narrower policy")
    allowed = {}
    for i in range(1, 21):
        outputs = ["catalogue", "state_one_method_sets"]
        if case == "pass" or not 11 <= i <= 14:
            outputs.append("scarcity_ranking")
        if case == "pass":
            outputs.append("ghgrp_c_minus_w_scarcity_ranking")
        allowed[f"{i:02}"] = outputs
    if review["supported_outputs"] != allowed:
        raise ValueError(f"{case} changed the registered market restriction")
