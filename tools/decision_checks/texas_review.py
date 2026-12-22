"""Recheck a BD-231 report from the pinned CSV, without the producer's masks or path search."""
import csv
import io
import json
from decimal import Decimal
from fractions import Fraction
from hashlib import sha256
from itertools import combinations
from math import ceil, comb, floor, isfinite, lcm
from time import monotonic

REPORT_LIMIT = 64 * 1024
WIDTHS = (0, 5, 10, 20)
METHODS = ("optimal", "gap", "degree", "greedy")
TONNES_PER_ST = Fraction(90_718_474, 100_000_000)


def unique(fields):
    obj = dict(fields)
    if len(obj) != len(fields):
        raise ValueError("duplicate Texas report field")
    return obj


def require(actual, expected, field):
    # In Python True == 1 == 1.0. Preserve JSON types at every level.
    if json.dumps(actual, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError(f"Texas replay mismatch at {field}")


def read_join(raw, *, sites=None):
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
        reasons = []
        if site["is_open"] != "Y":
            reasons.append("not_open")
        if site["grade"] not in ("A", "B"):
            reasons.append("outside_grades_A_B")
        if site["permit_shared_with_other_fid"] != "False":
            reasons.append("shared_permit")
        if sites is not None:
            sites[key] = {
                "name": site["ghgrp_name"],
                "grade": site["grade"],
                "permits": site["permits"].split("|"),
                "excluded_for": reasons,
            }
        if reasons:
            continue
        # Put both measures in metric tons. The common positive conversion
        # preserves order, separation percentages and relative gaps.
        state = Fraction(Decimal(site["s_rem_st"])) * TONNES_PER_ST
        federal = Fraction(Decimal(site["capacity_t"])) - Fraction(Decimal(site["g_cum_t_asof"]))
        if state <= 0:
            raise ValueError("invalid Texas state remainder")
        if sites is not None:
            sites[key].update(state_st=site["s_rem_st"], capacity_t=site["capacity_t"],
                              cumulative_t=site["g_cum_t_asof"], federal_st=short_tons(federal),
                              federal_minus_state_st=short_tons(federal - state))
        if federal < 0:
            mandatory.append(key)
        else:
            pool[key] = state, federal
    if len(pool) + len(mandatory) > 64 or len(pool) < 3:
        raise ValueError("unsupported Texas review cohort")
    return len(population), sorted(mandatory), pool


def short_tons(tonnes):
    """Outward whole short tons for display only. Compare exact tonnes upstream."""
    amount = tonnes / TONNES_PER_ST
    return [floor(amount), ceil(amount)]


def explain(sites, pool, edges, width, row, method):
    choice = row[method]
    selected = set(choice["ids"])
    reached = []
    lo, hi = Fraction(100 - width, 100), Fraction(100 + width, 100)
    for pair in sorted(edges):
        if selected.isdisjoint(pair):
            continue
        # Both leads are positive even at the closest ends of the stressed ranges.
        a, b = sorted(pair, key=lambda i: pool[i][0])
        state = lo * pool[b][0] - hi * pool[a][0]
        federal = lo * pool[a][1] - hi * pool[b][1]
        if min(state, federal) <= 0:
            raise ValueError("Texas pair lacks a strict reversal")
        reached.append(
            {
                "higher_state": b,
                "higher_federal": a,
                "min_state_lead_st": short_tons(state),
                "min_federal_lead_st": short_tons(federal),
            }
        )
    require(len(reached), choice["reached"], "distinct pairs reached")
    return {
        "stress_pct": width,
        "method": method,
        "selected": choice["ids"],
        "sites": sites,
        "reached": reached,
        "untouched": len(edges) - len(reached),
        "equal_cost_review_only": True,
        "optimal_sets": row["co_optimal"],
        "best_reach": row["optimal"]["reached"],
    }


def reversals(pool, width):
    # The pinned decimal inputs have a common integer grid on each axis.
    # For x >= y, strict separation is 100*(x-y) > width*(x+y).
    # This checks the original distances without using the producer's
    # interval endpoints or allocating Fractions for every pair.
    def grid(axis):
        scale = lcm(*(p[axis].denominator for p in pool.values()))
        return {i: p[axis].numerator * (scale // p[axis].denominator) for i, p in pool.items()}

    state, federal = grid(0), grid(1)
    ordered = sorted(pool, key=state.__getitem__)
    return {tuple(sorted((a, b))) for a, b in combinations(ordered, 2)
            if 100 * (state[b] - state[a]) > width * (state[b] + state[a])
            and 100 * (federal[a] - federal[b]) > width * (federal[a] + federal[b])}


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


def choices(ids, gap, edges, *, seconds=0.1):
    if not isfinite(seconds):
        raise ValueError("invalid replay deadline")
    deadline = monotonic() + min(0.1, seconds)
    if not 3 <= len(ids) <= 64 or comb(len(ids), 3) > 25_000:
        raise TimeoutError("Texas replay exceeds the subset limit")
    neighbors = {i: set() for i in ids}
    for a, b in edges:
        neighbors[a].add(b)
        neighbors[b].add(a)
    degree = {i: len(neighbors[i]) for i in ids}
    static = sorted(ids, key=lambda i: (-degree[i], i))
    # Adding site c covers degree[c] new edges minus one for each selected
    # neighbor. Reuse that first subtraction across every pair and triple.
    n = len(ids)
    degrees = [degree[i] for i in ids]
    adjacent = [[j in neighbors[i] for j in ids] for i in ids]
    gains = [[d - hit for d, hit in zip(degrees, row, strict=True)] for row in adjacent]
    zeros = [0] * n

    def reach(selected):
        return sum(not selected.isdisjoint(edge) for edge in edges)

    def record(selected):
        return {"ids": list(selected), "reached": reach(set(selected))}

    greedy = []
    rows = []
    for k in (1, 2, 3):
        greedy.append(max((i for i in ids if i not in greedy), key=lambda i: len(neighbors[i].difference(greedy))))
        best, count = -1, 0
        # Complete each prefix in ID order. Each block has at most 64
        # candidates, so the wall clock is checked even on small graphs.
        for prefix in combinations(range(n-1), k-1):
            if monotonic() >= deadline:
                raise TimeoutError("Texas replay search timed out")
            start = prefix[-1]+1 if prefix else 0
            base = degrees[prefix[0]] if prefix else 0
            gain = gains[prefix[0]] if prefix else degrees
            subtract = zeros
            if k == 3:
                base += gain[prefix[1]]
                subtract = adjacent[prefix[1]]
            count += n - start
            for c in range(start, n):
                score = base + gain[c] - subtract[c]
                if score > best:
                    winner, best, ties = [ids[j] for j in (*prefix, c)], score, 1
                elif score == best:
                    ties += 1
        require(count, comb(n, k), f"budget {k} subset count")
        optimum = record(winner)
        require(best, optimum["reached"], f"budget {k} edge count")
        rows.append(
            {
                "k": k,
                "subsets": count,
                "co_optimal": ties,
                "gap": record(gap[:k]),
                "greedy": record(greedy),
                "degree": record(static[:k]),
                "optimal": optimum,
            }
        )
    if monotonic() >= deadline:
        raise TimeoutError("Texas replay search timed out")
    return rows, [i for i in ids if degree[i] == degree[static[0]]]


def checked_choices(pool, mandatory, width, cohort, edges, *, seconds=0.1):
    """Check a producer's entire equal-cost search with an independent incidence count."""
    ids = sorted(pool)
    gap = sorted(ids, key=lambda i: -abs(pool[i][1] / pool[i][0] - 1))
    rows, first = choices(ids, gap, edges, seconds=seconds)
    require(cohort, {**cohort_fields(pool, mandatory, width, edges), "alternatives": rows},
            f"{width}% review choices")
    return rows, first


def cohort_fields(pool, mandatory, width, edges):
    return {"eligible": len(pool) + len(mandatory), "mandatory": mandatory,
            "stress_pct": width, "pairs": comb(len(pool), 2), "conflicts": len(edges)}


def verify(report, raw, digest, *, reviews=None, stress_pct=0, method="optimal", seconds=0.1):
    """Return the stress comparison only after every claim and both witnesses check."""
    require(sha256(raw).hexdigest(), digest, "source digest")
    if len(report) > REPORT_LIMIT:
        raise ValueError("oversized Texas report")
    try:
        doc = json.loads(report, object_pairs_hook=unique)
    except (json.JSONDecodeError, RecursionError) as exc:
        raise ValueError("invalid Texas report JSON") from exc
    if not isinstance(doc, dict) or not isinstance(doc.get("result"), dict) or not doc["result"]:
        raise ValueError("missing Texas comparison")
    result = doc.pop("result")
    require(doc, {"case": "texas", "diagnostic_only": True}, "diagnostic scope")
    cohorts = result.pop("cohorts", None)
    witness = result.pop("witness", None)
    require(result, {"source_sha256": digest, "equal_cost_review_only": True}, "cut and costs")
    if not isinstance(cohorts, list) or len(cohorts) != 4:
        raise ValueError("expected all four Texas comparisons")
    if reviews is not None and (type(reviews) is not int or reviews not in (1, 2, 3)
                                or type(stress_pct) is not int or stress_pct not in WIDTHS
                                or method not in METHODS):
        raise ValueError("unsupported Texas review selection")
    sites = {} if reviews is not None else None
    total, mandatory, pool = read_join(raw, sites=sites)
    # A stale cohort at any width is already a mismatch, even if the first
    # search would exhaust its budget. Check these facts before searching.
    graphs = {}
    for cohort, width in zip(cohorts, WIDTHS, strict=True):
        if (not isinstance(cohort, dict) or not isinstance(cohort.get("alternatives"), list)
                or len(cohort["alternatives"]) != 3):
            raise ValueError("missing Texas choices")
        graphs[width] = reversals(pool, width)
        require({k: v for k, v in cohort.items() if k != "alternatives"},
                cohort_fields(pool, mandatory, width, graphs[width]), f"{width}% comparison")
        require([(row.get("k"), row.get("subsets")) for row in cohort["alternatives"] if isinstance(row, dict)],
                [(k, comb(len(pool), k)) for k in (1, 2, 3)], f"{width}% subset counts")
    verify_witness(pool, graphs[0], witness)
    stress = []
    for cohort, width in zip(cohorts, WIDTHS, strict=True):
        edges = graphs[width]
        rows, first = checked_choices(pool, mandatory, width, cohort, edges, seconds=seconds)
        if width == 0:
            original = set(rows[-1]["optimal"]["ids"])
        if reviews is not None and width == stress_pct:
            detail = explain(sites, pool, edges, width, rows[reviews - 1], method)
        stress.append(
            {
                "stress_pct": width,
                "conflicts": len(edges),
                "best_single_ids": first,
                "best_single_reach": rows[0]["optimal"]["reached"],
                "original_reach": sum(not original.isdisjoint(edge) for edge in edges),
                "reoptimized": rows[-1]["optimal"],
                "gap_reach": rows[-1]["gap"]["reached"],
            }
        )
    summary = {
        "source_sha256": digest,
        "source_rows": total,
        "mandatory": mandatory,
        "optional": len(pool),
        "minimum_cover": len(witness["cover"]),
        "independent": len(witness["cliques"]),
        "stress": stress,
    }
    if reviews is not None:
        summary["review"] = detail
    return summary
