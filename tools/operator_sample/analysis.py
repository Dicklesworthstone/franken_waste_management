"""Correction-aware, exact arithmetic analysis of an authorized sample.

This is an owner-side preflight report, not production admission or a GateRecord.
Amounts are aggregated at their native occurrence grain, never over join rows.
Only source knowledge visible at the requested cut can affect the projection.
"""

from __future__ import annotations

from collections import Counter, defaultdict
from dataclasses import dataclass
from fractions import Fraction
import re

from contract import ContractError, Dataset, HISTORY_FORMATS, Package, parse_time


MASS_UG = {"lb": 453_592_370, "kg": 1_000_000_000,
           "st": 907_184_740_000, "t": 1_000_000_000_000}
MASS_BASES = {"AsReceived", "Dry", "VolatileSolids", "Doc", "Carbon"}
PRICE_BASES = {"PostedSchedule", "PostedQuote", "Contracted", "Internal", "NetOfIntercompany"}
SCALE_CLASSES = {"CertifiedStatic", "InMotion", "Estimated", "VolumeDerived", "Unscaled"}
LINE_KINDS = {"base", "service", "volume", "surcharge", "tax", "credit", "refund", "other"}
I128_MAX = (1 << 127) - 1
DECIMAL = re.compile(r"[+-]?[0-9]+(?:\.[0-9]+)?\Z")
ROW_CATEGORIES = ("duplicate", "future", "quarantined", "superseded", "voided",
                  "out_of_scope", "supporting", "active")
NO_CLAIM_NAMES = (
    "execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
    "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
    "competition_law_clearance_claim", "billing_entitlement_determination",
)


def _number(value: str) -> Fraction:
    if not isinstance(value, str) or len(value) > 128 or not DECIMAL.fullmatch(value):
        raise ValueError("expected bounded decimal string")
    return Fraction(value)


def _decimal_text(value: Fraction) -> str:
    """Render an exact terminating decimal without a float or context rounding."""
    numerator, denominator = value.numerator, value.denominator
    twos = fives = 0
    while denominator % 2 == 0:
        denominator //= 2
        twos += 1
    while denominator % 5 == 0:
        denominator //= 5
        fives += 1
    if denominator != 1:
        raise ValueError("non-terminating decimal")
    places = max(twos, fives)
    scaled = abs(numerator) * 2 ** (places - twos) * 5 ** (places - fives)
    digits = str(scaled).zfill(places + 1)
    if places:
        digits = (digits[:-places] + "." + digits[-places:]).rstrip("0").rstrip(".")
    return ("-" if numerator < 0 else "") + digits


class Issues:
    """Bound diagnostics and omit source cell contents, including record identifiers."""

    def __init__(self) -> None:
        self.rows: list[dict] = []
        self.count = 0
        self.by_reason: Counter = Counter()

    def add(self, row: dict, code: str, reason: str, message: str,
            next_action: str = "Correct or supply the source evidence and rerun the sample inspector.") -> None:
        self.count += 1
        self.by_reason[reason] += 1
        if len(self.rows) < 1000:
            self.rows.append({
                "dataset_id": row.get("__dataset__", ""),
                "row": int(row["__row__"]) if row.get("__row__", "").isdigit() else None,
                "code": code, "reason": reason, "message": message,
                "next_action": next_action,
            })


@dataclass
class Projected:
    dataset: Dataset
    active: dict[str, dict]
    primary: set[str]
    summary: dict
    dispositions: list[str]


def _payload(row: dict) -> tuple:
    return tuple(sorted((key, value) for key, value in row.items() if not key.startswith("__")))


def _summary(dataset: Dataset) -> dict:
    return {
        "dataset_id": dataset.spec["dataset_id"], "kind": dataset.spec["kind"],
        "source_system": dataset.spec["source_system"], "sha256": dataset.sha256,
        "row_accounting": {"input": len(dataset.rows), **dict.fromkeys(ROW_CATEGORIES, 0)},
        "missing_known_at_rows": sum(not row.get("known_at") for row in dataset.rows),
    }


def _project(dataset: Dataset, manifest: dict, issues: Issues, *,
             link_history: bool = False) -> Projected:
    """Fold one visible revision chain per occurrence, preserving physical rows.

    Relationships have knowledge time but no fabricated event date. Their scope
    is determined by the selected endpoint populations after this history fold.
    """
    summary = _summary(dataset)
    counts = summary["row_accounting"]
    dispositions = [""] * len(dataset.rows)
    cut = parse_time(manifest["as_known_at"])
    start, end = parse_time(manifest["period_start"]), parse_time(manifest["period_end"])
    billing_window = (manifest.get("billing_invoice_window")
                      if manifest["format"] == "fwaste-operator-sample-v4"
                      and dataset.spec["kind"] == "invoices" else None)
    posting_start = parse_time(billing_window["posting_start"]) if billing_window else None
    posting_end = parse_time(billing_window["posting_end"]) if billing_window else None
    groups: dict[str, list[tuple[int, dict, object, object]]] = defaultdict(list)
    blocked: set[str] = set()
    for position, row in enumerate(dataset.rows):
        identifier = row.get("id", "")
        try:
            known = parse_time(row.get("known_at") or manifest["extracted_at"])
        except ContractError:
            dispositions[position] = "quarantined"
            blocked.add(identifier)
            issues.add(row, "FWASTE-REF-254", "invalid_known_at", "Source knowledge time is invalid.")
            continue
        # Do this before checking payloads: later evidence must not poison an older view.
        if known > cut:
            dispositions[position] = "future"
            continue
        try:
            event = None if link_history else parse_time(row.get("event_at", ""))
            if (not identifier or not row.get("revision") or row.get("status") not in {"active", "void"}
                    or (not link_history and (row.get("scope_role") or "primary") not in {"primary", "support"})
                    or (dataset.spec["kind"] == "clauses" and row.get("scope_role") != "support")):
                raise ValueError("invalid occurrence")
        except (ContractError, ValueError):
            dispositions[position] = "quarantined"
            blocked.add(identifier)
            issues.add(row, "FWASTE-REF-254", "invalid_occurrence", "Occurrence identity, event time, status or scope is invalid.")
            continue
        groups[identifier].append((position, row, known, event))
    active: dict[str, dict] = {}
    primary: set[str] = set()
    for identifier in sorted(groups):
        records = groups[identifier]
        revisions: dict[str, tuple[int, dict, object, object]] = {}
        distinct_rows = []
        seen = set()
        conflict = identifier in blocked
        for entry in records:
            position, row, _, _ = entry
            payload = _payload(row)
            if payload in seen:
                dispositions[position] = "duplicate"
                continue
            seen.add(payload)
            distinct_rows.append(entry)
            revision = row["revision"]
            if revision in revisions:
                conflict = True
            revisions[revision] = entry
        children: dict[str, list[str]] = defaultdict(list)
        roots = []
        for revision, (_, row, known, _) in revisions.items():
            parent = row.get("supersedes", "")
            if not parent:
                roots.append(revision)
            elif parent not in revisions or revisions[parent][2] > known:
                conflict = True
            else:
                children[parent].append(revision)
        if len(roots) != 1 or any(len(values) != 1 for values in children.values()):
            conflict = True
        walked = set()
        current = roots[0] if roots else None
        while current is not None and current not in walked:
            walked.add(current)
            descendants = children.get(current, [])
            current = descendants[0] if len(descendants) == 1 else None
        if len(walked) != len(revisions):
            conflict = True
        if conflict:
            for position, _, _, _ in distinct_rows:
                dispositions[position] = "quarantined"
            issues.add(distinct_rows[0][1], "FWASTE-REF-532", "conflicting_history",
                       "An occurrence has conflicting, incomplete or non-monotonic revision history.",
                       "Supply an unambiguous source revision chain; do not choose a last writer.")
            continue
        terminal = next(key for key in revisions if not children.get(key))
        for position, _, _, _ in revisions.values():
            dispositions[position] = "superseded"
        position, row, _, event = revisions[terminal]
        if row["status"] == "void":
            dispositions[position] = "voided"
        elif not link_history and row.get("scope_role") == "support":
            dispositions[position] = "supporting"
            active[identifier] = row
        elif not link_history and not start <= event < end:
            if billing_window and posting_start <= event < posting_end:
                # Retain the source occurrence for explicit billing joins while
                # keeping posting-month totals and source controls unchanged.
                dispositions[position] = "supporting"
                active[identifier] = row
            else:
                dispositions[position] = "out_of_scope"
        else:
            dispositions[position] = "active"
            active[identifier] = row
            primary.add(identifier)
    assert all(value in ROW_CATEGORIES for value in dispositions)
    counts.update(Counter(dispositions))
    assert sum(counts[key] for key in ROW_CATEGORIES) == counts["input"]
    return Projected(dataset, active, primary, summary, dispositions)


def _exact_mass(row: dict, fields: tuple[str, ...]) -> tuple[int, ...]:
    """Read source quantities in one explicit basis, without rounding."""
    if row.get("unit") not in MASS_UG or row.get("mass_basis") not in MASS_BASES:
        raise ContractError("FWASTE-REF-100", 3, "mass_basis",
                            "Mass unit and basis must be explicit and supported.")
    try:
        resolution = _number(row.get("resolution", ""))
        amounts = [_number(row.get(field, "")) for field in fields]
        factor = MASS_UG[row["unit"]]
        quanta = [resolution * factor] + [value * factor for value in amounts]
        if (resolution <= 0 or any(value < 0 for value in amounts)
                or any(value.denominator != 1 or value > I128_MAX for value in quanta)
                or any((value / resolution).denominator != 1 for value in amounts)):
            raise ValueError("invalid quantum")
    except (ValueError, ZeroDivisionError):
        raise ContractError("FWASTE-REF-126", 3, "mass_quantum",
                            "Mass must be exact in micrograms at the declared source resolution.") from None
    return tuple(int(value) for value in quanta[1:])


def _ticket_totals(projections: dict[str, Projected], issues: Issues):
    quality = dict.fromkeys(("active", "measured", "estimated", "unscaled", "quarantined"), 0)
    groups: dict[tuple, list[int]] = defaultdict(lambda: [0, 0, 0])
    native: dict[tuple, int] = defaultdict(int)
    incomplete: set[str] = set()
    observations: dict[tuple[str, str], int] = {}
    for dataset_id, projection in sorted(projections.items()):
        if projection.dataset.spec["kind"] != "tickets":
            continue
        for identifier in sorted(projection.primary):
            row = projection.active[identifier]
            quality["active"] += 1
            code, reason, message = "FWASTE-REF-254", "ticket_metadata", "Measured tickets need scale class, tare source and lane."
            scale = row.get("scale_class")
            if scale not in SCALE_CLASSES or not row.get("tare_source") or not row.get("lane_id"):
                pass
            elif scale in {"Estimated", "VolumeDerived"}:
                quality["estimated"] += 1
                incomplete.add(dataset_id)
                continue
            elif scale == "Unscaled":
                quality["unscaled"] += 1
                incomplete.add(dataset_id)
                continue
            elif scale == "InMotion" and not (
                re.fullmatch(r"[0-9]{1,7}", row.get("tolerance_ppm", ""))
                and 0 < int(row["tolerance_ppm"]) <= 1_000_000
            ):
                reason, message = "in_motion_tolerance", "In-motion measurements need a positive bounded tolerance in ppm."
            elif row.get("unit") not in MASS_UG or row.get("mass_basis") not in MASS_BASES:
                code, reason, message = "FWASTE-REF-100", "mass_basis", "Mass unit and basis must be explicit and supported."
            elif row.get("movement") not in {"inbound", "outbound", "internal"}:
                reason, message = "movement", "Ticket movement must be inbound, outbound or internal."
            else:
                try:
                    gross, tare, net = _exact_mass(row, ("gross", "tare", "net"))
                except ContractError as error:
                    code, reason, message = error.code, error.reason, error.message
                else:
                    residual = gross - tare - net
                    group = (row["mass_basis"], row["movement"])
                    totals = groups[group]
                    totals[0] += net
                    totals[1] += 1
                    totals[2] += residual
                    native[(dataset_id, *group)] += net
                    observations[(dataset_id, identifier)] = net
                    quality["measured"] += 1
                    if residual:
                        issues.add(row, "FWASTE-REF-146", "scale_residual",
                                   "Gross minus tare differs from reported net; the signed residual is retained.",
                                   "Reconcile the original scale values; do not force the residual to zero.")
                    continue
            quality["quarantined"] += 1
            incomplete.add(dataset_id)
            issues.add(row, code, reason, message)
    totals = [
        {"mass_basis": basis, "movement": movement, "mass_ug": str(values[0]),
         "tickets": values[1], "gross_minus_tare_minus_net_ug": str(values[2])}
        for (basis, movement), values in sorted(groups.items())
    ]
    return totals, quality, native, incomplete, observations


def _exact_invoice_amount(row: dict) -> int:
    """Qualify one signed native line and return exact i128 microcurrency."""
    amount = _number(row.get("amount", ""))
    micro = amount * 1_000_000
    if (not re.fullmatch(r"[A-Z]{3}", row.get("currency", ""))
            or row.get("price_basis") not in PRICE_BASES or row.get("line_kind") not in LINE_KINDS
            or micro.denominator != 1 or abs(micro) > I128_MAX
            or (row["line_kind"] in {"credit", "refund"} and amount > 0)):
        raise ValueError("invalid invoice")
    return int(micro)


def _invoice_totals(projections: dict[str, Projected], issues: Issues):
    quality = dict.fromkeys(("active", "admitted", "quarantined"), 0)
    groups: dict[tuple, list] = defaultdict(lambda: [Fraction(0), 0])
    native: dict[tuple, Fraction] = defaultdict(Fraction)
    incomplete: set[str] = set()
    observations: dict[tuple[str, str], int] = {}
    for dataset_id, projection in sorted(projections.items()):
        if projection.dataset.spec["kind"] != "invoices":
            continue
        for identifier in sorted(projection.primary):
            row = projection.active[identifier]
            quality["active"] += 1
            try:
                micro = _exact_invoice_amount(row)
                amount = Fraction(micro, 1_000_000)
            except ValueError:
                quality["quarantined"] += 1
                incomplete.add(dataset_id)
                issues.add(row, "FWASTE-REF-254", "invoice_amount",
                           "Invoice lines need signed exact amounts, currency, price basis and line kind; credits are nonpositive.")
                continue
            key = (row["currency"], row["price_basis"], row["line_kind"])
            groups[key][0] += amount
            groups[key][1] += 1
            native[(dataset_id, row["currency"], row["price_basis"])] += amount
            observations[(dataset_id, identifier)] = int(micro)
            quality["admitted"] += 1
    totals = [
        {"currency": currency, "price_basis": basis, "line_kind": kind,
         "amount": _decimal_text(values[0]), "lines": values[1]}
        for (currency, basis, kind), values in sorted(groups.items())
    ]
    return totals, quality, native, incomplete, observations


def _relationship_rows(dataset: Dataset, manifest: dict, issues: Issues, count_edge):
    """Return only current visible link observations for endpoint validation."""
    if manifest["format"] in HISTORY_FORMATS:
        projection = _project(dataset, manifest, issues, link_history=True)
        for row, disposition in zip(dataset.rows, projection.dispositions):
            if disposition == "future":
                count_edge(row, "future_edges")
            elif disposition == "quarantined":
                count_edge(row, "invalid_edges")
        # History admission and endpoint admission are distinct. Reclassify each
        # surviving terminal row below as an active edge or a quarantined edge.
        projection.summary["row_accounting"]["active"] = 0
        return list(projection.active.values()), projection.summary

    summary = _summary(dataset)
    counts = summary["row_accounting"]
    cut = parse_time(manifest["as_known_at"])
    groups: dict[str, list[dict]] = defaultdict(list)
    blocked = set()
    for row in dataset.rows:
        try:
            known = parse_time(row.get("known_at") or manifest["extracted_at"])
        except ContractError:
            counts["quarantined"] += 1
            blocked.add(row.get("id", ""))
            count_edge(row, "invalid_edges")
            issues.add(row, "FWASTE-REF-254", "link_known_at", "Link evidence has an invalid knowledge time.")
            continue
        if known > cut:
            counts["future"] += 1
            count_edge(row, "future_edges")
        elif not row.get("id"):
            counts["quarantined"] += 1
            count_edge(row, "invalid_edges")
            issues.add(row, "FWASTE-REF-254", "link_identity", "Link evidence needs an occurrence identifier.")
        else:
            groups[row["id"]].append(row)
    candidates = []
    for edge_id in sorted(groups):
        unique = {}
        for row in groups[edge_id]:
            key = _payload(row)
            if key in unique:
                counts["duplicate"] += 1
            else:
                unique[key] = row
        rows = list(unique.values())
        if len(rows) != 1 or edge_id in blocked:
            counts["quarantined"] += len(rows)
            for row in rows:
                count_edge(row, "invalid_edges")
            issues.add(rows[0], "FWASTE-REF-532", "conflicting_link", "A link occurrence has conflicting visible payloads.")
            continue
        candidates.append(rows[0])
    return candidates, summary


def _joins(package: Package, projections: dict[str, Projected], issues: Issues):
    declarations = package.manifest.get("joins", [])
    states = {}
    by_signature = {}
    by_endpoints: dict[tuple, list[str]] = defaultdict(list)
    for declaration in declarations:
        identifier = declaration["id"]
        states[identifier] = {
            "declaration": declaration, "direct": set(), "attested": set(), "inferred": set(),
            "observed_evidence": 0, "orphan_edges": 0, "invalid_edges": 0, "future_edges": 0,
            "blocked_left": set(), "blocked_right": set(),
        }
        endpoints = (declaration["left_dataset"], declaration["right_dataset"])
        by_signature[(*endpoints, declaration["kind"])] = identifier
        by_endpoints[endpoints].append(identifier)

    def related(row):
        endpoints = (row.get("left_dataset"), row.get("right_dataset"))
        exact = by_signature.get((*endpoints, row.get("relation_kind")))
        return [exact] if exact is not None else by_endpoints.get(endpoints, [])

    def count_edge(row, category):
        for identifier in related(row):
            states[identifier][category] += 1
            if category == "invalid_edges":
                for side in ("left", "right"):
                    endpoint = row.get(side + "_id")
                    if endpoint:
                        states[identifier]["blocked_" + side].add(endpoint)

    summaries = []
    for dataset_id, dataset in sorted(package.datasets.items()):
        if dataset.spec["kind"] != "links":
            continue
        candidates, summary = _relationship_rows(dataset, package.manifest, issues, count_edge)
        counts = summary["row_accounting"]
        for row in candidates:
            endpoints = (row.get("left_dataset"), row.get("right_dataset"))
            declaration_id = by_signature.get((*endpoints, row.get("relation_kind")))
            if declaration_id is None or row.get("method") not in {"direct", "attested", "inferred"}:
                counts["quarantined"] += 1
                count_edge(row, "invalid_edges")
                issues.add(row, "FWASTE-REF-254", "link_relation", "Link evidence must name a declared relationship and method.")
                continue
            state = states[declaration_id]
            left, right = projections[endpoints[0]], projections[endpoints[1]]
            pair = (row.get("left_id"), row.get("right_id"))
            if pair[0] not in left.active or pair[1] not in right.active:
                counts["quarantined"] += 1
                state["orphan_edges"] += 1
                state["blocked_left"].add(pair[0])
                state["blocked_right"].add(pair[1])
                issues.add(row, "FWASTE-REF-254", "orphan_link", "A link endpoint is absent from the selected visible population.")
                continue
            counts["active"] += 1
            state[row["method"]].add(pair)
            if row["method"] in {"direct", "attested"}:
                state["observed_evidence"] += 1
        assert sum(counts[key] for key in ROW_CATEGORIES) == counts["input"]
        summaries.append(summary)
    reports = []
    for identifier, state in sorted(states.items()):
        declaration = state["declaration"]
        direct = state["direct"]
        attested = state["attested"] - direct
        observed = direct | attested
        inferred = state["inferred"] - observed
        sides = {}
        for index, side in enumerate(("left", "right")):
            projection = projections[declaration[side + "_dataset"]]
            degrees = Counter(pair[index] for pair in observed)
            histogram = Counter(degrees[entity] for entity in projection.active)
            directly_matched = {pair[index] for pair in direct}
            matched = set(degrees)
            sides[side] = {
                "eligible": len(projection.active), "eligible_primary": len(projection.primary),
                "eligible_supporting": len(projection.active) - len(projection.primary),
                "matched": len(matched), "unmatched": len(projection.active) - len(matched),
                "direct_matched": len(directly_matched), "attested_only_matched": len(matched - directly_matched),
                "ambiguous": len({pair[index] for pair in inferred}),
                "degree_histogram": {str(degree): count for degree, count in sorted(histogram.items())},
            }
        reports.append({
            **declaration, "observed_pairs": len(observed), "direct_pairs": len(direct),
            "attested_pairs": len(attested), "inferred_pairs": len(inferred),
            "duplicate_evidence": state["observed_evidence"] - len(observed), **sides,
            **{key: state[key] for key in ("orphan_edges", "invalid_edges", "future_edges")},
        })
    return reports, summaries, states


def _controls(package: Package, projections: dict[str, Projected], mass_native: dict,
              invoice_native: dict, incomplete: set[str], issues: Issues):
    results = []
    for index, control in enumerate(package.manifest.get("controls", [])):
        dataset_id = control["dataset_id"]
        result = {"index": index, **control, "status": "unresolved"}
        try:
            expected = _number(control["amount"])
            if control["kind"] == "net_mass":
                expected *= MASS_UG[control["unit"]]
                actual = Fraction(mass_native.get((dataset_id, control["basis"], control["movement"]), 0))
                result["comparison_unit"] = "ug"
            else:
                actual = invoice_native.get((dataset_id, control["unit"], control["price_basis"]), Fraction(0))
                result["comparison_unit"] = control["unit"]
            result["expected"] = _decimal_text(expected)
            result["actual"] = _decimal_text(actual)
            result["residual"] = _decimal_text(actual - expected)
            broken = projections[dataset_id].summary["row_accounting"]["quarantined"] > 0
            result["status"] = "partial" if broken or dataset_id in incomplete else (
                "matched" if actual == expected else "mismatch")
        except (ValueError, KeyError):
            pass
        if result["status"] != "matched":
            issues.add({"__dataset__": dataset_id}, "FWASTE-REF-509", "control_reconciliation",
                       "A declared population control could not be fully reconciled.",
                       "Reconcile the declared period, knowledge cut, primary population, units and exclusions.")
        results.append(result)
    statuses = {result["status"] for result in results}
    status = "unverified" if not results else (
        "matched_declared_controls" if statuses == {"matched"} else "mismatch")
    return results, {"status": status, "independently_attested": False,
                     "scope": "Declared controls over active primary rows at the selected knowledge cut."}


def analyze_package(package: Package) -> dict:
    """Report selected populations and evidence; never infer allocations or authority."""
    issues = Issues()
    projections = {
        identifier: _project(dataset, package.manifest, issues)
        for identifier, dataset in sorted(package.datasets.items()) if dataset.spec["kind"] != "links"
    }
    ticket_totals, ticket_quality, mass_native, mass_incomplete, ticket_masses = _ticket_totals(projections, issues)
    invoice_totals, invoice_quality, invoice_native, invoice_incomplete, invoice_amounts = _invoice_totals(projections, issues)
    joins, link_summaries, relation_graphs = _joins(package, projections, issues)
    from placement import reconcile_placements

    placement_comparison = reconcile_placements(package, projections, relation_graphs,
                                                ticket_masses, _exact_mass, issues)
    from billing import analyze_billing

    billing_comparison = analyze_billing(package, projections, relation_graphs,
                                         invoice_amounts, _number, _decimal_text, issues,
                                         _exact_invoice_amount)
    controls, completeness = _controls(package, projections, mass_native, invoice_native,
                                       mass_incomplete | invoice_incomplete, issues)
    summaries = [projection.summary for projection in projections.values()] + link_summaries
    manifest = package.manifest
    return {
        "format": "fwaste-operator-sample-report-v1", "tool_version": "0.6.0",
        "sample_format": manifest["format"],
        **{key: manifest[key] for key in ("sample_id", "tenant_id", "provenance",
                                         "as_known_at", "period_start", "period_end")},
        "manifest_sha256": package.manifest_sha256,
        "authorization_sha256": package.authorization_sha256, "received_at": package.received_at,
        "report_scope": "tenant_only", "datasets": sorted(summaries, key=lambda value: value["dataset_id"]),
        "ticket_totals": ticket_totals, "ticket_quality": ticket_quality,
        "invoice_totals": invoice_totals, "invoice_quality": invoice_quality,
        "placement_comparison": placement_comparison,
        "billing_comparison": billing_comparison,
        "joins": joins, "controls": controls, "completeness": completeness,
        "issues": issues.rows, "issue_count": issues.count, "issues_truncated": issues.count > len(issues.rows),
        "issues_by_reason": dict(sorted(issues.by_reason.items())),
        "supportable": [
            {"decision": "relationship_feasibility", "status": "supported" if joins else "unsupported",
             "reason": "Coverage describes only declared populations and supplied relationship evidence."},
            {"decision": "ticket_accounting", "status": "conditional" if ticket_quality["measured"] else "unsupported",
             "reason": "Measured source net amounts and signed scale residuals; population completeness needs separate evidence."},
            {"decision": "invoice_accounting", "status": "conditional" if invoice_quality["admitted"] else "unsupported",
             "reason": "Signed invoice lines by currency and price basis; these are not collected cash."},
            {"decision": "ticket_placement_comparison",
             "status": "conditional" if placement_comparison["joins"] else "unsupported",
             "reason": "Distinct recorded amounts over declared relationship components; physical flow completeness and conservation are not established."},
            {"decision": "fixed_charge_billing_comparison",
             "status": "conditional" if any(billing_comparison["status_counts"][status] for status in (
                 "RecordedAmountsAgree", "CustomerOwesCandidate", "OperatorOwesCandidate", "Disputed")) else "unsupported",
             "reason": "Reviewed fixed clauses and actual service evidence can support bidirectional recorded-charge comparisons; disputes, missing evidence and ambiguous relationships remain explicit."},
            {"decision": "airspace_burn", "status": "unsupported",
             "reason": "No state-indexed density, placement reconciliation or survey evidence is admitted by this tool."},
            {"decision": "financial_lift", "status": "unsupported",
             "reason": "A sample and its relationships do not identify a causal effect."},
        ],
        "no_claims": dict.fromkeys(NO_CLAIM_NAMES, False),
        "field_checkpoint_met": False, "production_admission_performed": False,
        "financial_lift_claim": False, "per_account_mass_claim": False,
    }
