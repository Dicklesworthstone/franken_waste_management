"""BD-041. Rebuild the Texas P02 comparison before reading its saved result."""
from collections import Counter, defaultdict
import csv
from fractions import Fraction
import io
import math
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "week1_capture"))
import ghgrp
from federal_mirror import filing_sites, with_filing_source
import texas
import texas_review

STATE = texas.SOURCE.with_name("tx_as187_fy2024_landfills.csv")
FRS = texas.SOURCE.with_name("frs_tx_programs.csv")
DIGESTS = {STATE: "33175b9b086595455c7d2e234afd178dcb79460de58c32a0f9587eecd4cc3974",
           FRS: "5cac23051b5d528a96babc86e5e29af984173fdab71748e2bd20e469afb1553c",
           texas.SOURCE: texas.DIGEST}
TONNES_PER_ST = texas_review.TONNES_PER_ST
# Frozen P02 step 5 vocabulary. R is the relaxed sensitivity cohort only.
STOP = set("""LANDFILL LANDFILLS SANITARY COUNTY CITY OF THE SOLID WASTE DISPOSAL SITE FACILITY
MUNICIPAL MSW LF INC LLC LP TX TEXAS CA CALIFORNIA REGIONAL RECYCLING ENVIRONMENTAL CENTER CENTRE
MANAGEMENT CLASS AND CO COMPANY SYSTEMS SYSTEM SERVICES SERVICE AREA DISTRICT RESOURCE RECOVERY
PARK FACILITIES AUTHORITY SWDS SLF MRF II III I IV DS""".split())


def read_csv(path):
    data = ghgrp.verified(path, DIGESTS[path], 2 << 20)
    return list(csv.DictReader(io.StringIO(data.decode("utf-8")), strict=True))


def tokens(name):
    return set(re.findall("[A-Z0-9]{2,}", name.upper())) - STOP


def distance(site, permit):
    coords = site["latitude"], site["longitude"], permit["list_lat"], permit["list_lon"]
    if not all(coords):
        return math.inf
    a, b, c, d = map(lambda x: math.radians(float(x)), coords)
    h = math.sin((c-a)/2)**2 + math.cos(a)*math.cos(c)*math.sin((d-b)/2)**2
    return 12742 * math.asin(math.sqrt(h))


def spatial(site, permits):
    name = tokens(site["facility_name"])
    close, relaxed = [], []
    for row in permits:
        km = distance(site, row)
        if km > 25:
            continue
        names = tokens(row["site_name"]), tokens(row["list_name"])
        if km <= 1 and any(name & other for other in names):
            close.append(row)
        elif any(len(name & other) >= 2 or (name & other and 2*len(name & other) >= len(name | other))
                 for other in names):
            relaxed.append(row)
    return ("B", close) if close else ("R", relaxed)


def join(sites, programs, permits):
    """Reproduce the frozen FRS chain first. Count shared permits before any exclusion."""
    tx = {i: s for i, s in sites.items() if s["state"] == "TX"}
    programs_by_site = defaultdict(set)
    for row in programs:
        key = row["facility_id"]
        if key not in tx or not row["frs_id"] or tx[key]["frs_id"] != row["frs_id"]:
            raise ValueError(f"FRS identity mismatch at {key}")
        if row["pgm_sys_acrnm"] == "TX-TCEQ ACR":
            programs_by_site[key].add(row["pgm_sys_id"].strip().upper())
    if len({p["permit"] for p in permits if p["permit"]}) != len(permits):
        raise ValueError("missing or repeated AS-187 permit")

    results, uses = {}, Counter()
    for key, site in sorted(tx.items()):
        matched = [p for p in permits if programs_by_site[key].intersection(
            rn for rn in p["rn"].upper().split("|") if rn)]
        grade, matched = ("A", matched) if matched else spatial(site, permits)
        if not matched:
            continue
        chosen = [p for p in matched if "1" in p["type"]] or matched
        primary = min(chosen, key=lambda p: (-Fraction(p["tons_fy2024_st"]), p["permit"]))
        ids = sorted(p["permit"] for p in matched)
        uses.update(ids)
        results[key] = dict(grade=grade, permits=ids, counted=sorted(p["permit"] for p in chosen),
                            ghgrp_name=site["facility_name"], tx_type=primary["type"],
                            primary=primary["permit"], name=primary["site_name"], is_open=site["is_open"],
                            state_st=sum(Fraction(p["rem_tons_st"]) for p in chosen))
    for match in results.values():
        match["shared"] = any(uses[p] > 1 for p in match["permits"])
    return results, sorted(tx.keys() - results.keys())


def disposal_years(key, site):
    """Keep every method row for a facility-year together, including repeats across tables."""
    by_year = defaultdict(list)
    for tag in ("historic", "annual"):
        for row in site[tag]:
            if (row["facility_id"] != key or row["table"] != tag or row["reporting_vintage"] != 2023
                    or row["t3_isolated"] is not False or type(row["year"]) is not int
                    or not 1900 <= row["year"] <= 2023):
                raise ValueError(f"foreign disposal row for {key}")
            by_year[row["year"]].append(Fraction(ghgrp.decimal(row["tons"])))
    return by_year


def year_bounds(key, site, *, through):
    """One interval per facility-year, across both tables. Never sum method rows."""
    if not site["annual"]:
        raise ghgrp.Refusal(260, 3, f"missing annual series for {key}", "Supply both disposal tables.")
    by_year = disposal_years(key, site)
    if (not any(r["year"] == through for r in site["annual"])
            or set(by_year) != set(range(min(by_year), through + 1))):
        raise ValueError(f"incomplete disposal series at {key}")
    return {year: (min(q), max(q)) for year, q in by_year.items()}, by_year


def union(key, site):
    bounds, by_year = year_bounds(key, site, through=2023)
    usage = [sum(q[end] for q in bounds.values()) for end in (0, 1)]
    # The FY2024 join extends the last observed year to August 31 by 8/12.
    # Keep the extrapolation separate from the submitted cumulative total.
    projected = [q * Fraction(8, 12) for q in bounds[2023]]
    return dict(observed=usage, extrapolation=projected, years=len(bounds),
                repeats=sum(len(q)-1 for q in by_year.values()),
                quarantine={str(y): sorted(map(str, set(by_year[y]))) for y, (a, b) in bounds.items() if a != b})


def display(value):
    """Round only for display. Remainders, order statistics and strata use rationals."""
    n = round(value * 1_000_000)
    return ("-" if n < 0 else "") + f"{abs(n)//1_000_000}.{abs(n)%1_000_000:06d}"


def distribution(values):
    ordered = sorted(values)
    if not ordered:
        return {"count": 0}

    def quantile(percent):
        i, part = divmod((len(ordered) - 1) * percent, 100)
        return display(ordered[i] + Fraction(part, 100) * (ordered[min(i+1, len(ordered)-1)] - ordered[i]))

    return dict(count=len(ordered), within_factor_two=sum(Fraction(1, 2) <= x <= 2 for x in ordered),
                minimum=quantile(0), p25=quantile(25), median=quantile(50), p75=quantile(75),
                maximum=quantile(100))


def reconstruct(sites, links):
    """Calculate from original components. The saved join is deliberately absent from this interface."""
    rows, balances, history, near, other = {}, {}, [], [], []
    for key, match in sorted(links.items()):
        site, state = sites[key], match["state_st"]
        reasons = []
        if match["grade"] not in ("A", "B"):
            reasons.append("relaxed_only")
        if match["is_open"] != "Y":
            reasons.append("closed")
        if match["shared"]:
            reasons.append("shared_permit")
        entry = dict(match, state_st=str(state), excluded_for=reasons, capacity_t=site["capacity_t"])
        rows[key] = entry
        if reasons:
            continue
        if state <= 0:
            raise ValueError(f"nonpositive state remainder at {key}")
        series = union(key, site)
        if series["quarantine"]:
            raise ghgrp.Refusal(531, 8, f"quarantined facility-years at {key}: {series['quarantine']}",
                                "Inspect the disagreeing totals. Do not pick a point for the benchmark.")
        observed, projection = series["observed"][0], series["extrapolation"][0]
        capacity = Fraction(ghgrp.decimal(site["capacity_t"]))
        used = observed + projection
        remainder = (capacity - used) / TONNES_PER_ST
        ratio = remainder / state
        balances[key] = state, remainder
        near_full = state / (state + used / TONNES_PER_ST) < Fraction(3, 10)
        (near if near_full else other).append(ratio)
        # Original P02 history-only diagnostic rounded the metric remainder to
        # tenths before converting to whole short tons. Never use it for W(t).
        hist = {r["year"]: Fraction(r["tons"]) for r in site["historic"]}
        hist_st = round(round(capacity - sum(hist.values()), 1) / TONNES_PER_ST)
        history.append(hist_st / state)
        entry.update(years=series["years"], duplicate_rows=series["repeats"],
                     reported_cumulative_t=display(observed), extrapolated_t=display(projection),
                     cumulative_t=round(used), remaining_st=round(remainder), ratio=display(ratio),
                     history_only_diagnostic_st=hist_st, near_full=near_full,
                     contradictions=["negative_remaining"] if remainder < 0 else [])
    return dict(sites=rows, near_full=distribution(near), other=distribution(other),
                union=distribution(near + other), history_only_diagnostic=distribution(history)), balances


def compare_saved(result, balances, saved):
    """The aggregate can survive a permit swap. Check identities and each reported quantity first."""
    reference = texas.balances(saved)
    sites = result["sites"]
    if set(sites) != {r["facility_id"] for r in saved} or balances.keys() != reference.keys():
        raise ValueError("the source and saved populations differ")
    for r in saved:
        key = r["facility_id"]
        site = sites[key]
        fields = dict(grade=site["grade"], is_open=site["is_open"], permits="|".join(site["permits"]),
                      ghgrp_name=site["ghgrp_name"], tx_type=site["tx_type"],
                      permit_shared_with_other_fid=str(site["shared"]), tx_site_name=site["name"])
        numbers = dict(s_rem_st=site["state_st"], capacity_t=site["capacity_t"],
                       n_permits=len(site["permits"]), n_type1=len(site["counted"]))
        if key in balances:
            numbers.update(g_cum_t_asof=site["cumulative_t"], g_rem_st_asof=site["remaining_st"],
                           g_rem_hist_only_st=site["history_only_diagnostic_st"])
        for field, value in fields.items():
            if value != r[field]:
                raise ValueError(f"{key} differs at {field}")
        for field, value in numbers.items():
            if Fraction(value) != Fraction(r[field]):
                raise ValueError(f"{key} differs at {field}")
    return reference


def review_balances(result, balances, reference, reviews, stress_pct, method, *, seconds=0.1, proposed=()):
    """Compare strict orders before and after reporting precision. Keep the site audit on timeout."""
    if (type(stress_pct) is not int or stress_pct not in texas_review.WIDTHS
            or method not in texas_review.METHODS
            or (reviews is not None and (type(reviews) is not int or reviews not in (1, 2, 3)))):
        raise ValueError("unsupported Texas review selection")
    # The verifier and its outward-rounded lead bounds take metric tons.
    pool = {i: (s * TONNES_PER_ST, g * TONNES_PER_ST) for i, (s, g) in balances.items() if g >= 0}
    mandatory = sorted(balances.keys() - pool.keys())
    edges = texas_review.reversals(pool, stress_pct)
    saved = {i: pair for i, pair in reference.items() if pair[1] >= 0}
    changed = sorted(edges.symmetric_difference(texas.conflicts(saved, stress_pct)))
    result.update(mandatory=mandatory, stress_pct=stress_pct, conflicts=len(edges), changed_pairs=changed,
                  changed_mandatory=sorted(pool.keys() ^ saved.keys()))
    if reviews is None:
        return
    search = texas.compare(balances, stress_pct, seconds=seconds)
    if "unavailable" in search:
        result["review_unavailable"] = search["unavailable"]
        return
    try:
        rows, _ = texas_review.checked_choices(pool, mandatory, stress_pct, search, edges, seconds=seconds)
    except TimeoutError as exc:
        result["review_unavailable"] = str(exc)
        return
    detail = texas_review.explain(result["sites"], pool, edges, stress_pct, rows[reviews-1], method,
                                  proposed=proposed)
    if proposed:
        detail["balance_basis"] = "unrounded_filings_plus_eight_months"
    # The full site records are already present at the top level.
    detail.pop("sites")
    result["review"] = detail


def challenge(path=ghgrp.WARC, *, reviews=None, stress_pct=0, method="optimal", seconds=0.1, proposed=()):
    try:
        sites, receipt = filing_sites(path)
        links, unmatched = join(sites, read_csv(FRS), read_csv(STATE))
        result, balances = reconstruct(sites, links)
        reference = compare_saved(result, balances, read_csv(texas.SOURCE))
        review_balances(result, balances, reference, reviews, stress_pct, method, seconds=seconds, proposed=proposed)
    except ghgrp.Refusal:
        raise
    except FileNotFoundError as exc:
        raise ghgrp.Refusal(253, 5, f"missing {Path(exc.filename).name}",
                            "Restore the pinned inputs or pass --warc with the local EPA archive.") from exc
    except (ValueError, KeyError, ArithmeticError, OSError) as exc:
        raise ghgrp.Refusal(531, 8, str(exc), "Inspect the reported facility and restore the frozen inputs.") from exc
    result.update(reporting_year=2023, as_of="2024-08-31", archive_date="2026-12-01",
                  extrapolation="8/12 of last reported annual total", unmatched=unmatched,
                  matched=len(links), excluded=len(links) - len(balances),
                  digest_sha256={ghgrp.WARC.name: ghgrp.DIGEST, **{k.name: v for k, v in DIGESTS.items()}})
    return with_filing_source(result, receipt)
