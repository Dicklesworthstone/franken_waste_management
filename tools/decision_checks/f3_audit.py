"""Replay a bound F3 decision without the forecasting store or a running mirror."""
from itertools import combinations

import f3
from f3 import Refusal, canonical, wire
from f3_commitment import REPLAY, check, commitment, digest


def disposition(a, b, field):
    """The left and right markets are in stable ID order, never rank order."""
    x, y = a.get(field), b.get(field)
    if x is None or y is None:
        return {"outcome": "typed_empty"}
    if a["holdout_scarcity_rank"] == b["holdout_scarcity_rank"]:
        return {"outcome": "tied_rank"}
    if x[1] < y[0]:
        left, gap = True, y[0] - x[1]
    elif y[1] < x[0]:
        left, gap = False, x[0] - y[1]
    else:
        return {"outcome": "touching" if x[1] == y[0] or y[1] == x[0] else "overlap"}
    correct = left == (a["holdout_scarcity_rank"] < b["holdout_scarcity_rank"])
    return dict(outcome="correct" if correct else "wrong", first="left" if left else "right",
                separation_years=str(gap))


def decisions(markets):
    rows = f3.roster(canonical(markets))
    report, exact = f3.evaluate(rows)
    pairs = []
    for i, j in combinations(range(len(rows)), 2):
        a, b = rows[i], rows[j]
        pairs.append(dict(left=i, right=j, twin=disposition(a, b, "twin_life"),
                          baseline=disposition(a, b, "ghgrp_only_life")))
    check(len(pairs) == f3.PAIRS, "Incomplete pair inventory.", REPLAY)
    for field, name in (("twin_life", "twin"), ("ghgrp_only_life", "baseline")):
        determined = f3.pairs(rows, field)
        replayed = {}
        for pair in pairs:
            result = pair[name]
            if result["outcome"] in ("correct", "wrong"):
                replayed[pair["left"], pair["right"]] = result["outcome"] == "correct", result["separation_years"]
        check(replayed == {ij: (ok, str(gap)) for ij, (ok, gap) in determined.items()},
              "Pair decisions disagree with the ranking.", REPLAY)

    counts = list(f3.triples(f3.pairs(rows, "twin_life")))
    draws = [dict(indices=sample, distinct_pairs=den, determinate=det, wrong=wrong)
             for sample, (den, det, wrong) in zip(f3.schedule(), counts)]
    check(len(draws) == f3.DRAWS, "Incomplete draw schedule.", REPLAY)
    return report, counts, dict(exact=exact, pairs=pairs, draws=draws)


def review(doc, request, binding, mirror_reply):
    """Only a checked release and a full native comparison can supply a score."""
    try:
        expected, counts, audit = decisions(binding["markets"])
        f3.check_report(mirror_reply, expected, draws=counts)
    except Refusal:
        raise
    except (ValueError, ArithmeticError, KeyError, TypeError, RecursionError) as exc:
        raise Refusal(531, 8, "The submitted decision cannot be replayed.", REPLAY) from exc
    rows = doc["markets"]
    empty = [{"market_id": r["market_id"], "reason": r["empty_reason"]} for r in rows if r["twin_life"] is None]
    unknowns = [{"market_id": r["market_id"], "sites": r["unknowns"]} for r in rows if r["unknowns"]]
    # A raw-file hash identifies an exact copy. A decision identifies the
    # observations and outcome independently of order and JSON whitespace.
    decision = dict(predictions=request["commitment"], labels=binding["label_commitment"],
                    report=expected, **audit)
    return dict(format="fwaste.f3_review.v1", binding=binding, ordered_ids=request["ordered_ids"],
                policy=request["policy"], typed_empties=empty, retained_unknowns=unknowns,
                report=expected, mirror_sha256=digest(mirror_reply),
                decision_digest=commitment("decision", decision), publication_authorized=False,
                execution_authorized=False, **audit)


def check_copy(raw, expected):
    try:
        submitted = wire.parse(raw)
        if canonical(submitted) != canonical(expected):
            raise Refusal(531, 8, "Archived regional review differs from the replay.", REPLAY)
    except Refusal:
        raise
    except (ValueError, TypeError, RecursionError) as exc:
        raise Refusal(531, 8, "Malformed archived review.", REPLAY) from exc
