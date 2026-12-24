"""Compare joint, hypothetical measurements on one E124 offer. No purchasing authority."""
import re
from dataclasses import dataclass
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
from math import ceil, floor, isfinite
from time import monotonic

import e124
import measurement


FEES = ("acquisition_cents", "delay_cents", "disruption_cents")
MODELS = ("survey", "calibration", "composition_band")


def instant(text):
    if not isinstance(text, str):
        raise ValueError("measurement times must be UTC strings")
    value = datetime.strptime(text, "%Y-%m-%dT%H:%M:%SZ")
    if value.isoformat() + "Z" != text:
        raise ValueError("measurement times must be UTC to the second")
    return value


def eligible(instruments, cut):
    if not isinstance(instruments, list) or len(instruments) > 8:
        raise ValueError("supply at most eight measurement candidates")
    models, costs, excluded = {}, {}, {}
    for item in instruments:
        if not isinstance(item, dict) or set(item) != {
                "id", "model", "authorized", "available_from", "expires_at", *FEES}:
            raise ValueError("expected a complete measurement candidate")
        key = item["id"]
        if (not isinstance(key, str) or not re.fullmatch("[a-z0-9-]{1,64}", key)
                or key in excluded or key in models):
            raise ValueError("measurement IDs must be unique lowercase identifiers")
        if item["model"] not in MODELS or not isinstance(item["authorized"], bool):
            raise ValueError("unsupported measurement model or missing authorization flag")
        if any(not isinstance(item[k], str) or not re.fullmatch("0|[1-9][0-9]{0,17}", item[k]) for k in FEES):
            raise ValueError("measurement prices must be nonnegative whole cents in decimal strings")
        start, end = instant(item["available_from"]), instant(item["expires_at"])
        if start >= end:
            raise ValueError("measurement availability window must be nonempty")
        if not item["authorized"]:
            excluded[key] = "unauthorized"
        elif cut < start:
            excluded[key] = "not_yet_available"
        elif cut >= end:
            excluded[key] = "expired"
        else:
            models[key] = item["model"]
            costs[key] = Fraction(sum(int(item[k]) for k in FEES), 100)
    return models, costs, excluded


def split_auf(spec, auf):
    """A band report can split the AUF interval, never replace it by a point."""
    if "auf_band" not in spec:
        return None, 0
    band = spec["auf_band"]
    if not isinstance(band, dict) or set(band) != {"cut_st_per_cy", "survey_shift_above_years"}:
        raise ValueError("expected an AUF cut and a survey shift")
    cut = e124.amount(band["cut_st_per_cy"], "cut_st_per_cy")
    shift = band["survey_shift_above_years"]
    if not auf[0] < cut < auf[1] or not isinstance(shift, str) or not re.fullmatch("0|-?[1-6]", shift):
        raise ValueError("use an interior AUF cut and a signed whole-year shift from -6 to 6")
    # The upper band is open at the cut. The limiting payoff there is its
    # infimum, so the closed bound gives the exact supremum of regret.
    return cut, int(shift)


def worlds(lives, bands, radius, shift, models):
    if len(lives) * (2*radius + 1) * len(bands) > 1024:
        raise TimeoutError("measurement search exceeds 1024 joint states")
    bounds = []
    # One shared latent bias and AUF band per world. A cloned reading cannot
    # acquire an independent noise draw or reveal the exact AUF within a band.
    columns = {model: [] for model in set(models.values())}
    for band, (low, high) in enumerate(bands):
        for year in lives:
            for bias in range(-radius, radius + 1):
                bounds.append((low[year], high[year]))
                report = dict(survey=year + bias + band*shift, calibration=bias, composition_band=band)
                for model in columns:
                    columns[model].append(report[model])
    return bounds, {name: columns[model] for name, model in models.items()}


def at_cut(low, high, auf, cut, deadline):
    # At each life the displaced volume is proportional to reciprocal AUF.
    # Interpolate the two exact quote columns in volume, before cent rounding.
    weight = Fraction(auf[0], cut) * Fraction(auf[1] - cut, auf[1] - auf[0])
    other = 1 - weight
    middle = {}
    for t, value in low.items():
        if monotonic() >= deadline:
            raise TimeoutError("measurement search exceeded its time budget")
        middle[t] = weight * value + other * high[t]
    return middle


def compare(bounds, readings, costs, deadline):
    rows, ranking = [], []
    for choice, residual, count, witness, (lo, hi) in measurement.alternatives(
            bounds, readings, costs, 2, deadline):
        total, _, names = choice
        if not names:
            baseline = residual
        ranking.append(choice)
        rows.append(dict(signals=list(names), cells=count, cost_cents=int((total-residual)*100),
                         worst_cost_cents=measurement.cents(total),
                         residual_regret_cents=measurement.cents(residual),
                         net_reduction_cents=measurement.cents(baseline-total),
                         worst_report=dict(zip(names, witness, strict=True)),
                         worst_report_net_pv_cents=[floor(100*lo), ceil(100*hi)]))
    # Use exact losses before the cent enclosure. The empty set wins a cost tie.
    budgets = []
    for k in range(3):
        winner = min((i for i, (_, size, _) in enumerate(ranking) if size <= k),
                     key=ranking.__getitem__)
        budgets.append(dict(budget=k, **rows[winner]))
    if monotonic() >= deadline:
        raise TimeoutError("measurement search exceeded its time budget")
    return dict(states=len(bounds), alternatives=rows, budgets=budgets)


@dataclass(frozen=True)
class Scenario:
    metadata: dict
    models: dict[str, str]
    costs: dict[str, Fraction]
    boundary: Fraction | None
    shift: int

    @property
    def radius(self):
        return self.metadata["bias_radius_years"]


def scenario(profile, raw, quote, auf):
    """Bind the dated inputs for both the forward search and the saved-report reader."""
    spec = e124.document(raw)
    required = {"format", "profile_sha256", "as_of", "bias_radius_years", "instruments"}
    if set(spec) - {"auf_band"} != required or spec["format"] != "fwaste.measurement_scenario.v1":
        raise ValueError("expected a fwaste.measurement_scenario.v1")
    if spec["profile_sha256"] != sha256(profile).hexdigest():
        raise e124.QuoteMismatch("measurement scenario belongs to a different profile")
    cut = instant(spec["as_of"])
    if quote is not None and spec["as_of"] != e124.document(quote).get("as_of"):
        raise e124.QuoteMismatch("measurement and quote valuation times differ")
    models, costs, excluded = eligible(spec["instruments"], cut)
    radius = e124.years(spec["bias_radius_years"], "bias_radius_years")
    if radius > 6:
        raise ValueError("bias radius must be 0 through 6 years")
    boundary, shift = split_auf(spec, auf)
    if "composition_band" in models.values() and auf[0] != auf[1] and boundary is None:
        raise ValueError("a composition report on uncertain AUF requires a declared band")
    metadata = {"scenario_sha256": sha256(raw).hexdigest(), "as_of": spec["as_of"], "excluded": excluded,
                "purchase_authorized": False, "bias_radius_years": radius, "auf_band": spec.get("auf_band")}
    return Scenario(metadata, models, costs, boundary, shift)


def analyze(profile, raw, quote=None, *, seconds=0.1):
    card, _, auf, lives, low, high, _ = e124.valuation(profile, quote)
    spec = scenario(profile, raw, quote, auf)
    result = dict(spec.metadata)
    if not isfinite(seconds):
        raise ValueError("measurement time limit must be finite")
    deadline = monotonic() + min(0.1, seconds)
    try:
        bands = [(low, high)]
        if spec.boundary is not None:
            middle = at_cut(low, high, auf, spec.boundary, deadline)
            bands = [(low, middle), (middle, high)]
        bounds, readings = worlds(lives, bands, spec.radius, spec.shift, spec.models)
        result.update(compare(bounds, readings, spec.costs, deadline))
    except TimeoutError as exc:
        result["unavailable"] = str(exc)
    card["measurements"] = result
    return card
