"""Recheck a BD-231 report from the pinned CSV, without the producer's masks or path search."""
import csv
from decimal import Decimal
from fractions import Fraction
from hashlib import sha256
import io
from itertools import combinations
import json
from math import comb
from time import monotonic


REPORT_LIMIT = 64 * 1024


def unique(fields):
    obj = dict(fields)
    if len(obj) != len(fields):
        raise ValueError("duplicate Texas report field")
    return obj


def require(actual, expected, field):
    # In Python True == 1 == 1.0. Preserve JSON types at every level.
    if json.dumps(actual, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError(f"Texas replay mismatch at {field}")


def read_join(raw):
    rows = csv.reader(io.StringIO(raw.decode("utf-8")), strict=True)
    header = next(rows)
    population = set()
    mandatory = []
    pool = {}
    for row in rows:
        site = dict(zip(header, row, strict=True))
        key = site["facility_id"]
        if not key.isascii() or not key.isdecimal() or key in population:
            raise ValueError("invalid facility identity in Texas join")
        population.add(key)
        if (site["is_open"] != "Y" or site["grade"] not in ("A", "B")
                or site["permit_shared_with_other_fid"] != "False"):
            continue
        # Put both measures in metric tons. The common positive conversion
        # preserves order, separation percentages and relative gaps.
        state = Fraction(Decimal(site["s_rem_st"])) * Fraction(90_718_474, 100_000_000)
        federal = Fraction(Decimal(site["capacity_t"])) - Fraction(Decimal(site["g_cum_t_asof"]))
        if state <= 0:
            raise ValueError("invalid Texas state remainder")
        if federal < 0:
            mandatory.append(key)
        else:
            pool[key] = state, federal
    if len(pool) + len(mandatory) > 64 or len(pool) < 3:
        raise ValueError("unsupported Texas review cohort")
    return len(population), sorted(mandatory), pool


def reversals(pool, width):
    # Orient each pair by the state estimate. A reversal survives the
    # widening iff even the closest endpoints are in opposite orders.
    ordered = sorted(pool, key=lambda i: pool[i][0])
    return {tuple(sorted((a, b))) for a, b in combinations(ordered, 2)
            if pool[b][0] * (100 - width) > pool[a][0] * (100 + width)
            and pool[a][1] * (100 - width) > pool[b][1] * (100 + width)}


def verify_witness(pool, edges, witness):
    if not isinstance(witness, dict) or set(witness) != {"cover", "cliques"}:
        raise ValueError("missing or unexpected Texas witness fields")
    cover, groups = witness["cover"], witness["cliques"]
    if (not isinstance(cover, list) or not isinstance(groups, list)
            or any(not isinstance(g, list) or not g for g in groups)
            or any(type(i) is not str or i not in pool for g in [cover, *groups] for i in g)):
        raise ValueError("invalid witness membership")
    require(sorted(i for g in groups for i in g), sorted(pool), "clique partition")
    if any(pair not in edges for g in groups for pair in combinations(sorted(g), 2)):
        raise ValueError("a claimed clique contains a compatible pair")
    # Each group allows at most one unreviewed site. An actual cover
    # attaining that bound proves minimality without trusting its construction.
    chosen = set(cover)
    if (len(cover) != len(chosen) or len(chosen) + len(groups) != len(pool)
            or any(chosen.isdisjoint(edge) for edge in edges)):
        raise ValueError("minimum cover does not meet the clique bound or misses an edge")


def choices(ids, gap, edges):
    deadline = monotonic() + 0.1
    neighbors = {i: set() for i in ids}
    for a, b in edges:
        neighbors[a].add(b)
        neighbors[b].add(a)
    degree = {i: len(neighbors[i]) for i in ids}
    static = sorted(ids, key=lambda i: (-degree[i], i))

    def reach(selected):
        return sum(not selected.isdisjoint(edge) for edge in edges)

    def record(selected):
        return {"ids": list(selected), "reached": reach(set(selected))}

    greedy = []
    rows = []
    for k in (1, 2, 3):
        if comb(len(ids), k) > 25_000:
            raise TimeoutError("Texas replay exceeds the subset limit")
        greedy.append(max((i for i in ids if i not in greedy), key=lambda i: reach({*greedy, i})))
        best = -1
        for count, candidate in enumerate(combinations(ids, k), 1):
            if count % 256 == 0 and monotonic() >= deadline:
                raise TimeoutError("Texas replay search timed out")
            # An edge internal to the selection occurs twice in the degree
            # sum. Subtract it once. IDs and edge endpoints are in ID order.
            a = candidate[0]
            score = degree[a]
            if k >= 2:
                b = candidate[1]
                score += degree[b] - (b in neighbors[a])
            if k == 3:
                c = candidate[2]
                score += degree[c] - (c in neighbors[a]) - (c in neighbors[b])
            if score > best:
                winner, best, ties = candidate, score, 1
            elif score == best:
                ties += 1
        optimum = record(winner)
        require(best, optimum["reached"], f"budget {k} edge count")
        rows.append(dict(k=k, subsets=count, co_optimal=ties, gap=record(gap[:k]),
                         greedy=record(greedy), degree=record(static[:k]), optimal=optimum))
    if monotonic() >= deadline:
        raise TimeoutError("Texas replay search timed out")
    return rows, [i for i in ids if degree[i] == degree[static[0]]]


def verify(report, raw, digest):
    """Return the stress comparison only after every claim and both witnesses check."""
    require(sha256(raw).hexdigest(), digest, "source digest")
    if len(report) > REPORT_LIMIT:
        raise ValueError("oversized Texas report")
    try:
        doc = json.loads(report, object_pairs_hook=unique)
    except (json.JSONDecodeError, RecursionError) as exc:
        raise ValueError("invalid Texas report JSON") from exc
    if not isinstance(doc, dict) or not isinstance(doc.get("result"), dict):
        raise ValueError("missing Texas comparison")
    result = doc.pop("result")
    require(doc, {"case": "texas", "diagnostic_only": True}, "diagnostic scope")
    cohorts = result.pop("cohorts", None)
    witness = result.pop("witness", None)
    require(result, {"source_sha256": digest, "equal_cost_review_only": True}, "cut and costs")
    if not isinstance(cohorts, list) or len(cohorts) != 4:
        raise ValueError("expected all four Texas comparisons")
    total, mandatory, pool = read_join(raw)
    ids = sorted(pool)
    gap = sorted(ids, key=lambda i: -abs(pool[i][1] / pool[i][0] - 1))
    stress = []
    for cohort, width in zip(cohorts, (0, 5, 10, 20), strict=True):
        edges = reversals(pool, width)
        if width == 0:
            verify_witness(pool, edges, witness)
        rows, first = choices(ids, gap, edges)
        require(cohort, dict(eligible=len(pool) + len(mandatory), mandatory=mandatory,
                             stress_pct=width, pairs=comb(len(pool), 2), conflicts=len(edges),
                             alternatives=rows), f"{width}% review choices")
        if width == 0:
            original = set(rows[-1]["optimal"]["ids"])
        stress.append(dict(stress_pct=width, conflicts=len(edges), best_single_ids=first,
                           best_single_reach=rows[0]["optimal"]["reached"],
                           original_reach=sum(not original.isdisjoint(edge) for edge in edges),
                           reoptimized=rows[-1]["optimal"], gap_reach=rows[-1]["gap"]["reached"]))
    return dict(source_sha256=digest, source_rows=total, mandatory=mandatory, optional=len(ids),
                minimum_cover=len(witness["cover"]), independent=len(witness["cliques"]), stress=stress)
