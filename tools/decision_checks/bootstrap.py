"""BD-230 offline reference for fully ordered F3 fixtures, never a publication decision."""
from collections import Counter
from fractions import Fraction
from itertools import combinations, islice
from math import comb, isfinite
from time import monotonic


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
        operations = ["open", "leaf"] * k + ["single"] * (n - 2 * k)
    elif max(degrees.values()) == k:
        # Retain the multiplicity of the common endpoint through its last leaf.
        operations = ["open"] + ["keep"] * (k - 1) + ["leaf"] + ["single"] * (n - k - 1)
    else:
        raise ValueError("oracle supports only a matching or a single star")

    # (slots filled, same-ID pairs, errors, open endpoint copies) -> string count
    layer = {(0, 0, 0, 0): 1}
    for op in operations:
        following = Counter()
        for (used, duplicates, wrong, active), mass in layer.items():
            if monotonic() > deadline:
                raise TimeoutError("exact tail unavailable within time budget")
            for c in range(n - used + 1):
                copies = c if op == "open" else active if op == "keep" else 0
                key = used + c, duplicates + comb(c, 2), wrong + active * c, copies
                following[key] += mass * comb(used + c, c)
                if len(following) > max_states:
                    raise TimeoutError("exact tail unavailable within state budget")
        layer = following
    hist = Counter()
    for (used, duplicates, wrong, _), mass in layer.items():
        if used == n:
            hist[comb(n, 2) - duplicates, wrong] += mass
    if sum(hist.values()) != n**n:
        raise ArithmeticError("bootstrap mass does not cover the sample space")
    if monotonic() >= deadline:
        raise TimeoutError("exact tail unavailable within time budget")
    return hist


def exact_tail(ranks):
    """Evaluate a complete permutation of holdout ranks in predicted order."""
    n = len(ranks)
    if (not 2 <= n <= 20 or any(type(rank) is not int for rank in ranks)
            or set(ranks) != set(range(1, n + 1))):
        raise ValueError("requires fully ordered ranks 1 through n with no abstentions")
    errors = {(i, j) for i, j in combinations(range(n), 2) if ranks[i] > ranks[j]}
    rates = Counter()
    for (den, wrong), mass in distribution(n, errors).items():
        rates[Fraction(wrong, den) if den else Fraction()] += mass
    total = n**n
    cumulative = 0
    for rate, mass in sorted(rates.items()):
        cumulative += mass
        if 20 * cumulative >= 19 * total:
            return {"wrong": len(errors), "pairs": comb(n, 2), "q95": str(rate),
                    "above_five_percent": str(sum(m for r, m in rates.items() if 20 * r > 1)),
                    "strings": str(total)}
    raise ArithmeticError("empty bootstrap law")


def challenge():
    matched = [2, 1, 4, 3, 6, 5, 8, 7, *range(9, 21)]
    shared = [2, 3, 4, 5, 1, *range(6, 21)]
    return {"matching": exact_tail(matched), "star": exact_tail(shared)}
