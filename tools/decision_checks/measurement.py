"""Offline E124 counterexamples for the plan. No purchasing or acceptance authority."""
from fractions import Fraction
from itertools import combinations, groupby, product, repeat
from math import ceil, floor, isfinite, lcm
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
    return payoffs(YEARS, density, rate, 100_000, 5, 45, 5, 32)


def payoffs(lives, density, rate, tons, years, price, variable_cost, displaced_per_cy):
    """Contribution in present dollars for one AUF endpoint at every feasible life."""
    discount = Fraction(1, 1 + rate)
    offer = (price - variable_cost) * tons * sum(discount**k for k in range(1, years + 1))
    displaced = Fraction(tons * years * displaced_per_cy, density)
    return {year: offer - displaced * discount**year for year in lives}


def cell_regret(low, high):
    return min(max(0, -low), max(0, high))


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
    return max(cell_regret(min(v), max(v)) for v in cells.values())


def cents(value):
    return [floor(value * 100), ceil(value * 100)]


def bounded_lifetime_loss(low, high, radius):
    """Worst exact regret and report count for validated, ordered yearly payoff bounds."""
    first, last = min(low), max(low)
    reports = range(first - radius, last + radius + 1)
    worst = max(cell_regret(low[max(first, r - radius)], high[min(last, r + radius)])
                for r in reports)
    return worst, len(reports)


def lifetime_table(low, high):
    """Life reports never reveal AUF. Net rises with both life and AUF, so two corners
    certify the worst loss in each contiguous cell, including an error report outside the set.
    """
    if not low or any(type(t) is not int or not 0 <= t <= 200 or not exact(value)
                      for series in (low, high) for t, value in series.items()):
        raise ValueError("expected exact payoffs for integer years from 0 to 200")
    first, last = min(low), max(low)
    lives = range(first, last + 1)
    if (low.keys() != high.keys() or len(low) != len(lives)
            or any(low[t] > high[t] for t in lives)
            or any(series[t] < series[t-1] for series in (low, high) for t in lives[1:])):
        raise ValueError("expected ordered payoff bounds on a consecutive life set")

    baseline = cell_regret(low[first], high[last])

    def price(loss):
        reduction = baseline - loss
        # At break-even, keeping the original evidence costs no more. Do the
        # strict comparison before rounding, even for a sub-cent reduction.
        fee = ceil(reduction * 100) - 1 if reduction > 0 else None
        return {"regret_cents": cents(loss), "reduction_cents": cents(reduction), "max_fee_cents": fee}

    cuts = {}
    separating = []
    for cut in range(first - 1, last + 1):
        left = cell_regret(low[first], high[cut]) if cut >= first else 0
        right = cell_regret(low[cut + 1], high[last]) if cut < last else 0
        cuts[str(cut)] = price(max(left, right))
        if first <= cut < last and high[cut] < 0 < low[cut + 1]:
            separating.append(cut)
    errors = {}
    for radius in range(7):
        worst, count = bounded_lifetime_loss(low, high, radius)
        errors[str(radius)] = dict(price(worst), reports=count)
    return {
        "integer_life_only": True,
        "no_information_cents": cents(baseline),
        "net_pv_cents": {str(t): [floor(low[t] * 100), ceil(high[t] * 100)] for t in lives},
        "ambiguous_years": [t for t in lives if low[t] <= 0 <= high[t]],
        "separating_cuts": separating,
        "cut_after_year": cuts,
        "bounded_error": errors,
    }


def joint_cells(bounds, columns, deadline, limit):
    """Group worlds by what is observable. No action may use the hidden bias or AUF."""
    cells = {}
    reports = zip(*columns, strict=True) if columns else repeat((), len(bounds))
    for pos, (pair, report) in enumerate(zip(bounds, reports, strict=True)):
        if pos % 64 == 0 and monotonic() >= deadline:
            raise TimeoutError("measurement search exceeded its time budget")
        prior = cells.get(report)
        if prior is None:
            if len(cells) >= limit:
                raise TimeoutError("measurement search exceeded its cell budget")
            cells[report] = pair
        else:
            cells[report] = min(prior[0], pair[0]), max(prior[1], pair[1])
    return cells


def payoff_ranks(bounds):
    """Order exact payoffs once. Bias changes reports but repeats the same yearly bounds."""
    runs = [(pair, sum(1 for _ in group)) for pair, group in groupby(bounds)]
    # A signed rank preserves order, zero and negation. Those are the only
    # operations in the cell extrema and minimax loss. Keep one slot per world.
    # A long discount horizon can leave thousands of bits in a denominator.
    # Use reduced ratios for lookups to avoid repeated rational hashing.
    magnitudes = {(0, 1): 0}
    for pair, _ in runs:
        for x in pair:
            value = abs(x)
            magnitudes[value.numerator, value.denominator] = value

    # Long offers often share one denominator per AUF endpoint. Order these
    # as integers even if hundreds of payoffs converge on the same amount.
    # Bound the LCM to three factors (low, cut, high). For arbitrary inputs
    # use a monotone prefix and break every tie with the original fraction.
    denominators = {d for n, d in magnitudes if n}
    if len(denominators) <= 3:
        scale = lcm(*denominators)
        weights = {d: scale // d for d in denominators | {1}}
        amounts = sorted(magnitudes.values(), key=lambda x: x.numerator * weights[x.denominator])
    else:
        amounts = sorted(magnitudes.values(), key=lambda x: ((x.numerator << 64) // x.denominator, x))
    values = {i: x for i, x in enumerate(amounts)}
    values.update({-i: -x for i, x in enumerate(amounts) if i})
    rank = {(x.numerator, x.denominator): i for i, x in values.items()}
    indexed = []
    for (lo, hi), count in runs:
        indexed.extend([(rank[lo.numerator, lo.denominator], rank[hi.numerator, hi.denominator])] * count)
    return indexed, values


def alternatives(bounds, readings, costs, budget, deadline):
    """One pass over the empty, singleton and pair portfolios, in stable tie order."""
    if monotonic() >= deadline:
        raise TimeoutError("measurement search exceeded its time budget")
    indexed, values = payoff_ranks(bounds)
    remaining = 1024
    for size in range(budget + 1):
        for subset in combinations(sorted(readings), size):
            columns = [readings[i] for i in subset]
            cells = joint_cells(indexed, columns, deadline, remaining)
            remaining -= len(cells)
            # A cell has one decision. Its two extreme payoffs bound the regret
            # of each choice even if intermediate payoffs are not enumerated.
            worst, report = max((cell_regret(*pair), outcome) for outcome, pair in cells.items())
            # Restore exact amounts before charging costs or comparing portfolios.
            loss = values[worst]
            lo, hi = cells[report]
            choice = loss + sum(costs[i] for i in subset), size, subset
            if monotonic() >= deadline:
                raise TimeoutError("measurement search exceeded its time budget")
            yield choice, loss, len(cells), report, (values[lo], values[hi])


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
    if (set(net) != set(YEARS) or any(type(k) is not int or not exact(v) for k, v in net.items())):
        raise ValueError("missing or inexact payoff")
    bounds = [(net[t], net[t]) for t, _ in STATES]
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
    loss, _, subset = min(row[0] for row in alternatives(bounds, readings, costs, budget, deadline))
    if monotonic() >= deadline:
        raise TimeoutError("measurement search exceeded its time budget")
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
