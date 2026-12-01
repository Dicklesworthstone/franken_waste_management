"""Screen fixed service charges against recorded invoice lines.

This consumes already-projected source observations. It evaluates only explicit
observed clause assignments, counts each native observation once, and preserves
missing evidence as unknown. A discrepancy is a candidate for review, not a
determination of entitlement, collected cash, or economic lift.
"""

from __future__ import annotations

from collections import Counter, defaultdict
from fractions import Fraction
import hashlib
import heapq
from itertools import product
import re

from contract import ContractError, parse_time


MAX_CASES = 1000
MAX_ROW_REFS = 128
MICRO = 1_000_000
I128_MAX = (1 << 127) - 1
SERVICE_UNITS = {"Lift", "Pull", "LooseCy", "ContainerDay"}
CHARGE_KINDS = {"base", "service", "volume", "surcharge", "tax", "other"}
CASE_STATUSES = (
    "RecordedAmountsAgree", "CustomerOwesCandidate", "OperatorOwesCandidate",
    "Disputed", "IncompleteEvidence", "AmbiguousRelationships", "UnsupportedClause",
)
NO_CLAIMS = {
    "billing_entitlement_determination": False,
    "collected_cash_claim": False,
    "financial_lift_claim": False,
}


def _identity(key):
    digest = hashlib.sha256()
    for value in ("fwaste-fixed-charge-case-v1", *key):
        encoded = value.encode("utf-8")
        digest.update(len(encoded).to_bytes(8, "big"))
        digest.update(encoded)
    return "sha256:" + digest.hexdigest()


def _row_number(row):
    value = row.get("__row__", "")
    return int(value) if value.isdigit() else None


def _row_refs(keys, rows):
    references = ((key[0], _row_number(rows[key])) for key in keys)
    selected = heapq.nsmallest(MAX_ROW_REFS, references, key=lambda item: (item[0], item[1] or 0))
    return [{"dataset_id": dataset, "row": row} for dataset, row in selected]


def _issue(issues, row, reason, message, code="FWASTE-REF-144"):
    issues.add(row, code, reason, message,
               "Supply the reviewed clause and its actual service and invoice evidence, then rerun the inspector.")


def _scope_token(value):
    return value if isinstance(value, str) and value.strip() else None


def _posting_window(package):
    declaration = package.manifest.get("billing_invoice_window")
    if package.manifest["format"] != "fwaste-operator-sample-v4" or declaration is None:
        return None
    return parse_time(declaration["posting_start"]), parse_time(declaration["posting_end"])


def _posting_instant(row):
    try:
        return parse_time(row.get("event_at", ""))
    except ContractError:
        return None


def _inside_posting_window(row, window, cut):
    event = _posting_instant(row)
    return event is not None and window[0] <= event < window[1] and event <= cut


def _unassigned_scopes(package, projections, source_rows, clause_rows, graph, window):
    """Index omissions without turning account resemblance into an assignment.

    Missing scope labels are wildcards only for this negative completeness
    check. They can withhold a comparison; they can never supply a quantity.
    """
    services = set()
    invoices = set()
    period_start = parse_time(package.manifest["period_start"])
    period_end = parse_time(package.manifest["period_end"])
    cut = parse_time(package.manifest["as_known_at"])

    def assigned_to_compatible_scope(key, row, kind):
        assignments = graph["by_source"].get(key, ())
        if (len(assignments) != 1 or key in graph["blocked_sources"]
                or key in graph["ambiguous_sources"]):
            return False
        clause = clause_rows[next(iter(assignments))]
        fields = ("account_id", "agreement_id")
        fields += (("service_kind", "service_unit") if kind == "stops" else ("currency", "price_basis"))
        if any(not _scope_token(row.get(field)) or row.get(field) != clause.get(field) for field in fields):
            return False
        try:
            if kind == "stops":
                if row.get("service_unit") not in SERVICE_UNITS:
                    return False
                return (parse_time(clause["event_at"]) <= parse_time(row["event_at"])
                        < parse_time(clause.get("effective_to", "")))
            if window is not None and not _inside_posting_window(row, window, cut):
                return False
            return (row.get("line_kind") in {clause.get("line_kind"), "credit", "refund"}
                    and parse_time(row.get("service_start", "")) == period_start
                    and parse_time(row.get("service_end", "")) == period_end)
        except ContractError:
            return False

    def index_row(kind, row):
        account = _scope_token(row.get("account_id"))
        agreement = _scope_token(row.get("agreement_id"))
        if kind == "stops":
            if row.get("planned_or_actual") == "planned":
                return
            unit = row.get("service_unit")
            services.add((account, agreement, _scope_token(row.get("service_kind")),
                          unit if unit in SERVICE_UNITS else None))
        else:
            try:
                start = parse_time(row.get("service_start", ""))
                end = parse_time(row.get("service_end", ""))
                # A well-formed, disjoint period is affirmative evidence that
                # this unmatched line is outside the selected service month.
                if start < end and (end <= period_start or start >= period_end):
                    return
            except ContractError:
                pass
            kind = _scope_token(row.get("line_kind"))
            if kind not in CHARGE_KINDS:
                kind = None
            invoices.add((account, agreement, kind))

    for key, row in source_rows.items():
        projection = projections[key[0]]
        kind = projection.dataset.spec["kind"]
        eligible_for_omission = key[1] in projection.primary
        if kind == "invoices" and window is not None:
            # A source-marked support row may be an overlapping reference copy.
            # Its exclusion is distinct from a primary late posting retained
            # with a supporting projection disposition.
            if row.get("scope_role") == "support":
                continue
            # Even a known same-cohort line outside the chosen posting window
            # can invalidate a candidate; it cannot be silently discarded.
            event = _posting_instant(row)
            eligible_for_omission = event is None or event <= cut
        if eligible_for_omission and not assigned_to_compatible_scope(key, row, kind):
            index_row(kind, row)
    # Conflicted or malformed visible histories must not disappear from the
    # completeness boundary merely because they supplied no active occurrence.
    # The projector has already excluded future revisions before quarantine.
    for projection in projections.values():
        kind = projection.dataset.spec["kind"]
        if kind not in {"stops", "invoices"}:
            continue
        for row, disposition in zip(projection.dataset.rows, projection.dispositions):
            if kind == "invoices" and window is not None:
                if disposition not in {"quarantined", "out_of_scope"}:
                    continue
                if row.get("scope_role") == "support":
                    continue
                event = _posting_instant(row)
                if event is None or event <= cut:
                    index_row(kind, row)
                continue
            if disposition != "quarantined" or row.get("scope_role") == "support":
                continue
            try:
                event = parse_time(row.get("event_at", ""))
                if not period_start <= event < period_end:
                    continue
            except ContractError:
                pass
            index_row(kind, row)
    return services, invoices


def _scope_has_omission(index, labels):
    # Four scope axes at most: bounded work per clause, not a row/clauses join.
    return any(candidate in index for candidate in product(*((value, None) for value in labels)))


def _relations(projections, relation_graphs, clause_rows, source_rows, issues):
    """Combine declarations before assessing duplicates or ambiguous assignment."""
    observed = set()
    inferred = set()
    blocked_sources = set()
    blocked_clauses = set()
    declaration_count = invalid_declarations = 0
    evidence_count = 0

    def block_endpoint(dataset_id, identifier):
        key = (dataset_id, identifier)
        kind = projections[dataset_id].dataset.spec["kind"]
        if kind == "clauses":
            blocked_clauses.add(key)
        elif kind in {"stops", "invoices"}:
            blocked_sources.add(key)

    for state in relation_graphs.values():
        declaration = state["declaration"]
        relation = declaration["kind"]
        if relation not in {"service_clause", "invoice_clause"}:
            continue
        declaration_count += 1
        left_id, right_id = declaration["left_dataset"], declaration["right_dataset"]
        left, right = projections[left_id], projections[right_id]
        expected_kind = "stops" if relation == "service_clause" else "invoices"
        pairs = state["direct"] | state["attested"]
        valid_declaration = (left.dataset.spec["kind"] == expected_kind
                             and right.dataset.spec["kind"] == "clauses")
        if not valid_declaration:
            invalid_declarations += 1
            for left_native, right_native in pairs | state["inferred"]:
                block_endpoint(left_id, left_native)
                block_endpoint(right_id, right_native)
            _issue(issues, {"__dataset__": right_id}, "billing_relationship_kind",
                   "A billing relation must connect actual-service or invoice records to clauses.",
                   "FWASTE-REF-254")
        else:
            evidence_count += state.get("observed_evidence", len(pairs))
            observed.update(((left_id, left_native), (right_id, right_native))
                            for left_native, right_native in pairs)
            inferred.update(((left_id, left_native), (right_id, right_native))
                            for left_native, right_native in state["inferred"])
        for value in state.get("blocked_left", ()):
            block_endpoint(left_id, value)
        for value in state.get("blocked_right", ()):
            block_endpoint(right_id, value)

    by_clause = defaultdict(set)
    by_source = defaultdict(set)
    for source, clause in observed:
        if source in source_rows and clause in clause_rows:
            by_clause[clause].add(source)
            by_source[source].add(clause)
        else:
            blocked_sources.add(source)
            blocked_clauses.add(clause)

    # An inferred copy of an observed association is not a new candidate. Do
    # this globally so repeating a declaration cannot create false ambiguity.
    unresolved = inferred - observed
    ambiguous_sources = {source for source, _ in unresolved}
    ambiguous_clauses = {clause for _, clause in unresolved}
    multiply_assigned = {source for source, clauses in by_source.items() if len(clauses) > 1}
    ambiguous_sources.update(multiply_assigned)
    for source in ambiguous_sources:
        ambiguous_clauses.update(by_source.get(source, ()))
    for source in blocked_sources:
        blocked_clauses.update(by_source.get(source, ()))
    return {
        "by_clause": by_clause, "by_source": by_source,
        "ambiguous_sources": ambiguous_sources, "ambiguous_clauses": ambiguous_clauses,
        "blocked_sources": blocked_sources, "blocked_clauses": blocked_clauses,
        "multiply_assigned": multiply_assigned,
        "summary": {
            "declarations": declaration_count, "invalid_declarations": invalid_declarations,
            "observed_pairs": len(observed), "inferred_pairs": len(unresolved),
            "duplicate_evidence": max(0, evidence_count - len(observed)),
            "multiply_assigned_observations": len(multiply_assigned),
        },
    }


def _clause(row, number, issues):
    blockers = set()
    unsupported = False
    if row.get("clause_kind") != "fixed_unit":
        unsupported = True
        blockers.add("unsupported_clause_kind")
    if row.get("service_unit") not in SERVICE_UNITS:
        unsupported = True
        blockers.add("unsupported_service_unit")
    if row.get("scope_role") != "support":
        blockers.add("clause_reference_scope")
    if not all(_scope_token(row.get(field)) for field in ("account_id", "agreement_id", "rule_edition", "service_kind")):
        blockers.add("missing_clause_evidence")
    if not re.fullmatch(r"[A-Z]{3}", row.get("currency", "")):
        blockers.add("invalid_clause_currency")
    if row.get("price_basis") != "Contracted":
        blockers.add("unsupported_price_basis")
    if row.get("line_kind") not in CHARGE_KINDS:
        blockers.add("unsupported_charge_kind")
    if row.get("dispute_state") not in {"undisputed", "disputed"}:
        blockers.add("invalid_dispute_state")
    rate = start = end = None
    try:
        rate = number(row.get("rate", ""))
        if rate < 0:
            raise ValueError("negative rate")
    except ValueError:
        blockers.add("invalid_fixed_rate")
    try:
        start, end = parse_time(row.get("event_at", "")), parse_time(row.get("effective_to", ""))
        if end <= start:
            raise ValueError("empty effective interval")
    except (ValueError, ContractError):
        blockers.add("invalid_clause_interval")
    for reason in sorted(blockers):
        _issue(issues, row, reason,
               "The fixed charge needs supported terms, a nonnegative rate, effective dates and reviewed source evidence.")
    return {"rate": rate, "start": start, "end": end, "blockers": blockers,
            "unsupported": unsupported, "valid": not blockers}


def _service_amount(key, row, clause, terms, package, projections, graph, number, issues):
    blockers = set()
    if key[1] not in projections[key[0]].primary:
        blockers.add("supporting_service")
    if key in graph["multiply_assigned"]:
        blockers.add("multiple_clause_assignments")
    if row.get("planned_or_actual") != "actual":
        blockers.add("service_not_actual")
    if _scope_token(row.get("exception_kind")):
        blockers.add("service_exception_unresolved")
    for field in ("account_id", "agreement_id", "service_kind", "service_unit"):
        if not row.get(field) or row.get(field) != clause.get(field):
            blockers.add("service_" + field + "_mismatch")
    quantity = None
    try:
        quantity = number(row.get("service_quantity", ""))
        if quantity < 0 or (clause.get("service_unit") != "LooseCy" and quantity.denominator != 1):
            raise ValueError("invalid service quantity")
    except ValueError:
        blockers.add("invalid_service_quantity")
    if terms["valid"]:
        try:
            event = parse_time(row.get("event_at", ""))
            if event > parse_time(package.manifest["as_known_at"]):
                blockers.add("service_after_knowledge_cut")
            if not terms["start"] <= event < terms["end"]:
                blockers.add("service_outside_clause_interval")
        except ContractError:
            blockers.add("invalid_service_time")
    amount = None
    if not blockers and terms["valid"]:
        calculated = terms["rate"] * quantity * MICRO
        if calculated.denominator != 1 or calculated > I128_MAX:
            blockers.add("nonrepresentable_expected_amount")
        else:
            amount = calculated.numerator
    for reason in sorted(blockers):
        _issue(issues, row, reason,
               "A charge needs one actual primary service with matching clause terms and an exactly representable quantity.")
    return amount, blockers


def _invoice_amount(key, row, clause, package, projections, graph, invoice_amounts,
                    issues, window, invoice_amount):
    blockers = set()
    primary = key[1] in projections[key[0]].primary
    source_primary = row.get("scope_role") in {None, "", "primary"}
    if not source_primary or (window is None and not primary):
        blockers.add("supporting_invoice")
    if window is not None:
        event = _posting_instant(row)
        if event is None:
            blockers.add("invalid_invoice_posting_time")
        else:
            if not window[0] <= event < window[1]:
                blockers.add("invoice_outside_posting_window")
            if event > parse_time(package.manifest["as_known_at"]):
                blockers.add("invoice_after_knowledge_cut")
    if key in graph["multiply_assigned"]:
        blockers.add("multiple_clause_assignments")
    amount = invoice_amounts.get(key)
    if source_primary and not primary and window is not None and _inside_posting_window(
            row, window, parse_time(package.manifest["as_known_at"])):
        try:
            amount = invoice_amount(row)
        except ValueError:
            amount = None
    if amount is None:
        blockers.add("invalid_invoice_amount")
    for field in ("account_id", "agreement_id", "currency", "price_basis"):
        if not row.get(field) or row.get(field) != clause.get(field):
            blockers.add("invoice_" + field + "_mismatch")
    if row.get("line_kind") not in {clause.get("line_kind"), "credit", "refund"}:
        blockers.add("invoice_line_kind_mismatch")
    try:
        if (parse_time(row.get("service_start", "")) != parse_time(package.manifest["period_start"])
                or parse_time(row.get("service_end", "")) != parse_time(package.manifest["period_end"])):
            blockers.add("invoice_service_period_mismatch")
    except ContractError:
        blockers.add("invalid_invoice_service_period")
    for reason in sorted(blockers):
        _issue(issues, row, reason,
               "An invoice comparison needs an eligible signed line for the same account, agreement, clause and service period.")
    return (amount if not blockers else None), blockers


def _case(key, row, linked, package, projections, source_rows, graph,
          invoice_amounts, number, decimal_text, issues, unassigned, window, invoice_amount):
    terms = _clause(row, number, issues)
    blockers = set(terms["blockers"])
    if parse_time(package.manifest["period_end"]) > parse_time(package.manifest["as_known_at"]):
        blockers.add("billing_period_not_closed")
    service_keys = {value for value in linked if projections[value[0]].dataset.spec["kind"] == "stops"}
    invoice_keys = linked - service_keys
    native_invoice_keys = {value for value in invoice_keys if value[1] in projections[value[0]].primary}
    period_end = parse_time(package.manifest["period_end"])
    late_invoice_keys = {value for value in invoice_keys
                         if (event := _posting_instant(source_rows[value])) is not None and event >= period_end}
    if not service_keys:
        blockers.add("missing_service_evidence")
    if not invoice_keys:
        blockers.add("missing_invoice_evidence")
    if key in graph["ambiguous_clauses"]:
        blockers.add("ambiguous_relationships")
    if key in graph["blocked_clauses"]:
        blockers.add("invalid_relationship_evidence")
    if _scope_has_omission(unassigned[0], tuple(_scope_token(row.get(field)) for field in
                                              ("account_id", "agreement_id", "service_kind", "service_unit"))):
        blockers.add("unassigned_service_evidence")
    if _scope_has_omission(unassigned[1], tuple(_scope_token(row.get(field)) for field in
                                              ("account_id", "agreement_id", "line_kind"))):
        blockers.add("unassigned_invoice_evidence")
    if row.get("dispute_state") == "disputed":
        blockers.add("disputed_clause")

    expected_values = []
    billed_values = []
    missing_services = missing_invoices = 0
    included_supporting_invoices = included_late_invoices = 0
    for source in sorted(service_keys):
        amount, problems = _service_amount(source, source_rows[source], row, terms,
                                           package, projections, graph, number, issues)
        blockers.update(problems)
        if amount is None:
            missing_services += 1
        else:
            expected_values.append(amount)
    for source in sorted(invoice_keys):
        amount, problems = _invoice_amount(source, source_rows[source], row, package,
                                           projections, graph, invoice_amounts, issues, window, invoice_amount)
        blockers.update(problems)
        if amount is None:
            missing_invoices += 1
        else:
            billed_values.append(amount)
            included_supporting_invoices += source not in native_invoice_keys
            included_late_invoices += source in late_invoice_keys

    known_expected = sum(expected_values) if expected_values else None
    known_billed = sum(billed_values) if billed_values else None
    if known_expected is not None and abs(known_expected) > I128_MAX:
        blockers.add("expected_total_out_of_range")
        known_expected = None
    if known_billed is not None and abs(known_billed) > I128_MAX:
        blockers.add("billed_total_out_of_range")
        known_billed = None
    expected = known_expected if service_keys and not missing_services and terms["valid"] else None
    billed = known_billed if invoice_keys and not missing_invoices else None
    comparison_blockers = blockers - {"disputed_clause"}
    difference = None
    if expected is not None and billed is not None and not comparison_blockers:
        difference = billed - expected
        if abs(difference) > I128_MAX:
            blockers.add("difference_out_of_range")
            comparison_blockers.add("difference_out_of_range")
            difference = None

    direction = None
    if terms["unsupported"]:
        status = "UnsupportedClause"
    elif key in graph["ambiguous_clauses"]:
        status = "AmbiguousRelationships"
    elif comparison_blockers or difference is None:
        status = "IncompleteEvidence"
    elif row.get("dispute_state") == "disputed":
        status = "Disputed"
    elif difference < 0:
        status, direction = "CustomerOwesCandidate", "CustomerOwes"
    elif difference > 0:
        status, direction = "OperatorOwesCandidate", "OperatorOwes"
    else:
        status = "RecordedAmountsAgree"

    def rendered(amount):
        return decimal_text(Fraction(amount, MICRO)) if amount is not None else None

    return {
        "case_id": _identity(key), "clause_dataset": key[0], "clause_row": _row_number(row),
        "service_count": len(service_keys), "invoice_count": len(invoice_keys),
        "native_primary_invoice_count": len(native_invoice_keys),
        "supporting_invoice_count": len(invoice_keys) - len(native_invoice_keys),
        "late_posting_invoice_count": len(late_invoice_keys),
        "included_supporting_invoice_count": included_supporting_invoices,
        "included_late_posting_invoice_count": included_late_invoices,
        "service_rows": _row_refs(service_keys, source_rows),
        "invoice_rows": _row_refs(invoice_keys, source_rows),
        "row_refs_truncated": len(service_keys) > MAX_ROW_REFS or len(invoice_keys) > MAX_ROW_REFS,
        "currency": row.get("currency") if re.fullmatch(r"[A-Z]{3}", row.get("currency", "")) else None,
        "price_basis": "Contracted",
        "expected_amount": rendered(expected), "net_billed_amount": rendered(billed),
        "difference": rendered(difference),
        "known_expected_amount": rendered(known_expected), "known_net_billed_amount": rendered(known_billed),
        "missing_service_amount_count": missing_services,
        "missing_invoice_amount_count": missing_invoices,
        "direction": direction, "status": status, "blockers": sorted(blockers),
        **NO_CLAIMS,
    }, difference


def analyze_billing(package, projections, relation_graphs, invoice_amounts,
                    number, decimal_text, issues, invoice_amount):
    """Evaluate fixed-unit source clauses without cash or entitlement claims."""
    window = _posting_window(package)
    clause_rows = {}
    source_rows = {}
    service_keys = set()
    invoice_keys = set()
    supporting_services = supporting_invoices = 0
    for dataset_id, projection in projections.items():
        kind = projection.dataset.spec["kind"]
        for identifier, row in projection.active.items():
            key = (dataset_id, identifier)
            if kind == "clauses":
                clause_rows[key] = row
            elif kind in {"stops", "invoices"}:
                source_rows[key] = row
                (service_keys if kind == "stops" else invoice_keys).add(key)
                if identifier not in projection.primary:
                    if kind == "stops":
                        supporting_services += 1
                    else:
                        supporting_invoices += 1
    graph = _relations(projections, relation_graphs, clause_rows, source_rows, issues)
    unassigned = _unassigned_scopes(package, projections, source_rows, clause_rows, graph, window)
    counts = Counter(dict.fromkeys(CASE_STATUSES, 0))
    candidate_amounts = defaultdict(int)
    candidate_counts = Counter()
    # Keep the lowest hashed identities while calculating every case and total.
    details = []
    for key, row in sorted(clause_rows.items()):
        case, difference = _case(key, row, graph["by_clause"].get(key, set()), package,
                                 projections, source_rows, graph, invoice_amounts,
                                 number, decimal_text, issues, unassigned, window, invoice_amount)
        counts[case["status"]] += 1
        if case["direction"] is not None:
            group = (case["currency"], case["direction"])
            candidate_amounts[group] += abs(difference)
            candidate_counts[group] += 1
        entry = (-int(case["case_id"].split(":", 1)[1], 16), case)
        if len(details) < MAX_CASES:
            heapq.heappush(details, entry)
        elif entry[0] > details[0][0]:
            heapq.heapreplace(details, entry)
    cases = sorted((value[1] for value in details), key=lambda case: case["case_id"])
    matched = set(graph["by_source"])
    candidate_totals = []
    for (currency, direction), amount in sorted(candidate_amounts.items()):
        candidate_totals.append({
            "currency": currency, "direction": direction,
            "amount": decimal_text(Fraction(amount, MICRO)) if amount <= I128_MAX else None,
            "cases": candidate_counts[(currency, direction)],
            "blockers": [] if amount <= I128_MAX else ["candidate_total_out_of_range"],
        })
    return {
        "status": "reported" if clause_rows or graph["summary"]["declarations"] else "not_requested",
        "profile": "fixed_unit", "case_count": len(clause_rows), "cases": cases,
        "cases_truncated": len(clause_rows) > len(cases),
        "service_period": {"start": package.manifest["period_start"], "end": package.manifest["period_end"]},
        "native_invoice_period": {"start": package.manifest["period_start"], "end": package.manifest["period_end"]},
        "billing_invoice_window": dict(package.manifest["billing_invoice_window"]) if window is not None else None,
        "as_known_at": package.manifest["as_known_at"],
        "status_counts": dict(counts), "candidate_totals": candidate_totals,
        "population": {
            "clauses": len(clause_rows), "services": len(service_keys), "invoices": len(invoice_keys),
            "supporting_services": supporting_services, "supporting_invoices": supporting_invoices,
            "matched_services": len(service_keys & matched), "matched_invoices": len(invoice_keys & matched),
            "unmatched_services": len(service_keys - matched), "unmatched_invoices": len(invoice_keys - matched),
            "unmatched_clauses": sum(not graph["by_clause"].get(key) for key in clause_rows),
            "ambiguous_services": len(service_keys & graph["ambiguous_sources"]),
            "ambiguous_invoices": len(invoice_keys & graph["ambiguous_sources"]),
        },
        "relationships": graph["summary"],
        "scope": "Contrast-only comparison of supplied actual services and signed invoice lines under reviewed fixed clauses.",
        **NO_CLAIMS,
    }
