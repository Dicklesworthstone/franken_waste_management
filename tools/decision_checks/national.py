"""Public RY2023 HH reporters and their September 2024 LMOP program links."""
from collections import Counter
from fractions import Fraction
import re

from texas_source import disposal_years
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


def disposal(key, site):
    """Balance only the contiguous submitted years, with no state-date extrapolation."""
    years = disposal_years(key, site)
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
        balance = Fraction(ghgrp.decimal(site["capacity_t"])) - used
        result.update(cumulative_t=tons(used), remainder_t=tons(balance),
                      status="negative_remainder" if balance < 0 else "nonnegative_remainder")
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


def challenge(hh_path, lmop_path, *, stage=None, echo=None, as_of=None, **selection):
    try:
        if echo is not None and as_of is not None and as_of < frs.CAPTURED:
            raise ghgrp.Refusal(253, 5, "ECHO registry evidence was not yet available",
                                f"Omit the registry check or select a cut at or after {frs.CAPTURED}.")
        sites, hh_cut = ghgrp.read_release(hh_path, include_parents=True, stage=stage)
        landfills, lmop_cut = lmop.read_landfills(lmop_path, stage=stage, catalogue=True)
        result = investigate(sites, landfills, hh_cut, lmop_cut, as_of=as_of, **selection)
        if echo is not None:
            # Registry IDs can be shared with a reporter outside the requested state or batch.
            registry = frs.compare(sites, echo, stage=stage)
            records = registry.pop("sites")
            for key, card in result["sites"].items():
                card["registry"] = records[key]
            result["registry"] = registry
            result["known_from"] = max(result["known_from"], registry["captured_at"])
            result["as_of"] = as_of or result["known_from"]
        result.update(ghgrp_warc_sha256=ghgrp.DIGEST, lmop_warc_sha256=lmop.DIGEST, workbook_url=lmop.URL,
                      workbook_sha256=lmop.XLSX, stage_checked=stage is not None)
        return result
    except ghgrp.Refusal as exc:
        if exc.code == 530:
            raise ghgrp.Refusal(530, 8, "unrecognized national evidence", exc.remedy) from exc
        raise
    except FileNotFoundError as exc:
        raise ghgrp.Refusal(253, 5, "missing national evidence",
                            "Restore the required HH, LMOP and any requested ECHO archives.") from exc
    except (ValueError, KeyError, ArithmeticError, OSError) as exc:
        raise ghgrp.Refusal(531, 8, "national evidence failed reconciliation",
                            "Check the pinned HH and LMOP releases and any supplied stage.") from exc
