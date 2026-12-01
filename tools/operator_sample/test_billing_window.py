"""Independent v4 billing cohorts over synthetic service and posting periods.

Late signed invoice observations may inform a declared service comparison while
the source's posting-month totals and controls keep their original population.
No fixture is operator evidence or a claim of cash, entitlement, or lift.
"""

from copy import deepcopy
from decimal import Decimal
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from analysis import analyze_package  # noqa: E402
from contract import Dataset  # noqa: E402
from test_analysis import PERIOD_END, PERIOD_START, invoice_control  # noqa: E402
from test_billing import (  # noqa: E402
    CLAIM_FLAGS, billed, invoice_edge, sample, service, service_edge,
)


WINDOW_END = "2026-02-05T00:00:00Z"
LATE_POSTING = "2026-02-03T10:00:00Z"
LATE_KNOWLEDGE = "2026-02-03T11:00:00Z"
CORRECTION_KNOWLEDGE = "2026-02-04T12:00:00Z"
FUTURE_KNOWLEDGE = "2026-02-06T00:00:00Z"


def late_invoice(identifier="I1", amount="60", **changes):
    row = billed(identifier, amount, event_at=LATE_POSTING, known_at=LATE_KNOWLEDGE)
    row.update(changes)
    return row


def window_sample(*, posting_start=PERIOD_START, posting_end=WINDOW_END,
                  cut=WINDOW_END, with_window=True, **changes):
    result = sample(cut=cut, **changes)
    result.manifest["format"] = "fwaste-operator-sample-v4"
    if with_window:
        result.manifest["billing_invoice_window"] = {
            "posting_start": posting_start, "posting_end": posting_end,
        }
    return result


def add_reference_export(fixture, rows, *, linked):
    """Declare a separate source's references without conflating its namespace."""
    identifier = "invoice_references"
    spec = deepcopy(fixture.datasets["invoices"].spec)
    spec.update(dataset_id=identifier, source_system="reference-system",
                path=identifier + ".csv", rows=len(rows))
    records = []
    for number, source in enumerate(rows, 1):
        row = deepcopy(source)
        row.update(__dataset__=identifier, __row__=str(number))
        records.append(row)
    fixture.datasets[identifier] = Dataset(spec=spec, rows=records, sha256=spec["sha256"])
    fixture.manifest["files"].append(spec)
    fixture.manifest["joins"].append({
        "id": "reference_clause", "left_dataset": identifier,
        "right_dataset": "clauses", "kind": "invoice_clause",
    })
    if linked:
        links = fixture.datasets["links"]
        for number, row in enumerate(records, 1):
            edge = invoice_edge("LREF" + str(number), row["id"], left_dataset=identifier)
            edge.update(__dataset__="links", __row__=str(len(links.rows) + 1))
            links.rows.append(edge)
        links.spec["rows"] = len(links.rows)
    return fixture


class BillingWindowTests(unittest.TestCase):
    def analyze(self, **changes):
        return analyze_package(window_sample(**changes))

    def case(self, report):
        comparison = report["billing_comparison"]
        self.assertEqual(comparison["status"], "reported")
        self.assertEqual(comparison["case_count"], 1)
        self.assertEqual(len(comparison["cases"]), 1)
        self.assertEqual(sum(comparison["status_counts"].values()), 1)
        result = comparison["cases"][0]
        for target in (comparison, result):
            for flag in CLAIM_FLAGS:
                self.assertIs(target[flag], False)
        return result

    def amount(self, row, field, expected):
        if expected is None:
            self.assertIsNone(row[field])
        else:
            self.assertIsInstance(row[field], str)
            self.assertEqual(Decimal(row[field]), Decimal(expected))

    def incomplete(self, report):
        case = self.case(report)
        self.assertEqual(case["status"], "IncompleteEvidence")
        self.assertTrue(case["blockers"])
        self.assertIsNone(case["difference"])
        self.assertIsNone(case["direction"])
        self.assertEqual(report["billing_comparison"]["candidate_totals"], [])
        return case

    def accounting(self, report, dataset_id="invoices"):
        counts = next(row["row_accounting"] for row in report["datasets"]
                      if row["dataset_id"] == dataset_id)
        self.assertEqual(counts["input"], sum(value for key, value in counts.items()
                                            if key != "input"))
        return counts

    def native_amount(self, report):
        return sum((Decimal(row["amount"]) for row in report["invoice_totals"]), Decimal(0))

    def test_late_primary_invoice_supports_billing_but_not_posting_month_totals(self):
        report = self.analyze(invoices=[late_invoice()])
        case = self.case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amount(case, "expected_amount", "60")
        self.amount(case, "net_billed_amount", "60")
        self.amount(case, "difference", "0")
        self.assertEqual(case["native_primary_invoice_count"], 0)
        self.assertEqual(case["supporting_invoice_count"], 1)
        self.assertEqual(case["late_posting_invoice_count"], 1)
        self.assertEqual(case["included_supporting_invoice_count"], 1)
        self.assertEqual(case["included_late_posting_invoice_count"], 1)
        self.assertEqual(report["invoice_totals"], [])
        self.assertEqual(report["invoice_quality"]["admitted"], 0)
        self.assertEqual(self.accounting(report)["supporting"], 1)
        self.assertEqual(self.accounting(report)["active"], 0)

    def test_report_names_service_native_posting_window_and_knowledge_scopes(self):
        comparison = self.analyze(invoices=[late_invoice()])["billing_comparison"]
        self.assertEqual(comparison["service_period"], {"start": PERIOD_START, "end": PERIOD_END})
        self.assertEqual(comparison["native_invoice_period"], {"start": PERIOD_START, "end": PERIOD_END})
        self.assertEqual(comparison["billing_invoice_window"], {
            "posting_start": PERIOD_START, "posting_end": WINDOW_END,
        })
        self.assertEqual(comparison["as_known_at"], WINDOW_END)
        self.assertEqual(comparison["population"]["invoices"], 1)
        self.assertEqual(comparison["population"]["supporting_invoices"], 1)

    def test_explicit_primary_and_blank_source_roles_allow_late_billing(self):
        for role in ("primary", ""):
            with self.subTest(scope_role=role):
                report = self.analyze(invoices=[late_invoice(scope_role=role)])
                case = self.case(report)
                self.assertEqual(case["status"], "RecordedAmountsAgree")
                self.amount(case, "net_billed_amount", "60")
                self.assertEqual(case["included_supporting_invoice_count"], 1)
                self.assertEqual(report["invoice_totals"], [])

    def test_explicit_source_support_stays_reference_only_when_linked(self):
        report = self.analyze(invoices=[late_invoice(scope_role="support")])
        case = self.incomplete(report)
        self.amount(case, "net_billed_amount", None)
        self.amount(case, "known_net_billed_amount", None)
        self.assertEqual(case["invoice_count"], 1)
        self.assertEqual(case["included_supporting_invoice_count"], 0)
        self.assertEqual(case["included_late_posting_invoice_count"], 0)

    def test_cross_source_reference_copy_cannot_double_the_authoritative_invoice(self):
        fixture = add_reference_export(
            window_sample(invoices=[late_invoice()]),
            [late_invoice(scope_role="support")], linked=True,
        )
        report = analyze_package(fixture)
        case = self.incomplete(report)
        self.amount(case, "expected_amount", "60")
        self.amount(case, "net_billed_amount", None)
        self.amount(case, "known_net_billed_amount", "60")
        self.assertEqual(case["invoice_count"], 2)
        self.assertEqual(case["missing_invoice_amount_count"], 1)
        self.assertEqual(case["included_supporting_invoice_count"], 1)
        self.assertEqual(case["included_late_posting_invoice_count"], 1)
        self.assertEqual(self.accounting(report, "invoice_references")["supporting"], 1)

    def test_unassigned_cross_source_reference_copy_is_not_missing_billable_evidence(self):
        fixture = add_reference_export(
            window_sample(invoices=[late_invoice()]),
            [late_invoice(scope_role="support")], linked=False,
        )
        report = analyze_package(fixture)
        case = self.case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.amount(case, "net_billed_amount", "60")
        self.amount(case, "difference", "0")
        self.assertEqual(case["invoice_count"], 1)
        self.assertNotIn("unassigned_invoice_evidence", case["blockers"])
        self.assertEqual(report["billing_comparison"]["population"]["invoices"], 2)
        self.assertEqual(report["billing_comparison"]["population"]["unmatched_invoices"], 1)

    def test_unassigned_reference_credit_does_not_block_an_authoritative_candidate(self):
        for posting in (LATE_POSTING, WINDOW_END):
            with self.subTest(event_at=posting):
                fixture = add_reference_export(
                    window_sample(invoices=[billed(amount="70")], cut=FUTURE_KNOWLEDGE),
                    [late_invoice("I2", "-10", line_kind="credit", scope_role="support",
                                  event_at=posting, known_at=posting)], linked=False,
                )
                case = self.case(analyze_package(fixture))
                self.assertEqual(case["status"], "OperatorOwesCandidate")
                self.amount(case, "net_billed_amount", "70")
                self.amount(case, "difference", "10")

    def test_signed_adjustments_and_redelivery_count_once_without_changing_native_controls(self):
        credit = late_invoice("I2", "-10", line_kind="credit")
        fixture = window_sample(
            services=[service(quantity="2")],
            invoices=[billed("I1", "70"), credit,
                      late_invoice("I3", "-5", line_kind="refund"), deepcopy(credit)],
            links=[service_edge(), invoice_edge(), invoice_edge("LI2", "I2"),
                   invoice_edge("LI3", "I3"),
                   invoice_edge("LI2-attested", "I2", method="attested")],
        )
        fixture.manifest["controls"] = [invoice_control("70")]
        report = analyze_package(fixture)
        case = self.case(report)
        self.assertEqual(case["status"], "OperatorOwesCandidate")
        self.amount(case, "expected_amount", "40")
        self.amount(case, "net_billed_amount", "55")
        self.amount(case, "difference", "15")
        self.assertEqual(case["invoice_count"], 3)
        self.assertEqual(case["native_primary_invoice_count"], 1)
        self.assertEqual(case["included_late_posting_invoice_count"], 2)
        self.assertEqual(self.accounting(report)["duplicate"], 1)
        self.assertEqual(self.native_amount(report), Decimal("70"))
        self.assertEqual(report["invoice_quality"]["admitted"], 1)
        self.assertEqual(report["controls"][0]["status"], "matched")
        self.amount(report["controls"][0], "actual", "70")
        self.assertEqual(report["completeness"]["status"], "matched_declared_controls")

    def test_early_posting_in_explicit_window_is_supporting_but_not_late(self):
        report = self.analyze(
            posting_start="2025-12-20T00:00:00Z",
            invoices=[late_invoice(event_at="2025-12-20T00:00:00Z",
                                   known_at="2025-12-20T01:00:00Z")],
        )
        case = self.case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        self.assertEqual(case["included_supporting_invoice_count"], 1)
        self.assertEqual(case["late_posting_invoice_count"], 0)
        self.assertEqual(case["included_late_posting_invoice_count"], 0)
        self.assertEqual(report["invoice_totals"], [])

    def test_v4_without_window_preserves_v3_monthly_admission(self):
        for role in ("primary", "support"):
            with self.subTest(scope_role=role):
                fixture = window_sample(with_window=False, invoices=[late_invoice(scope_role=role)])
                report = analyze_package(fixture)
                legacy = deepcopy(fixture)
                legacy.manifest["format"] = "fwaste-operator-sample-v3"
                previous = analyze_package(legacy)
                self.incomplete(report)
                self.assertIsNone(report["billing_comparison"]["billing_invoice_window"])
                self.assertEqual(report["billing_comparison"], previous["billing_comparison"])
                self.assertEqual(report["invoice_totals"], previous["invoice_totals"])
                self.assertEqual(self.accounting(report), self.accounting(previous))

    def test_window_does_not_widen_service_occurrence_population(self):
        report = self.analyze(
            services=[service(event_at=LATE_POSTING, known_at=LATE_KNOWLEDGE)],
            invoices=[late_invoice()],
        )
        case = self.incomplete(report)
        self.assertEqual(case["service_count"], 0)
        self.assertEqual(self.accounting(report, "stops")["out_of_scope"], 1)

    def test_supporting_service_is_not_promoted_by_invoice_window(self):
        report = self.analyze(services=[service(scope_role="support")], invoices=[late_invoice()])
        case = self.incomplete(report)
        self.amount(case, "expected_amount", None)
        self.amount(case, "net_billed_amount", "60")
        self.assertIn("supporting_service", case["blockers"])

    def test_unassigned_late_charge_cannot_be_inferred_from_account_and_agreement(self):
        report = self.analyze(invoices=[late_invoice()], links=[service_edge()])
        case = self.incomplete(report)
        self.assertEqual(case["invoice_count"], 0)
        self.amount(case, "net_billed_amount", None)
        self.assertIn("unassigned_invoice_evidence", case["blockers"])

    def test_unassigned_late_credit_blocks_false_overbilling_for_primary_source_roles(self):
        for role in ("primary", ""):
            with self.subTest(scope_role=role):
                report = self.analyze(invoices=[billed(amount="70"),
                    late_invoice("I2", "-10", line_kind="credit", scope_role=role)])
                case = self.incomplete(report)
                self.assertEqual(case["invoice_count"], 1)
                self.assertIn("unassigned_invoice_evidence", case["blockers"])
                self.assertEqual(self.native_amount(report), Decimal("70"))

    def test_known_quarantined_late_credit_is_not_silently_omitted(self):
        report = self.analyze(invoices=[billed(amount="70"),
            late_invoice("I2", "-10", line_kind="credit"),
            late_invoice("I2", "-20", line_kind="credit")])
        case = self.incomplete(report)
        self.assertIn("unassigned_invoice_evidence", case["blockers"])
        self.assertEqual(self.accounting(report)["quarantined"], 2)

    def test_known_credit_outside_chosen_window_still_blocks_incomplete_comparison(self):
        for posting in ("2025-12-31T23:59:59Z", WINDOW_END):
            for role in ("primary", ""):
                with self.subTest(event_at=posting, scope_role=role):
                    report = self.analyze(cut=FUTURE_KNOWLEDGE,
                        invoices=[billed(amount="70"), late_invoice("I2", "-10",
                            line_kind="credit", event_at=posting, known_at=posting,
                            scope_role=role)])
                    case = self.incomplete(report)
                    self.assertIn("unassigned_invoice_evidence", case["blockers"])
                    self.assertEqual(case["invoice_count"], 1)
                    self.assertEqual(self.native_amount(report), Decimal("70"))

    def test_posting_end_is_exclusive_for_authoritative_source_invoice(self):
        report = self.analyze(invoices=[late_invoice(event_at=WINDOW_END, known_at=WINDOW_END)])
        case = self.incomplete(report)
        self.assertEqual(self.accounting(report)["out_of_scope"], 1)
        self.assertEqual(case["invoice_count"], 0)
        self.assertEqual(case["included_supporting_invoice_count"], 0)

    def test_unrelated_unassigned_late_credit_does_not_poison_known_case(self):
        for changes in (
            {"account_id": "another-account"},
            {"agreement_id": "another-agreement"},
            {"service_start": PERIOD_END, "service_end": "2026-03-01T00:00:00Z"},
        ):
            with self.subTest(changes=changes):
                report = self.analyze(invoices=[billed(amount="70"),
                    late_invoice("I2", "-10", line_kind="credit", **changes)])
                case = self.case(report)
                self.assertEqual(case["status"], "OperatorOwesCandidate")
                self.amount(case, "difference", "10")

    def test_linked_late_line_needs_matching_scope_currency_basis_and_full_service_period(self):
        for changes in (
            {"account_id": "another-account"},
            {"agreement_id": "another-agreement"},
            {"currency": "EUR"},
            {"price_basis": "PostedSchedule"},
            {"line_kind": "tax"},
            {"service_start": "2026-01-02T00:00:00Z"},
            {"service_end": "2026-02-02T00:00:00Z"},
        ):
            with self.subTest(changes=changes):
                report = self.analyze(invoices=[late_invoice(**changes)])
                case = self.incomplete(report)
                self.amount(case, "net_billed_amount", None)
                self.assertEqual(case["included_supporting_invoice_count"], 0)

    def test_late_money_uses_exact_signed_validator_instead_of_unchecked_support_sum(self):
        for changes in (
            {"amount": "60.0000001"},
            {"amount": "NaN"},
            {"amount": "5", "line_kind": "credit"},
            {"amount": "5", "line_kind": "refund"},
        ):
            with self.subTest(changes=changes):
                case = self.incomplete(self.analyze(invoices=[late_invoice(**changes)]))
                self.assertIn("invalid_invoice_amount", case["blockers"])
                self.assertEqual(case["included_late_posting_invoice_count"], 0)

    def test_explicit_zero_late_amount_and_zero_actual_quantity_are_valid_observations(self):
        report = self.analyze(services=[service(quantity="0")], invoices=[late_invoice(amount="0")])
        case = self.case(report)
        self.assertEqual(case["status"], "RecordedAmountsAgree")
        for field in ("expected_amount", "net_billed_amount", "difference"):
            self.amount(case, field, "0")
        self.assertEqual(case["included_late_posting_invoice_count"], 1)

    def test_future_conflicting_credit_histories_do_not_poison_the_earlier_cut(self):
        rows = [billed(amount="70"), late_invoice("I2", "-10", line_kind="credit"),
                late_invoice("I2", "-20", line_kind="credit", known_at=FUTURE_KNOWLEDGE),
                late_invoice("I2", "-30", line_kind="credit", known_at=FUTURE_KNOWLEDGE)]
        links = [service_edge(), invoice_edge(), invoice_edge("LI2", "I2")]
        earlier = self.analyze(invoices=rows, links=links)
        self.assertEqual(self.case(earlier)["status"], "RecordedAmountsAgree")
        self.amount(self.case(earlier), "net_billed_amount", "60")
        self.assertEqual(self.accounting(earlier)["future"], 2)
        self.assertEqual(self.accounting(earlier)["quarantined"], 0)
        later = self.analyze(invoices=rows, links=links, cut=FUTURE_KNOWLEDGE)
        self.incomplete(later)
        self.assertEqual(self.accounting(later)["quarantined"], 3)

    def test_late_credit_correction_changes_service_comparison_only_when_known(self):
        rows = [billed(amount="70"), late_invoice("I2", "-5", line_kind="credit"),
                late_invoice("I2", "-10", line_kind="credit", revision="v2",
                             supersedes="v1", known_at=CORRECTION_KNOWLEDGE)]
        links = [service_edge(), invoice_edge(), invoice_edge("LI2", "I2")]
        earlier = self.analyze(invoices=rows, links=links,
                               posting_end="2026-02-04T00:00:00Z", cut="2026-02-04T00:00:00Z")
        later = self.analyze(invoices=rows, links=links, posting_end="2026-02-04T00:00:00Z")
        self.assertEqual(self.case(earlier)["status"], "OperatorOwesCandidate")
        self.amount(self.case(earlier), "difference", "5")
        self.assertEqual(self.case(later)["status"], "RecordedAmountsAgree")
        self.amount(self.case(later), "net_billed_amount", "60")
        self.assertEqual(earlier["invoice_totals"], later["invoice_totals"])
        self.assertEqual(self.native_amount(later), Decimal("70"))
        self.assertEqual(self.accounting(later)["superseded"], 1)

    def test_retracted_assignment_of_live_late_credit_blocks_candidate(self):
        rows = [billed(amount="70"), late_invoice("I2", "-10", line_kind="credit")]
        edges = [service_edge(), invoice_edge(), invoice_edge("LI2", "I2"),
                 invoice_edge("LI2", "I2", revision="v2", supersedes="v1", status="void",
                              known_at=CORRECTION_KNOWLEDGE)]
        earlier = self.analyze(invoices=rows, links=edges,
                               posting_end="2026-02-04T00:00:00Z", cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.case(earlier)["status"], "RecordedAmountsAgree")
        later = self.analyze(invoices=rows, links=edges, posting_end="2026-02-04T00:00:00Z")
        self.assertIn("unassigned_invoice_evidence", self.incomplete(later)["blockers"])
        self.assertEqual(self.accounting(later, "links")["voided"], 1)

    def test_void_credit_and_void_assignment_remove_only_the_retracted_observation(self):
        rows = [billed(amount="70"), late_invoice("I2", "-10", line_kind="credit"),
                late_invoice("I2", "-10", line_kind="credit", revision="v2", supersedes="v1",
                             status="void", known_at=CORRECTION_KNOWLEDGE)]
        edges = [service_edge(), invoice_edge(), invoice_edge("LI2", "I2"),
                 invoice_edge("LI2", "I2", revision="v2", supersedes="v1", status="void",
                              known_at=CORRECTION_KNOWLEDGE)]
        earlier = self.analyze(invoices=rows, links=edges,
                               posting_end="2026-02-04T00:00:00Z", cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.case(earlier)["status"], "RecordedAmountsAgree")
        later = self.analyze(invoices=rows, links=edges, posting_end="2026-02-04T00:00:00Z")
        case = self.case(later)
        self.assertEqual(case["status"], "OperatorOwesCandidate")
        self.amount(case, "net_billed_amount", "70")
        self.amount(case, "difference", "10")
        self.assertEqual(case["invoice_count"], 1)
        self.assertEqual(self.accounting(later)["voided"], 1)

    def test_missing_source_knowledge_uses_extraction_before_late_line_admission(self):
        rows = [billed(amount="70"), late_invoice("I2", "-10", line_kind="credit", known_at="")]
        edges = [service_edge(), invoice_edge(),
                 invoice_edge("LI2", "I2", known_at=FUTURE_KNOWLEDGE)]
        earlier = self.analyze(invoices=rows, links=edges)
        case = self.case(earlier)
        self.assertEqual(case["status"], "OperatorOwesCandidate")
        self.amount(case, "difference", "10")
        self.assertEqual(self.accounting(earlier)["future"], 1)
        later = self.analyze(invoices=rows, links=edges, cut=FUTURE_KNOWLEDGE)
        self.assertEqual(self.case(later)["status"], "RecordedAmountsAgree")
        self.amount(self.case(later), "net_billed_amount", "60")

    def test_inferred_late_invoice_relationship_cannot_supply_a_billed_amount(self):
        report = self.analyze(invoices=[late_invoice()],
            links=[service_edge(), invoice_edge(method="inferred")])
        case = self.case(report)
        self.assertEqual(case["status"], "AmbiguousRelationships")
        self.amount(case, "net_billed_amount", None)
        self.amount(case, "difference", None)
        self.assertEqual(case["included_supporting_invoice_count"], 0)
        self.assertEqual(report["billing_comparison"]["candidate_totals"], [])


if __name__ == "__main__":
    unittest.main()
