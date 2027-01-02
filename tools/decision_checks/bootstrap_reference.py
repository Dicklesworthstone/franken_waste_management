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


def matching_slots(n, size):
    """Yield free slots, squared counts, wrong pairs and ways to place the affected IDs.

    List one representative per multiset of endpoint counts, largest pair
    first. Place each pair in the slots still free. There are 'left' choices
    of its label and two orientations unless its counts tie. On the r-th
    identical pair divide by r, since exchanging those labels changes nothing.
    The accumulated label factor is size! / (left! * product(repetitions!)).
    """
    def visit(free, left, previous, repeat, square, wrong, ways):
        if not left:
            yield free, square, wrong, ways
            return
        for a in range(min(previous[0], free) + 1):
            for b in range(min(a, free - a) + 1):
                pair = (a, b)
                if pair > previous:
                    break
                r = repeat + 1 if pair == previous else 1
                slots = comb(free, a) * comb(free - a, b)
                weight = ways * left * slots * (1 if a == b else 2) // r
                yield from visit(free - a - b, left - 1, pair, r, square + a*a + b*b, wrong + a*b, weight)

    yield from visit(n, size, (n, n), 0, 0, 0, 1)


def affected(n, shape, errors):
    if shape == "matching":
        yield from matching_slots(n, errors)
        return
    for hub in range(n + 1):
        for leaves in partitions(n - hub, errors, n):
            counts = (hub, *leaves)
            used = sum(counts)
            orders = factorial(used) // prod(map(factorial, counts))
            ways = labelings(leaves) * comb(n, used) * orders
            yield n - used, sum(c*c for c in counts), hub * sum(leaves), ways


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
    for free, square, wrong, ways in affected(n, shape, errors):
        if monotonic() >= deadline:
            raise TimeoutError("occupancy enumeration exceeded time budget")
        for rest, mass in other[free].items():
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
