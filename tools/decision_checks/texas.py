"""BD-231. An offline equal-cost coverage comparison, separate from R07 and F3."""
import csv
import hashlib
import io
from fractions import Fraction
from itertools import combinations
from math import comb, isfinite
from pathlib import Path
from time import monotonic

SOURCE = (Path(__file__).resolve().parents[2] / ".mor/run-20261130T2200Z/repro"
          / "P02-SB-landfill-identification/tx_joined.csv")
DIGEST = "789a0ab334809e4ea82fa148a4265b13a75405b3e392603dc554227d6c24a8a4"


class SourceMismatch(ValueError):
    def __init__(self, observed):
        self.observed = observed
        super().__init__("Texas source digest differs from the registered comparison")


def balances(rows):
    values = {}
    seen = set()
    for r in rows:
        # Unknown spellings in this fixed cut cannot silently exclude a site.
        if (not isinstance(r, dict) or r.get("grade") not in ("A", "B", "R")
                or r.get("is_open") not in ("Y", "N")
                or r.get("permit_shared_with_other_fid") not in ("False", "True")):
            raise ValueError("missing or invalid cohort membership fields")
        # Check the source population before exclusion. Two different grades
        # or open flags for one ID cannot make it a unique observation.
        key = r.get("facility_id")
        if not isinstance(key, str) or not key or key != key.strip() or key in seen:
            raise ValueError("invalid or repeated facility ID")
        seen.add(key)
        if (r["grade"] not in {"A", "B"} or r["is_open"] != "Y"
                or r["permit_shared_with_other_fid"] != "False"):
            continue
        if any(not isinstance(r.get(k), str) or not r[k].strip()
               for k in ("s_rem_st", "capacity_t", "g_cum_t_asof")):
            raise ValueError("missing eligible balance")
        state = Fraction(r["s_rem_st"])
        if state <= 0:
            raise ValueError("state denominator must be positive")
        federal = (Fraction(r["capacity_t"]) - Fraction(r["g_cum_t_asof"])) / Fraction("0.90718474")
        values[key] = state, federal
    return values


def pinned_balances(raw):
    observed = hashlib.sha256(raw).hexdigest()
    if observed != DIGEST:
        raise SourceMismatch(observed)
    return balances(csv.DictReader(io.StringIO(raw.decode("utf-8"))))


def read_pinned(path=SOURCE):
    return pinned_balances(path.read_bytes())


def valid_balances(values):
    if not isinstance(values, dict) or len({type(i) for i in values}) > 1:
        return False
    return all((type(i) is int or (type(i) is str and i.strip()))
               and type(pair) in (tuple, list) and len(pair) == 2
               and all(type(x) in (int, Fraction) for x in pair) and pair[0] > 0
               for i, pair in values.items())


def conflicts(values, percent):
    """Only count opposite *strict* orders that survive both interval expansions."""
    if type(percent) not in (int, Fraction) or not 0 <= percent < 100:
        raise ValueError("invalid stress width")
    if not valid_balances(values) or any(g < 0 for _, g in values.values()):
        raise ValueError("the comparison requires exact balances after mandatory review exclusions")
    # Each endpoint has the common divisor 100 * percent.denominator.
    # Cancel it once and keep each balance's own positive denominator.
    scale = 100 * percent.denominator
    lo, hi = scale - percent.numerator, scale + percent.numerator

    def interval(x):
        return lo * x.numerator, hi * x.numerator, x.denominator

    def before(a, b):
        # The upper end of a must be strictly below the lower end of b.
        return a[1] * b[2] < b[0] * a[2]

    ends = {i: (interval(s), interval(g)) for i, (s, g) in values.items()}
    edges = []
    for i, j in combinations(sorted(values), 2):
        si, gi = ends[i]
        sj, gj = ends[j]
        if (before(si, sj) and before(gj, gi)) or (before(sj, si) and before(gi, gj)):
            edges.append((i, j))
    return edges


def compare(values, percent=0, *, picks=3, costs=None, seconds=0.1, subset_cap=25_000):
    """Choose additional reviews at one unit each, or at a supplied common exact cost."""
    if not valid_balances(values):
        raise ValueError("expected distinct facility IDs, positive state balances and exact amounts")
    if type(picks) is not int or type(subset_cap) is not int or not isfinite(seconds):
        raise ValueError("invalid review budget")
    mandatory = sorted(i for i, (_, g) in values.items() if g < 0)
    pool = {i: pair for i, pair in values.items() if pair[1] >= 0}
    result = {"eligible": len(values), "mandatory": mandatory, "stress_pct": percent,
              "pairs": comb(len(pool), 2)}
    # The 64-site cap bounds the bit table to 64 masks of at most 2,016 bits.
    if len(values) > 64 or not 1 <= picks <= min(3, len(pool)):
        return dict(result, unavailable="unsupported review budget or cohort")
    if costs is not None:
        id_type = type(next(iter(pool)))
        if (type(costs) is not dict or costs.keys() != pool.keys()
                or any(type(i) is not id_type or type(c) not in (int, Fraction) or c < 0
                       for i, c in costs.items())
                or len(set(costs.values())) != 1):
            return dict(result, unavailable="one common exact cost required for all optional reviews")
    deadline = monotonic() + min(seconds, 0.1)
    edges = conflicts(pool, percent)
    masks = dict.fromkeys(sorted(pool), 0)
    for pos, (i, j) in enumerate(edges):
        masks[i] |= 1 << pos
        masks[j] |= 1 << pos

    def hit(selection):
        mask = 0
        for site in selection:
            mask |= masks[site]
        return mask.bit_count()

    def report(selection):
        reached = hit(selection)
        if reached != sum(i in selection or j in selection for i, j in edges):
            raise ArithmeticError("edge incidence disagrees with mask union")
        return {"ids": list(selection), "reached": reached}

    gap = sorted(masks, key=lambda i: abs(Fraction(pool[i][1], pool[i][0]) - 1), reverse=True)
    degree = sorted(masks, key=lambda i: masks[i].bit_count(), reverse=True)
    greedy = []
    alternatives = []
    ids = list(masks)
    bits = list(masks.values())
    for k in range(1, picks + 1):
        count = comb(len(masks), k)
        if count > min(subset_cap, 25_000):
            return dict(result, unavailable="subset budget exceeded")
        greedy.append(max((i for i in masks if i not in greedy), key=lambda i: hit(greedy + [i])))
        best = -1
        winners = 0
        # All completions of a prefix share its union. Visit every subset in
        # lexicographic order, with at most 64 completions between clock checks.
        visited = 0
        for prefix in combinations(range(len(ids)-1), k-1):
            if monotonic() >= deadline:
                return dict(result, unavailable="search timed out")
            mask = 0
            for pos in prefix:
                mask |= bits[pos]
            start = prefix[-1]+1 if prefix else 0
            visited += len(ids) - start
            for last in range(start, len(ids)):
                score = (mask | bits[last]).bit_count()
                if score > best:
                    choice = [ids[j] for j in (*prefix, last)]
                    best, winners = score, 1
                elif score == best:
                    winners += 1
        if visited != count:
            raise ArithmeticError("incomplete subset enumeration")
        alternatives.append({"k": k, "subsets": count, "co_optimal": winners,
                             "gap": report(gap[:k]), "degree": report(degree[:k]),
                             "greedy": report(greedy), "optimal": report(choice)})
    if monotonic() >= deadline:
        return dict(result, unavailable="search timed out")
    return dict(result, conflicts=len(edges), alternatives=alternatives)


def check_cover(pool, edges, cover, groups):
    """An upper bound by incidence and an equal lower bound by disjoint cliques."""
    # A valid cover for an incomplete graph need not cover the source balances.
    # Reconstruct the nominal relation independently of the interval search.
    if not valid_balances(pool) or len(pool) > 64 or any(g < 0 for _, g in pool.values()):
        return False
    if not all(type(seq) in (list, tuple) for seq in (edges, cover, groups)):
        return False
    # Reject malformed IDs before Python can equate True, 1 and 1.0.
    id_type = type(next(iter(pool), None))
    if any(type(seq) not in (list, tuple)
           or any(type(i) is not id_type for i in seq) for seq in [cover, *edges, *groups]):
        return False
    pairs = {(i, j) for i, j in combinations(sorted(pool), 2)
             if (pool[i][0] - pool[j][0]) * (pool[i][1] - pool[j][1]) < 0}
    supplied = list(edges)
    if len(supplied) != len(pairs) or set(map(tuple, supplied)) != pairs:
        return False
    vertices = [i for group in groups for i in group]
    if (sorted(vertices) != sorted(pool) or not set(cover) <= set(pool)
            or len(set(cover)) != len(cover) or any(not group for group in groups)):
        return False
    remaining = set(pool) - set(cover)
    if any(i in remaining and j in remaining for i, j in pairs):
        return False
    return (len(remaining) == len(groups)
            and all(pair in pairs for g in groups for pair in combinations(sorted(g), 2)))


def cover_witness(values):
    if not valid_balances(values):
        raise ValueError("invalid facility balances")
    if len(values) > 64:
        raise ValueError("cover exceeds the registered cohort bound")
    pool = {i: pair for i, pair in values.items() if pair[1] >= 0}
    # Longest nondecreasing state sequence after sorting by federal balance.
    # Break ties by state balance so an equal federal balance cannot create an edge.
    paths = {}
    for j in sorted(pool, key=lambda x: (pool[x][1], pool[x][0], x)):
        prefixes = (p for i, p in paths.items() if pool[i][0] <= pool[j][0])
        paths[j] = max(prefixes, key=len, default=[]) + [j]
    independent = max(paths.values(), key=len, default=[])
    cover = sorted(set(pool) - set(independent))
    groups = [[i for i, p in paths.items() if len(p) == k] for k in range(1, len(independent) + 1)]
    if not check_cover(pool, conflicts(pool, 0), cover, groups):
        raise ArithmeticError("invalid minimum-cover certificate")
    return {"cover": cover, "cliques": groups}


def comparison(raw, *, seconds=0.1):
    values = pinned_balances(raw)
    cohorts = []
    for width in (0, 5, 10, 20):
        row = compare(values, width, seconds=seconds)
        if "unavailable" in row:
            raise TimeoutError(row["unavailable"])
        cohorts.append(row)
    return {"source_sha256": DIGEST, "equal_cost_review_only": True, "witness": cover_witness(values),
            "cohorts": cohorts}


def challenge():
    return comparison(SOURCE.read_bytes())
