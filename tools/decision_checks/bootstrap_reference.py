"""BD-230 cross-check by unordered occupancies and multinomial coefficients.

The insertion recurrence in bootstrap.py never runs here. Permuting equal
counts, swapping endpoints, or exchanging whole error pairs preserves both
statistics, so one representative and its multiplicity suffice.
"""
from collections import Counter
from math import comb, factorial, isfinite, prod
from time import monotonic


def labelings(items):
    """Ways to assign a multiset to distinguishable labels, including zeros."""
    return factorial(len(items)) // prod(factorial(k) for k in Counter(items).values())


def partitions(budget, size, maximum):
    """Nonincreasing occupancies of exactly size labels, using at most budget draws."""
    if not size:
        yield ()
        return
    for first in range(min(maximum, budget) + 1):
        for rest in partitions(budget - first, size - 1, first):
            yield (first, *rest)


def matchings(budget, size, previous):
    """Descending pairs (larger count first), with permutation symmetry removed."""
    if not size:
        yield ()
        return
    for a in range(min(previous[0], budget) + 1):
        for b in range(min(a, budget - a) + 1):
            if (a, b) <= previous:
                for rest in matchings(budget - a - b, size - 1, (a, b)):
                    yield ((a, b), *rest)


def affected(n, shape, errors):
    if shape == "star":
        for hub in range(n + 1):
            for leaves in partitions(n - hub, errors, n):
                yield (hub, *leaves), hub * sum(leaves), labelings(leaves)
    else:
        for pairs in matchings(n, errors, (n, n)):
            orientations = 2 ** sum(a != b for a, b in pairs)
            counts = tuple(c for pair in pairs for c in pair)
            yield counts, sum(a * b for a, b in pairs), orientations * labelings(pairs)


def histogram(n, shape, errors, *, deadline):
    """Count joint masses of distinct-ID pairs and incorrect pairs for the two fixtures."""
    if (type(n) is not int or not 2 <= n <= 20 or type(errors) is not int or not 0 <= errors <= 4
            or not isfinite(deadline)
            or shape not in ("matching", "star")):
        raise ValueError("reference requires 2..20 markets and at most four matching or star errors")
    isolates = n - (2 * errors if shape == "matching" else errors + 1)
    if isolates < 0:
        raise ValueError("error pattern exceeds roster")

    # Group assignments of unaffected IDs by draw count and sum of squares.
    # Each multiset of c copies has m! / product(c!) distinct draw orders.
    other = [Counter() for _ in range(n + 1)]
    for counts in partitions(n, isolates, n):
        if monotonic() >= deadline:
            raise TimeoutError("occupancy enumeration exceeded time budget")
        m = sum(counts)
        orders = factorial(m) // prod(map(factorial, counts))
        other[m][sum(c*c for c in counts)] += labelings(counts) * orders

    hist = Counter()
    for counts, wrong, assignments in affected(n, shape, errors):
        if monotonic() >= deadline:
            raise TimeoutError("occupancy enumeration exceeded time budget")
        used = sum(counts)
        # Choose which slots contain affected IDs, then order those copies.
        ways = assignments * comb(n, used) * (factorial(used) // prod(map(factorial, counts)))
        square = sum(c*c for c in counts)
        for rest, mass in other[n - used].items():
            denominator = (n*n - square - rest) // 2
            hist[denominator, wrong] += ways * mass
            if len(hist) > 25_000:
                raise TimeoutError("occupancy enumeration exceeded state budget")
    if sum(hist.values()) != n**n:
        raise ArithmeticError("occupancy enumeration lost bootstrap mass")
    return hist


def check(observed, n, shape, errors, *, deadline):
    expected = histogram(n, shape, errors, deadline=deadline)
    for key in sorted(expected.keys() | observed.keys()):
        if observed.get(key) != expected.get(key):
            raise ArithmeticError(f"{shape} bin {key}: observed {observed.get(key)}, expected {expected.get(key)}")
