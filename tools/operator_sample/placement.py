"""Compare source-recorded ticket and placement amounts without flow claims.

Only already-projected observations and relationships enter this module. The
graph traversal counts each endpoint once, including isolated endpoints. A
reported numerical agreement does not establish physical boundary closure,
independent measurements, source completeness, or a conservation-grade balance.
"""

from __future__ import annotations

from collections import Counter, defaultdict
import hashlib
import heapq

from contract import ContractError


MAX_COMPONENTS = 1000
MAX_ROW_REFS = 128
PLACEMENT_ROLES = {"Waste", "Adc", "DailyCover"}
MEASUREMENT_KINDS = {"measured", "estimated", "allocated", "unmeasured"}


def _placement_observations(projections, exact_mass, issues):
    amounts = {}
    quality = dict.fromkeys(
        ("active", "measured", "estimated", "allocated", "unmeasured", "quarantined", "supporting"), 0)
    for dataset_id, projection in sorted(projections.items()):
        if projection.dataset.spec["kind"] != "placements":
            continue
        for identifier, row in sorted(projection.active.items()):
            if identifier not in projection.primary:
                quality["supporting"] += 1
                continue
            quality["active"] += 1
            kind = row.get("measurement_kind")
            if kind not in MEASUREMENT_KINDS:
                quality["quarantined"] += 1
                issues.add(row, "FWASTE-REF-254", "placement_measurement_kind",
                           "A placement needs an explicit supported measurement kind.",
                           "Map the source kind to measured, estimated, allocated or unmeasured.")
                continue
            if kind != "measured":
                quality[kind] += 1
                continue
            if (not all(row.get(field) for field in ("cell_id", "zone_id", "lift_id"))
                    or row.get("role") not in PLACEMENT_ROLES):
                quality["quarantined"] += 1
                issues.add(row, "FWASTE-REF-254", "placement_cohort",
                           "A measured placement needs cell, zone, lift and an explicit placement role.",
                           "Supply the source cohort and Waste, Adc or DailyCover role without inferring them from billing.")
                continue
            try:
                amount, = exact_mass(row, ("mass",))
            except ContractError as error:
                quality["quarantined"] += 1
                issues.add(row, error.code, error.reason, error.message, error.next_action)
                continue
            quality["measured"] += 1
            amounts[(dataset_id, identifier)] = amount
    assert sum(quality[key] for key in ("measured", "estimated", "allocated", "unmeasured", "quarantined")) == quality["active"]
    return amounts, quality


def _component_id(left_dataset, right_dataset, ticket_ids, placement_ids):
    # Length prefixes give an unambiguous encoding without constructing one
    # potentially very large JSON string or exposing native IDs in the report.
    digest = hashlib.sha256()
    for group in (
        ("fwaste-placement-component-v1", left_dataset, right_dataset),
        ("tickets", *sorted(ticket_ids)),
        ("placements", *sorted(placement_ids)),
    ):
        digest.update(len(group).to_bytes(8, "big"))
        for token in group:
            encoded = token.encode("utf-8")
            digest.update(len(encoded).to_bytes(8, "big"))
            digest.update(encoded)
    return "sha256:" + digest.hexdigest()


def _row_refs(projection, identifiers):
    rows = []
    for identifier in identifiers:
        value = projection.active[identifier].get("__row__", "")
        if value.isdigit():
            rows.append(int(value))
    return sorted(rows)[:MAX_ROW_REFS]


def _components(adjacency):
    """Traverse the observed bipartite graph once, retaining isolated vertices."""
    visited = set()
    for first in sorted(adjacency):
        if first in visited:
            continue
        visited.add(first)
        pending = [first]
        tickets = []
        placements = []
        while pending:
            side, identifier = pending.pop()
            (tickets if side == 0 else placements).append(identifier)
            for neighbour in adjacency[(side, identifier)]:
                if neighbour not in visited:
                    visited.add(neighbour)
                    pending.append(neighbour)
        yield tickets, placements


def _component_report(left_dataset, right_dataset, left, right, ticket_ids, placement_ids,
                      ticket_masses, placement_masses, ambiguous_left, ambiguous_right,
                      blocked_left, blocked_right):
    ticket_amounts = defaultdict(int)
    placement_amounts = defaultdict(int)
    blockers = set()
    missing_tickets = missing_placements = 0
    ticket_primary = placement_primary = 0
    if not placement_ids:
        blockers.add("unmatched_tickets")
    if not ticket_ids:
        blockers.add("unmatched_placements")
    for identifier in ticket_ids:
        row = left.active[identifier]
        if identifier in left.primary:
            ticket_primary += 1
        else:
            blockers.add("supporting_records")
        amount = ticket_masses.get((left_dataset, identifier))
        if identifier not in left.primary or amount is None:
            missing_tickets += 1
        else:
            ticket_amounts[row["mass_basis"]] += amount
        if row.get("movement") != "inbound":
            blockers.add("non_inbound_ticket")
        if row.get("scale_class") == "InMotion":
            blockers.add("in_motion_qualification_unresolved")
        if identifier in ambiguous_left:
            blockers.add("ambiguous_relationships")
        if identifier in blocked_left:
            blockers.add("invalid_relationship_evidence")
    for identifier in placement_ids:
        row = right.active[identifier]
        if identifier in right.primary:
            placement_primary += 1
        else:
            blockers.add("supporting_records")
        amount = placement_masses.get((right_dataset, identifier))
        if identifier not in right.primary or amount is None:
            missing_placements += 1
        else:
            placement_amounts[row["mass_basis"]] += amount
        if identifier in ambiguous_right:
            blockers.add("ambiguous_relationships")
        if identifier in blocked_right:
            blockers.add("invalid_relationship_evidence")
    if missing_tickets:
        blockers.add("missing_ticket_mass")
    if missing_placements:
        blockers.add("missing_placement_mass")
    bases = set(ticket_amounts) | set(placement_amounts)
    if len(bases) > 1:
        blockers.add("incompatible_mass_basis")
    basis = next(iter(bases)) if len(bases) == 1 else None
    # A known zero is retained. Absence or incompatible bases never become zero.
    ticket_total = ticket_amounts.get(basis) if basis is not None else None
    placement_total = placement_amounts.get(basis) if basis is not None else None
    difference = None
    if "ambiguous_relationships" in blockers:
        status = "AmbiguousRelationships"
    elif "incompatible_mass_basis" in blockers:
        status = "IncompatibleMassBasis"
    elif blockers:
        status = "IncompleteObservations"
    else:
        assert ticket_total is not None and placement_total is not None
        difference = ticket_total - placement_total
        status = "RecordedAmountsAgree" if difference == 0 else "RecordedAmountsDiffer"
    ticket_rows = _row_refs(left, ticket_ids)
    placement_rows = _row_refs(right, placement_ids)
    return {
        "component_id": _component_id(left_dataset, right_dataset, ticket_ids, placement_ids),
        "ticket_count": len(ticket_ids), "placement_count": len(placement_ids),
        "ticket_primary_count": ticket_primary, "placement_primary_count": placement_primary,
        "mass_basis": basis, "comparison_unit": "ug",
        "ticket_mass_ug": str(ticket_total) if ticket_total is not None else None,
        "placement_mass_ug": str(placement_total) if placement_total is not None else None,
        "ticket_mass_by_basis": {key: str(value) for key, value in sorted(ticket_amounts.items())},
        "placement_mass_by_basis": {key: str(value) for key, value in sorted(placement_amounts.items())},
        "missing_ticket_mass_count": missing_tickets,
        "missing_placement_mass_count": missing_placements,
        "observed_difference_ug": str(difference) if difference is not None else None,
        "difference_definition": "ticket_recorded_mass_minus_placement_recorded_mass",
        "status": status, "blockers": sorted(blockers),
        "ticket_rows": ticket_rows, "placement_rows": placement_rows,
        "row_refs_truncated": len(ticket_rows) < len(ticket_ids) or len(placement_rows) < len(placement_ids),
        "conservation_claim": False, "airspace_claim": False,
    }


def reconcile_placements(package, projections, relation_graphs, ticket_masses, exact_mass, issues):
    """Compare declared ticket/placement records; no implicit joins or allocations.

    The emitted component budget is global to this report. Counts and status
    histograms include all components even when their row detail is truncated.
    Placement qualification is computed once per source dataset, not per join.
    """
    placement_masses, quality = _placement_observations(projections, exact_mass, issues)
    reports = []
    unsupported = []
    remaining = MAX_COMPONENTS
    total_components = 0
    for join_id, state in sorted(relation_graphs.items()):
        declaration = state["declaration"]
        if declaration["kind"] != "ticket_placement":
            continue
        left_dataset, right_dataset = declaration["left_dataset"], declaration["right_dataset"]
        left, right = projections[left_dataset], projections[right_dataset]
        if left.dataset.spec["kind"] != "tickets" or right.dataset.spec["kind"] != "placements":
            unsupported.append({
                "join_id": join_id,
                "reason": "requires_ticket_to_placement_orientation",
            })
            continue
        observed = state["direct"] | state["attested"]
        inferred = state["inferred"] - observed
        ambiguous_left = {pair[0] for pair in inferred}
        ambiguous_right = {pair[1] for pair in inferred}
        blocked_left = state.get("blocked_left", set())
        blocked_right = state.get("blocked_right", set())
        adjacency = {(0, identifier): [] for identifier in left.active}
        adjacency.update({(1, identifier): [] for identifier in right.active})
        for ticket_id, placement_id in observed:
            ticket_vertex, placement_vertex = (0, ticket_id), (1, placement_id)
            # This module consumes admitted edges; invalid endpoints must have
            # been retained as blockers by the relationship analysis boundary.
            if ticket_vertex not in adjacency or placement_vertex not in adjacency:
                raise ValueError("relationship graph contains an unresolved endpoint")
            adjacency[ticket_vertex].append(placement_vertex)
            adjacency[placement_vertex].append(ticket_vertex)
        status_counts = Counter()
        retained = []
        component_count = 0
        for ticket_ids, placement_ids in _components(adjacency):
            component = _component_report(
                left_dataset, right_dataset, left, right, ticket_ids, placement_ids,
                ticket_masses, placement_masses, ambiguous_left, ambiguous_right,
                blocked_left, blocked_right,
            )
            status_counts[component["status"]] += 1
            component_count += 1
            if remaining:
                # Keep the smallest stable component identities in bounded
                # memory, independent of input ordering or hash-table order.
                entry = (-int(component["component_id"][7:], 16), component_count, component)
                if len(retained) < remaining:
                    heapq.heappush(retained, entry)
                elif entry[0] > retained[0][0]:
                    heapq.heapreplace(retained, entry)
        components = sorted((entry[2] for entry in retained), key=lambda row: row["component_id"])
        remaining -= len(components)
        total_components += component_count
        reports.append({
            "join_id": join_id, "left_dataset": left_dataset, "right_dataset": right_dataset,
            "component_count": component_count, "reported_component_count": len(components),
            "components_truncated": component_count > len(components),
            "status_counts": dict(sorted(status_counts.items())),
            "observed_pairs": len(observed), "inferred_pairs": len(inferred),
            "ticket_count": len(left.active), "placement_count": len(right.active),
            "unmatched_ticket_count": sum(not adjacency[(0, identifier)] for identifier in left.active),
            "unmatched_placement_count": sum(not adjacency[(1, identifier)] for identifier in right.active),
            "components": components, "conservation_claim": False, "airspace_claim": False,
        })
    emitted = MAX_COMPONENTS - remaining
    return {
        "status": "reported" if reports or unsupported else "not_requested",
        "joins": reports, "unsupported_joins": unsupported,
        "component_count": total_components, "reported_component_count": emitted,
        "components_truncated": total_components > emitted,
        "placement_quality": quality, "conservation_claim": False, "airspace_claim": False,
        "interpretation": (
            "Source-declared recorded amounts at the selected knowledge cut. Numerical agreement does not "
            "establish independent measurements, source completeness, a closed physical boundary or airspace."
        ),
    }
