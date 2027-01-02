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
        operations = ["pair"] * k
    elif max(degrees.values()) == k:
        # Retain the multiplicity of the common endpoint through its last leaf.
        operations = ["open"] + ["keep"] * (k - 1) + ["leaf"]
    else:
        raise ValueError("oracle supports only a matching or a single star")

    singles = ["single"] * (n - len(degrees))
    layer = _insert(n, operations, max_states, deadline, singles=singles)
    hist = Counter()
    for (used, duplicates, wrong, _), mass in layer.items():
        if used == n:
            hist[limit - duplicates, wrong] += mass
    if sum(hist.values()) != n**n:
        raise ArithmeticError("bootstrap mass does not cover the sample space")
    if monotonic() >= deadline:
        raise TimeoutError("exact tail unavailable within time budget")
    return hist


def _pair_choices(n, used):
    """Insert both endpoints of a disjoint error edge, including zero copies.

    Swapping a and b preserves C(used+a,a) C(used+a+b,b), duplicates and
    mistakes. Count distinct orientations twice and equal counts once.
    """
    for a in range(n - used + 1):
        for b in range(min(a, n - used - a) + 1):
            total = used + a + b
            ways = comb(used + a, a) * comb(total, b) * (1 if a == b else 2)
            yield 0, total, comb(a, 2) + comb(b, 2), ways, a*b


def _columns(n, operations, max_states, deadline):
    """Insert a market or a disjoint pair, grouping states by their insertion choices.

    For fixed (used, wrong, active), all duplicate counts have the same
    transitions. Store their string counts as the digits of one integer.
    A digit is at most n**used <= n**n, so it cannot carry into its neighbor.
    Inserting c copies shifts the digits by C(c, 2) and scales each by
    C(used+c, c). A separate bit per occupied digit counts the actual
    states, including partial draws and unfinished endpoints.
    """
    width = (n**n).bit_length()
    choices = [
        [(c, used + c, comb(c, 2), comb(used + c, c), 0) for c in range(n - used + 1)]
        for used in range(n + 1)
    ]
    pairs = [list(_pair_choices(n, u)) for u in range(n + 1)] if "pair" in operations else ()
    layer = {(0, 0, 0): (1, 1)}
    for op in operations:
        moves = pairs if op == "pair" else choices
        following = {}
        states = opened = 0
        for (used, wrong, active), (present, mass) in layer.items():
            if monotonic() >= deadline:
                raise TimeoutError("exact tail unavailable within time budget")
            if op == "pair":
                # Count the intermediate open layer too. Its state retains
                # a, so used+a and a uniquely recover the previous length.
                opened += present.bit_count() * (n - used + 1)
                if opened > max_states:
                    raise TimeoutError("exact tail unavailable within state budget")
            for c, total, extra, ways, mistakes in moves[used]:
                copies = c if op == "open" else active if op == "keep" else 0
                key = total, wrong + active * c + mistakes, copies
                mask, old = following.get(key, (0, 0))
                new = present << extra
                states += (new & ~mask).bit_count()
                if states > max_states:
                    raise TimeoutError("exact tail unavailable within state budget")
                following[key] = mask | new, old + ((mass * ways) << (width * extra))
        layer = following
    return layer


def _insert(n, operations, max_states, deadline, *, singles=()):
    """Decode each occupied digit, interleaving isolated IDs for the full law."""
    if operations and len(singles) > 1:
        affected = _columns(n, operations, max_states, deadline)
        isolated = _columns(n, singles, max_states, deadline)
        layer = _interleave(n, affected, isolated, max_states, deadline)
    else:
        layer = _columns(n, [*operations, *singles], max_states, deadline)
    width = (n**n).bit_length()
    result = {}
    digit = (1 << width) - 1
    for (used, wrong, active), (present, mass) in layer.items():
        if monotonic() >= deadline:
            raise TimeoutError("exact tail unavailable within time budget")
        while present:
            duplicates = present.bit_length() - 1
            result[used, duplicates, wrong, active] = (mass >> (width * duplicates)) & digit
            present ^= 1 << duplicates
    return result


def _interleave(n, affected, isolated, max_states, deadline):
    """Interleave independent strings, tracking even the shorter draws.

    Every isolated market can be absent, so each earlier layer embeds in
    the final one. Check all supports. Only full draws need their masses:
    multiplying the two polynomials adds duplicate counts in every split.
    """
    choices = []
    for c in range(n + 1):
        present, mass = isolated[c, 0, 0]
        offsets = []
        while present:
            d = present.bit_length() - 1
            offsets.append(d)
            present ^= 1 << d
        choices.append((offsets, mass * comb(n, c)))
    masks = {}
    counts = Counter()
    states = 0
    for (used, wrong, _), (present, mass) in affected.items():
        if monotonic() >= deadline:
            raise TimeoutError("exact tail unavailable within time budget")
        free = n - used
        for c in range(free + 1):
            key = used + c, wrong, 0
            old = mask = masks.get(key, 0)
            for offset in choices[c][0]:
                mask |= present << offset
            states += (mask ^ old).bit_count()
            if states > max_states:
                raise TimeoutError("exact tail unavailable within state budget")
            masks[key] = mask
        counts[n, wrong, 0] += mass * choices[free][1]
    return {key: (masks[key], total) for key, total in counts.items()}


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
