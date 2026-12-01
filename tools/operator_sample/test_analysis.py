"""Adversarial fixtures for operator sample analysis, independent of file decoding.

All records are synthetic. These checks exercise the public report contract and
never assert that a real operator consented or that a field gate passed.
"""

from copy import deepcopy
from decimal import Decimal
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from contract import Dataset, Package  # noqa: E402
from analysis import analyze_package  # noqa: E402


PERIOD_START = "2026-01-01T00:00:00Z"
PERIOD_END = "2026-02-01T00:00:00Z"
CUT = "2026-02-01T00:00:00Z"
EXTRACTED = "2026-02-06T00:00:00Z"
SHORT_TON_UG = 907_184_740_000


def occurrence(identifier, **changes):
    row = {
        "id": identifier,
        "revision": "v1",
        "event_at": "2026-01-15T10:00:00Z",
        "known_at": "2026-01-15T11:00:00Z",
        "status": "active",
        "supersedes": "",
    }
    row.update(changes)
    return row


def ticket(identifier="T1", net="10", **changes):
    row = occurrence(
        identifier, gross=str(Decimal(net) + Decimal("2")), tare="2", net=net,
        unit="st", resolution="0.001", mass_basis="AsReceived",
        scale_class="CertifiedStatic", tare_source="weighed", lane_id="lane-1",
        site_id="site-1", truck_id="truck-1", movement="inbound",
        material_code="msw", role="Waste",
    )
    row.update(changes)
    return row


def stop(identifier="S1", **changes):
    row = occurrence(
        identifier, route_id="route-1", route_day_id="route-1-20260115",
        truck_id="truck-1", stop_sequence="1", account_id="account-" + identifier,
        planned_or_actual="actual", service_kind="Lift", service_quantity="1",
        service_unit="lift",
    )
    row.update(changes)
    return row


def invoice(identifier="I1", amount="100.00", **changes):
    row = occurrence(
        identifier, account_id="account-S1", invoice_id="invoice-1",
        line_kind="base", amount=amount, currency="USD", price_basis="Contracted",
    )
    row.update(changes)
    return row


def link(identifier, left_id, right_id, **changes):
    row = {
        "id": identifier, "left_dataset": "stops", "left_id": left_id,
        "right_dataset": "tickets", "right_id": right_id,
        "relation_kind": "stop_ticket", "method": "direct",
        "known_at": "2026-01-16T00:00:00Z",
    }
    row.update(changes)
    return row


def mass_control(amount="10", unit="st"):
    return {"dataset_id": "tickets", "kind": "net_mass", "amount": amount,
            "unit": unit, "basis": "AsReceived", "movement": "inbound"}


def invoice_control(amount="100"):
    return {"dataset_id": "invoices", "kind": "invoice_amount", "amount": amount,
            "unit": "USD", "basis": "nominal", "price_basis": "Contracted"}


def package(*, tickets=(), stops=(), invoices=(), placements=(), links=(),
            as_known_at=CUT, joins=None, controls=None, provenance="synthetic"):
    datasets = {}
    files = []
    for kind, data in (("tickets", tickets), ("stops", stops),
                       ("invoices", invoices), ("placements", placements),
                       ("links", links)):
        # Include empty families: the denominator is then explicitly zero.
        spec = {
            "dataset_id": kind, "kind": kind,
            "source_system": "synthetic-test-source", "path": kind + ".csv",
            "rows": len(data), "sha256": "a" * 64, "columns": {},
        }
        rows = []
        for number, source_row in enumerate(data, 1):
            row = deepcopy(source_row)
            row.update(__row__=str(number), __dataset__=kind)
            rows.append(row)
        datasets[kind] = Dataset(spec=spec, rows=rows, sha256="a" * 64)
        files.append(spec)
    manifest = {
        "format": "fwaste-operator-sample-v1", "sample_id": "synthetic-month",
        "tenant_id": "synthetic-tenant", "provenance": provenance,
        "period_start": PERIOD_START, "period_end": PERIOD_END,
        "as_known_at": as_known_at, "extracted_at": EXTRACTED, "files": files,
        "joins": joins if joins is not None else [{
            "id": "stop_ticket", "left_dataset": "stops",
            "right_dataset": "tickets", "kind": "stop_ticket",
        }],
    }
    if controls is not None:
        manifest["controls"] = deepcopy(controls)
    return Package(manifest=manifest, manifest_sha256="b" * 64,
                   authorization_sha256="c" * 64, datasets=datasets,
                   received_at=EXTRACTED)


class AnalysisContractTests(unittest.TestCase):
    def analyze(self, **data):
        return analyze_package(package(**data))

    def mass(self, report, basis="AsReceived", movement="inbound"):
        matches = [row for row in report["ticket_totals"]
                   if row["mass_basis"] == basis and row["movement"] == movement]
        for row in matches:
            self.assertIsInstance(row["mass_ug"], str)
        return sum(int(row["mass_ug"]) for row in matches)

    def accounting(self, report, dataset_id):
        return next(row["row_accounting"] for row in report["datasets"]
                    if row["dataset_id"] == dataset_id)

    def join(self, report):
        return next(row for row in report["joins"] if row["id"] == "stop_ticket")

    def codes(self, report):
        return {issue["code"] for issue in report["issues"]}

    def test_future_correction_does_not_leak_into_old_cut(self):
        original = ticket()
        revised = ticket(net="12", revision="v2", supersedes="v1",
                         known_at="2026-02-03T00:00:00Z")
        past = self.analyze(tickets=[revised, original])
        later = self.analyze(tickets=[revised, original],
                             as_known_at="2026-02-04T00:00:00Z")
        self.assertEqual(self.mass(past), 10 * SHORT_TON_UG)
        self.assertEqual(self.accounting(past, "tickets")["future"], 1)
        self.assertEqual(self.mass(later), 12 * SHORT_TON_UG)
        self.assertEqual(self.accounting(later, "tickets")["superseded"], 1)

    def test_future_conflict_cannot_poison_a_past_projection(self):
        original = ticket()
        future_a = ticket(net="12", revision="v2", supersedes="v1",
                          known_at="2026-02-03T00:00:00Z")
        future_b = dict(future_a, net="14", gross="16")
        report = self.analyze(tickets=[original, future_a, future_b])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)
        self.assertEqual(self.accounting(report, "tickets")["future"], 2)

    def test_void_revision_removes_previously_measured_ticket(self):
        report = self.analyze(tickets=[ticket(), ticket(
            revision="v2", supersedes="v1", status="void",
            known_at="2026-01-20T00:00:00Z")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(self.accounting(report, "tickets")["voided"], 1)
        self.assertEqual(report["ticket_quality"]["active"], 0)

    def test_current_correction_moves_event_outside_selected_month(self):
        report = self.analyze(tickets=[ticket(), ticket(
            revision="v2", supersedes="v1", event_at=PERIOD_END, known_at=CUT)])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(self.accounting(report, "tickets")["out_of_scope"], 1)

    def test_duplicate_redelivery_is_not_a_second_occurrence(self):
        report = self.analyze(tickets=[ticket(), ticket()])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)
        self.assertEqual(self.accounting(report, "tickets")["duplicate"], 1)
        self.assertEqual(report["ticket_quality"]["measured"], 1)

    def test_distinct_occurrences_with_identical_amounts_both_count(self):
        report = self.analyze(tickets=[ticket("T1"), ticket("T2")])
        self.assertEqual(self.mass(report), 20 * SHORT_TON_UG)
        self.assertEqual(report["ticket_quality"]["measured"], 2)

    def test_conflicting_reused_revision_is_quarantined(self):
        report = self.analyze(tickets=[ticket(), ticket(net="11")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(self.accounting(report, "tickets")["quarantined"], 2)
        self.assertIn("FWASTE-REF-532", self.codes(report))

    def test_branching_corrections_do_not_choose_a_last_writer(self):
        report = self.analyze(tickets=[ticket(), ticket(
            net="11", revision="v2a", supersedes="v1",
            known_at="2026-01-20T00:00:00Z"), ticket(
            net="12", revision="v2b", supersedes="v1",
            known_at="2026-01-21T00:00:00Z")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(self.accounting(report, "tickets")["quarantined"], 3)

    def test_missing_predecessor_cannot_be_silently_accepted(self):
        report = self.analyze(tickets=[ticket(revision="v2", supersedes="missing")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(self.accounting(report, "tickets")["quarantined"], 1)

    def test_supersession_uses_parent_edges_not_lexical_revision_order(self):
        report = self.analyze(tickets=[
            ticket(revision="z-original"),
            ticket(net="12", revision="a-corrected", supersedes="z-original",
                   known_at="2026-01-20T00:00:00Z"),
        ])
        self.assertEqual(self.mass(report), 12 * SHORT_TON_UG)
        self.assertEqual(self.accounting(report, "tickets")["superseded"], 1)

    def test_backward_source_knowledge_time_quarantines_chain(self):
        report = self.analyze(tickets=[ticket(known_at="2026-01-25T00:00:00Z"),
                                      ticket(revision="v2", supersedes="v1",
                                             known_at="2026-01-20T00:00:00Z")])
        self.assertEqual(self.mass(report), 0)

    def test_missing_knowledge_time_uses_extraction_not_event_time(self):
        record = ticket()
        del record["known_at"]
        historical = self.analyze(tickets=[record])
        current = self.analyze(tickets=[record], as_known_at=EXTRACTED)
        self.assertEqual(self.mass(historical), 0)
        self.assertEqual(self.accounting(historical, "tickets")["future"], 1)
        self.assertEqual(self.mass(current), 10 * SHORT_TON_UG)
        dataset = next(row for row in current["datasets"] if row["dataset_id"] == "tickets")
        self.assertEqual(dataset["missing_known_at_rows"], 1)

    def test_cutoff_is_inclusive_and_period_end_is_exclusive(self):
        report = self.analyze(tickets=[
            ticket("known-on-cut", known_at=CUT),
            ticket("outside-month", event_at=PERIOD_END, known_at=CUT),
            ticket("before-month", event_at="2025-12-31T23:59:59Z"),
        ])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)
        self.assertEqual(self.accounting(report, "tickets")["out_of_scope"], 2)

    def test_time_offsets_are_compared_as_instants(self):
        report = self.analyze(tickets=[ticket(
            event_at="2025-12-31T19:00:00-05:00",
            known_at="2026-01-31T19:00:00-05:00")])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)

    def test_exact_mixed_unit_conversion_and_large_integer_output(self):
        report = self.analyze(tickets=[
            ticket("st", "1"), ticket("lb", "2000", unit="lb", resolution="0.1"),
            ticket("t", "1", unit="t"), ticket("kg", "1000", unit="kg", resolution="1"),
        ])
        self.assertEqual(self.mass(report), 2 * SHORT_TON_UG + 2_000_000_000_000)
        large = self.analyze(tickets=[ticket(net="1000000")])
        self.assertEqual(self.mass(large), 1_000_000 * SHORT_TON_UG)

    def test_different_mass_bases_and_movements_are_not_combined(self):
        report = self.analyze(tickets=[
            ticket("received", "10"), ticket("dry", "2", mass_basis="Dry"),
            ticket("outbound", "3", movement="outbound"),
            ticket("internal", "5", movement="internal"),
        ])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)
        self.assertEqual(self.mass(report, basis="Dry"), 2 * SHORT_TON_UG)
        self.assertEqual(self.mass(report, movement="outbound"), 3 * SHORT_TON_UG)
        self.assertEqual(self.mass(report, movement="internal"), 5 * SHORT_TON_UG)

    def test_unknown_ton_and_sub_microgram_quantum_are_not_admitted(self):
        report = self.analyze(tickets=[ticket("ambiguous", unit="ton"),
                                      ticket("submicro", "1", unit="lb", resolution="0.01")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(report["ticket_quality"]["quarantined"], 2)
        self.assertIn("FWASTE-REF-100", self.codes(report))
        self.assertIn("FWASTE-REF-126", self.codes(report))

    def test_missing_mandatory_ticket_metadata_is_quarantined(self):
        for field in ("lane_id", "scale_class", "tare_source"):
            with self.subTest(field=field):
                record = ticket()
                del record[field]
                report = self.analyze(tickets=[record])
                self.assertEqual(self.mass(report), 0)
                self.assertEqual(report["ticket_quality"]["quarantined"], 1)
                self.assertIn("FWASTE-REF-254", self.codes(report))

    def test_estimated_and_unscaled_records_do_not_enter_custody_totals(self):
        report = self.analyze(tickets=[ticket("measured"),
                                      ticket("estimate", scale_class="Estimated"),
                                      ticket("volume", scale_class="VolumeDerived"),
                                      ticket("unscaled", scale_class="Unscaled")])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)
        self.assertEqual(report["ticket_quality"]["measured"], 1)
        self.assertEqual(report["ticket_quality"]["estimated"], 2)
        self.assertEqual(report["ticket_quality"]["unscaled"], 1)

    def test_in_motion_requires_a_positive_tolerance(self):
        for tolerance in (None, "0", "-1"):
            with self.subTest(tolerance=tolerance):
                record = ticket(scale_class="InMotion")
                if tolerance is not None:
                    record["tolerance_ppm"] = tolerance
                report = self.analyze(tickets=[record])
                self.assertEqual(self.mass(report), 0)
                self.assertEqual(report["ticket_quality"]["quarantined"], 1)
        report = self.analyze(tickets=[ticket(scale_class="InMotion", tolerance_ppm="500")])
        self.assertEqual(self.mass(report), 10 * SHORT_TON_UG)

    def test_signed_scale_residual_is_not_replaced_with_zero(self):
        report = self.analyze(tickets=[ticket(net="8", gross="10", tare="3")])
        self.assertEqual(self.mass(report), 8 * SHORT_TON_UG)
        self.assertEqual(report["ticket_totals"][0]["gross_minus_tare_minus_net_ug"],
                         str(-SHORT_TON_UG))

    def test_measurement_quarantine_does_not_hide_observed_membership(self):
        record = ticket()
        del record["lane_id"]
        report = self.analyze(tickets=[record], stops=[stop()],
                              links=[link("L1", "S1", "T1")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(report["ticket_quality"]["quarantined"], 1)
        joined = self.join(report)
        self.assertEqual(joined["observed_pairs"], 1)
        self.assertEqual(joined["right"]["eligible"], 1)
        self.assertEqual(joined["right"]["matched"], 1)

    def test_many_to_many_join_has_distinct_denominators_and_no_mass_inflation(self):
        report = self.analyze(
            tickets=[ticket("T1", "10"), ticket("T2", "20"), ticket("T3", "5")],
            stops=[stop("S" + str(i)) for i in range(1, 6)],
            links=[
                link("L1", "S1", "T1"), link("L2", "S2", "T1"),
                link("L3", "S2", "T2"), link("L4", "S3", "T2", method="attested"),
                link("L5", "S1", "T1"),
                link("L6", "S4", "T1", method="inferred", candidate_set="C1"),
                link("L7", "S4", "T3", method="inferred", candidate_set="C1"),
            ],
        )
        joined = self.join(report)
        self.assertEqual(joined["observed_pairs"], 4)
        self.assertEqual(joined["direct_pairs"], 3)
        self.assertEqual(joined["attested_pairs"], 1)
        self.assertEqual(joined["inferred_pairs"], 2)
        self.assertEqual(joined["duplicate_evidence"], 1)
        self.assertEqual(joined["left"]["eligible"], 5)
        self.assertEqual(joined["left"]["matched"], 3)
        self.assertEqual(joined["left"]["unmatched"], 2)
        self.assertEqual(joined["right"]["eligible"], 3)
        self.assertEqual(joined["right"]["matched"], 2)
        self.assertEqual(joined["right"]["unmatched"], 1)
        self.assertEqual(joined["left"]["degree_histogram"], {"0": 2, "1": 2, "2": 1})
        self.assertEqual(joined["right"]["degree_histogram"], {"0": 1, "2": 2})
        self.assertEqual(self.mass(report), 35 * SHORT_TON_UG)
        self.assertIs(report["per_account_mass_claim"], False)

    def test_direct_observation_dominates_other_evidence_for_same_pair(self):
        report = self.analyze(tickets=[ticket()], stops=[stop()], links=[
            link("L1", "S1", "T1", method="inferred", candidate_set="C1"),
            link("L2", "S1", "T1", method="attested"), link("L3", "S1", "T1"),
        ])
        joined = self.join(report)
        self.assertEqual(joined["observed_pairs"], 1)
        self.assertEqual(joined["direct_pairs"], 1)
        self.assertEqual(joined["attested_pairs"], 0)
        self.assertEqual(joined["inferred_pairs"], 0)
        self.assertEqual(joined["left"]["ambiguous"], 0)

    def test_orphan_wrong_relation_and_future_edges_cannot_improve_coverage(self):
        report = self.analyze(tickets=[ticket()], stops=[stop()], links=[
            link("orphan", "missing-stop", "T1"),
            link("wrong", "S1", "T1", relation_kind="invoice_ticket"),
            link("future", "S1", "T1", known_at="2026-02-03T00:00:00Z"),
        ])
        joined = self.join(report)
        self.assertEqual(joined["observed_pairs"], 0)
        self.assertEqual(joined["left"]["matched"], 0)
        self.assertEqual(joined["right"]["matched"], 0)
        self.assertEqual(joined["orphan_edges"], 1)
        self.assertGreaterEqual(joined["invalid_edges"], 1)
        self.assertEqual(joined["future_edges"], 1)

    def test_conflicting_link_occurrence_does_not_choose_first_candidate(self):
        report = self.analyze(tickets=[ticket("T1"), ticket("T2")], stops=[stop()], links=[
            link("L1", "S1", "T1"), link("L1", "S1", "T2"),
        ])
        self.assertEqual(self.join(report)["observed_pairs"], 0)
        self.assertIn("FWASTE-REF-532", self.codes(report))

    def test_credit_lines_currency_and_price_basis_stay_separate(self):
        report = self.analyze(invoices=[
            invoice("base", "9007199254740993.01"),
            invoice("credit", "-12.34", line_kind="credit"),
            invoice("cad", "50.00", currency="CAD"),
            invoice("internal", "20.00", price_basis="Internal"),
        ])
        totals = {(row["currency"], row["price_basis"], row["line_kind"]): row
                  for row in report["invoice_totals"]}
        self.assertEqual(len(totals), 4)
        expected = {("USD", "Contracted", "base"): Decimal("9007199254740993.01"),
                    ("USD", "Contracted", "credit"): Decimal("-12.34"),
                    ("CAD", "Contracted", "base"): Decimal("50.00"),
                    ("USD", "Internal", "base"): Decimal("20.00")}
        for key, value in expected.items():
            with self.subTest(key=key):
                self.assertIsInstance(totals[key]["amount"], str)
                self.assertEqual(Decimal(totals[key]["amount"]), value)
                self.assertEqual(totals[key]["lines"], 1)

    def test_invoice_correction_and_void_do_not_double_count(self):
        report = self.analyze(invoices=[
            invoice("I1", "100.00"),
            invoice("I1", "125.00", revision="v2", supersedes="v1",
                    known_at="2026-01-20T00:00:00Z"),
            invoice("I2", "50.00"),
            invoice("I2", "50.00", revision="v2", supersedes="v1", status="void",
                    known_at="2026-01-20T00:00:00Z"),
        ])
        self.assertEqual(sum(Decimal(row["amount"]) for row in report["invoice_totals"]),
                         Decimal("125.00"))
        self.assertEqual(report["invoice_quality"]["admitted"], 1)

    def test_out_of_period_support_invoice_is_joinable_without_monthly_amount(self):
        report = self.analyze(
            tickets=[ticket()],
            invoices=[
                invoice("primary", "100.00"),
                invoice("support", "750.00", scope_role="support",
                        event_at="2025-12-20T00:00:00Z"),
            ],
            links=[link("L1", "support", "T1", left_dataset="invoices",
                        relation_kind="invoice_ticket")],
            joins=[{"id": "invoice_ticket", "left_dataset": "invoices",
                    "right_dataset": "tickets", "kind": "invoice_ticket"}],
        )
        self.assertEqual(sum(Decimal(row["amount"]) for row in report["invoice_totals"]),
                         Decimal("100.00"))
        joined = report["joins"][0]
        self.assertEqual(joined["observed_pairs"], 1)
        self.assertEqual(joined["left"]["eligible"], 2)
        self.assertEqual(joined["left"]["eligible_primary"], 1)
        self.assertEqual(joined["left"]["eligible_supporting"], 1)
        self.assertEqual(joined["left"]["matched"], 1)
        self.assertEqual(self.accounting(report, "invoices")["supporting"], 1)
        self.assertEqual(self.accounting(report, "invoices")["active"], 1)

    def test_unknown_scope_role_cannot_bypass_monthly_projection(self):
        report = self.analyze(tickets=[ticket(scope_role="other")])
        self.assertEqual(self.mass(report), 0)
        self.assertEqual(self.accounting(report, "tickets")["quarantined"], 1)

    def test_row_accounting_partitions_every_physical_input_row(self):
        report = self.analyze(tickets=[
            ticket("duplicate"), ticket("duplicate"),
            ticket("old"), ticket("old", revision="v2", supersedes="v1",
                                  known_at="2026-01-20T00:00:00Z"),
            ticket("void", status="void"),
            ticket("future", known_at="2026-02-03T00:00:00Z"),
            ticket("outside", event_at=PERIOD_END, known_at=CUT),
            ticket("bad", revision="v2", supersedes="absent"),
        ])
        categories = ("duplicate", "future", "quarantined", "superseded",
                      "voided", "out_of_scope", "supporting", "active")
        for dataset in report["datasets"]:
            with self.subTest(dataset=dataset["dataset_id"]):
                accounting = dataset["row_accounting"]
                self.assertEqual(sum(accounting[key] for key in categories), accounting["input"])
        counts = self.accounting(report, "tickets")
        self.assertEqual(counts["input"], 8)
        self.assertEqual(counts["active"], 2)

    def test_input_order_does_not_change_amounts_or_join_statistics(self):
        data = package(
            tickets=[ticket("T1"), ticket("T2", "20"), ticket(
                "T1", "12", revision="v2", supersedes="v1",
                known_at="2026-01-20T00:00:00Z")],
            stops=[stop("S1"), stop("S2")],
            links=[link("L1", "S1", "T1"), link("L2", "S2", "T1"),
                   link("L3", "S2", "T2")],
        )
        first = analyze_package(data)
        for dataset in data.datasets.values():
            dataset.rows.reverse()
        second = analyze_package(data)
        self.assertEqual(first["ticket_totals"], second["ticket_totals"])
        self.assertEqual(first["joins"], second["joins"])

    def test_report_does_not_claim_gate_completion_or_financial_lift(self):
        for provenance in ("synthetic", "operator"):
            with self.subTest(provenance=provenance):
                report = self.analyze(tickets=[ticket()], provenance=provenance)
                for field in ("field_checkpoint_met", "production_admission_performed",
                              "financial_lift_claim", "per_account_mass_claim"):
                    self.assertIs(report[field], False)
                self.assertIs(report["completeness"]["independently_attested"], False)
                self.assertEqual(report["completeness"]["status"], "unverified")

    def test_declared_controls_match_exact_units_and_signed_invoice_native_grain(self):
        report = self.analyze(
            tickets=[ticket("st", "1"), ticket("lb", "2000", unit="lb", resolution="0.1")],
            invoices=[invoice("base", "100.01"), invoice("credit", "-0.01", line_kind="credit"),
                      invoice("cad", "700.00", currency="CAD"),
                      invoice("internal", "800.00", price_basis="Internal")],
            controls=[mass_control("4000", "lb"), invoice_control("100.000000")],
        )
        mass, money = report["controls"]
        self.assertEqual(mass["status"], "matched")
        self.assertEqual(mass["comparison_unit"], "ug")
        self.assertEqual(mass["actual"], str(2 * SHORT_TON_UG))
        self.assertEqual(mass["expected"], str(2 * SHORT_TON_UG))
        self.assertEqual(mass["residual"], "0")
        self.assertEqual(money["status"], "matched")
        self.assertEqual(money["comparison_unit"], "USD")
        self.assertEqual(Decimal(money["actual"]), Decimal("100"))
        self.assertEqual(Decimal(money["residual"]), Decimal("0"))
        self.assertEqual(report["completeness"]["status"], "matched_declared_controls")
        self.assertIs(report["completeness"]["independently_attested"], False)
        self.assertIs(report["field_checkpoint_met"], False)

    def test_control_mismatch_retains_signed_mass_and_money_residuals(self):
        report = self.analyze(tickets=[ticket()], invoices=[invoice(amount="99.99")],
                              controls=[mass_control("12"), invoice_control("100")])
        mass, money = report["controls"]
        self.assertEqual(mass["status"], "mismatch")
        self.assertEqual(mass["residual"], str(-2 * SHORT_TON_UG))
        self.assertEqual(money["status"], "mismatch")
        self.assertEqual(Decimal(money["residual"]), Decimal("-0.01"))
        self.assertEqual(report["completeness"]["status"], "mismatch")
        self.assertIn("FWASTE-REF-509", self.codes(report))

    def test_measurement_or_history_quarantine_cannot_match_zero_control(self):
        missing_metadata = ticket()
        del missing_metadata["lane_id"]
        cases = ([missing_metadata], [ticket(), ticket(net="11")])
        for records in cases:
            with self.subTest(records=len(records)):
                report = self.analyze(tickets=records, controls=[mass_control("0")])
                control = report["controls"][0]
                self.assertEqual(control["actual"], "0")
                self.assertEqual(control["expected"], "0")
                self.assertNotEqual(control["status"], "matched")
                self.assertNotEqual(report["completeness"]["status"], "matched_declared_controls")
                self.assertIn("FWASTE-REF-509", self.codes(report))

    def test_invoice_quarantine_cannot_match_zero_control(self):
        report = self.analyze(invoices=[invoice(amount="12", line_kind="credit")],
                              controls=[invoice_control("0")])
        self.assertEqual(report["invoice_quality"]["quarantined"], 1)
        control = report["controls"][0]
        self.assertEqual(control["actual"], "0")
        self.assertNotEqual(control["status"], "matched")
        self.assertNotEqual(report["completeness"]["status"], "matched_declared_controls")

    def test_controls_exclude_support_and_out_of_period_primary_rows(self):
        report = self.analyze(
            tickets=[ticket("primary"),
                     ticket("support", "50", scope_role="support", event_at="2025-12-20T00:00:00Z"),
                     ticket("outside", "70", event_at=PERIOD_END, known_at=CUT)],
            invoices=[invoice("primary"),
                      invoice("support", "750", scope_role="support", event_at="2025-12-20T00:00:00Z"),
                      invoice("outside", "600", event_at=PERIOD_END, known_at=CUT)],
            controls=[mass_control("10"), invoice_control("100")],
        )
        self.assertEqual([control["status"] for control in report["controls"]],
                         ["matched", "matched"])
        self.assertEqual(report["controls"][0]["actual"], str(10 * SHORT_TON_UG))
        self.assertEqual(Decimal(report["controls"][1]["actual"]), Decimal("100"))
        self.assertEqual(report["completeness"]["status"], "matched_declared_controls")


if __name__ == "__main__":
    unittest.main()
