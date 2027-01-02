"""Replay the native F3 simulation against the caller's 20 original markets (BD-227)."""

import json
import sys
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import combinations
from math import lcm
from pathlib import Path
from string import ascii_lowercase, ascii_uppercase
from unicodedata import is_normalized

import bootstrap
import mirror_wire as wire

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "week1_capture"))
from ghgrp import Refusal

SIZE = 20
PAIRS = 190
DRAWS = 200
STATE_CASE = str.maketrans(ascii_lowercase, ascii_uppercase)
FIELDS = {
    "market_id",
    "state",
    "is_publishing_state",
    "is_holdout_state",
    "ghgrp_only_life",
    "holdout_scarcity_rank",
    "unmatched_sites_retained",
}


def canonical(obj):
    return json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def interval(value, basis):
    if (
        not isinstance(value, dict)
        or set(value) != {"lo", "hi", "basis", "unit"}
        or value["basis"] != basis
        or value["unit"] != "yr"
    ):
        raise ValueError("wrong life interval fields or basis")
    lo, hi = wire.decimal(value["lo"]), wire.decimal(value["hi"])
    if not 0 <= lo <= hi:
        raise ValueError("life is negative or reversed")
    return lo, hi


def roster(raw):
    """Use exact IDs throughout. Only the state-wide flag check ignores ASCII case."""
    rows = wire.parse(raw)
    if not isinstance(rows, list) or len(rows) != SIZE:
        raise ValueError("expected 20 markets")
    indexed, flags, holdouts = {}, {}, set()
    for row in rows:
        if not isinstance(row, dict) or row.keys() - {"twin_life"} != FIELDS:
            raise ValueError("wrong market fields")
        key, state = row["market_id"], row["state"]
        for text in (key, state):
            if not isinstance(text, str) or not text.strip() or not is_normalized("NFC", text):
                raise ValueError("expected nonblank NFC labels")
            text.encode("utf-8")  # Reject lone surrogates escaped in JSON.
        if key in indexed or state.strip() != state:
            raise ValueError("duplicate ID or padded state")
        pub, held = row["is_publishing_state"], row["is_holdout_state"]
        if (
            not isinstance(pub, bool)
            or not isinstance(held, bool)
            or flags.setdefault(state.translate(STATE_CASE), pub) != pub
        ):
            raise ValueError("invalid flags or inconsistent state")
        if held:
            holdouts.add(state)
        for name, bits in (("holdout_scarcity_rank", 32), ("unmatched_sites_retained", 64)):
            if type(row[name]) is not int or not 0 <= row[name] < (1 << bits):
                raise ValueError("rank or retained count out of range")
        row["ghgrp_only_life"] = interval(row["ghgrp_only_life"], "ghgrp_c_minus_w")
        if row.get("twin_life") is not None:
            row["twin_life"] = interval(row["twin_life"], "regional_life")
        indexed[key] = row
    if holdouts not in ({"MI"}, {"NC"}) or any(
        (r["state"].translate(STATE_CASE) in holdouts) != r["is_holdout_state"] for r in rows
    ):
        raise ValueError("the roster must flag exactly one MI or NC holdout state")
    return [indexed[k] for k in sorted(indexed)]


def pairs(rows, field):
    """Map each determinate pair to its correctness and, for the twin, separation."""
    result = {}
    for i, j in combinations(range(SIZE), 2):
        a, b = rows[i], rows[j]
        if (
            a.get(field) is None
            or b.get(field) is None
            or a["holdout_scarcity_rank"] == b["holdout_scarcity_rank"]
        ):
            continue
        if a[field][0] > b[field][0]:
            a, b = b, a
        end, start = a[field][1], b[field][0]
        if end >= start:
            continue
        # The native margin uses a checked i128 common denominator, even
        # when the reduced difference would fit. Only the twin needs one.
        if field == "twin_life" and start * lcm(start.denominator, end.denominator) >= 2**127:
            raise ValueError("unrepresentable separation margin")
        result[i, j] = (a["holdout_scarcity_rank"] < b["holdout_scarcity_rank"], start - end)
    return result


def schedule():
    """Registered SplitMix64 stream. Reduce each u64 before indexing the sorted IDs."""
    mask = 2**64 - 1
    seed = 0x00F3000120261203
    for _ in range(DRAWS):
        draw = []
        for _ in range(SIZE):
            seed = (seed + 0x9E3779B97F4A7C15) & mask
            x = ((seed ^ (seed >> 30)) * 0xBF58476D1CE4E5B9) & mask
            x = ((x ^ (x >> 27)) * 0x94D049BB133111EB) & mask
            draw.append((x ^ (x >> 31)) % SIZE)
        yield draw


def ratio(a, b):
    return Fraction(a, b) if b else Fraction()


def triples(twin):
    """Count copies by market independently of the native loop over pairs of positions."""
    for draw in schedule():
        counts = Counter(draw)
        denominator = (SIZE**2 - sum(c * c for c in counts.values())) // 2
        determined = wrong = 0
        for (i, j), (ok, _) in twin.items():
            n = counts[i] * counts[j]
            determined += n
            if not ok:
                wrong += n
        yield [denominator, determined, wrong]


def bounds(twin):
    agreements, errors = [], []
    for denominator, determined, wrong in triples(twin):
        agreements.append(ratio(determined - wrong, determined))
        errors.append(ratio(wrong, denominator))
    return sorted(agreements)[9], sorted(errors)[190]


def fixed(value, places=4):
    scale = 10**places
    integer, remainder = divmod(round(value * scale), scale)
    return f"{integer}.{remainder:0{places}d}"


def risk(twin):
    """Add only whole separation classes. No correctness label decides a cutoff."""
    buckets = Counter(margin for _, margin in twin.values())
    mistakes = Counter(margin for ok, margin in twin.values() if not ok)
    points, cuts = [], []
    targets = {(len(twin) * step + 3) // 4 for step in range(1, 5)}
    used = wrong = 0
    for margin in sorted(buckets, reverse=True):
        start = used
        used += buckets[margin]
        wrong += mistakes[margin]
        if any(start < t <= used for t in targets):
            points.append(
                {
                    "pairs_included": used,
                    "coverage_pct": fixed(Fraction(100 * used, PAIRS), 2),
                    "selective_risk_pct": fixed(Fraction(100 * wrong, used), 2),
                }
            )
            cuts.append({"at_least_years": str(margin), "pairs": used, "wrong": wrong})
    return points, cuts


def gate(rows, reasons):
    if not reasons:
        return {"outcome": "passed"}
    material = {
        "trigger_reason": "; ".join(reasons),
        "preserved": ["catalogue", "state_one_method_sets", "publishing_state_scarcity_rankings"],
        "withdrawn": ["ghgrp_c_minus_w_scarcity_ranking", "non_publishing_state_scarcity_rankings"],
        "pub_markets": [r["market_id"] for r in rows if r["is_publishing_state"]],
        "sandbox_markets": [r["market_id"] for r in rows if not r["is_publishing_state"]],
    }
    commitment = sha256(b"fwaste\0kill-twin-cap\0v1\0" + canonical(material)).hexdigest()
    return {
        "outcome": "kill_twin_cap_triggered",
        "reasons": reasons,
        "fallback": {
            "trigger_reason": material["trigger_reason"],
            "preserved_outputs": material["preserved"],
            "withdrawn_outputs": material["withdrawn"],
            "publishing_state_markets": material["pub_markets"],
            "sandboxed_ghgrp_markets": material["sandbox_markets"],
            "fallback_digest": f"sha256:{commitment}",
        },
    }


def evaluate(rows):
    twin = pairs(rows, "twin_life")
    baseline = pairs(rows, "ghgrp_only_life")
    errors = [ij for ij, (ok, _) in twin.items() if not ok]
    correct = len(twin) - len(errors)
    empty = sum(row.get("twin_life") is None for row in rows)
    accuracy = ratio(correct, len(twin))
    reference = ratio(sum(ok for ok, _ in baseline.values()), len(baseline))
    beats = bool(baseline) and accuracy > reference
    lower, upper = bounds(twin)
    reasons = []
    if len(twin) * 2 < PAIRS:
        reasons.append(f"determinate coverage {len(twin)}/190 < 50%")
    if lower < Fraction(3, 5):
        reasons.append("market-block bootstrap agreement LB95 < 0.60")
    if upper > Fraction(1, 20):
        reasons.append("wrong-robust-order UB95 > 5% of frozen 190-pair denominator")
    if not baseline:
        reasons.append("GHGRP-only C-W baseline has no determinate pairs")
    elif not beats:
        reasons.append("F3 did not beat GHGRP-only C-W agreement")
    if empty > 4:
        reasons.append(f"empty-set rate {empty}/20 > 20%")
    curve, cuts = risk(twin)
    report = {
        "market_count": SIZE,
        "frozen_pair_denominator": PAIRS,
        "empty_set_count": empty,
        "empty_set_rate": fixed(Fraction(empty, SIZE)),
        "determinate_pairs": len(twin),
        "correct_ordered_pairs": correct,
        "determinate_coverage": fixed(Fraction(len(twin), PAIRS)),
        "conditional_correctness": fixed(accuracy),
        "wrong_robust_pairs": len(errors),
        "agreement_lb95": fixed(lower),
        "wrong_robust_ub95": fixed(upper),
        "ghgrp_only_conditional_correctness": fixed(reference),
        "beats_ghgrp_only": beats,
        "bootstrap_replicates": DRAWS,
        "risk_coverage_curve": curve,
        "gate_outcome": gate(rows, reasons),
    }
    return report, {
        "agreement_lb95": str(lower),
        "wrong_robust_ub95": str(upper),
        "risk_thresholds": cuts,
        "wrong_pairs": [[rows[i]["market_id"], rows[j]["market_id"]] for i, j in errors],
        "baseline_determinate_pairs": len(baseline),
    }


def exact_diagnostic(rows, report):
    """The full synthetic law cannot replace the registered decision."""
    if report["determinate_pairs"] != PAIRS:
        return {"unavailable": "the exact law requires every pair to be determinate"}
    wrong = report["wrong_robust_pairs"]
    if wrong > 4:
        return {"unavailable": "the occupancy check supports at most four reversals"}
    ordered = sorted(rows, key=lambda r: r["twin_life"])
    rank = [r["holdout_scarcity_rank"] for r in ordered]
    ordinal = {r: i for i, r in enumerate(sorted(rank), 1)}
    inversions = [(i, j) for i, j in combinations(range(SIZE), 2) if rank[i] > rank[j]]
    degrees = Counter(i for edge in inversions for i in edge)
    if len(inversions) != wrong:
        raise ArithmeticError("inconsistent reversal count")
    if len(degrees) == 2 * wrong:
        pattern = "matching"
    elif max(degrees.values()) == wrong:
        pattern = "star"
    else:
        return {"unavailable": "reversals form neither disjoint pairs nor one star"}
    try:
        law = bootstrap.exact_tail([ordinal[r] for r in rank], pattern=pattern, expected_errors=wrong)
    except TimeoutError as exc:
        return {"unavailable": str(exc)}
    return {"pattern": pattern, **law}


PAIR_REMEDY = ("Run fwaste-mirror twin-f3-eval --compare-pairs on the original markets. "
               "Keep the direct result until every draw agrees.")


def check_report(report, expected, *, draws=None):
    """Name the first mismatched field without echoing untrusted labels or values."""
    try:
        actual = wire.parse(report)
        if draws is not None:
            expected = dict(diagnostic_only=True, report=expected, draws=draws)
        contract = wire.success("twin-f3-eval", expected)
        if (
            not isinstance(actual, dict)
            or actual.keys() != contract.keys()
            or not isinstance(actual["result"], dict)
        ):
            raise ValueError("unexpected F3 envelope")
        # Only the archived pre-wire F3 example has a date-only clock. Its
        # bytes are pinned and all its numerical fields still have to replay.
        archived = actual["verb"] == "mirror twin-f3-eval"
        if archived and draws is None:
            contract.update(verb="mirror twin-f3-eval", as_of=wire.MIRROR_DATE, result=expected)
        if actual["result"].keys() != contract["result"].keys():
            raise ValueError("unexpected F3 fields")
        if draws is not None:
            submitted = actual["result"]["draws"]
            if not isinstance(submitted, list) or len(submitted) != DRAWS:
                raise Refusal(531, 8, "F3 requires 200 market draws", PAIR_REMEDY)
            for index, (got, target) in enumerate(zip(submitted, draws)):
                if canonical(got) != canonical(target):
                    raise Refusal(531, 8, f"F3 replay differs at draw {index} (zero based)", PAIR_REMEDY)
        for obj, target in ((actual, contract), (actual["result"], contract["result"])):
            for key, value in target.items():
                if key != "result" and canonical(obj[key]) != canonical(value):
                    raise Refusal(
                        531,
                        8,
                        f"F3 replay differs at {key}",
                        PAIR_REMEDY if draws is not None else
                        "Run fwaste-mirror twin-f3-eval on the original markets and compare the complete output.",
                    )
        if archived and sha256(report).hexdigest() != "917fb41a92f0980a6db84516e6f4cc6d737cf3edcb455172bd4d91de8db782a5":
            raise ValueError("only the original archived F3 response uses this framing")
    except Refusal:
        raise
    except ValueError as exc:
        if draws is not None:
            raise Refusal(531, 8, "malformed F3 pair comparison", PAIR_REMEDY) from exc
        raise Refusal(
            531, 8, "malformed F3 report", "Supply the complete JSON envelope from fwaste-mirror twin-f3-eval."
        ) from exc


def check(markets, report, *, exact=False, compare_pairs=False):
    try:
        rows = roster(markets)
        expected, details = evaluate(rows)
    except (ValueError, ArithmeticError, KeyError, TypeError) as exc:
        raise Refusal(
            531,
            8,
            "invalid F3 roster",
            "Check the 20 unique market IDs, holdout and publishing flags, ranks, bases and year intervals.",
        ) from exc
    draws = list(triples(pairs(rows, "twin_life"))) if compare_pairs else None
    check_report(report, expected, draws=draws)
    result = {
        "markets_sha256": sha256(markets).hexdigest(),
        "report_sha256": sha256(report).hexdigest(),
        "registered_draws": DRAWS,
        "market_count": SIZE,
        "frozen_pair_denominator": PAIRS,
        "determinate_pairs": expected["determinate_pairs"],
        "empty_set_count": expected["empty_set_count"],
        "gate_outcome": expected["gate_outcome"],
        **details,
        "holdout_provenance_verified": False,
        "publication_authorized": False,
        "execution_authorized": False,
    }
    if draws is not None:
        result["draws_sha256"] = sha256(bytes(n for triple in draws for n in triple)).hexdigest()
    if exact:
        try:
            result["exact_diagnostic"] = exact_diagnostic(rows, expected)
        except (ArithmeticError, ValueError) as exc:
            raise Refusal(
                531, 8, "inconsistent exact F3 counts", "Compare both enumerations on the original rank ordering."
            ) from exc
    return result
