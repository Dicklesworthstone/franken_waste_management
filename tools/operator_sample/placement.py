"""Compare source-recorded amounts across all declared ticket/placement sources.

Only projected observations and relationships enter this module. The global
graph counts each namespaced endpoint once, including isolated endpoints from
declared populations. Agreement does not establish physical boundary closure,
independent measurements, source completeness, or a conservation-grade balance.
"""

from __future__ import annotations

from collections import Counter, defaultdict
import hashlib
import heapq

from contract import ContractError


FORMAT = "fwaste-operator-placement-comparison-v2"
MAX_COMPONENTS = 1000
MAX_ROW_REFS = 128
I128_MAX = (1 << 127) - 1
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


def _component_id(ticket_keys, placement_keys):
    # Each token and group is length-delimited. Dataset identity is part of
    # every endpoint, so equal native IDs from distinct sources stay distinct.
    digest = hashlib.sha256()

    def token(value):
        encoded = value.encode("utf-8")
        digest.update(len(encoded).to_bytes(8, "big"))
        digest.update(encoded)

    token("fwaste-placement-component-v2")
    for kind, keys in (("tickets", ticket_keys), ("placements", placement_keys)):
        token(kind)
        digest.update(len(keys).to_bytes(8, "big"))
        for dataset_id, identifier in sorted(keys):
            token(dataset_id)
            token(identifier)
    return "sha256:" + digest.hexdigest()


def _row_refs(projections, keys):
    def references():
        for dataset_id, identifier in keys:
            value = projections[dataset_id].active[identifier].get("__row__", "")
            if value.isdigit():
                yield dataset_id, int(value)

    selected = heapq.nsmallest(MAX_ROW_REFS, references())
    return [{"dataset_id": dataset_id, "row": row} for dataset_id, row in selected]


def _components(adjacency):
    """Traverse the global observed bipartite graph, including isolated vertices."""
    visited = set()
    for first in sorted(adjacency):
        if first in visited:
            continue
        visited.add(first)
        pending = [first]
        tickets = []
        placements = []
        while pending:
            side, dataset_id, identifier = pending.pop()
            (tickets if side == 0 else placements).append((dataset_id, identifier))
            for neighbour in adjacency[(side, dataset_id, identifier)]:
                if neighbour not in visited:
                    visited.add(neighbour)
                    pending.append(neighbour)
        yield tickets, placements


def _component_report(projections, ticket_keys, placement_keys, ticket_masses,
                      placement_masses, ambiguous, blocked):
    ticket_amounts = defaultdict(int)
    placement_amounts = defaultdict(int)
    blockers = set()
    missing_tickets = missing_placements = ticket_primary = placement_primary = 0
    if not ticket_keys:
        blockers.add("missing_ticket_records")
    if not placement_keys:
        blockers.add("missing_placement_records")
    for dataset_id, identifier in ticket_keys:
        key = (dataset_id, identifier)
        projection = projections[dataset_id]
        row = projection.active[identifier]
        if identifier in projection.primary:
            ticket_primary += 1
        else:
            blockers.add("supporting_records")
        amount = ticket_masses.get(key)
        if identifier not in projection.primary or amount is None:
            missing_tickets += 1
        else:
            ticket_amounts[row["mass_basis"]] += amount
        if row.get("movement") != "inbound":
            blockers.add("non_inbound_ticket")
        if row.get("scale_class") == "InMotion":
            blockers.add("in_motion_qualification_unresolved")
        if key in ambiguous:
            blockers.add("ambiguous_relationships")
        if key in blocked:
            blockers.add("invalid_relationship_evidence")
    for dataset_id, identifier in placement_keys:
        key = (dataset_id, identifier)
        projection = projections[dataset_id]
        row = projection.active[identifier]
        if identifier in projection.primary:
            placement_primary += 1
        else:
            blockers.add("supporting_records")
        amount = placement_masses.get(key)
        if identifier not in projection.primary or amount is None:
            missing_placements += 1
        else:
            placement_amounts[row["mass_basis"]] += amount
        if key in ambiguous:
            blockers.add("ambiguous_relationships")
        if key in blocked:
            blockers.add("invalid_relationship_evidence")
    if missing_tickets:
        blockers.add("missing_ticket_mass")
    if missing_placements:
        blockers.add("missing_placement_mass")

    # Individual source amounts have already passed the exact-mass boundary.
    # A component sum needs its own check; valid rows can exceed i128 together.
    for amounts, reason in ((ticket_amounts, "ticket_total_out_of_range"),
                            (placement_amounts, "placement_total_out_of_range")):
        for basis, amount in amounts.items():
            if not 0 <= amount <= I128_MAX:
                amounts[basis] = None
                blockers.add(reason)
    bases = set(ticket_amounts) | set(placement_amounts)
    if len(bases) > 1:
        blockers.add("incompatible_mass_basis")
    basis = next(iter(bases)) if len(bases) == 1 else None
    # A known zero is retained. Absence, incompatible bases and overflow never
    # become zero, and known partial totals cannot authorize a comparison.
    ticket_total = ticket_amounts.get(basis) if basis is not None else None
    placement_total = placement_amounts.get(basis) if basis is not None else None
    difference = None
    if not blockers:
        assert ticket_total is not None and placement_total is not None
        candidate = ticket_total - placement_total
        if abs(candidate) > I128_MAX:
            blockers.add("difference_out_of_range")
        else:
            difference = candidate
    if "ambiguous_relationships" in blockers:
        status = "AmbiguousRelationships"
    elif "incompatible_mass_basis" in blockers:
        status = "IncompatibleMassBasis"
    elif blockers:
        status = "IncompleteObservations"
    else:
        status = "RecordedAmountsAgree" if difference == 0 else "RecordedAmountsDiffer"
    ticket_rows = _row_refs(projections, ticket_keys)
    placement_rows = _row_refs(projections, placement_keys)
    return {
        "component_id": _component_id(ticket_keys, placement_keys),
        "ticket_datasets": sorted({key[0] for key in ticket_keys}),
        "placement_datasets": sorted({key[0] for key in placement_keys}),
        "ticket_count": len(ticket_keys), "placement_count": len(placement_keys),
        "ticket_primary_count": ticket_primary, "placement_primary_count": placement_primary,
        "mass_basis": basis, "comparison_unit": "ug",
        "ticket_mass_ug": str(ticket_total) if ticket_total is not None else None,
        "placement_mass_ug": str(placement_total) if placement_total is not None else None,
        "ticket_mass_by_basis": {key: str(value) if value is not None else None
                                for key, value in sorted(ticket_amounts.items())},
        "placement_mass_by_basis": {key: str(value) if value is not None else None
                                   for key, value in sorted(placement_amounts.items())},
        "missing_ticket_mass_count": missing_tickets,
        "missing_placement_mass_count": missing_placements,
        "observed_difference_ug": str(difference) if difference is not None else None,
        "difference_definition": "ticket_recorded_mass_minus_placement_recorded_mass",
        "status": status, "blockers": sorted(blockers),
        "ticket_rows": ticket_rows, "placement_rows": placement_rows,
        "row_refs_truncated": len(ticket_rows) < len(ticket_keys) or len(placement_rows) < len(placement_keys),
        "conservation_claim": False, "airspace_claim": False,
    }


def reconcile_placements(package, projections, relation_graphs, ticket_masses, exact_mass, issues):
    """Count each native endpoint once across all valid declared source pairs.

    Per-join reports retain topology only. Numeric comparisons and their status
    counts belong to one global graph, so another declaration cannot reuse a
    ticket or placement amount. Future evidence has already been filtered out.
    """
    placement_masses, quality = _placement_observations(projections, exact_mass, issues)
    reports = []
    unsupported = []
    observed = set()
    inferred = set()
    blocked = set()
    populations = set()

    def block_endpoint(dataset_id, identifier):
        if projections[dataset_id].dataset.spec["kind"] in {"tickets", "placements"}:
            blocked.add((dataset_id, identifier))

    for join_id, state in sorted(relation_graphs.items()):
        declaration = state["declaration"]
        if declaration["kind"] != "ticket_placement":
            continue
        left_dataset, right_dataset = declaration["left_dataset"], declaration["right_dataset"]
        left, right = projections[left_dataset], projections[right_dataset]
        local_observed = state["direct"] | state["attested"]
        local_inferred = state["inferred"] - local_observed
        for identifier in state.get("blocked_left", ()):
            block_endpoint(left_dataset, identifier)
        for identifier in state.get("blocked_right", ()):
            block_endpoint(right_dataset, identifier)
        if left.dataset.spec["kind"] != "tickets" or right.dataset.spec["kind"] != "placements":
            unsupported.append({
                "join_id": join_id,
                "reason": "requires_ticket_to_placement_orientation",
            })
            # A malformed orientation must not leave the same native endpoint
            # numerically usable through a different, correctly shaped join.
            for left_id, right_id in local_observed | local_inferred:
                block_endpoint(left_dataset, left_id)
                block_endpoint(right_dataset, right_id)
            continue
        populations.update((left_dataset, right_dataset))
        observed.update(((left_dataset, left_id), (right_dataset, right_id))
                        for left_id, right_id in local_observed)
        inferred.update(((left_dataset, left_id), (right_dataset, right_id))
                        for left_id, right_id in local_inferred)
        matched_tickets = {pair[0] for pair in local_observed}
        matched_placements = {pair[1] for pair in local_observed}
        reports.append({
            "join_id": join_id, "left_dataset": left_dataset, "right_dataset": right_dataset,
            "observed_pairs": len(local_observed), "inferred_pairs": len(local_inferred),
            "ticket_count": len(left.active), "placement_count": len(right.active),
            "unmatched_ticket_count": len(left.active) - len(matched_tickets),
            "unmatched_placement_count": len(right.active) - len(matched_placements),
            "conservation_claim": False, "airspace_claim": False,
        })

    # An observed copy resolves the same inferred pair even if declarations
    # repeat it. Distinct sources with equal native IDs are still distinct pairs.
    inferred.difference_update(observed)
    ambiguous = {key for pair in inferred for key in pair}
    adjacency = {}
    for dataset_id in sorted(populations):
        projection = projections[dataset_id]
        side = 0 if projection.dataset.spec["kind"] == "tickets" else 1
        adjacency.update(((side, dataset_id, identifier), []) for identifier in projection.active)
    for (ticket_dataset, ticket_id), (placement_dataset, placement_id) in observed:
        ticket_vertex = (0, ticket_dataset, ticket_id)
        placement_vertex = (1, placement_dataset, placement_id)
        if ticket_vertex not in adjacency or placement_vertex not in adjacency:
            raise ValueError("relationship graph contains an unresolved endpoint")
        adjacency[ticket_vertex].append(placement_vertex)
        adjacency[placement_vertex].append(ticket_vertex)

    retained = []
    status_counts = Counter()
    component_count = 0
    for ticket_keys, placement_keys in _components(adjacency):
        component = _component_report(projections, ticket_keys, placement_keys, ticket_masses,
                                      placement_masses, ambiguous, blocked)
        component_count += 1
        status_counts[component["status"]] += 1
        entry = (-int(component["component_id"][7:], 16), component_count, component)
        if len(retained) < MAX_COMPONENTS:
            heapq.heappush(retained, entry)
        elif entry[0] > retained[0][0]:
            heapq.heapreplace(retained, entry)
    components = sorted((entry[2] for entry in retained), key=lambda row: row["component_id"])
    ticket_count = unmatched_tickets = unmatched_placements = 0
    for key, neighbours in adjacency.items():
        if key[0] == 0:
            ticket_count += 1
            unmatched_tickets += not neighbours
        else:
            unmatched_placements += not neighbours
    return {
        "format": FORMAT,
        "status": "reported" if reports or unsupported else "not_requested",
        "joins": reports, "unsupported_joins": unsupported,
        "components": components, "component_count": component_count,
        "reported_component_count": len(components),
        "components_truncated": component_count > len(components),
        "status_counts": dict(sorted(status_counts.items())),
        "observed_pairs": len(observed), "inferred_pairs": len(inferred),
        "ticket_count": ticket_count, "placement_count": len(adjacency) - ticket_count,
        "unmatched_ticket_count": unmatched_tickets,
        "unmatched_placement_count": unmatched_placements,
        "placement_quality": quality, "conservation_claim": False, "airspace_claim": False,
        "interpretation": (
            "Source-declared recorded amounts across all declared ticket/placement populations at the selected "
            "knowledge cut. Numerical agreement does not establish independent measurements, source completeness, "
            "a closed physical boundary or airspace."
        ),
    }
