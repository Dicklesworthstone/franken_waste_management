"""Offline E124 counterexamples for the plan. No purchasing or acceptance authority."""
from fractions import Fraction
from itertools import combinations, product
from math import ceil, floor

YEARS = range(8, 21)
STATES = tuple(product(YEARS, range(-6, 7)))


def values(density=Fraction(2, 5), rate=Fraction(7, 100)):
    if density <= 0 or rate < 0:
        raise ValueError("positive density and nonnegative discount rate required")
    discount = Fraction(1, 1 + rate)
    offer = (45 - 5) * 100_000 * sum(discount**k for k in range(1, 6))
    displaced = Fraction(500_000 * 32) / density
    return {year: offer - displaced * discount**year for year in YEARS}


def regret(net, reports):
    """Minimax over deterministic accept/reject choices after each possible report."""
    cells = {}
    for state, report in reports:
        cells.setdefault(report, []).append(net[state])
    if not cells:
        raise ValueError("empty observation model")
    return max(min(max(0, -min(v)), max(0, max(v))) for v in cells.values())


def cents(value):
    return [floor(value * 100), ceil(value * 100)]


def portfolio(net, signals, costs, budget):
    """Compare feasible subsets including doing nothing. Charge per instrument once."""
    if not 0 <= budget <= 2 or set(signals) != set(costs) or any(c < 0 for c in costs.values()):
        raise ValueError("invalid budget or costs")
    alternatives = []
    for size in range(budget + 1):
        for subset in combinations(sorted(signals), size):
            reports = ((t, tuple(signals[i](t, bias) for i in subset)) for t, bias in STATES)
            loss = regret(net, reports) + sum(costs[i] for i in subset)
            alternatives.append((loss, size, subset))
    loss, _, subset = min(alternatives)
    return {"signals": list(subset), "worst_cost_cents": cents(loss)}


def challenge():
    net = values()
    cuts = {str(c): cents(regret(net, ((t, t > c) for t in YEARS))) for c in range(7, 21)}
    errors = {str(e): cents(regret(net, ((t, t + b) for t, b in STATES if abs(b) <= e)))
              for e in range(7)}
    signals = {"survey": lambda t, b: t + b, "calibration": lambda t, b: b}
    return {"integer_life_only": True, "worlds": len(STATES), "cut_after_year": cuts,
            "bounded_error": errors, "net_cents": {str(t): cents(net[t]) for t in YEARS},
            "budgets": [portfolio(net, signals, dict.fromkeys(signals, 1_000), k) for k in range(3)]}
