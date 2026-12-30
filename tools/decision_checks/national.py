"""Public HH and LMOP catalogue with optional local Texas and California comparisons."""
from collections import Counter
import csv
from fractions import Fraction
from pathlib import Path
import re
from typing import NamedTuple

import site_card
from texas_source import disposal_years
import federal_mirror
import frs
import ghgrp
import lmop


def tons(value):
    """Print the full finite decimal. Each validated input has at most 18 fractional digits."""
    scaled = abs(value) * 10**18
    if scaled.denominator != 1:
        raise ValueError("inexact metric tons")
    whole, part = divmod(scaled.numerator, 10**18)
    return ("-" if value < 0 else "") + f"{whole}.{part:018d}".rstrip("0").rstrip(".")


def history(sources, years, amounts, capacity):
    """Explain each year's contribution against the fixed RY2023 design capacity."""
    if sources["years"].keys() != years.keys():
        raise ValueError("unmatched source year")
    complete = amounts["cumulative_t"] is not None
    cumulative, first_above = Fraction(0), None
    entries = []
    for year in sorted(years.keys() | set(amounts["missing_years"])):
        values = years.get(year, ())
        rows = sources["years"].get(year, [])
        if sorted(values) != sorted(Fraction(ghgrp.decimal(row["reported_t"])) for row in rows):
            raise ValueError("disposal citations disagree with the reported totals")
        value = values[0] if len(set(values)) == 1 else None
        if complete:
            if value is None:
                raise ValueError("unresolved year in a cumulative total")
            cumulative += value
            if first_above is None and cumulative > capacity:
                first_above = year
        entries.append(dict(year=year, rows=rows, total_t=tons(value) if value is not None else None,
                            cumulative_t=tons(cumulative) if complete else None))
    if complete and tons(cumulative) != amounts["cumulative_t"]:
        raise ValueError("history disagrees with cumulative disposal")
    return dict(sources, years=entries, first_above_2023_capacity=first_above)


def disposal(key, site):
    """Balance only the contiguous submitted years, with no state-date extrapolation."""
    years = disposal_years(key, site)
    capacity = Fraction(ghgrp.decimal(site["capacity_t"]))
    first = min(years, default=None)
    last_annual = max((r["year"] for r in site["annual"]), default=None)
    missing = sorted(set(range(first or 2023, 2024)) - years.keys())
    conflicts = {y: sorted(set(values)) for y, values in years.items() if len(set(values)) > 1}
    result = dict(first_reported_year=first, last_annual_year=last_annual, missing_years=missing,
                  reported_years=len(years), repeat_rows=sum(len(v)-1 for v in years.values()),
                  quarantine={str(y): [tons(q) for q in values] for y, values in conflicts.items()},
                  annual_2023_t=None, cumulative_t=None, remainder_t=None)
    if last_annual == 2023 and 2023 not in conflicts:
        result["annual_2023_t"] = tons(years[2023][0])
    if last_annual is None:
        result["status"] = "missing_annual"
    elif last_annual < 2023:
        result["status"] = "missing_2023_annual"
    elif missing:
        result["status"] = "gap"
    elif conflicts:
        result["status"] = "conflicting_totals"
    else:
        used = sum(values[0] for values in years.values())
        balance = capacity - used
        result.update(cumulative_t=tons(used), remainder_t=tons(balance),
                      status="negative_remainder" if balance < 0 else "nonnegative_remainder")
    if "quantity_sources" in site:
        result["history"] = history(site["quantity_sources"], years, result, capacity)
    return result


def radius_query(lat, lon, radius):
    """Use the same integer microdegrees as the release readers."""
    def degrees(text, limit):
        if not re.fullmatch(r"-?[0-9]{1,3}(?:\.[0-9]{1,6})?", text) or abs(Fraction(text)) > limit:
            raise ValueError(f"expected degrees from -{limit} to {limit} with at most six decimal places")
        return int(Fraction(text) * 1_000_000)

    if not re.fullmatch("[1-9][0-9]{0,7}", radius):
        raise ValueError("expected a positive radius in whole meters with at most eight digits")
    return dict(lat_e6=degrees(lat, 90), lon_e6=degrees(lon, 180)), int(radius)


def nearby(facilities, landfills, query, state):
    """Search reported points independently. A hit on a candidate never validates a link."""
    origin, radius = query
    if state and not any(row["state"] == state for rows in (facilities, landfills) for row in rows):
        raise ghgrp.Refusal(253, 5, "no HH or LMOP records for this jurisdiction",
                            "Check the postal code or omit --state to search across borders.")
    hits, missing = [], {}
    for source, key, rows in (("hh", "ghgrp_id", facilities), ("lmop", "lmop_id", landfills)):
        missing[source] = 0
        for row in rows:
            if state and row["state"] != state:
                continue
            distance = lmop.meters(origin, row["location"])
            if distance is None:
                missing[source] += 1
            elif distance <= radius:
                hits.append(dict(source=source, id=row[key], name=row["name"], meters=distance,
                                 location=row["location"], ghgrp_id=row["ghgrp_id"]))
    hits.sort(key=lambda h: (h["meters"], h["source"], h["id"]))
    return dict(radius_m=radius, state=state, missing_points=missing, hits=hits)


def investigate(sites, landfills, hh_cut, lmop_cut, *, ids=None, name=None, state=None, as_of=None,
                all_sites=False, lmop_id=None, near=None):
    cut = max(hh_cut, lmop_cut)
    if as_of is not None and as_of < cut:
        raise ghgrp.Refusal(253, 5, "incomplete national evidence at this cut",
                            f"Use both releases at or after {cut}.")
    facilities = lmop.facilities(sites)
    links = lmop.reconcile(facilities, landfills)
    by_id = {row["lmop_id"]: row for row in landfills}
    query = name.strip().casefold() if name else None
    requested = set(ids or ())
    details = any((requested, query, state, all_sites, lmop_id, near))
    if near:
        area = nearby(facilities, landfills, near, state)
        reporters = {hit["ghgrp_id"] for hit in area["hits"]}
        listings = {hit["id"] for hit in area["hits"] if hit["source"] == "lmop"}

    def matches(row):
        if near:
            return row["lmop_id"] in listings
        if lmop_id:
            return row["lmop_id"] == lmop_id
        return not query or any(query in text.casefold() for text in (row["name"], row["alias"]) if text)

    # A program listing outside the filing cohort has no supported HH balance. Keep the
    # original program ID, even when the workbook names a reporter absent from RY2023.
    outside = [r for r in landfills if r["ghgrp_id"] not in sites]
    lmop_only = {r["lmop_id"]: r for r in outside if details and not requested
                 and (not state or r["state"] == state) and matches(r)}
    cards, statuses, states = {}, Counter(), Counter()
    for facility in facilities:
        key = facility["ghgrp_id"]
        site = sites[key]
        amounts = disposal(key, site)
        statuses[amounts["status"]] += 1
        states[site["state"]] += 1
        if not details:
            continue
        if near:
            if key not in reporters:
                continue
        elif (state and site["state"] != state) or (requested and key not in requested):
            continue
        # Filter by name only after reconciliation. Matching one alias cannot resolve a tie.
        if key in links["unique_pairs"]:
            match, codes = "unique", [links["unique_pairs"][key]]
        elif key in links["ambiguous"]:
            match, codes = "ambiguous", [r["lmop_id"] for r in links["ambiguous"][key]]
        else:
            match, codes = "unmatched", []
        candidates = [by_id[code] for code in codes]
        if lmop_id and lmop_id not in codes:
            continue
        if query and query not in facility["name"].casefold() and not any(map(matches, candidates)):
            continue
        cards[key] = dict(name=facility["name"], state=facility["state"], county=facility["county"],
                          frs_id=facility["frs_id"], open_2023=site["is_open"] == "Y",
                          reported_parent=site["parent_company"], parent_source=site["parent_source"],
                          pages=site["pages"], capacity_t=site["capacity_t"], disposal=amounts,
                          program_match=match, lmop_candidates=[
                              dict(r, meters=lmop.meters(facility["location"], r["location"])) for r in candidates])
    if (requested and requested != cards.keys()) or (details and not near and not cards and not lmop_only):
        raise ghgrp.Refusal(253, 5, "missing requested HH reporter or LMOP listing",
                            "Check each ID, program and state, or search by a shorter name.")
    cohort = dict(reporters=len(sites), by_state=states, open_2023=sum(s["is_open"] == "Y" for s in sites.values()),
                  disposal=statuses, unique_program_ids=links["unique_program_ids"],
                  lmop_rows=len(landfills), lmop_status=Counter(r["status"] for r in landfills),
                  lmop_only=len(outside), lmop_only_status=Counter(r["status"] for r in outside),
                  ambiguous=sorted(links["ambiguous"]), unmatched=links["no_program_match"],
                  target_unique=lmop.TARGET[0], target_reporters=lmop.TARGET[1],
                  target_met=(links["unique_program_ids"], len(sites)) == lmop.TARGET)
    result = dict(cohort=cohort, sites=cards, lmop_only=lmop_only, reporting_year=2023, lmop_release="2024-09",
                  known_from=cut, as_of=as_of or cut, hh_last_page_at=hh_cut, lmop_captured_at=lmop_cut,
                  unit="metric_tons", tier="T1", source_only=True, export_authorized=False,
                  current_control_claim=False, capacity_disclosure_claim=False, decision_grade=False)
    if near:
        result["nearby"] = area
    return result


def outcome(comparison):
    """One outcome per selected pilot reporter, independent of the number of linked listings."""
    if comparison is None:
        return "unavailable"
    if "threshold" not in comparison:
        return comparison.get("review", "comparable")
    answers = comparison["threshold"]
    if answers["state"] == "depends":
        return "density_sensitive"
    if answers["federal"] == answers["state"]:
        return "both_" + answers["federal"]
    return "federal_only" if answers["federal"] == "at_least" else "state_only"


class StateCheck(NamedTuple):
    swis: Path
    threshold_st: int | None


def state_comparison(sites, result, swis, as_of, threshold):
    """Keep the public cards intact. State comparisons attach to HH IDs, never to individual LMOP hits."""
    cards = {}
    for key, source in result["sites"].items():
        if source["state"] not in ("TX", "CA"):
            continue
        card = dict(state=source["state"], excluded_for=["unmatched"])
        if "registry" in source:
            # State support augments the two ID records. Keep those additions local.
            registry = source["registry"]
            card["registry"] = dict(hh=registry["hh"].copy(), echo=registry["echo"].copy())
        cards[key] = card
    pilot = dict(sites=cards, known_from=result["known_from"], digest_sha256={}, threshold_st=threshold,
                 comparison_unit="short_tons",
                 outside_pilot=len(result["sites"])-len(cards), lmop_only=len(result["lmop_only"]),
                 export_authorized=False, decision_grade=False)
    site_card.compare_states(sites, pilot, swis, as_of, ranges=True)
    if "registry" in result:
        pilot["registry_review"] = site_card.registry_review(cards)
    for card in cards.values():
        card["outcome"] = outcome(card.get("comparison"))
    pilot["outcomes"] = Counter(card["outcome"] for card in cards.values())
    return pilot


class Mirror(NamedTuple):
    store: Path
    pages: Path
    binary: str
    frs_pages: Path | None = None


def challenge(hh_path=None, lmop_path=None, *, stage=None, echo=None, as_of=None, state_check=None,
              history=False, mirror=None, **selection):
    try:
        recover_registry = None
        if echo is not None and as_of is not None and as_of < frs.CAPTURED:
            raise ghgrp.Refusal(253, 5, "ECHO registry evidence was not yet available",
                                f"Omit the registry check or select a cut at or after {frs.CAPTURED}.")
        if mirror is None:
            sites, hh_cut = ghgrp.read_release(hh_path or ghgrp.WARC, include_parents=True,
                                               stage=stage, history=history)
            landfills, lmop_cut = lmop.read_landfills(lmop_path or lmop.WARC, stage=stage, catalogue=True)
        else:
            if not as_of or hh_path or lmop_path or stage:
                raise ValueError("national mirror requires one explicit cut and no archive or stage")
            try:
                if mirror.frs_pages is not None:
                    if echo is not None:
                        raise ValueError("choose a single registry source")
                    recover_registry = federal_mirror.registry_reader(
                        mirror.store, mirror.binary, as_of, mirror.pages, mirror.frs_pages)
                receipt, records = federal_mirror.read_mirror(
                    mirror.store, mirror.binary, as_of, mirror.pages, history=history, reuse=True)
            except ghgrp.Refusal as exc:
                # The native reader calls the same knowledge cut --as-known-at.
                raise ghgrp.Refusal(exc.code, exc.status, str(exc),
                                    exc.remedy.replace("--as-known-at", "--as-of")) from exc
            except FileNotFoundError as exc:
                raise ghgrp.Refusal(253, 5, "missing mirror input or page directory parent",
                                    "Check the BD-001 store, executable and parent of --pages.") from exc
            sites, landfills, hh_cut, lmop_cut = records
        result = investigate(sites, landfills, hh_cut, lmop_cut, as_of=as_of, **selection)
        if mirror is not None:
            # Preserve both capture times. The mirror admitted the release later.
            result["federal_mirror"] = receipt
            result["known_from"] = max(result["known_from"], receipt["known_from"])
        if echo is not None or recover_registry is not None:
            # Registry IDs can be shared with a reporter outside the requested state or batch.
            if recover_registry is None:
                registry = frs.compare(sites, echo, stage=stage)
            else:
                registry_receipt, body = recover_registry()
                registry = frs.compare(sites, None, downloaded=body)
                registry["mirror"] = registry_receipt
            records = registry.pop("sites")
            for key, card in result["sites"].items():
                card["registry"] = records[key]
            result["registry"] = registry
            result["known_from"] = max(result["known_from"], registry["captured_at"])
            result["as_of"] = as_of or result["known_from"]
        result.update(ghgrp_warc_sha256=ghgrp.DIGEST, lmop_warc_sha256=lmop.DIGEST, workbook_url=lmop.URL,
                      workbook_sha256=lmop.XLSX, stage_checked=stage is not None)
        if state_check is not None:
            pilot = state_comparison(sites, result, state_check.swis, as_of, state_check.threshold_st)
            # Neither the public tier nor the CAS check covers local state evidence.
            result["federal_tier"] = result.pop("tier")
            result["federal_stage_checked"] = result.pop("stage_checked")
            result.update(state_comparison=pilot, known_from=pilot["known_from"],
                          as_of=as_of or pilot["known_from"])
        return result
    except ghgrp.Refusal as exc:
        if exc.code == 530:
            raise ghgrp.Refusal(530, 8, "unrecognized lookup evidence", exc.remedy) from exc
        raise
    except FileNotFoundError as exc:
        raise ghgrp.Refusal(253, 5, "missing lookup evidence",
                            "Restore the pinned archives and any requested state comparison files.") from exc
    except (ValueError, KeyError, ArithmeticError, OSError, csv.Error) as exc:
        raise ghgrp.Refusal(531, 8, "lookup evidence failed reconciliation",
                            "Check the pinned releases, local comparisons and any supplied stage.") from exc
