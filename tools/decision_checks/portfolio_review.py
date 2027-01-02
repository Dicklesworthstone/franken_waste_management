"""Read a saved BD-236 comparison by inverting the instruments, one density band at a time.

Share the E124 quote and scenario readers. Recompute the joint payoffs, feasible
reports, loss table and budget winners without the forward search or its ranks.
"""
import json
import re
from fractions import Fraction
from hashlib import sha256
from itertools import combinations, pairwise
from math import isfinite, lcm
from time import monotonic

import e124
import portfolio

REPORT_LIMIT = 512 * 1024


class Conflict(ValueError):
    def __init__(self, observed, possible):
        super().__init__("the readings have no common life, bias and AUF in this scenario")
        self.observed = observed
        self.possible = possible


def document(raw):
    def unique(fields):
        obj = dict(fields)
        if len(obj) != len(fields):
            raise ValueError
        return obj

    def integer(token):
        if token == "-0" or len(token) > 160:
            raise ValueError
        return int(token)

    def reject(_):
        raise ValueError

    if len(raw) > REPORT_LIMIT:
        raise e124.QuoteMismatch("measurement report exceeds 512 KiB")
    try:
        return json.loads(raw.decode("utf-8"), object_pairs_hook=unique, parse_int=integer,
                          parse_float=reject, parse_constant=reject)
    except (ValueError, RecursionError) as exc:
        raise e124.QuoteMismatch("invalid measurement report") from exc


def require(actual, expected, field):
    """Name the first differing field, without printing untrusted values."""
    if isinstance(expected, dict) and isinstance(actual, dict) and actual.keys() == expected.keys():
        for key, value in expected.items():
            require(actual[key], value, f"{field}.{key}")
    elif isinstance(expected, list) and isinstance(actual, list) and len(actual) == len(expected):
        for index, value in enumerate(expected):
            require(actual[index], value, f"{field}.{index}")
    # The bounded JSON parser has already excluded floats. Among the
    # remaining JSON values Python treats true as 1 and false as 0.
    elif actual != expected or isinstance(actual, bool) != isinstance(expected, bool):
        raise e124.QuoteMismatch(f"measurement replay mismatch at {field}")


def observations(words, models):
    readings = {}
    for word in words:
        key, _, amount = word.partition("=")
        if key not in models or key in readings or not re.fullmatch(r"0|-?[1-9][0-9]{0,2}", amount):
            raise ValueError("use --observed ID=INTEGER once per eligible instrument")
        readings[key] = int(amount)
    if len(readings) > 2:
        raise ValueError("at most two readings may be supplied")
    return readings


def intersections(models, lives, radius, band, shift):
    """Yield each possible report in this band and the complete support behind it.

    A calibration fixes the common bias. A survey fixes the sum of life and
    bias after subtracting the band shift. Clones repeat the same reading.
    """
    first, last = lives[0], lives[-1]
    biases = range(-radius, radius+1) if "calibration" in models else (None,)
    for bias in biases:
        lo, hi = (-radius, radius) if bias is None else (bias, bias)
        values = {"calibration": bias, "composition_band": band}
        if "survey" not in models:
            key = tuple(values[m] for m in models)
            yield key, first, last, lo, hi, len(lives) * (hi-lo+1)
            continue
        for total in range(first+lo, last+hi+1):
            start, stop = max(first, total-hi), min(last, total-lo)
            values["survey"] = total + band*shift
            key = tuple(values[m] for m in models)
            yield key, start, stop, total-stop, total-start, stop-start+1


def scaled_payoffs(q, lives, densities):
    """Return exact present values at each endpoint and the number of units per cent."""
    rate = q["rate"]
    d = 1 / (1 + rate)
    annuity = (1-d**q["years"]) / rate if rate else q["years"]
    tons = q["tons_per_year"] * 100
    offer = tons * (q["price_per_st"] - q["variable_cost_per_st"]) * annuity
    displacement = tons * q["years"] * q["displaced_contribution_per_cy"]
    charges = [displacement / auf for auf in densities]
    # One denominator makes the many report comparisons integer comparisons.
    # Reserve the largest discount denominator before scaling the charges.
    power = d.denominator ** lives[-1]
    scale = lcm(offer.denominator, power * lcm(*(x.denominator for x in charges)))
    fixed = offer.numerator * (scale // offer.denominator)
    weights = [x.numerator * ((scale // power) // x.denominator) for x in charges]
    amounts = [{} for _ in charges]
    # factor = power * d**t. Each successive year consumes one of the
    # remaining denominator factors, so this division is always exact.
    factor = d.numerator**lives[0] * d.denominator**(lives[-1] - lives[0])
    for t in lives:
        if t != lives[0]:
            factor = factor // d.denominator * d.numerator
        for column, weight in zip(amounts, weights, strict=True):
            column[t] = fixed - weight * factor
    return amounts, scale


def bounds(x, scale):
    return [x // scale, -(-x // scale)]


def conditional(readings, ranges, net, attained, scale, q, pv_tons):
    lo, hi = net
    accept, reject = max(0, -lo), max(0, hi)
    # Repricing shifts every feasible payoff by the same discounted tonnage.
    # The joint endpoints already include the correlation between year and
    # AUF. Combining the shortest year with the lowest AUF can invent a state.
    prices = e124.price_bounds(q, Fraction(lo, scale * 100), pv_tons)
    best = e124.price_bounds(q, Fraction(hi, scale * 100), pv_tons)
    last_loss = best["first_nonnegative_price_cents_per_st"] - 1
    # At an open AUF cut every feasible net can be positive even though
    # the infimum is zero. The supremum always has a feasible endpoint.
    positive = lo > 0 or (lo == 0 and not attained)
    tie_possible = attained and (prices["first_nonnegative_price_cents_per_st"] !=
                                 prices["first_strictly_positive_price_cents_per_st"])
    return {"readings": readings, "states": sum(r["states"] for r in ranges), "ranges": ranges,
            "net_pv_cents": [lo // scale, -(-hi // scale)], "infimum_attained": attained,
            **prices, "last_strictly_negative_price_cents_per_st": last_loss if last_loss > 0 else None,
            "tie_possible_at_first_nonnegative_price": tie_possible,
            "accept_regret_cents": bounds(accept, scale),
            "reject_regret_cents": bounds(reject, scale),
            "minimax_regret_cents": bounds(min(accept, reject), scale),
            "sign": "positive" if positive else "negative" if hi < 0 else "unresolved"}


def reports(names, spec, lives, amounts, endpoints, readings, limit, deadline):
    instruments = [spec.models[n] for n in names]
    target = tuple(readings[n] for n in names) if readings and readings.keys() == set(names) else None
    cells, ranges, closed_minimum = {}, [], None
    for k, (low, high) in enumerate(pairwise(amounts)):
        for key, first, last, left, right, count in intersections(instruments, lives, spec.radius, k, spec.shift):
            if monotonic() >= deadline:
                raise TimeoutError("measurement review exceeded its time budget")
            # Value increases with both life and AUF. For the upper band the
            # open lower endpoint gives the infimum, not a feasible density.
            lo, hi = low[first], high[last]
            if key in cells:
                old_lo, old_hi = cells[key]
                lo, hi = min(lo, old_lo), max(hi, old_hi)
            elif len(cells) >= limit:
                raise TimeoutError("measurement review exceeded its cell budget")
            cells[key] = lo, hi
            if key == target:
                if k == 0:
                    closed_minimum = low[first]
                ranges.append({"life_years": [first, last], "bias_years": [left, right],
                               "life_plus_bias_years": first+right if "survey" in instruments else None,
                               "auf_st_per_cy": endpoints[k:k+2], "lower_inclusive": k == 0, "states": count})
    if target is None:
        return cells, None
    if target not in cells:
        return cells, Conflict(readings, [dict(zip(names, key, strict=True)) for key in sorted(cells)])
    return cells, (ranges, cells[target], closed_minimum == cells[target][0])


def comparison(q, lives, auf, spec, endpoints, readings, deadline, pv_tons):
    densities = [auf[0], spec.boundary, auf[1]] if spec.boundary is not None else list(auf)
    states = len(lives) * (2*spec.radius+1) * (len(densities)-1)
    if states > 1024:
        raise TimeoutError("measurement review exceeds 1024 joint states")
    if monotonic() >= deadline:
        raise TimeoutError("measurement review exceeded its time budget")
    amounts, scale = scaled_payoffs(q, lives, densities)
    rows, score, used, detail = [], [], 0, None
    for size in range(3):
        for names in combinations(sorted(spec.models), size):
            cells, selected = reports(names, spec, lives, amounts, endpoints, readings, 1024-used, deadline)
            used += len(cells)
            if selected is not None:
                detail = selected
            loss, witness = max((max(0, min(-lo, hi)), key) for key, (lo, hi) in cells.items())
            lo, hi = cells[witness]
            if not names:
                baseline = loss
            fee = sum(int(spec.costs[i]*100) for i in names)
            total = loss + fee * scale
            score.append((total, size, names))
            rows.append({"signals": list(names), "cells": len(cells), "cost_cents": fee,
                         "worst_cost_cents": bounds(total, scale), "residual_regret_cents": bounds(loss, scale),
                         "net_reduction_cents": bounds(baseline-total, scale),
                         "worst_report": dict(zip(names, witness, strict=True)),
                         "worst_report_net_pv_cents": [lo // scale, -(-hi // scale)]})
    winners = []
    for budget in range(3):
        index = min((s, i) for i, s in enumerate(score) if s[1] <= budget)[1]
        winners.append({"budget": budget, **rows[index]})
    if detail is not None and not isinstance(detail, Conflict):
        detail = conditional(readings, *detail, scale, q, pv_tons)
    return {**spec.metadata, "states": states, "budgets": winners, "alternatives": rows}, used, detail


def verify(profile, raw, report, quote=None, *, observed=(), seconds=0.1):
    card, q, auf, lives, _, _, pv_tons = e124.valuation(profile, quote)
    spec = portfolio.scenario(profile, raw, quote, auf)
    readings = observations(observed, spec.models)
    doc = document(report)
    if not isinstance(doc, dict) or not isinstance(doc.get("result"), dict):
        raise e124.QuoteMismatch("expected a saved measurement comparison")
    result = doc.pop("result")
    require(doc, {"case": "measurement", "diagnostic_only": True}, "envelope")
    given = result.pop("measurements", None)
    require(result, card, "result")
    if not isinstance(given, dict) or "unavailable" in given:
        raise e124.QuoteMismatch("expected a complete measurement comparison")
    if not isfinite(seconds):
        raise ValueError("measurement time limit must be finite")
    ends = e124.document(profile)["auf_st_per_cy"]
    endpoints = [ends["lo"], ends["hi"]]
    if spec.boundary is not None:
        endpoints.insert(1, spec.metadata["auf_band"]["cut_st_per_cy"])
    deadline = monotonic() + min(seconds, 0.1)
    try:
        expected, used, detail = comparison(q, lives, auf, spec, endpoints, readings, deadline, pv_tons)
        require(given, expected, "result.measurements")
        if monotonic() >= deadline:
            raise TimeoutError("measurement review exceeded its time budget")
    except TimeoutError as exc:
        card["measurement_review"] = {**spec.metadata, "unavailable": str(exc)}
        return card
    # A corrupted comparison takes precedence over a conflicting observation.
    if isinstance(detail, Conflict):
        raise detail
    checked = {**spec.metadata, "report_sha256": sha256(report).hexdigest(), "states": expected["states"],
               "subsets": len(expected["alternatives"]), "cells": used, "budgets": expected["budgets"]}
    if detail is not None:
        detail["selected_for_budgets"] = [b["budget"] for b in checked["budgets"]
                                          if b["signals"] == sorted(readings)]
        checked["conditional"] = detail
    card["measurement_review"] = checked
    return card
