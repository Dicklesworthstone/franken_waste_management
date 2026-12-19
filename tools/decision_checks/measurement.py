"""Offline E124 counterexamples for the plan. No purchasing or acceptance authority."""
from fractions import Fraction
from itertools import combinations, product
from math import ceil, floor, isfinite
from time import monotonic

YEARS = range(8, 21)
STATES = tuple(product(YEARS, range(-6, 7)))


def exact(value):
    return type(value) in (int, Fraction)


def valid_report(value):
    # A fresh NaN compares unequal even to another NaN. Using it as a cell
    # key would give a broken instrument perfect information about the world.
    if type(value) is tuple:
        return all(valid_report(part) for part in value)
    return exact(value) or type(value) is bool or (type(value) is str and bool(value.strip()))


def values(density=Fraction(2, 5), rate=Fraction(7, 100)):
    if not exact(density) or not exact(rate) or density <= 0 or rate < 0:
        raise ValueError("positive density and nonnegative discount rate required")
    discount = Fraction(1, 1 + rate)
    offer = (45 - 5) * 100_000 * sum(discount**k for k in range(1, 6))
    displaced = Fraction(500_000 * 32) / density
    return {year: offer - displaced * discount**year for year in YEARS}


def regret(net, reports):
    """Minimax over deterministic accept/reject choices after each possible report."""
    cells = {}
    covered = set()
    for state, report in reports:
        if type(state) is not int or state not in net or not exact(net[state]):
            raise ValueError("missing or inexact payoff")
        if not valid_report(report):
            raise ValueError("an observation must have an exact, nonmissing report")
        covered.add(state)
        cells.setdefault(report, []).append(net[state])
        if len(cells) > 1024:
            raise ValueError("observation model exceeds cell budget")
    if not cells or covered != net.keys():
        raise ValueError("observation model must cover every feasible lifetime")
    return max(min(max(0, -min(v)), max(0, max(v))) for v in cells.values())


def cents(value):
    return [floor(value * 100), ceil(value * 100)]


def portfolio(net, signals, costs, budget, *, seconds=0.1):
    """Compare feasible subsets including doing nothing. Charge per instrument once."""
    # A sensor callback can share these dictionaries with its caller. Keep
    # the prices, payoffs and available functions fixed at decision time.
    net, signals, costs = dict(net), dict(signals), dict(costs)
    if (type(budget) is not int or not 0 <= budget <= 2 or set(signals) != set(costs)
            or not isfinite(seconds) or any(type(i) is not str or not i.strip() for i in signals)
            or any(not exact(c) or c < 0 for c in costs.values())):
        raise ValueError("invalid measurement budget, signal IDs or costs")
    deadline = monotonic() + min(seconds, 0.1)
    # Evaluate each instrument once per shared world. Only cell equality
    # matters, so discard the raw reports before reading the next instrument.
    readings = {}
    if budget:
        for name in sorted(signals):
            cells = {}
            column = bytearray()
            for t, bias in STATES:
                if monotonic() >= deadline:
                    raise TimeoutError("measurement search exceeded its time budget")
                report = signals[name](t, bias)
                if not valid_report(report):
                    raise ValueError("an observation must have an exact, nonmissing report")
                # At most 169 distinct reports for this E124 diagnostic.
                column.append(cells.setdefault(report, len(cells)))
            readings[name] = column
    best = None
    for size in range(budget + 1):
        for subset in combinations(readings, size):
            if monotonic() >= deadline:
                raise TimeoutError("measurement search exceeded its time budget")
            reports = ((t, tuple(readings[i][pos] for i in subset)) for pos, (t, _) in enumerate(STATES))
            loss = regret(net, reports) + sum(costs[i] for i in subset)
            choice = loss, size, subset
            if best is None or choice < best:
                best = choice
    if monotonic() >= deadline:
        raise TimeoutError("measurement search exceeded its time budget")
    loss, _, subset = best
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
