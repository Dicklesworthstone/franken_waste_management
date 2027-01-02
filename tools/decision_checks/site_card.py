"""BD-204. Investigate a facility in the frozen P02 comparisons, without claiming current capacity."""
from collections import defaultdict
import csv
from fractions import Fraction
from itertools import product
from math import ceil, floor, prod

import california as ca
import texas_source as tx
import frs
import registry_changes
from ghgrp import Refusal, verified
from federal_mirror import filing_sites, registry_reader, with_filing_source


def select(sites, ids, name, state):
    """Resolve public federal identities only. A partial batch is a missing-input error."""
    query = name.strip().casefold() if name else None
    keys = sorted(k for k, site in sites.items()
                  if site["state"] in ("CA", "TX") and (not state or site["state"] == state)
                  and (not ids or k in ids)
                  and (not query or query in site["facility_name"].casefold()))
    if not keys or (ids and set(keys) != set(ids)):
        raise Refusal(253, 5, "missing requested Texas or California HH facility",
                      "Check every ID, or search by --state and a shorter --name.")
    return keys


def threshold_result(low, high, threshold):
    if low >= threshold:
        return "at_least"
    return "below" if high < threshold else "depends"


def threshold_ranges(federal, low, high):
    """Inclusive positive integer thresholds for each kind of disagreement, in short tons."""
    if low < 0 or high < low or federal < 0:
        raise ValueError("invalid remainder for threshold ranges")
    # A source clears the threshold at equality. For a band, all values
    # clear through floor(low) and none clear above floor(high).
    def interval(a, b):
        first, last = floor(a) + 1, floor(b)
        return [first, last] if first <= last else None

    return dict(federal_only_st=interval(high, federal), state_only_st=interval(federal, low),
                density_sensitive_st=interval(low, high))


def compare(federal, band, threshold, *, ranges=False):
    """Compare exact alternatives. Outward integer brackets are for display only."""
    low, high = band
    result = dict(federal_st=[floor(federal), ceil(federal)], state_st=[floor(low), ceil(high)],
                  federal_minus_state_st=[floor(federal-high), ceil(federal-low)])
    if federal < 0:
        result["review"] = "negative_remaining"
        return result
    if ranges:
        result["threshold_ranges"] = threshold_ranges(federal, low, high)
    if threshold is not None:
        a = threshold_result(federal, federal, threshold)
        b = threshold_result(low, high, threshold)
        result["threshold"] = dict(federal=a, state=b)
        if a != b:
            result["review"] = "density_sensitive" if b == "depends" else "source_disagreement"
    return result


def permit_cases(key, links, amounts, threshold):
    """Hold P02's type filter fixed. Vary each disputed permit once across its whole component."""
    users = defaultdict(list)
    for facility, link in sorted(links.items()):
        for permit in link["counted"]:
            users[permit].append(facility)
    component, pending = set(), [key]
    while pending:
        facility = pending.pop()
        if facility not in component:
            component.add(facility)
            for permit in links[facility]["counted"]:
                pending.extend(users[permit])
    permits = sorted({p for k in component for p in links[k]["counted"]})
    disputed = {p: [None, *users[p]] for p in permits if len(users[p]) > 1}
    if not disputed:
        return None
    if prod(map(len, disputed.values())) > 1024:
        raise ValueError("too many unresolved permit assignments for this release")
    fixed = {k: sum(amounts[p] for p in links[k]["counted"] if p not in disputed)
             for k in sorted(component)}
    cases = []
    for choices in product(*disputed.values()):
        assignment = dict(zip(disputed, choices, strict=True))
        totals = fixed.copy()
        for permit, facility in assignment.items():
            if facility is not None:
                totals[facility] += amounts[permit]
        case = dict(assigned_to=assignment, attributed_st=totals)
        if threshold is not None:
            case["at_least"] = [k for k, value in totals.items() if value >= threshold]
        cases.append(case)
    bounds = {}
    for k in fixed:
        values = [c["attributed_st"][k] for c in cases]
        bounds[k] = [min(values), max(values)]
    return dict(fixed_st=fixed, disputed_st={p: amounts[p] for p in disputed},
                attributed_bounds_st=bounds, assignments=cases)


def registries(result, key):
    """Check the same local records under every observed federal key."""
    card = result["sites"][key]
    if "registry" in card:
        yield card["registry"]
    for release in result.get("registry_history", ()):
        yield release["sites"][key]["registry"]


def texas_support(registry, programs, permits):
    """Check the known P02 chains under both keys. ECHO itself has no TX-TCEQ ACR program."""
    for source in ("hh", "echo"):
        member = registry[source]
        key = member["frs_id"]
        rows = [(i, row) for i, row in enumerate(programs, 2) if key and row["frs_id"] == key]
        # P02 only queried the 2023 keys. An unqueried ID is not a failed permit link.
        if not rows:
            member["tx_permit_links"] = None
            continue
        by_rn = defaultdict(list)
        for i, row in rows:
            rn = row["pgm_sys_id"].strip().upper()
            if row["pgm_sys_acrnm"] == "TX-TCEQ ACR" and rn:
                by_rn[rn].append(i)
        member["tx_permit_links"] = {}
        for i, permit in enumerate(permits, 2):
            hits = sorted(n for rn in set(permit["rn"].upper().split("|")) for n in by_rn.get(rn, ()))
            if hits:
                member["tx_permit_links"][permit["permit"]] = dict(as187_row=i, frs_rows=hits)


def texas_cards(sites, result, *, ranges=False):
    cards, threshold = result["sites"], result["threshold_st"]
    programs, permits = tx.read_csv(tx.FRS), tx.read_csv(tx.STATE)
    links, _ = tx.join(sites, programs, permits)
    report, balances = tx.reconstruct(sites, links)
    tx.compare_saved(report, balances, tx.read_csv(tx.texas.SOURCE))
    result["digest_sha256"].update({path.name: digest for path, digest in tx.DIGESTS.items()})
    result["texas"] = dict(measurement_date="2024-08-31", p02_release="2026-11-30",
                           extrapolation="8/12 of the 2023 annual rate")
    for key, card in cards.items():
        if card["state"] == "TX":
            for link in registries(result, key):
                texas_support(link, programs, permits)
    rows = {r["permit"]: (i, r) for i, r in enumerate(permits, 2)}
    amounts = {}
    for permit, (_, row) in rows.items():
        value = Fraction(row["rem_tons_st"])
        if value.denominator != 1 or value < 0:
            raise ValueError("expected whole nonnegative AS-187 short tons")
        amounts[permit] = int(value)
    disputes = {}
    for key in sorted(cards.keys() & links.keys()):
        card, link = cards[key], report["sites"][key]
        card.update(grade=link["grade"], excluded_for=link["excluded_for"], permits={})
        for permit in link["permits"]:
            index, row = rows[permit]
            frs_rows = [i for i, p in enumerate(programs, 2)
                        if p["facility_id"] == key and p["pgm_sys_acrnm"] == "TX-TCEQ ACR"
                        and p["pgm_sys_id"].strip()
                        and p["pgm_sys_id"].strip().upper() in row["rn"].upper().split("|")]
            card["permits"][permit] = dict(as187_row=index, frs_rows=frs_rows, type=row["type"],
                                           remaining_st=amounts[permit], counted=permit in link["counted"])
        if link["shared"]:
            cases = permit_cases(key, links, amounts, threshold)
            if cases:
                group = min(cases["attributed_bounds_st"])
                disputes[group] = cases
                card["permit_group"] = group
        if key in balances:
            state, federal = balances[key]
            card.update(observed_t=link["reported_cumulative_t"], extrapolated_t=link["extrapolated_t"],
                        comparison=compare(federal, (state, state), threshold, ranges=ranges))
    if disputes:
        result["texas"]["permit_groups"] = disputes
        result["texas"]["assumption"] = ("Fixed P02 type selection. Each shared permit goes to at most "
                                          "one candidate. Zero attributed tons do not imply zero capacity.")


def activity_member(record, counted):
    """Refer to restricted activity rows by number. Keep the reasons for exclusions visible."""
    if record["act_status"] not in ("Active", "Inactive", "Closing"):
        return dict(row=record["row"], excluded_for="status")
    if record["rem_cap"] is None:
        return dict(row=record["row"], excluded_for="missing_remainder")
    if record["cap_uom"] != "Cubic Yards":
        return dict(row=record["row"], excluded_for="unit")
    if record["row"] not in counted:
        raise ValueError("unaccounted disposal activity")
    return dict(row=record["row"], measured_on=ca.measurement_date(record["rem_cap_date"])[0])


def role_timing(role, dates):
    """The start alone can rule out a link at a measurement. It cannot prove control."""
    candidates = []
    for row in role["candidates"]:
        start = row["started_on"]
        timing = {day: ("unknown" if not start else "later_start" if start > day else "started_by")
                  for day in dates}
        candidates.append(dict(row, timing=timing))
    return dict(role, candidates=candidates)


def california_support(registry, activities):
    """Compare against the same active P02 candidates. Keep the restricted keys local."""
    for source in ("hh", "echo"):
        member = registry[source]
        key = member["frs_id"]
        evidence = dict(same=[], different=[], unknown=[])
        for row in activities:
            if row["act_status"] not in ("Active", "Inactive", "Closing"):
                continue
            other = row["frs_id"]
            status = "unknown" if not key or not other else "same" if key == other else "different"
            evidence[status].append(row["row"])
        member["swis_activity_rows"] = evidence


def registry_review(cards):
    """Flag changes in exact state support. Missing TX coverage cannot disprove a link."""
    review = {}
    for key, card in sorted(cards.items()):
        registry = card["registry"]
        hh, echo = registry["hh"], registry["echo"]
        if card["state"] == "TX":
            old, new = hh["tx_permit_links"], echo["tx_permit_links"]
            if old and new is None:
                review[key] = dict(reason="check_echo_permits", permits=sorted(old))
            elif new and old is None:
                review[key] = dict(reason="check_hh_permits", permits=sorted(new))
            elif old is not None and new is not None and old.keys() != new.keys():
                review[key] = dict(reason="different_permits", hh_only=sorted(old.keys() - new.keys()),
                                   echo_only=sorted(new.keys() - old.keys()))
        elif "swis_activity_rows" in hh:
            before = set(hh["swis_activity_rows"]["same"])
            after = set(echo["swis_activity_rows"]["same"])
            if before != after:
                review[key] = dict(reason="different_swis_support", hh_only=sorted(before - after),
                                   echo_only=sorted(after - before))
    return review


def california_cards(sites, result, swis, as_of, *, ranges=False):
    cards, threshold = result["sites"], result["threshold_st"]
    archive = verified(swis, ca.SWIS_SHA, 2 << 20)
    report, roles, links, records = ca.replay(sites, archive, owners=True, as_of=as_of)
    result["digest_sha256"].update(roles["digest_sha256"])
    result["known_from"] = max(result["known_from"], roles["known_from"])
    result["california"] = dict(activity_url=ca.URL, captured_at=report["swis_captured_at"],
                                role_sources=roles["role_sources"], tier=report["swis_tier"],
                                auf_st_per_cy=report["auf_st_per_cy"], extrapolation=report["extrapolation"])
    for key in sorted(cards.keys() & links.keys()):
        card, link, row = cards[key], links[key], report["sites"][key]
        counted = {a["row"] for a in link["cy"]}
        activities = [a for a in records if a["swis"] in link["swis"]]
        members = [activity_member(a, counted) for a in activities]
        for registry in registries(result, key):
            california_support(registry, activities)
        card.update(grade=row["grade"], excluded_for=row["excluded_for"], activities=members,
                    frs_conflict=row["frs_conflict"], measurement_dates=row["activity_dates"])
        if key in roles["sites"]:
            evidence = roles["sites"][key]
            card["roles"] = {role: role_timing(evidence[role], row["activity_dates"])
                             for role in ("owner", "operator")}
        if "screen_unavailable" in row:
            card["screen_unavailable"] = row["screen_unavailable"]
        if "conditional_airspace" in row:
            activity = link["cy"][0]
            _, when = ca.measurement_date(activity["rem_cap_date"])
            _, _, _, rem = ca.balance(key, sites[key], when)
            screen = compare(rem / tx.TONNES_PER_ST, ca.airspace_band(activity["rem_cap"]), threshold,
                             ranges=ranges)
            card.update(observed_t=row["observed_t"], extrapolated_t=row["extrapolated_t"],
                        comparison=screen, position=row["conditional_airspace"]["position"])


def compare_states(sites, result, swis, as_of, *, ranges=False):
    """Join on the full release so a hidden co-claimant still constrains a selected permit."""
    states = {card["state"] for card in result["sites"].values()}
    if "CA" in states:
        california_cards(sites, result, swis, as_of, ranges=ranges)
    if "TX" in states:
        texas_cards(sites, result, ranges=ranges)


def attach_registry_history(result, releases, as_of):
    """Keep later registry evidence separate from the frozen P02 match and amounts."""
    previous = result["sites"]
    received = frs.CAPTURED
    history = []
    for meta, rows in releases:
        stamp = meta["known_from"]
        if stamp <= received:
            raise Refusal(208, 3, "overlapping registry observations", "Supply distinct ECHO captures in order.")
        if as_of is None or stamp > as_of:
            raise Refusal(253, 5, "ECHO observation not yet available", f"Use --as-of {stamp} or later.")
        selected = {}
        changed = []
        for key, card in previous.items():
            row = rows[key]
            # The support checks annotate these two members. A repeated ZIP
            # shares the federal join but must keep separate local evidence.
            registry = dict(row, hh=row["hh"].copy(), echo=row["echo"].copy())
            selected[key] = dict(state=card["state"], registry=registry)
            if card["registry"]["echo"]["frs_id"] != row["echo"]["frs_id"]:
                changed.append(key)
        history.append(dict(meta, previous_known_from=received, sites=selected, changed_ids=sorted(changed)))
        previous, received = selected, stamp
    if history:
        result["registry_history"] = history
        result["known_from"] = max(result["known_from"], received)


def review_registries(result):
    """Flag a new lookup only when it was absent from the preceding observation."""
    previous = result["registry_review"] = registry_review(result["sites"])
    for release in result.get("registry_history", ()):
        review = registry_review(release["sites"])
        release.update(registry_review=review, newly_flagged=sorted(review.keys() - previous.keys()),
                       no_longer_flagged=sorted(previous.keys() - review.keys()))
        previous = review


def investigate(sites, keys, swis, as_of, threshold, echo=None, *, recover_registry=None, releases=()):
    latest = max(page["captured_at"] for site in sites.values() for page in site["pages"])
    if as_of is not None and as_of < latest:
        raise Refusal(253, 5, "incomplete federal evidence at this cut",
                      "Use the captured release at or after its availability date.")
    cards = {}
    for key in keys:
        site = sites[key]
        cards[key] = dict(name=site["facility_name"], state=site["state"], open_2023=site["is_open"] == "Y",
                          reported_parent=site["parent_company"], parent_source=site["parent_source"],
                          capacity_t=site["capacity_t"], pages=site["pages"], excluded_for=["unmatched"])
    result = dict(sites=cards, reporting_year=2023, known_from=latest, threshold_st=threshold,
                  digest_sha256={ca.EPA.name: ca.EPA_SHA}, current_control_claim=False,
                  export_authorized=False, decision_grade=False, capacity_disclosure_claim=False)
    if echo is not None or recover_registry is not None:
        if as_of is not None and as_of < frs.CAPTURED:
            raise Refusal(253, 5, "ECHO registry evidence was not yet available",
                          f"Use --as-of {frs.CAPTURED} or later, or omit the FRS comparison.")
        if recover_registry is None:
            national = frs.compare(sites, echo)
        else:
            receipt, body = recover_registry()
            national = frs.compare(sites, echo, downloaded=body)
            national["mirror"] = receipt
        links = national.pop("sites")
        result["digest_sha256"].update(national.pop("digest_sha256"))
        result["national_frs"] = national
        for key, card in cards.items():
            card["registry"] = links[key]
        attach_registry_history(result, releases, as_of)
    compare_states(sites, result, swis, as_of)
    if echo is not None or recover_registry is not None:
        result["known_from"] = max(result["known_from"], frs.CAPTURED)
        review_registries(result)
    result["as_of"] = as_of or result["known_from"]
    return result


def challenge(path, swis, *, ids, name, state, as_of, threshold, echo=None, frs_pages=None, observations=()):
    try:
        if observations:
            if as_of is None or (echo is None and frs_pages is None):
                raise ValueError("later ECHO observations need an explicit cut and baseline")
            registry_changes.checked_cuts(observations, (), as_of)
        registry = None
        if frs_pages is not None:
            registry = registry_reader(path.store, path.binary, as_of, path.pages, frs_pages)
        sites, receipt = filing_sites(path, include_parents=True)
        keys = select(sites, ids, name, state)
        releases = registry_changes.registry_releases(sites, observations) if observations else ()
        result = investigate(sites, keys, swis, as_of, threshold, echo,
                             recover_registry=registry, releases=releases)
        return with_filing_source(result, receipt)
    except Refusal as exc:
        if exc.code == 530:
            raise Refusal(530, 8, "unrecognized facility evidence", exc.remedy) from exc
        if frs_pages is not None and "--as-known-at" in exc.remedy:
            raise Refusal(exc.code, exc.status, str(exc), exc.remedy.replace("--as-known-at", "--as-of")) from exc
        raise
    except FileNotFoundError as exc:
        raise Refusal(253, 5, "missing facility evidence",
                      "Restore the P02 files and the required local EPA, ECHO and SWIS captures.") from exc
    except (ValueError, KeyError, ArithmeticError, OSError, csv.Error) as exc:
        raise Refusal(531, 8, "facility evidence failed reconciliation",
                      "Run the state source comparison and check the pinned releases.") from exc
