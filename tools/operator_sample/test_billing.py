"""Independent fixed-charge comparisons using only synthetic operator records.

These fixtures exercise the public report. They do not assert that a discrepancy
is a legal entitlement, collected cash, or evidence of incremental lift.
"""

from copy import deepcopy
from decimal import Decimal
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from analysis import analyze_package  # noqa: E402
from contract import Dataset  # noqa: E402
from test_analysis import (  # noqa: E402
    CUT, PERIOD_END, PERIOD_START, invoice, link, occurrence, package, stop,
)


BILLING_JOINS = [
    {"id": "service_clause", "left_dataset": "stops",
     "right_dataset": "clauses", "kind": "service_clause"},
    {"id": "invoice_clause", "left_dataset": "invoices",
     "right_dataset": "clauses", "kind": "invoice_clause"},
]
LATER_CUT = "2026-02-04T00:00:00Z"
FUTURE_KNOWLEDGE = "2026-02-03T00:00:00Z"
CLAIM_FLAGS = (
    "billing_entitlement_determination", "collected_cash_claim",
    "financial_lift_claim",
)


def clause(identifier="C1", rate="20", **changes):
    row = occurrence(
        identifier, event_at="2025-12-01T00:00:00Z",
        known_at="2025-12-02T00:00:00Z", scope_role="support",
        account_id="account-S1", agreement_id="agreement-1",
        rule_edition="edition-1", clause_kind="fixed_unit", service_kind="Pull",
        service_unit="Pull", rate=rate, currency="USD", price_basis="Contracted",
        effective_to="2026-03-01T00:00:00Z", dispute_state="undisputed",
        line_kind="service",
    )
    row.update(changes)
    return row


def service(identifier="S1", quantity="3", **changes):
    row = stop(
        identifier, account_id="account-S1", agreement_id="agreement-1",
        service_kind="Pull", service_unit="Pull", service_quantity=quantity,
    )
    row.update(changes)
    return row


def billed(identifier="I1", amount="60", **changes):
    row = invoice(
        identifier, amount, agreement_id="agreement-1", line_kind="service",
        service_start=PERIOD_START, service_end=PERIOD_END,
    )
    row.update(changes)
    return row


def service_edge(identifier="LS1", service_id="S1", clause_id="C1", **changes):
    row = link(
        identifier, service_id, clause_id, left_dataset="stops",
        right_dataset="clauses", relation_kind="service_clause",
        revision="v1", status="active", supersedes="",
    )
    row.update(changes)
    return row


def invoice_edge(identifier="LI1", invoice_id="I1", clause_id="C1", **changes):
    row = link(
        identifier, invoice_id, clause_id, left_dataset="invoices",
        right_dataset="clauses", relation_kind="invoice_clause",
        revision="v1", status="active", supersedes="",
    )
    row.update(changes)
    return row


def sample(*, clauses=None, services=None, invoices=None, links=None,
           joins=None, cut=CUT):
    result = package(
        stops=[service()] if services is None else services,
        invoices=[billed()] if invoices is None else invoices,
        links=[service_edge(), invoice_edge()] if links is None else links,
        joins=deepcopy(BILLING_JOINS if joins is None else joins),
        as_known_at=cut,
    )
    source_rows = [clause()] if clauses is None else clauses
    spec = {
        "dataset_id": "clauses", "kind": "clauses",
        "source_system": "synthetic-contract-source", "path": "clauses.csv",
        "rows": len(source_rows), "sha256": "d" * 64, "columns": {},
    }
    rows = []
    for number, source in enumerate(source_rows, 1):
        row = deepcopy(source)
        row.update(__row__=str(number), __dataset__="clauses")
        rows.append(row)
    result.datasets["clauses"] = Dataset(spec=spec, rows=rows, sha256="d" * 64)
    result.manifest["files"].append(spec)
    result.manifest["format"] = "fwaste-operator-sample-v3"
    return result


class BillingComparisonTests(unittest.TestCase):
    def analyze(self, **changes):
        return analyze_package(sample(**changes))

    def comparison(self, report):
        return report["billing_comparison"]

    def one_case(self, report):
        comparison = self.comparison(report)
        self.assertEqual(comparison["status"], "reported")
        self.assertEqual(comparison["case_count"], 1)
        self.assertEqual(len(comparison["cases"]), 1)
        return comparison["cases"][0]

    def amounts(self, case, expected, billed_amount, difference):
        for key, value in (("expected_amount", expected),
                           ("net_billed_amount", billed_amount),
                           ("difference", difference)):
            with self.subTest(amount=key):
                if value is None:
                    self.assertIsNone(case[key])
                else:
                    self.assertIsInstance(case[key], str)
                    self.assertEqual(Decimal(case[key]), Decimal(value))

    def candidates(self, report):
        result = {}
        for row in self.comparison(report)["candidate_totals"]:
            key = (row["currency"], row["direction"])
            self.assertNotIn(key, result)
            self.assertIsInstance(row["amount"], str)
            result[key] = (Decimal(row["amount"]), row["cases"])
        return result

    def statuses(self, report):
        counts = self.comparison(report)["status_counts"]
        self.assertEqual(sum(counts.values()), self.comparison(report)["case_count"])
        return {status: count for status, count in counts.items() if count}

    def assert_incomplete(self, report):
        case = self.one_case(report)
        self.assertEqual(case["status"], "IncompleteEvidence")
        self.assertTrue(case["blockers"])
        self.assertIsNone(case["difference"])
        self.assertIsNone(case["direction"])
        self.assertEqual(self.candidates(report), {})
        return case

    def test_fixed_pull_fee_uses_actual_service_without_an_index(self):
        report = self.analyze()
        case = self.one_case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amounts(case, "60", "60", "0")
        self.assertEqual(case["service_count"], 1)
        self.assertEqual(case["invoice_count"], 1)
        self.assertEqual(case["currency"], "USD")
        self.assertEqual(case["price_basis"], "Contracted")
        self.assertEqual(case["blockers"], [])
        self.assertEqual(self.candidates(report), {})
        for target in (case, self.comparison(report)):
            for flag in CLAIM_FLAGS:
                self.assertIs(target[flag], False)

    def test_under_and_over_billing_have_opposite_candidate_directions(self):
        for amount, difference, status, direction in (
            ("50", "-10", "CustomerOwesCandidate", "CustomerOwes"),
            ("70", "10", "OperatorOwesCandidate", "OperatorOwes"),
        ):
            with self.subTest(direction=direction):
                report = self.analyze(invoices=[billed(amount=amount)])
                case = self.one_case(report)
                self.assertEqual(case["status"], status)
                self.assertEqual(case["direction"], direction)
                self.amounts(case, "60", amount, difference)
                self.assertEqual(self.candidates(report), {
                    ("USD", direction): (Decimal("10"), 1),
                })

    def test_paired_discrepancies_are_not_netted_into_a_single_recovery(self):
        report = self.analyze(
            clauses=[clause("C1"), clause("C2")],
            services=[service("S1"), service("S2")],
            invoices=[billed("I1", "40"), billed("I2", "80")],
            links=[service_edge("LS1", "S1", "C1"),
                   service_edge("LS2", "S2", "C2"),
                   invoice_edge("LI1", "I1", "C1"),
                   invoice_edge("LI2", "I2", "C2")],
        )
        comparison = self.comparison(report)
        self.assertEqual(comparison["case_count"], 2)
        self.assertEqual(self.statuses(report), {
            "CustomerOwesCandidate": 1, "OperatorOwesCandidate": 1,
        })
        self.assertEqual(self.candidates(report), {
            ("USD", "CustomerOwes"): (Decimal("20"), 1),
            ("USD", "OperatorOwes"): (Decimal("20"), 1),
        })

    def test_signed_credits_and_refunds_net_once_at_native_invoice_grain(self):
        charge = billed("I1", "100")
        credit = billed("I2", "-20", line_kind="credit")
        refund = billed("I3", "-10", line_kind="refund")
        report = self.analyze(
            services=[service(quantity="4")],
            invoices=[charge, credit, refund, deepcopy(credit)],
            links=[service_edge(), invoice_edge(),
                   invoice_edge("LI2", "I2"), invoice_edge("LI3", "I3"),
                   invoice_edge("repeat-credit-evidence", "I2", method="attested")],
        )
        case = self.one_case(report)
        self.assertEqual(case["status"], "CustomerOwesCandidate")
        self.assertEqual(case["invoice_count"], 3)
        self.amounts(case, "80", "70", "-10")
        self.assertEqual(self.candidates(report), {
            ("USD", "CustomerOwes"): (Decimal("10"), 1),
        })

    def test_multiple_services_and_lines_do_not_form_a_cartesian_charge(self):
        report = self.analyze(
            services=[service("S1", "2"), service("S2", "3")],
            invoices=[billed("I1", "30"), billed("I2", "40"),
                      billed("I3", "30")],
            links=[service_edge(), service_edge("LS2", "S2"),
                   service_edge("attested-S1", method="attested"),
                   invoice_edge(), invoice_edge("LI2", "I2"),
                   invoice_edge("LI3", "I3")],
        )
        case = self.one_case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amounts(case, "100", "100", "0")
        self.assertEqual(case["service_count"], 2)
        self.assertEqual(case["invoice_count"], 3)
        self.assertEqual(self.comparison(report)["population"]["matched_services"], 2)
        self.assertEqual(self.comparison(report)["population"]["matched_invoices"], 3)

    def test_unassigned_charge_cannot_turn_its_credits_into_false_underbilling(self):
        for assignment in ("absent", "void"):
            with self.subTest(assignment=assignment):
                links = [service_edge(), invoice_edge("LI2", "I2"),
                         invoice_edge("LI3", "I3")]
                if assignment == "void":
                    links.extend([invoice_edge(), invoice_edge(
                        revision="v2", supersedes="v1", status="void",
                        known_at="2026-01-20T00:00:00Z")])
                report = self.analyze(
                    services=[service(quantity="2")],
                    invoices=[billed("I1", "70"), billed("I2", "-10", line_kind="credit"),
                              billed("I3", "-5", line_kind="refund")],
                    links=links,
                )
                case = self.assert_incomplete(report)
                self.assertEqual(Decimal(case["known_expected_amount"]), Decimal("40"))
                self.assertEqual(Decimal(case["known_net_billed_amount"]), Decimal("-15"))
                self.assertEqual(self.comparison(report)["population"]["unmatched_invoices"], 1)

    def test_unassigned_actual_service_blocks_a_false_candidate_without_auto_assignment(self):
        report = self.analyze(
            services=[service("S1", "2"), service("S2", "3")],
            invoices=[billed(amount="30")],
        )
        case = self.assert_incomplete(report)
        self.assertEqual(Decimal(case["known_expected_amount"]), Decimal("40"))
        self.assertEqual(Decimal(case["known_net_billed_amount"]), Decimal("30"))
        self.assertEqual(self.comparison(report)["population"]["unmatched_services"], 1)

    def test_unassigned_records_for_an_unrelated_account_do_not_block_valid_case(self):
        report = self.analyze(
            services=[service(), service("S2", "20", account_id="unrelated-account")],
            invoices=[billed(amount="70"), billed("I2", "1000", account_id="unrelated-account")],
        )
        case = self.one_case(report)
        self.assertEqual(case["status"], "OperatorOwesCandidate")
        self.amounts(case, "60", "70", "10")
        self.assertEqual(self.candidates(report), {
            ("USD", "OperatorOwes"): (Decimal("10"), 1),
        })
        population = self.comparison(report)["population"]
        self.assertEqual(population["unmatched_services"], 1)
        self.assertEqual(population["unmatched_invoices"], 1)

    def test_quarantined_unassigned_invoice_history_still_blocks_same_scope_comparison(self):
        for known_at in ("2026-01-15T11:00:00Z", FUTURE_KNOWLEDGE):
            with self.subTest(known_at=known_at):
                invoices = [billed("I1", "50"), billed("I2", "10", known_at=known_at),
                            billed("I2", "20", known_at=known_at)]
                if known_at == FUTURE_KNOWLEDGE:
                    past = self.analyze(invoices=invoices)
                    self.assertEqual(self.one_case(past)["status"], "CustomerOwesCandidate")
                    self.amounts(self.one_case(past), "60", "50", "-10")
                visible = self.analyze(invoices=invoices, cut=LATER_CUT)
                case = self.assert_incomplete(visible)
                self.assertEqual(Decimal(case["known_expected_amount"]), Decimal("60"))
                self.assertEqual(Decimal(case["known_net_billed_amount"]), Decimal("50"))

    def test_quarantined_unassigned_service_history_still_blocks_same_scope_comparison(self):
        for known_at in ("2026-01-15T11:00:00Z", FUTURE_KNOWLEDGE):
            with self.subTest(known_at=known_at):
                services = [service("S1", "3"), service("S2", "1", known_at=known_at),
                            service("S2", "2", known_at=known_at)]
                if known_at == FUTURE_KNOWLEDGE:
                    past = self.analyze(services=services, invoices=[billed(amount="80")])
                    self.assertEqual(self.one_case(past)["status"], "OperatorOwesCandidate")
                    self.amounts(self.one_case(past), "60", "80", "20")
                visible = self.analyze(services=services, invoices=[billed(amount="80")], cut=LATER_CUT)
                case = self.assert_incomplete(visible)
                self.assertEqual(Decimal(case["known_expected_amount"]), Decimal("60"))
                self.assertEqual(Decimal(case["known_net_billed_amount"]), Decimal("80"))

    def test_invoice_assigned_to_wrong_account_clause_still_blocks_its_own_account(self):
        report = self.analyze(
            clauses=[clause("C1"), clause("C2", account_id="other-account")],
            invoices=[billed("I1", "50"), billed("I2", "10")],
            links=[service_edge(), invoice_edge(), invoice_edge("LI2", "I2", "C2")],
        )
        comparison = self.comparison(report)
        self.assertEqual(comparison["case_count"], 2)
        self.assertEqual(self.statuses(report), {"IncompleteEvidence": 2})
        self.assertEqual(self.candidates(report), {})
        own_account_case = next(case for case in comparison["cases"] if case["clause_row"] == 1)
        self.assertIsNone(own_account_case["difference"])
        self.assertEqual(own_account_case["invoice_count"], 1)
        self.assertEqual(own_account_case["invoice_rows"], [{"dataset_id": "invoices", "row": 1}])
        self.assertEqual(Decimal(own_account_case["known_expected_amount"]), Decimal("60"))
        self.assertEqual(Decimal(own_account_case["known_net_billed_amount"]), Decimal("50"))

    def test_fractional_loose_volume_keeps_exact_decimal_arithmetic(self):
        report = self.analyze(
            clauses=[clause(rate="3.20", service_kind="Volume", service_unit="LooseCy")],
            services=[service(quantity="2.5", service_kind="Volume", service_unit="LooseCy")],
            invoices=[billed(amount="8.00")],
        )
        case = self.one_case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amounts(case, "8", "8", "0")

    def test_missing_negative_and_fractional_count_quantities_are_not_zero_filled(self):
        for quantity in ("", "-1", "1.5", "NaN"):
            with self.subTest(quantity=quantity):
                report = self.analyze(services=[service(quantity=quantity)])
                case = self.assert_incomplete(report)
                self.amounts(case, None, "60", None)
                self.assertGreaterEqual(case["missing_service_amount_count"], 1)

    def test_explicit_zero_quantity_and_zero_invoice_are_observations(self):
        report = self.analyze(services=[service(quantity="0")],
                              invoices=[billed(amount="0")])
        case = self.one_case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amounts(case, "0", "0", "0")
        self.assertEqual(case["missing_service_amount_count"], 0)
        self.assertEqual(case["missing_invoice_amount_count"], 0)

    def test_missing_service_or_invoice_side_is_not_evidence_of_zero(self):
        for missing in ("services", "invoices"):
            with self.subTest(missing=missing):
                changes = {missing: [], "links": [
                    invoice_edge() if missing == "services" else service_edge(),
                ]}
                report = self.analyze(**changes)
                case = self.assert_incomplete(report)
                self.amounts(case, None if missing == "services" else "60",
                             None if missing == "invoices" else "60", None)

    def test_a_plan_cannot_substitute_for_actual_service(self):
        report = self.analyze(services=[service(planned_or_actual="planned")])
        case = self.assert_incomplete(report)
        self.amounts(case, None, "60", None)

    def test_unresolved_missed_or_blocked_service_cannot_support_a_charge(self):
        for exception_kind in ("missed", "blocked"):
            with self.subTest(exception_kind=exception_kind):
                report = self.analyze(services=[service(exception_kind=exception_kind)],
                                      invoices=[billed(amount="50")])
                case = self.assert_incomplete(report)
                self.amounts(case, None, "50", None)
                self.assertIn("service_exception_unresolved", case["blockers"])
                self.assertEqual(case["missing_service_amount_count"], 1)

    def test_future_dated_actual_service_is_not_completed_at_the_knowledge_cut(self):
        services = [service(event_at="2026-01-30T10:00:00Z")]
        early = self.analyze(services=services, invoices=[billed(amount="50")],
                             cut="2026-01-20T00:00:00Z")
        case = self.assert_incomplete(early)
        self.amounts(case, None, "50", None)
        self.assertIn("service_after_knowledge_cut", case["blockers"])
        self.assertEqual(case["missing_service_amount_count"], 1)
        after_completion = self.analyze(services=services, invoices=[billed(amount="50")])
        self.amounts(self.one_case(after_completion), "60", "50", "-10")

    def test_partial_month_service_cannot_be_compared_with_a_full_month_invoice(self):
        invoices = [billed(amount="50", event_at="2026-01-19T00:00:00Z",
                           known_at="2026-01-19T01:00:00Z")]
        early = self.analyze(invoices=invoices, cut="2026-01-20T00:00:00Z")
        case = self.assert_incomplete(early)
        self.assertIn("billing_period_not_closed", case["blockers"])
        self.assertEqual(case["missing_service_amount_count"], 0)
        self.assertEqual(case["missing_invoice_amount_count"], 0)
        self.amounts(case, "60", "50", None)
        closed = self.analyze(invoices=invoices, cut=PERIOD_END)
        self.assertEqual(self.one_case(closed)["status"], "CustomerOwesCandidate")
        self.amounts(self.one_case(closed), "60", "50", "-10")

    def test_service_identity_kind_and_unit_must_match_the_clause(self):
        for changes in (
            {"account_id": "another-account"},
            {"agreement_id": "another-agreement"},
            {"service_kind": "Lift"},
            {"service_unit": "Lift"},
        ):
            with self.subTest(changes=changes):
                report = self.analyze(services=[service(**changes)])
                case = self.assert_incomplete(report)
                self.amounts(case, None, "60", None)

    def test_invoice_identity_currency_basis_and_line_kind_must_match(self):
        for changes in (
            {"account_id": "another-account"},
            {"agreement_id": "another-agreement"},
            {"currency": "EUR"},
            {"price_basis": "Spot"},
            {"line_kind": "tax"},
            {"line_kind": "credit", "amount": "10"},
            {"amount": ""},
        ):
            with self.subTest(changes=changes):
                report = self.analyze(invoices=[billed(**changes)])
                case = self.assert_incomplete(report)
                self.amounts(case, "60", None, None)

    def test_invoice_coverage_must_equal_the_selected_service_period(self):
        for changes in (
            {"service_start": "2025-12-01T00:00:00Z"},
            {"service_end": "2026-01-31T00:00:00Z"},
            {"service_start": ""},
            {"service_end": ""},
        ):
            with self.subTest(changes=changes):
                report = self.analyze(invoices=[billed(**changes)])
                case = self.assert_incomplete(report)
                self.amounts(case, "60", None, None)

    def test_supporting_services_and_invoices_do_not_enter_monthly_money(self):
        for family in ("services", "invoices"):
            with self.subTest(family=family):
                row = service() if family == "services" else billed()
                row.update(scope_role="support", event_at="2025-12-15T10:00:00Z")
                report = self.analyze(**{family: [row]})
                case = self.assert_incomplete(report)
                self.amounts(case, None if family == "services" else "60",
                             None if family == "invoices" else "60", None)
                known_key = ("known_expected_amount" if family == "services"
                             else "known_net_billed_amount")
                self.assertIsNone(case[known_key])
                self.assertEqual(self.comparison(report)["population"][
                    "supporting_" + family], 1)

    def test_clause_effective_start_is_inclusive_and_end_exclusive(self):
        event = service()["event_at"]
        at_start = self.analyze(clauses=[clause(event_at=event)])
        self.assertEqual(self.one_case(at_start)["status"], "RecordedAmountsAgree")
        at_end = self.analyze(clauses=[clause(effective_to=event)])
        case = self.assert_incomplete(at_end)
        self.amounts(case, None, "60", None)

    def test_unusable_fixed_clause_fields_leave_incomplete_evidence(self):
        for changes in (
            {"rate": ""}, {"rate": "-1"}, {"rate": "NaN"},
            {"rule_edition": ""}, {"effective_to": ""},
            {"effective_to": "2025-11-30T00:00:00Z"},
            {"currency": ""}, {"price_basis": "Spot"},
        ):
            with self.subTest(changes=changes):
                self.assert_incomplete(self.analyze(clauses=[clause(**changes)]))

    def test_unsupported_formula_or_service_unit_is_not_a_fixed_charge(self):
        for changes in (
            {"clause_kind": "indexed"}, {"clause_kind": "own_cost"},
            {"service_unit": "ShortTon"},
        ):
            with self.subTest(changes=changes):
                report = self.analyze(clauses=[clause(**changes)])
                case = self.one_case(report)
                self.assertEqual(case["status"], "UnsupportedClause")
                self.assertIsNone(case["difference"])
                self.assertIsNone(case["direction"])
                self.assertEqual(self.candidates(report), {})

    def test_future_rate_revision_cannot_change_an_earlier_comparison(self):
        clauses = [clause(rate="30", revision="v2", supersedes="v1",
                          known_at=FUTURE_KNOWLEDGE), clause()]
        past = self.analyze(clauses=clauses)
        later = self.analyze(clauses=clauses, cut=LATER_CUT)
        self.amounts(self.one_case(past), "60", "60", "0")
        self.amounts(self.one_case(later), "90", "60", "-30")
        self.assertEqual(self.one_case(later)["status"], "CustomerOwesCandidate")

    def test_future_service_revision_cannot_retroactively_change_quantity(self):
        services = [service(), service(quantity="4", revision="v2", supersedes="v1",
                                       known_at=FUTURE_KNOWLEDGE)]
        past = self.analyze(services=services)
        later = self.analyze(services=services, cut=LATER_CUT)
        self.amounts(self.one_case(past), "60", "60", "0")
        self.amounts(self.one_case(later), "80", "60", "-20")
        self.assertEqual(self.one_case(later)["service_count"], 1)

    def test_invoice_correction_and_void_replace_instead_of_accumulate(self):
        for status in ("active", "void"):
            with self.subTest(status=status):
                invoices = [billed(), billed(amount="80", revision="v2",
                                            supersedes="v1", status=status,
                                            known_at=FUTURE_KNOWLEDGE)]
                past = self.analyze(invoices=invoices)
                later = self.analyze(invoices=invoices, cut=LATER_CUT)
                self.amounts(self.one_case(past), "60", "60", "0")
                if status == "active":
                    self.amounts(self.one_case(later), "60", "80", "20")
                    self.assertEqual(self.one_case(later)["invoice_count"], 1)
                else:
                    case = self.assert_incomplete(later)
                    self.amounts(case, "60", None, None)

    def test_disputed_arithmetic_never_enters_candidate_totals(self):
        report = self.analyze(clauses=[clause(dispute_state="disputed")],
                              invoices=[billed(amount="70")])
        case = self.one_case(report)
        self.assertEqual(case["status"], "Disputed")
        self.amounts(case, "60", "70", "10")
        self.assertIsNone(case["direction"])
        self.assertEqual(self.candidates(report), {})

    def test_future_dispute_resolution_only_changes_a_later_knowledge_cut(self):
        clauses = [clause(dispute_state="disputed"),
                   clause(revision="v2", supersedes="v1", known_at=FUTURE_KNOWLEDGE)]
        past = self.analyze(clauses=clauses, invoices=[billed(amount="70")])
        later = self.analyze(clauses=clauses, invoices=[billed(amount="70")], cut=LATER_CUT)
        self.assertEqual(self.one_case(past)["status"], "Disputed")
        self.assertEqual(self.candidates(past), {})
        self.assertEqual(self.one_case(later)["status"], "OperatorOwesCandidate")
        self.assertEqual(self.candidates(later), {
            ("USD", "OperatorOwes"): (Decimal("10"), 1),
        })

    def test_void_clause_cannot_support_a_candidate(self):
        report = self.analyze(clauses=[clause(), clause(
            revision="v2", supersedes="v1", status="void",
            known_at="2026-01-20T00:00:00Z")])
        comparison = self.comparison(report)
        self.assertEqual(comparison["population"]["clauses"], 0)
        self.assertEqual(comparison["case_count"], 0)
        self.assertEqual(self.candidates(report), {})

    def test_conflicting_clause_history_is_quarantined_without_poisoning_old_cut(self):
        revisions = [clause(), clause(rate="30", revision="v2", supersedes="v1",
                                     known_at=FUTURE_KNOWLEDGE),
                     clause(rate="40", revision="v2", supersedes="v1",
                            known_at=FUTURE_KNOWLEDGE)]
        past = self.analyze(clauses=revisions)
        later = self.analyze(clauses=revisions, cut=LATER_CUT)
        self.amounts(self.one_case(past), "60", "60", "0")
        self.assertEqual(self.comparison(later)["case_count"], 0)
        self.assertEqual(self.candidates(later), {})

    def test_inferred_service_or_invoice_assignment_is_not_charge_authority(self):
        for family in ("service", "invoice"):
            with self.subTest(family=family):
                report = self.analyze(links=[
                    service_edge(method="inferred" if family == "service" else "direct"),
                    invoice_edge(method="inferred" if family == "invoice" else "direct"),
                ])
                case = self.one_case(report)
                self.assertEqual(case["status"], "AmbiguousRelationships")
                self.assertIsNone(case["difference"])
                self.assertEqual(self.candidates(report), {})

    def test_one_service_assigned_to_two_clauses_does_not_charge_twice(self):
        report = self.analyze(
            clauses=[clause("C1"), clause("C2")],
            invoices=[billed("I1"), billed("I2")],
            links=[service_edge(), service_edge("LS2", "S1", "C2"),
                   invoice_edge(), invoice_edge("LI2", "I2", "C2")],
        )
        comparison = self.comparison(report)
        self.assertEqual(comparison["case_count"], 2)
        self.assertEqual(self.statuses(report), {"AmbiguousRelationships": 2})
        for case in comparison["cases"]:
            self.assertIsNone(case["difference"])
        self.assertEqual(self.candidates(report), {})

    def test_one_invoice_assigned_to_two_clauses_is_not_implicitly_allocated(self):
        report = self.analyze(
            clauses=[clause("C1"), clause("C2")],
            services=[service("S1"), service("S2")],
            links=[service_edge(), service_edge("LS2", "S2", "C2"),
                   invoice_edge(), invoice_edge("LI2", "I1", "C2")],
        )
        comparison = self.comparison(report)
        self.assertEqual(self.statuses(report), {"AmbiguousRelationships": 2})
        self.assertEqual(self.candidates(report), {})
        for case in comparison["cases"]:
            self.assertIsNone(case["difference"])

    def test_invalid_relationship_evidence_blocks_current_but_not_past_cut(self):
        for changes in (
            {"method": "guessed"}, {"relation_kind": "stop_ticket"},
            {"left_id": "missing-service"},
        ):
            with self.subTest(changes=changes):
                extra = service_edge("invalid-evidence", **changes)
                current = self.analyze(links=[service_edge(), invoice_edge(), extra])
                self.assert_incomplete(current)
                extra["known_at"] = FUTURE_KNOWLEDGE
                past = self.analyze(links=[service_edge(), invoice_edge(), extra])
                self.assertEqual(self.one_case(past)["status"], "RecordedAmountsAgree")
                self.amounts(self.one_case(past), "60", "60", "0")

    def test_reversed_relation_declaration_blocks_its_actual_clause_endpoint(self):
        reversed_join = {
            "id": "reverse-terms", "left_dataset": "clauses",
            "right_dataset": "stops", "kind": "service_clause",
        }
        report = self.analyze(
            invoices=[billed(amount="50")], joins=BILLING_JOINS + [reversed_join],
            links=[service_edge(), invoice_edge(), service_edge(
                "bad-reversed", left_dataset="clauses", left_id="C1",
                right_dataset="stops", right_id="S1")],
        )
        case = self.assert_incomplete(report)
        self.assertIn("invalid_relationship_evidence", case["blockers"])
        self.assertEqual(self.comparison(report)["relationships"]["invalid_declarations"], 1)

    def test_v3_relationship_correction_changes_only_the_later_clause_assignment(self):
        data = {
            "clauses": [clause("C1"), clause("C2")],
            "invoices": [billed("I1"), billed("I2")],
            "links": [service_edge(), service_edge(
                clause_id="C2", revision="v2", supersedes="v1",
                known_at=FUTURE_KNOWLEDGE), invoice_edge(),
                invoice_edge("LI2", "I2", "C2")],
        }
        past = self.analyze(**data)
        later = self.analyze(**data, cut=LATER_CUT)
        past_cases = {row["clause_row"]: row for row in self.comparison(past)["cases"]}
        later_cases = {row["clause_row"]: row for row in self.comparison(later)["cases"]}
        self.assertEqual(past_cases[1]["status"], "RecordedAmountsAgree")
        self.assertEqual(past_cases[2]["status"], "IncompleteEvidence")
        self.assertEqual(later_cases[1]["status"], "IncompleteEvidence")
        self.assertEqual(later_cases[2]["status"], "RecordedAmountsAgree")
        self.amounts(later_cases[1], None, "60", None)
        self.amounts(later_cases[2], "60", "60", "0")

    def test_v3_relationship_void_removes_evidence_instead_of_zeroing_amount(self):
        links = [service_edge(), invoice_edge(), invoice_edge(
            revision="v2", supersedes="v1", status="void", known_at=FUTURE_KNOWLEDGE)]
        past = self.analyze(links=links)
        later = self.analyze(links=links, cut=LATER_CUT)
        self.amounts(self.one_case(past), "60", "60", "0")
        self.amounts(self.assert_incomplete(later), "60", None, None)

    def test_exact_micro_money_survives_values_above_binary_float_precision(self):
        exact = "9007199254.740993"
        report = self.analyze(clauses=[clause(rate=exact)],
                              services=[service(quantity="1")],
                              invoices=[billed(amount=exact)])
        case = self.one_case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amounts(case, exact, exact, "0")

    def test_candidate_totals_keep_currencies_separate(self):
        report = self.analyze(
            clauses=[clause("C1"), clause("C2", currency="EUR")],
            services=[service("S1"), service("S2")],
            invoices=[billed("I1", "50"), billed("I2", "50", currency="EUR")],
            links=[service_edge(), service_edge("LS2", "S2", "C2"),
                   invoice_edge(), invoice_edge("LI2", "I2", "C2")],
        )
        self.assertEqual(self.candidates(report), {
            ("USD", "CustomerOwes"): (Decimal("10"), 1),
            ("EUR", "CustomerOwes"): (Decimal("10"), 1),
        })

    def test_case_detail_limit_preserves_all_counts_and_candidate_amounts(self):
        count = 1005
        data = {
            "clauses": [clause("C" + str(index), rate="1") for index in range(count)],
            "services": [service("S" + str(index), "1") for index in range(count)],
            "invoices": [billed("I" + str(index), "2") for index in range(count)],
            "links": [],
        }
        for index in range(count):
            data["links"].extend([
                service_edge("LS" + str(index), "S" + str(index), "C" + str(index)),
                invoice_edge("LI" + str(index), "I" + str(index), "C" + str(index)),
            ])
        report = self.analyze(**data)
        comparison = self.comparison(report)
        self.assertEqual(comparison["case_count"], count)
        self.assertEqual(len(comparison["cases"]), 1000)
        self.assertIs(comparison["cases_truncated"], True)
        self.assertEqual(self.statuses(report), {"OperatorOwesCandidate": count})
        self.assertEqual(self.candidates(report), {
            ("USD", "OperatorOwes"): (Decimal(count), count),
        })
        population = comparison["population"]
        for family in ("clauses", "services", "invoices", "matched_services", "matched_invoices"):
            self.assertEqual(population[family], count)
        self.assertEqual(population["unmatched_services"], 0)
        self.assertEqual(population["unmatched_invoices"], 0)
        reversed_report = self.analyze(**{key: list(reversed(rows)) for key, rows in data.items()})
        self.assertEqual([case["case_id"] for case in comparison["cases"]],
                         [case["case_id"] for case in self.comparison(reversed_report)["cases"]])
        self.assertEqual(self.candidates(reversed_report), self.candidates(report))

    def test_row_reference_limit_does_not_limit_observations_or_amounts(self):
        count = 200
        links = []
        for index in range(count):
            links.extend([
                service_edge("LS" + str(index), "S" + str(index)),
                invoice_edge("LI" + str(index), "I" + str(index)),
            ])
        report = self.analyze(
            clauses=[clause(rate="1")],
            services=[service("S" + str(index), "1") for index in range(count)],
            invoices=[billed("I" + str(index), "2") for index in range(count)], links=links,
        )
        case = self.one_case(report)
        self.assertEqual(case["service_count"], count)
        self.assertEqual(case["invoice_count"], count)
        self.assertIs(case["row_refs_truncated"], True)
        self.assertEqual(len(case["service_rows"]), 128)
        self.assertEqual(len(case["invoice_rows"]), 128)
        self.assertEqual([reference["row"] for reference in case["service_rows"]],
                         list(range(1, 129)))
        self.assertEqual([reference["row"] for reference in case["invoice_rows"]],
                         list(range(1, 129)))
        self.amounts(case, "200", "400", "200")
        self.assertEqual(self.candidates(report), {
            ("USD", "OperatorOwes"): (Decimal("200"), 1),
        })

    def test_unrepresentable_products_totals_and_differences_never_become_candidates(self):
        largest_micro_amount = (1 << 127) - 1
        largest_amount = (str(largest_micro_amount // 1_000_000) + "."
                          + str(largest_micro_amount % 1_000_000).zfill(6))
        cases = [
            ("product_overflow", {
                "clauses": [clause(rate=largest_amount)],
                "services": [service(quantity="2")], "invoices": [billed(amount="0")],
            }, "expected_amount"),
            ("fractional_micro_product", {
                "clauses": [clause(rate="0.000001", service_unit="LooseCy")],
                "services": [service(quantity="0.5", service_unit="LooseCy")],
                "invoices": [billed(amount="0")],
            }, "expected_amount"),
            ("expected_total_overflow", {
                "clauses": [clause(rate=largest_amount)],
                "services": [service("S1", "1"), service("S2", "1")],
                "invoices": [billed(amount="0")],
                "links": [service_edge(), service_edge("LS2", "S2"), invoice_edge()],
            }, "expected_amount"),
            ("billed_total_overflow", {
                "clauses": [clause(rate="0")], "services": [service(quantity="1")],
                "invoices": [billed("I1", largest_amount), billed("I2", largest_amount)],
                "links": [service_edge(), invoice_edge(), invoice_edge("LI2", "I2")],
            }, "net_billed_amount"),
            ("difference_overflow", {
                "clauses": [clause(rate=largest_amount)],
                "services": [service(quantity="1")],
                "invoices": [billed(amount="-" + largest_amount, line_kind="credit")],
            }, "difference"),
        ]
        for label, changes, unavailable in cases:
            with self.subTest(case=label):
                case = self.assert_incomplete(self.analyze(**changes))
                self.assertIsNone(case[unavailable])
                if label == "difference_overflow":
                    self.amounts(case, largest_amount, "-" + largest_amount, None)

    def test_candidate_summary_overflow_preserves_case_counts_but_withholds_total(self):
        largest_micro_amount = (1 << 127) - 1
        largest_amount = (str(largest_micro_amount // 1_000_000) + "."
                          + str(largest_micro_amount % 1_000_000).zfill(6))
        report = self.analyze(
            clauses=[clause("C1", rate=largest_amount), clause("C2", rate=largest_amount)],
            services=[service("S1", "1"), service("S2", "1")],
            invoices=[billed("I1", "0"), billed("I2", "0")],
            links=[service_edge(), service_edge("LS2", "S2", "C2"),
                   invoice_edge(), invoice_edge("LI2", "I2", "C2")],
        )
        comparison = self.comparison(report)
        self.assertEqual(comparison["case_count"], 2)
        self.assertEqual(self.statuses(report), {"CustomerOwesCandidate": 2})
        self.assertEqual(comparison["candidate_totals"], [{
            "currency": "USD", "direction": "CustomerOwes", "amount": None,
            "cases": 2, "blockers": ["candidate_total_out_of_range"],
        }])
        for case in comparison["cases"]:
            self.amounts(case, largest_amount, "0", "-" + largest_amount)

    def test_report_references_rows_and_does_not_expose_source_account_identifiers(self):
        private_account = "synthetic-private-account-marker"
        private_agreement = "synthetic-private-agreement-marker"
        private_clause = "synthetic-private-clause-marker"
        private_service = "synthetic-private-service-marker"
        private_invoice = "synthetic-private-invoice-marker"
        identity = {"account_id": private_account, "agreement_id": private_agreement}
        report = self.analyze(
            clauses=[clause(private_clause, **identity)],
            services=[service(private_service, **identity)],
            invoices=[billed(private_invoice, **identity)],
            links=[service_edge(service_id=private_service, clause_id=private_clause),
                   invoice_edge(invoice_id=private_invoice, clause_id=private_clause)],
        )
        comparison = self.comparison(report)
        encoded = json.dumps(comparison, sort_keys=True)
        for value in (private_account, private_agreement, private_clause,
                      private_service, private_invoice):
            self.assertNotIn(value, encoded)
        case = self.one_case(report)
        self.assertRegex(case["case_id"], r"^sha256:[0-9a-f]{64}$")
        self.assertEqual(case["service_rows"], [{"dataset_id": "stops", "row": 1}])
        self.assertEqual(case["invoice_rows"], [{"dataset_id": "invoices", "row": 1}])
        for target in (case, comparison):
            for flag in CLAIM_FLAGS:
                self.assertIs(target[flag], False)

    def test_legacy_samples_do_not_imply_an_unrequested_billing_evaluation(self):
        report = analyze_package(package(stops=[stop()], invoices=[invoice()]))
        comparison = self.comparison(report)
        self.assertEqual(comparison["status"], "not_requested")
        self.assertEqual(comparison["case_count"], 0)
        self.assertEqual(comparison["cases"], [])
        self.assertEqual(comparison["candidate_totals"], [])


if __name__ == "__main__":
    unittest.main()
