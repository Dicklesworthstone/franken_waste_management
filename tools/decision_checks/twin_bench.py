"""Local inputs and an exact, independent arithmetic check for BD-024.

The archived programs have different join rules. Retain every EPA method row
for the Rust compiler. No site-level data or resamples enter the register.
"""
from collections import defaultdict
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
from itertools import combinations
import json
from random import Random
from statistics import median

import texas_source as tx
import california as ca
from ghgrp import DIGEST, WARC, read_sites, verified

T_PER_ST = Fraction("0.90718474")
ARCHIVED = ("KA-WST-76", "KA-WST-92")


def encoded(value):
    return json.dumps(value, allow_nan=False, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return "sha256:" + sha256(encoded(value)).hexdigest()


def for_compiler(key, site):
    return dict(site_id=key, capacity_t=site["capacity_t"],
                historic=site["historic"], annual=site["annual"])


def quantile(values, probability):
    ordered = sorted(values)
    i, part = divmod((len(ordered) - 1) * probability, 1)
    return ordered[i] if not part else ordered[i] + part * (ordered[i + 1] - ordered[i])


def texas(sites):
    """Rebuild the grade A/B selection before consulting the P02 join, then verify it."""
    links, _ = tx.join(sites, tx.read_csv(tx.FRS), tx.read_csv(tx.STATE))
    result, balances = tx.reconstruct(sites, links)
    saved = tx.read_csv(tx.texas.SOURCE)
    tx.compare_saved(result, balances, saved)
    historic_control = result["history_only_diagnostic"]
    # P02 samples in CSV order with replacement. The script rounded quantities
    # before calculating ratios. Use unrounded, signed ratios for the KA.
    keys = [r["facility_id"] for r in saved if r["facility_id"] in balances]
    if len(set(keys)) != len(keys) or set(keys) != set(balances):
        raise ValueError("incomplete or duplicate P02 sites")
    sample = [dict(for_compiler(k, sites[k]), state_st=str(balances[k][0])) for k in keys]
    rng = Random(20261130)
    indices = range(len(keys))
    draws = [[rng.choice(indices) for _ in indices] for _ in range(2000)]
    data = dict(sites=sample, resamples=draws, sources={
        WARC.name: DIGEST, **{k.name: v for k, v in tx.DIGESTS.items()}})
    values = [balances[k][1] / balances[k][0] for k in keys]
    trace = []
    for key, value in zip(keys, values, strict=True):
        union = tx.union(key, sites[key])
        trace.append([key, str(union["observed"][0]), str(union["extrapolation"][0]),
                      str(balances[key][1] * T_PER_ST), str(value)])
    boot = sorted(median([values[i] for i in draw]) for draw in draws)
    result = dict(p25=quantile(values, Fraction(1, 4)), p50=median(values),
                  p75=quantile(values, Fraction(3, 4)), low=boot[49], high=boot[1949],
                  negatives=sum(v < 0 for v in values), sites=len(keys), hist_only_refusals=len(keys),
                  site_results_sha256=digest(trace))
    positive = [v for v in values if v > 0]
    return data, {k: str(v) for k, v in result.items()}, dict(
        historical_only_diagnostic=historic_control, positive_count=len(positive),
        positive_only_p50=str(median(positive)) if positive else None)


def dated_landfills(sites, activities):
    """B4 §1.0, distinct from P02's spatial fallback and all-disposal selection."""
    active = defaultdict(list)
    for r in activities:
        if (r["frs_id"] and r["act_status"] == "Active"
                and r["activity"] == "Solid Waste Landfill"):
            active[r["frs_id"]].append(r)
    for key, site in sorted(sites.items()):
        if site["state"] != "CA" or site["is_open"] != "Y":
            continue
        acts = active.get(site["frs_id"])
        if not acts or any(a["cap_uom"] != "Cubic Yards" or a["rem_cap"] is None for a in acts):
            continue
        volume = sum(a["rem_cap"] for a in acts)
        dates = [datetime.strptime(a["rem_cap_date"], "%m/%d/%Y %I:%M:%S %p").date()
                 for a in acts if a["rem_cap_date"]]
        if not dates or max(dates).year < 2019 or volume <= 0:
            continue
        yield key, volume, max(dates)


def historical_balance(key, site, day):
    """Hold B4's 365-day fraction and omitted intervening years fixed for comparison only."""
    bounds, _ = tx.year_bounds(key, site, through=2023)
    if any(lo != hi for lo, hi in bounds.values()):
        raise ValueError("inconsistent EPA annual totals")
    years = {year: value[0] for year, value in bounds.items()}
    rate = sum(years[y] for y in (2021, 2022, 2023)) / 3
    capacity = Fraction(site["capacity_t"])
    used = sum(t for y, t in years.items() if y < day.year)
    partial = years.get(day.year, rate) * Fraction(day.timetuple().tm_yday, 365)
    return capacity, capacity - used - partial, rate


def disjoint(intervals):
    return sum(b < c or d < a for (a, b), (c, d) in combinations(intervals, 2))


def ca_control(inputs, tonnes_per_unit, gap_multiple=0, keys=None):
    """One change at a time. The active unit is st. Metric results are a historical control."""
    densities, federal, state, both = [], [], [], []
    trace = []
    for i, (volume, day, (capacity, remaining, rate)) in enumerate(inputs):
        densities.append(remaining / volume / tonnes_per_unit)
        if keys is not None:
            trace.append([keys[i], str(remaining), str(rate), str(densities[-1])])
        if remaining <= 0 or rate <= 50000:
            continue
        remaining -= gap_multiple * rate * max(0, day.year - 2024)
        f = max(Fraction(0), remaining - capacity / 4) / rate, (remaining + capacity / 4) / rate
        s = (volume * tonnes_per_unit / 2 / rate, volume * tonnes_per_unit * 9 / 10 / rate)
        if keys is not None:
            trace[-1].extend(map(str, f + s))
        lo, hi = max(f[0], s[0]), min(f[1], s[1])
        federal.append(f)
        state.append(s)
        if lo <= hi:
            both.append((lo, hi))
    result = dict(sites=len(inputs), p50=median(densities), eligible=len(federal),
                  empty=len(federal) - len(both), survivors=len(both), pairs=len(both) * (len(both)-1) // 2,
                  robust=disjoint(both), federal_robust=disjoint(federal), state_robust=disjoint(state))
    if keys is not None:
        result["site_results_sha256"] = digest(trace)
    return {k: str(v) for k, v in result.items()}


def california(sites, *, as_of=None):
    records, _, captured = ca.read_activity(verified(ca.SWIS, ca.SWIS_SHA, 2 << 20), as_of=as_of)
    sample, inputs = [], []
    for k, volume, day in dated_landfills(sites, records):
        sample.append(dict(for_compiler(k, sites[k]), state_cy=str(volume), day=day.isoformat()))
        inputs.append((volume, day, historical_balance(k, sites[k], day)))
    # The SWIS disposal projection matches P02. The actual transport captured
    # on Dec 1 is not the original Nov 30 B4 tab file.
    data = dict(sites=sample, captured_at=captured, sources={
        WARC.name: DIGEST, ca.SWIS.name: ca.SWIS_SHA, ca.DISPOSAL.name: ca.DISPOSAL_SHA})
    return data, ca_control(inputs, T_PER_ST, keys=[r["site_id"] for r in sample]), dict(
        metric_control=ca_control(inputs, Fraction(1)),
        plus_one_rate=ca_control(inputs, Fraction(1), 1),
        plus_two_rates=ca_control(inputs, Fraction(1), 2),
        after_2023=sum(d.year > 2023 for _, d, _ in inputs),
        omitted_years=sum(d.year > 2024 for _, d, _ in inputs))


def cases(requested, *, filings=None):
    """The locked projection still names its original WARC, even on a verified mirror read."""
    result = {}
    if any(key in requested for key in ARCHIVED):
        sites, receipt = filings if filings is not None else (read_sites(), None)
        if "KA-WST-76" in requested:
            result["KA-WST-76"] = california(sites, as_of=receipt["as_known_at"] if receipt else None)
        if "KA-WST-92" in requested:
            result["KA-WST-92"] = texas(sites)
    return result
