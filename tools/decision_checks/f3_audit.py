"""Replay a bound F3 decision without the forecasting store or a running mirror."""
from fractions import Fraction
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


OUTPUTS = ("catalogue", "state_one_method_sets", "scarcity_ranking", "ghgrp_c_minus_w_scarcity_ranking")


def policy_effects(markets, report, exact):
    """Compute the narrower diagnostic outcome and preserve the registered restrictions."""
    # Use exact order statistics. Rounding either to the four-place
    # display value can put a boundary observation on the wrong side.
    narrow = dict(kind="severe_trigger_only", min_agreement_lb95_bps=4000, max_wrong_ub95_bps=2000)
    primary = report["gate_outcome"]
    check(primary["outcome"] in ("passed", "kill_twin_cap_triggered"),
          "The registered cap policy did not run.", REPLAY)
    alternative = primary
    missed = primary["outcome"] == "kill_twin_cap_triggered"
    if (missed and Fraction(exact["agreement_lb95"]) >= Fraction(2, 5)
            and Fraction(exact["wrong_robust_ub95"]) <= Fraction(1, 5)):
        alternative = dict(outcome="failed_cap_no_kill", reasons=primary["reasons"])
    # Rebuild access from the sealed markets, independently of the
    # publisher lists and of the sensitivity outcome in the mirror reply.
    access = {}
    for row in markets:
        allowed = ["catalogue", "state_one_method_sets"]
        if not missed or row["is_publishing_state"]:
            allowed.append("scarcity_ranking")
        if not missed:
            allowed.append("ghgrp_c_minus_w_scarcity_ranking")
        access[row["market_id"]] = allowed
    return dict(sensitivity_policy=narrow, sensitivity_outcome=alternative, supported_outputs=access)


def policy_comparison(binding, submitted, report, counts, exact, mirror_reply):
    """Require the submitted rows, every draw and both outcomes from the original native run."""
    rows = wire.parse(submitted)
    check(isinstance(rows, list) and len(rows) == f3.SIZE,
          "Expected the twenty submitted markets.", REPLAY)
    ordered = sorted(rows, key=lambda row: row["market_id"])
    check(canonical(ordered) == canonical(binding["markets"]),
          "The mirror input differs from the frozen join.", REPLAY)
    raw_digest = digest(submitted)
    policies = policy_effects(ordered, report, exact)
    comparison = dict(report=report, draws=counts, **policies)
    expected = wire.success("twin-f3-eval", dict(diagnostic_only=True, publication_authorized=False,
                                                markets_sha256=raw_digest, comparison=comparison))
    check(canonical(wire.parse(mirror_reply)) == canonical(expected),
          "F3 policy comparison differs from the submitted roster or independent replay.", REPLAY)
    return policies


def query(result, market, output, review_pin):
    """Only called after reconstructing and checking the entire archived policy review."""
    check(result["format"] == "fwaste.f3_policy_review.v1" and output in OUTPUTS,
          "Expected a policy comparison and a known output.", REPLAY)
    access = result["supported_outputs"]
    check(market in access, "Market absent from the frozen roster.", REPLAY)
    if output not in access[market]:
        if output == "scarcity_ranking":
            raise Refusal(907, 3, "KILL-TWIN-CAP restricts scarcity rankings to publishing states.",
                          "Use the catalogue or state one-method sets for this market.")
        if output == "ghgrp_c_minus_w_scarcity_ranking":
            raise Refusal(901, 3, "KILL-TWIN-CAP withdrew the GHGRP-only ranking.",
                          "Keep C minus W in the sandbox. Inspect the separate state observations.")
        raise Refusal(531, 8, "The checked policy lost a preserved output.", REPLAY)
    binding = result["binding"]
    gate = result["report"]["gate_outcome"]
    return dict(format="fwaste.f3_query.v1", market_id=market, output=output, supported=True,
                scope=binding["scope"], as_of=binding["as_of"], review_sha256=review_pin,
                decision_digest=result["decision_digest"], outcome=gate["outcome"],
                fallback_digest=gate.get("fallback", {}).get("fallback_digest"),
                publication_authorized=False, execution_authorized=False)


def review(doc, request, binding, mirror_reply, *, policy_markets=None):
    """Only a checked release and a full native comparison can supply a score."""
    try:
        expected, counts, audit = decisions(binding["markets"])
        if policy_markets is None:
            f3.check_report(mirror_reply, expected, draws=counts)
        else:
            audit.update(policy_comparison(binding, policy_markets, expected, counts, audit["exact"], mirror_reply))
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
    version = "fwaste.f3_review.v1" if policy_markets is None else "fwaste.f3_policy_review.v1"
    evidence = {} if policy_markets is None else {"markets_sha256": digest(policy_markets)}
    return dict(format=version, binding=binding, ordered_ids=request["ordered_ids"],
                policy=request["policy"], typed_empties=empty, retained_unknowns=unknowns,
                report=expected, mirror_sha256=digest(mirror_reply),
                decision_digest=commitment("decision", decision), publication_authorized=False,
                execution_authorized=False, **evidence, **audit)


def compare(first, second, markets, reordered, review_pin):
    """Challenge a checked review by changing only the order of the submitted markets."""
    check(first["format"] == second["format"] == "fwaste.f3_policy_review.v1",
          "Both replays must use the registered policy comparison.", REPLAY)
    # Both files already matched the same joined roster row for row.
    # A different indentation alone is not a permutation challenge.
    ids = [row["market_id"] for row in wire.parse(markets)]
    other = [row["market_id"] for row in wire.parse(reordered)]
    check(ids != other and sorted(ids) == sorted(other),
          "Expected a different ordering of the same market IDs.",
          "Permute complete rows of the joined roster and rerun the installed mirror.")
    files = ("markets_sha256", "mirror_sha256")
    for key in files:
        check(first[key] != second[key], "Expected distinct input and report digests.", REPLAY)

    def normalized(record):
        return canonical({k: v for k, v in record.items() if k not in files})

    check(normalized(first) == normalized(second),
          "The cap decision or its supporting evidence changed under permutation.", REPLAY)
    gate = first["report"]["gate_outcome"]
    binding = first["binding"]
    return dict(format="fwaste.f3_permutation.v1", scope=binding["scope"], as_of=binding["as_of"],
                review_sha256=review_pin, receipt_sha256=binding["receipt_sha256"],
                original={k: first[k] for k in files}, reordered={k: second[k] for k in files},
                decision_digest=first["decision_digest"], outcome=gate["outcome"],
                sensitivity_outcome=first["sensitivity_outcome"]["outcome"],
                fallback_digest=gate.get("fallback", {}).get("fallback_digest"),
                publication_authorized=False, execution_authorized=False)


def check_copy(raw, expected):
    try:
        submitted = wire.parse(raw)
        if canonical(submitted) != canonical(expected):
            raise Refusal(531, 8, "Archived regional review differs from the replay.", REPLAY)
    except Refusal:
        raise
    except (ValueError, TypeError, RecursionError) as exc:
        raise Refusal(531, 8, "Malformed archived review.", REPLAY) from exc
