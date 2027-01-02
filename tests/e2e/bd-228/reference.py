"""BD-228 synthetic answer from ordinal positions. Does not import the decision reader."""
from fractions import Fraction
from itertools import combinations
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[2] / "tools/decision_checks")]
from archives import PINS
from predictions import encode, pin
from test_resampling import direct, schedule


def formatted(number, digits=4):
    scale = 10**digits
    whole, part = divmod(round(number * scale), scale)
    return str(whole) + "." + str(part).zfill(digits)


def decision(state):
    # Synthetic years are separated by a stride of three and have width two.
    # In ID order the baseline positions are 20..1.
    positions = list(range(1, 21))
    if state == "MI":
        positions[9] = None
    elif state == "NC":
        positions[:8] = [2, 1, 4, 3, 6, 5, 8, 7]
    else:
        raise ValueError("unknown test case")
    return score(positions, list(range(1, 21)))


def score(positions, ranks):
    """Independent ordinal answer for the fixed synthetic forecasts and dated rank variants."""
    if len(ranks) != 20 or len(positions) != 20:
        raise ValueError("expected all twenty observations")
    pairs, margins, wrong = [], [], []
    baseline_total = baseline_correct = 0
    for i, j in combinations(range(20), 2):
        a, b = positions[i], positions[j]
        tied = ranks[i] == ranks[j]
        if None in (a, b):
            twin = {"outcome": "typed_empty"}
        elif tied:
            twin = {"outcome": "tied_rank"}
        else:
            gap = 3 * abs(a - b) - 2
            error = (a - b) * (ranks[i] - ranks[j]) < 0
            twin = dict(first="right" if a > b else "left", outcome="wrong" if error else "correct",
                        separation_years=str(gap))
            margins.append((gap, int(error)))
            if error:
                wrong.append([f"{i+1:02}", f"{j+1:02}"])
        if tied:
            baseline = {"outcome": "tied_rank"}
        else:
            correct = ranks[j] < ranks[i]
            baseline_total += 1
            baseline_correct += correct
            baseline = dict(first="right", outcome="correct" if correct else "wrong",
                            separation_years=str(3 * (j-i) - 2))
        pairs.append(dict(left=i, right=j, twin=twin, baseline=baseline))

    draws, lower, upper = [], [], []
    original = list(zip(positions, ranks))
    for sample in schedule():
        distinct, complete, errors = direct(original, sample)
        draws.append(dict(indices=sample, distinct_pairs=distinct, determinate=complete, wrong=errors))
        lower.append(Fraction(complete-errors, complete) if complete else Fraction())
        upper.append(Fraction(errors, distinct) if distinct else Fraction())
    lo, hi = sorted(lower)[9], sorted(upper)[190]
    # Pick the separation at each target and count all pairs at or above it.
    order = sorted(gap for gap, _ in margins)
    thresholds = {order[-((q * len(order) + 3)//4)] for q in range(1, 5)} if order else set()
    cuts, curve = [], []
    for threshold in sorted(thresholds, reverse=True):
        errors = [e for gap, e in margins if gap >= threshold]
        cuts.append(dict(at_least_years=str(threshold), pairs=len(errors), wrong=sum(errors)))
        curve.append(dict(pairs_included=len(errors), coverage_pct=formatted(Fraction(100*len(errors),190),2),
                          selective_risk_pct=formatted(Fraction(100*sum(errors),len(errors)),2)))

    ordered = len(margins)
    empty = positions.count(None)
    accuracy = Fraction(ordered-len(wrong), ordered) if ordered else Fraction()
    benchmark = Fraction(baseline_correct, baseline_total) if baseline_total else Fraction()
    beats = bool(baseline_total) and accuracy > benchmark
    failures = []
    if ordered < 95:
        failures.append(f"determinate coverage {ordered}/190 < 50%")
    if lo * 5 < 3:
        failures.append("market-block bootstrap agreement LB95 < 0.60")
    if hi * 20 > 1:
        failures.append("wrong-robust-order UB95 > 5% of frozen 190-pair denominator")
    if not baseline_total:
        failures.append("GHGRP-only C-W baseline has no determinate pairs")
    elif not beats:
        failures.append("F3 did not beat GHGRP-only C-W agreement")
    if empty > 4:
        failures.append(f"empty-set rate {empty}/20 > 20%")
    outcome = dict(outcome="passed")
    if failures:
        reason = "; ".join(failures)
        material = dict(trigger_reason=reason,
                        preserved=["catalogue", "state_one_method_sets", "publishing_state_scarcity_rankings"],
                        withdrawn=["ghgrp_c_minus_w_scarcity_ranking", "non_publishing_state_scarcity_rankings"],
                        pub_markets=[f"{k:02}" for k in range(1, 21) if not 11 <= k <= 14],
                        sandbox_markets=["11","12","13","14"])
        fallback = dict(trigger_reason=reason, preserved_outputs=material["preserved"],
                        withdrawn_outputs=material["withdrawn"], publishing_state_markets=material["pub_markets"],
                        sandboxed_ghgrp_markets=material["sandbox_markets"],
                        fallback_digest=pin(b"fwaste\0kill-twin-cap\0v1\0" + encode(material)))
        outcome = dict(outcome="kill_twin_cap_triggered", reasons=failures, fallback=fallback)
    exact = dict(agreement_lb95=str(lo), wrong_robust_ub95=str(hi), risk_thresholds=cuts,
                 wrong_pairs=wrong, baseline_determinate_pairs=baseline_total)
    report = dict(market_count=20, frozen_pair_denominator=190, bootstrap_replicates=200,
                  empty_set_count=empty, empty_set_rate=formatted(Fraction(empty,20)),
                  determinate_pairs=ordered, determinate_coverage=formatted(Fraction(ordered,190)),
                  correct_ordered_pairs=ordered-len(wrong), conditional_correctness=formatted(accuracy),
                  wrong_robust_pairs=len(wrong), agreement_lb95=formatted(lo), wrong_robust_ub95=formatted(hi),
                  ghgrp_only_conditional_correctness=formatted(benchmark), beats_ghgrp_only=beats,
                  risk_coverage_curve=curve, gate_outcome=outcome)
    return dict(report=report, exact=exact, pairs=pairs, draws=draws)


def compare(state, review):
    calculated = decision(state)
    for field, expected in calculated.items():
        if encode(review[field]) != encode(expected):
            raise ValueError(f"BD-228 independent {field} differ for {state}")
    empty = [] if state == "NC" else [dict(market_id="10", reason="contradiction")]
    ids = [f"{i:02}" for i in range(1, 21)]
    unknowns = [dict(market_id=key, sites=[key + "-b"]) for key in ids]
    if (review["typed_empties"] != empty or review["retained_unknowns"] != unknowns
            or review["ordered_ids"] != ids or review["binding"]["commitment"] != PINS[state][1]):
        raise ValueError("BD-228 lost a frozen identity, empty or unknown")
