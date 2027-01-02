"""BD-230 offline reference for fully ordered F3 fixtures, never a publication decision."""
from collections import Counter
from collections.abc import Mapping, Set
from fractions import Fraction
from itertools import combinations, islice
from math import comb, isfinite, lcm
from time import monotonic

import bootstrap_reference


def distribution(n, errors, *, max_states=25_000, seconds=5):
    """Count strings of n draws by (distinct-ID pair count, wrong pair count).

    errors is a set of unordered, zero-based market pairs. The caller must
    supply all determinate observations. A star and a matching have just one
    open endpoint at a time in the insertion orders used below.
    """
    if type(max_states) is not int or not isfinite(seconds):
        raise ValueError("invalid state or time budget")
    deadline = monotonic() + min(seconds, 5)
    max_states = min(max_states, 25_000)
    if type(n) is not int or not 2 <= n <= 20:
        raise ValueError("supply 2..20 markets")
    limit = comb(n, 2)
    errors = tuple(islice(errors, limit + 1))
    if (len(errors) > limit
            or any(type(pair) not in (tuple, list) or len(pair) != 2 for pair in errors)
            or any(type(i) is not int or type(j) is not int or not 0 <= i < j < n for i, j in errors)
            or len({(i, j) for i, j in errors}) != len(errors)):
        raise ValueError("supply 2..20 markets and distinct ordered endpoints i < j")
    degrees = Counter(i for pair in errors for i in pair)
    k = len(errors)
    if not k or max(degrees.values()) == 1:
        # Insert matched endpoints consecutively, then the isolated markets.
        operations = ["open", "leaf"] * k
    elif max(degrees.values()) == k:
        # Retain the multiplicity of the common endpoint through its last leaf.
        operations = ["open"] + ["keep"] * (k - 1) + ["leaf"]
    else:
        raise ValueError("oracle supports only a matching or a single star")

    singles = ["single"] * (n - len(operations))
    if operations and len(singles) > 1:
        affected = _insert(n, operations, max_states, deadline)
        isolated = _insert(n, singles, max_states, deadline)
        layer = _interleave(n, affected, isolated, max_states, deadline)
    else:
        layer = _insert(n, operations + singles, max_states, deadline)
    hist = Counter()
    for (used, duplicates, wrong, _), mass in layer.items():
        if used == n:
            hist[limit - duplicates, wrong] += mass
    if sum(hist.values()) != n**n:
        raise ArithmeticError("bootstrap mass does not cover the sample space")
    if monotonic() >= deadline:
        raise TimeoutError("exact tail unavailable within time budget")
    return hist


def _insert(n, operations, max_states, deadline):
    # (slots filled, same-ID pairs, errors, open endpoint copies) -> string count
    layer = {(0, 0, 0, 0): 1}
    # All states with the same number of used slots have the same choices
    # of positions for the next ID. Only the open endpoint affects errors.
    choices = [
        [(c, used + c, comb(c, 2), comb(used + c, c)) for c in range(n - used + 1)]
        for used in range(n + 1)
    ]
    for op in operations:
        following = Counter()
        for (used, duplicates, wrong, active), mass in layer.items():
            if monotonic() > deadline:
                raise TimeoutError("exact tail unavailable within time budget")
            for c, total, extra, ways in choices[used]:
                copies = c if op == "open" else active if op == "keep" else 0
                key = total, duplicates + extra, wrong + active * c, copies
                following[key] += mass * ways
                if len(following) > max_states:
                    raise TimeoutError("exact tail unavailable within state budget")
        layer = following
    return layer


def _interleave(n, affected, isolated, max_states, deadline):
    """Every draw splits uniquely into two ordered strings on disjoint IDs.

    Choose slots for the isolated string. No reversal touches it. Keep even
    the shorter draws for the state cap. Inserting zero copies carries each
    previous key forward, so the last isolated layer bounds every skipped one.
    """
    options = []
    for used in range(n + 1):
        if monotonic() >= deadline:
            raise TimeoutError("exact tail unavailable within time budget")
        options.append([
            (used + c, extra, ways * comb(used + c, c))
            for (c, extra, _, _), ways in isolated.items() if used + c <= n
        ])
    combined = Counter()
    for (used, duplicates, wrong, _), mass in affected.items():
        if monotonic() >= deadline:
            raise TimeoutError("exact tail unavailable within time budget")
        for total, extra, ways in options[used]:
            combined[total, duplicates + extra, wrong, 0] += mass * ways
            if len(combined) > max_states:
                raise TimeoutError("exact tail unavailable within state budget")
    return combined


def exact_tail(ranks, *, expected_errors=None, pattern=None):
    """Evaluate a complete permutation of holdout ranks in predicted order."""
    deadline = monotonic() + 5
    if isinstance(ranks, (Mapping, Set, str, bytes, bytearray)):
        raise ValueError("expected a sequence of ranks in predicted order")
    ranks = tuple(islice(ranks, 21))
    n = len(ranks)
    if (not 2 <= n <= 20 or any(type(rank) is not int for rank in ranks)
            or set(ranks) != set(range(1, n + 1))):
        raise ValueError("requires fully ordered ranks 1 through n with no abstentions")
    errors = {(i, j) for i, j in combinations(range(n), 2) if ranks[i] > ranks[j]}
    if expected_errors is not None and (type(expected_errors) is not int or expected_errors != len(errors)):
        raise ValueError("declared error count disagrees with the ranking")
    if pattern is not None:
        degrees = Counter(i for edge in errors for i in edge)
        if not ((pattern == "matching" and len(degrees) == 2 * len(errors))
                or (pattern == "star" and max(degrees.values(), default=0) == len(errors))):
            raise ValueError("declared error pattern disagrees with the ranking")
    hist = distribution(n, errors, seconds=deadline - monotonic())
    if pattern is not None:
        bootstrap_reference.check(hist, n, pattern, len(errors), deadline=deadline)
    # Every nonzero denominator is at most C(n, 2). A common denominator
    # lets equal rates coalesce and sort exactly without reducing each bin.
    limit = comb(n, 2)
    scale = lcm(*range(1, limit + 1))
    units = [0] + [scale // den for den in range(1, limit + 1)]
    rates = Counter()
    for (den, wrong), mass in hist.items():
        rates[wrong * units[den]] += mass
    total = n**n
    cumulative = 0
    for rate, mass in sorted(rates.items()):
        cumulative += mass
        if 20 * cumulative >= 19 * total:
            above = sum(m for r, m in rates.items() if 20 * r > scale)
            if monotonic() >= deadline:
                raise TimeoutError("exact tail unavailable within time budget")
            return {"wrong": len(errors), "pairs": limit, "q95": str(Fraction(rate, scale)),
                    "above_five_percent": str(above),
                    "strings": str(total)}
    raise ArithmeticError("empty bootstrap law")


def challenge():
    matched = [2, 1, 4, 3, 6, 5, 8, 7, *range(9, 21)]
    shared = [2, 3, 4, 5, 1, *range(6, 21)]
    return {"matching": exact_tail(matched, expected_errors=4, pattern="matching"),
            "star": exact_tail(shared, expected_errors=4, pattern="star")}
