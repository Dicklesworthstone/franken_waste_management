"""Local inputs and an exact, independent arithmetic check for BD-024.

The archived programs have different join rules. Retain every EPA method row
for the Rust compiler. No site-level data or resamples enter the register.
"""
from collections import Counter, defaultdict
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


CA_BAND = Fraction(1, 2), Fraction(9, 10)


def exclusion(remaining, rate):
    if remaining <= 0:
        return "nonpositive federal balance"
    if rate <= 50000:
        return "2021–23 mean at or below 50000 metric t/yr"
    return None


def windows(row, tonnes_per_unit, gap_multiple=0, band=CA_BAND):
    """Life in years. Hold the original eligible cohort fixed in the missing-year controls."""
    volume, day, (capacity, remaining, rate) = row
    if exclusion(remaining, rate):
        return None, None, None
    remaining -= gap_multiple * rate * max(0, day.year - 2024)
    half_width = capacity * Fraction(1, 4)
    federal = max(Fraction(0), remaining - half_width) / rate, (remaining + half_width) / rate
    state = tuple(volume * tonnes_per_unit * density / rate for density in band)
    lo, hi = max(federal[0], state[0]), min(federal[1], state[1])
    return federal, state, (lo, hi) if lo <= hi else None


def ca_control(inputs, tonnes_per_unit, gap_multiple=0, keys=None):
    """One change at a time. The active unit is st. Metric results are a historical control."""
    densities, federal, state, both = [], [], [], []
    trace = []
    for i, row in enumerate(inputs):
        volume, _, (_, remaining, rate) = row
        densities.append(remaining / volume / tonnes_per_unit)
        if keys is not None:
            trace.append([keys[i], str(remaining), str(rate), str(densities[-1])])
        f, s, joint = windows(row, tonnes_per_unit, gap_multiple)
        if f is None:
            continue
        if keys is not None:
            trace[-1].extend(map(str, f + s))
        federal.append(f)
        state.append(s)
        if joint is not None:
            both.append(joint)
    result = dict(sites=len(inputs), p50=median(densities), eligible=len(federal),
                  empty=len(federal) - len(both), survivors=len(both), pairs=len(both) * (len(both)-1) // 2,
                  robust=disjoint(both), federal_robust=disjoint(federal), state_robust=disjoint(state))
    if keys is not None:
        result["site_results_sha256"] = digest(trace)
    return {k: str(v) for k, v in result.items()}


def relation(left, right):
    if left is None or right is None:
        return "unavailable"
    if left[1] < right[0]:
        return "left_shorter"
    if right[1] < left[0]:
        return "right_shorter"
    return "overlap"


def transitions(before, after, *, details=False):
    """One common denominator, including pairs incident to empty intersections."""
    if before.keys() != after.keys():
        raise ValueError("comparison cohort changed")
    counts, changed = Counter(), []
    for a, b in combinations(sorted(before), 2):
        old, new = (relation(d[a], d[b]) for d in (before, after))
        if old == new:
            kind = old if old in ("unavailable", "overlap") else "same_order"
        elif "unavailable" in (old, new):
            other = new if old == "unavailable" else old
            kind = ("gained_" if old == "unavailable" else "lost_") + ("overlap" if other == "overlap" else "order")
        elif old == "overlap":
            kind = "overlap_to_order"
        elif new == "overlap":
            kind = "order_to_overlap"
        else:
            kind = "reversed"
        counts[kind] += 1
        if details and old != new:
            changed.append(dict(left=a, right=b, before=old, after=new))
    result = dict(pairs=sum(counts.values()), counts=dict(counts), reversed=counts["reversed"])
    if details:
        result["changed"] = changed
    return result


def sensitivity(keys, inputs, *, details=False):
    """Changing the unit on the same numbers changes the premise. Convert both endpoints to preserve it."""
    def years(bounds):
        return list(map(str, bounds)) if bounds is not None else None

    if len(keys) != len(inputs) or len(set(keys)) != len(keys):
        raise ValueError("expected distinct sites for both mass bases")
    metric, short, sites = {}, {}, {}
    gaps = {name: {} for name in ("metric_one", "metric_two", "short_one", "short_two")}
    metric_as_st = tuple(x / T_PER_ST for x in CA_BAND)
    short_as_t = tuple(x * T_PER_ST for x in CA_BAND)
    for key, row in zip(keys, inputs):
        volume, day, (_, remaining, rate) = row
        f, m, old = windows(row, Fraction(1))
        _, s, new = windows(row, T_PER_ST)
        if (windows(row, T_PER_ST, band=metric_as_st) != (f, m, old)
                or windows(row, Fraction(1), band=short_as_t) != (f, s, new)):
            raise ValueError("converting both density endpoints changed the life comparison")
        if f is not None:
            metric[key], short[key] = old, new
            for basis, unit in (("metric", Fraction(1)), ("short", T_PER_ST)):
                gaps[basis + "_one"][key] = windows(row, unit, 1)[2]
                gaps[basis + "_two"][key] = windows(row, unit, 2)[2]
        if details:
            sites[key] = dict(measurement=day.isoformat(), b4_year_fraction=str(Fraction(day.timetuple().tm_yday, 365)),
                              omitted_years=list(range(2024, day.year)), excluded=exclusion(remaining, rate),
                              federal_balance_t=str(remaining), mean_t_per_year=str(rate),
                              implied_t_cy=str(remaining / volume), implied_st_cy=str(remaining / volume / T_PER_ST),
                              federal_years=years(f), metric_state_years=years(m), short_state_years=years(s),
                              metric_intersection_years=years(old), short_intersection_years=years(new),
                              with_gap_years={label: years(values.get(key)) for label, values in gaps.items()})
    result = dict(eligible_sites=len(short), excluded_sites=len(keys) - len(short),
                  omitted_site_years=sum(max(0, day.year - 2024) for _, day, _ in inputs),
                  tonnes_per_st=str(T_PER_ST), numeric_band=list(map(str, CA_BAND)),
                  metric_band_as_st_cy=list(map(str, metric_as_st)), short_band_as_t_cy=list(map(str, short_as_t)),
                  physical_intervals_preserved=True,
                  metric_to_short=transitions(metric, short, details=details))
    for basis, original in (("metric", metric), ("short", short)):
        for rate, label in (("one", "one_rate"), ("two", "two_rates")):
            after = gaps[basis + "_" + rate]
            change = transitions(original, after, details=details)
            change["windows_changed"] = sum(original[k] != after[k] for k in original)
            result[f"{basis}_to_{label}"] = change
    if details:
        result["sites"] = sites
    return result


def california(sites, *, as_of=None):
    return california_comparison(sites, verified(ca.SWIS, ca.SWIS_SHA, 2 << 20), as_of)


def california_comparison(sites, archive, as_of, *, details=False):
    records, _, captured = ca.read_activity(archive, as_of=as_of)
    sample, inputs = [], []
    for k, volume, day in dated_landfills(sites, records):
        sample.append(dict(for_compiler(k, sites[k]), state_cy=str(volume), day=day.isoformat()))
        inputs.append((volume, day, historical_balance(k, sites[k], day)))
    # The SWIS disposal projection matches P02. The actual transport captured
    # on Dec 1 is not the original Nov 30 B4 tab file.
    data = dict(sites=sample, captured_at=captured, sources={
        WARC.name: DIGEST, ca.SWIS.name: ca.SWIS_SHA, ca.DISPOSAL.name: ca.DISPOSAL_SHA})
    keys = [r["site_id"] for r in sample]
    return data, ca_control(inputs, T_PER_ST, keys=keys), dict(
        sensitivity=sensitivity(keys, inputs, details=details),
        metric_control=ca_control(inputs, Fraction(1)),
        plus_one_rate=ca_control(inputs, Fraction(1), 1),
        plus_two_rates=ca_control(inputs, Fraction(1), 2),
        short_plus_one_rate=ca_control(inputs, T_PER_ST, 1),
        short_plus_two_rates=ca_control(inputs, T_PER_ST, 2),
        after_2023=sum(d.year > 2023 for _, d, _ in inputs),
        omitted_years=sum(d.year > 2024 for _, d, _ in inputs))


def basis_review(sites, archive, as_of):
    """Local explanation of KA-WST-76. Never substitute an alternative basis for a failed answer."""
    data, active, controls = california_comparison(sites, archive, as_of, details=True)
    return dict(known_from=data["captured_at"], as_of=as_of or data["captured_at"],
                projection_sha256=digest(data), projection_sources=data["sources"],
                swis_tier="T3", reporting_year=2023, requested_release="2026-11-30",
                original_b4_authenticated=False, decision_grade=False, export_authorized=False,
                capacity_disclosure_claim=False, benchmark="KA-WST-76", revision=2,
                short_tons=active, **controls,
                basis="The active assumption uses st/cy. The metric control uses t/cy with the same numbers.",
                gap_test="Subtract one or two 2021–23 mean annual loads per omitted year from the original balance.",
                next_check="Run tests/e2e/bd-024/run.sh KA-WST-76 2 with the same filings. "
                           "Recover the original B4 inputs and unit ruling before changing any comparison.")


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
