"""BD-230 cross-check by unordered occupancies and multinomial coefficients.

The insertion recurrence in bootstrap.py never runs here. Permuting equal
counts, swapping endpoints, or exchanging whole error pairs preserves both
statistics, so one representative and its multiplicity suffice.
"""
from collections import Counter
from math import comb, factorial, isfinite
from time import monotonic


def occupancies(n, size):
    """Count lengths, sums of squares and ordered words for labeled markets.

    List only positive occupancies in descending order. The unchosen labels
    have count zero. With r equal parts the last choice has r equivalent
    positions, so divide by r to preserve one labeling per assignment.
    The remaining factor is the multinomial coefficient for those labels.
    """
    def visit(used, left, largest, repeat, square, labels, divisor):
        yield used, square, labels * factorial(used) // divisor
        if left:
            for count in range(1, min(largest, n - used) + 1):
                r = repeat + 1 if count == largest else 1
                yield from visit(used + count, left - 1, count, r, square + count*count,
                                 labels * left // r, divisor * factorial(count))

    yield from visit(0, size, n, 0, 0, 1, 1)


def matching_slots(n, size):
    """Yield free slots, squared counts, wrong pairs and ways to place the affected IDs.

    List one representative per multiset of endpoint counts, largest pair
    first. Place each pair in the slots still free. There are 'left' choices
    of its label and two orientations unless its counts tie. On the r-th
    identical pair divide by r, since exchanging those labels changes nothing.
    The accumulated label factor is size! / (left! * product(repetitions!)).
    """
    choices = [[] for _ in range(n + 1)]
    for free, pool in enumerate(choices):
        for a in range(1, free + 1):
            for b in range(min(a, free - a) + 1):
                slots = comb(free, a) * comb(free - a, b)
                pool.append(((a, b), free - a - b, a*a + b*b, a*b, slots * (1 if a == b else 2)))

    stack = [(n, size, (n, n), 0, 0, 0, 1)]
    while stack:
        free, left, previous, repeat, square, wrong, ways = stack.pop()
        # Unused error pairs have two zeros. Count them once here.
        yield free, square, wrong, ways
        if left:
            for pair, remaining, extra, errors, slots in choices[free]:
                if pair > previous:
                    break
                r = repeat + 1 if pair == previous else 1
                weight = ways * left * slots // r
                stack.append((remaining, left - 1, pair, r, square + extra, wrong + errors, weight))


def affected(n, shape, errors):
    if shape == "matching":
        yield from matching_slots(n, errors)
        return
    for used, square, orders in occupancies(n, errors):
        ways = orders * comb(n, used)
        free = n - used
        for hub in range(free + 1):
            yield free - hub, square + hub*hub, hub * used, ways * comb(free, hub)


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
    for m, square, orders in occupancies(n, isolates):
        if monotonic() >= deadline:
            raise TimeoutError("occupancy enumeration exceeded time budget")
        other[m][square] += orders

    # Both error graphs are bipartite. Wrong pairs cross a cut, so even
    # counting every cross pair gives at most floor(n*n/4). A dense table
    # holds at most 101 * 191 cells, including the empty denominator.
    width = comb(n, 2) + 1
    height = n*n // 4 + 1
    if width * height > 25_000:
        raise TimeoutError("occupancy enumeration exceeded state budget")
    bins = [[0] * width for _ in range(height)]
    for free, square, wrong, ways in affected(n, shape, errors):
        if monotonic() >= deadline:
            raise TimeoutError("occupancy enumeration exceeded time budget")
        row = bins[wrong]
        remaining = n*n - square
        for rest, mass in other[free].items():
            row[(remaining - rest) // 2] += ways * mass
    hist = Counter({(den, wrong): mass for wrong, row in enumerate(bins)
                    for den, mass in enumerate(row) if mass})
    if monotonic() >= deadline:
        raise TimeoutError("occupancy enumeration exceeded time budget")
    if sum(hist.values()) != n**n:
        raise ArithmeticError("occupancy enumeration lost bootstrap mass")
    return hist


def check(observed, n, shape, errors, *, deadline):
    expected = histogram(n, shape, errors, deadline=deadline)
    if dict(expected) == dict(observed):
        return
    for key in sorted(expected.keys() | observed.keys()):
        if key not in observed or key not in expected or observed[key] != expected[key]:
            raise ArithmeticError(f"{shape} bin {key}: observed {observed.get(key)}, expected {expected.get(key)}")
