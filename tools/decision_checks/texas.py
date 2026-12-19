"""BD-231. An offline equal-cost coverage comparison, separate from R07 and F3."""
import csv
import hashlib
import io
from fractions import Fraction
from itertools import combinations
from math import comb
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
    for r in rows:
        if (r["grade"] not in {"A", "B"} or r["is_open"] != "Y"
                or r["permit_shared_with_other_fid"] != "False"):
            continue
        key = r["facility_id"]
        if not key.strip() or key in values:
            raise ValueError("missing or repeated facility ID")
        state = Fraction(r["s_rem_st"])
        if state <= 0:
            raise ValueError("state denominator must be positive")
        federal = (Fraction(r["capacity_t"]) - Fraction(r["g_cum_t_asof"])) / Fraction("0.90718474")
        values[key] = state, federal
    return values


def read_pinned(path=SOURCE):
    raw = path.read_bytes()
    observed = hashlib.sha256(raw).hexdigest()
    if observed != DIGEST:
        raise SourceMismatch(observed)
    return balances(csv.DictReader(io.StringIO(raw.decode("utf-8"))))


def conflicts(values, percent):
    """Only count opposite *strict* orders that survive both interval expansions."""
    if not 0 <= percent < 100:
        raise ValueError("invalid stress width")
    lo, hi = 100 - percent, 100 + percent
    def opposite(i, j):
        si, gi = values[i]
        sj, gj = values[j]
        return hi * si < lo * sj and lo * gi > hi * gj

    return [(i, j) for i, j in combinations(sorted(values), 2)
            if opposite(i, j) or opposite(j, i)]


def compare(values, percent=0, *, picks=3, seconds=0.1, subset_cap=25_000):
    mandatory = sorted(i for i, (_, g) in values.items() if g < 0)
    pool = {i: pair for i, pair in values.items() if pair[1] >= 0}
    result = {"eligible": len(values), "mandatory": mandatory, "stress_pct": percent,
              "pairs": comb(len(pool), 2)}
    # The 64-site cap bounds the bit table to 64 masks of at most 2,016 bits.
    if len(values) > 64 or not 1 <= picks <= min(3, len(pool)):
        return dict(result, unavailable="unsupported review budget or cohort")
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

    gap = sorted(masks, key=lambda i: abs(pool[i][1] / pool[i][0] - 1), reverse=True)
    degree = sorted(masks, key=lambda i: masks[i].bit_count(), reverse=True)
    greedy = []
    alternatives = []
    deadline = monotonic() + seconds
    for k in range(1, picks + 1):
        count = comb(len(masks), k)
        if count > subset_cap:
            return dict(result, unavailable="subset budget exceeded")
        greedy.append(max((i for i in masks if i not in greedy), key=lambda i: hit(greedy + [i])))
        best = -1
        winners = 0
        for idx, candidate in enumerate(combinations(masks, k)):
            if idx % 256 == 0 and monotonic() > deadline:
                return dict(result, unavailable="search timed out")
            score = hit(candidate)
            if score > best:
                choice, best, winners = candidate, score, 1
            elif score == best:
                winners += 1
        alternatives.append({"k": k, "subsets": count, "co_optimal": winners,
                             "gap": report(gap[:k]), "degree": report(degree[:k]),
                             "greedy": report(greedy), "optimal": report(choice)})
    if monotonic() > deadline:
        return dict(result, unavailable="search timed out")
    return dict(result, conflicts=len(edges), alternatives=alternatives)


def check_cover(pool, edges, cover, groups):
    """An upper bound by incidence and an equal lower bound by disjoint cliques."""
    # A valid cover for an incomplete graph need not cover the source balances.
    # Reconstruct the nominal relation independently of the interval search.
    if len(pool) > 64 or any(s <= 0 or g < 0 for s, g in pool.values()):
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
    pool = {i: pair for i, pair in values.items() if pair[1] >= 0}
    if len(pool) > 64:
        raise ValueError("cover exceeds the registered cohort bound")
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


def challenge():
    values = read_pinned()
    return {"source_sha256": DIGEST, "equal_cost_review_only": True, "witness": cover_witness(values),
            "cohorts": [compare(values, p) for p in (0, 5, 10, 20)]}
