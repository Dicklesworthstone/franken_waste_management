"""Independent recorded-amount comparisons over synthetic placement graphs."""

from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from analysis import analyze_package  # noqa: E402
from test_analysis import CUT, SHORT_TON_UG, link, occurrence, package, ticket  # noqa: E402


PLACEMENT_JOIN = {
    "id": "ticket_placement", "left_dataset": "tickets",
    "right_dataset": "placements", "kind": "ticket_placement",
}


def placement(identifier="P1", mass="10", **changes):
    row = occurrence(
        identifier, cell_id="synthetic-cell", zone_id="synthetic-zone",
        lift_id="synthetic-lift", role="Waste", mass=mass, unit="st",
        resolution="0.001", mass_basis="AsReceived", measurement_kind="measured",
    )
    row.update(changes)
    return row


def edge(identifier="L1", ticket_id="T1", placement_id="P1", **changes):
    return link(
        identifier, ticket_id, placement_id, left_dataset="tickets",
        right_dataset="placements", relation_kind="ticket_placement", **changes,
    )


def sample(*, tickets=None, placements=None, links=None, joins=None, cut=CUT, v2=False):
    result = package(
        tickets=[ticket()] if tickets is None else tickets,
        placements=[placement()] if placements is None else placements,
        links=[edge()] if links is None else links,
        joins=[PLACEMENT_JOIN] if joins is None else joins,
        as_known_at=cut,
    )
    if v2:
        result.manifest["format"] = "fwaste-operator-sample-v2"
    return result


class PlacementComparisonTests(unittest.TestCase):
    def analyze(self, **changes):
        return analyze_package(sample(**changes))

    def comparison(self, report):
        return report["placement_comparison"]

    def join(self, report):
        return self.comparison(report)["joins"][0]

    def one_component(self, report):
        joined = self.join(report)
        self.assertEqual(joined["component_count"], 1)
        self.assertEqual(len(joined["components"]), 1)
        return joined["components"][0]

    def assert_agree(self, component, amount):
        self.assertEqual(component["status"], "RecordedAmountsAgree")
        self.assertEqual(component["ticket_mass_ug"], str(amount))
        self.assertEqual(component["placement_mass_ug"], str(amount))
        self.assertEqual(component["mass_basis"], "AsReceived")
        self.assertEqual(component["observed_difference_ug"], "0")
        self.assertEqual(component["missing_ticket_mass_count"], 0)
        self.assertEqual(component["missing_placement_mass_count"], 0)
        self.assertEqual(component["blockers"], [])
        self.assertIs(component["conservation_claim"], False)
        self.assertIs(component["airspace_claim"], False)

    def test_split_placement_sums_each_native_observation_once(self):
        report = self.analyze(
            placements=[placement("P1", "6"), placement("P2", "4")],
            links=[edge("L1", "T1", "P1"), edge("L2", "T1", "P2")],
        )
        component = self.one_component(report)
        self.assertEqual(component["ticket_count"], 1)
        self.assertEqual(component["placement_count"], 2)
        self.assert_agree(component, 10 * SHORT_TON_UG)
        self.assertEqual(self.comparison(report)["placement_quality"]["measured"], 2)

    def test_merged_tickets_compare_at_component_grain_without_allocation(self):
        report = self.analyze(
            tickets=[ticket("T1", "10"), ticket("T2", "20")],
            placements=[placement("P1", "30")],
            links=[edge("L1", "T1", "P1"), edge("L2", "T2", "P1")],
        )
        component = self.one_component(report)
        self.assertEqual(component["ticket_count"], 2)
        self.assertEqual(component["placement_count"], 1)
        self.assert_agree(component, 30 * SHORT_TON_UG)
        self.assertIs(report["per_account_mass_claim"], False)

    def test_dense_many_to_many_graph_does_not_multiply_either_side(self):
        report = self.analyze(
            tickets=[ticket("T1", "10"), ticket("T2", "20")],
            placements=[placement("P1", "12"), placement("P2", "18")],
            links=[edge("L1", "T1", "P1"), edge("L2", "T1", "P2"),
                   edge("L3", "T2", "P1"), edge("L4", "T2", "P2"),
                   edge("repeated-evidence", "T1", "P1", method="attested")],
        )
        self.assertEqual(self.join(report)["observed_pairs"], 4)
        component = self.one_component(report)
        self.assertEqual(component["ticket_count"], 2)
        self.assertEqual(component["placement_count"], 2)
        self.assert_agree(component, 30 * SHORT_TON_UG)

    def test_signed_difference_is_ticket_minus_placement_without_a_plug(self):
        for amount, expected in (("8", 2 * SHORT_TON_UG), ("12", -2 * SHORT_TON_UG)):
            with self.subTest(placement_mass=amount):
                report = self.analyze(placements=[placement(mass=amount)])
                component = self.one_component(report)
                self.assertEqual(component["status"], "RecordedAmountsDiffer")
                self.assertEqual(component["observed_difference_ug"], str(expected))
                self.assertEqual(component["ticket_mass_ug"], str(10 * SHORT_TON_UG))
                self.assertEqual(component["placement_mass_ug"], str(int(amount) * SHORT_TON_UG))
                self.assertIs(component["conservation_claim"], False)

    def test_exact_unit_conversion_preserves_source_mass(self):
        report = self.analyze(
            tickets=[ticket(net="2000", unit="lb", resolution="0.1")],
            placements=[placement(mass="1", unit="st")],
        )
        self.assert_agree(self.one_component(report), SHORT_TON_UG)

    def test_recorded_zero_is_a_real_observation_and_not_missing_mass(self):
        report = self.analyze(tickets=[ticket(net="0")], placements=[placement(mass="0")])
        self.assert_agree(self.one_component(report), 0)
        self.assertEqual(self.comparison(report)["placement_quality"]["measured"], 1)

    def test_adc_and_daily_cover_roles_do_not_erase_recorded_mass(self):
        report = self.analyze(
            placements=[placement("P1", "4", role="Waste"),
                        placement("P2", "3", role="Adc"),
                        placement("P3", "3", role="DailyCover")],
            links=[edge("L1", "T1", "P1"), edge("L2", "T1", "P2"),
                   edge("L3", "T1", "P3")],
        )
        self.assert_agree(self.one_component(report), 10 * SHORT_TON_UG)
        self.assertEqual(self.comparison(report)["placement_quality"]["measured"], 3)
        self.assertIs(self.comparison(report)["airspace_claim"], False)

    def test_estimated_allocated_and_unmeasured_are_missing_not_zero(self):
        for kind in ("estimated", "allocated", "unmeasured"):
            with self.subTest(kind=kind):
                report = self.analyze(placements=[placement(measurement_kind=kind)])
                component = self.one_component(report)
                self.assertEqual(component["status"], "IncompleteObservations")
                self.assertIsNone(component["observed_difference_ug"])
                self.assertIsNone(component["placement_mass_ug"])
                self.assertEqual(component["missing_placement_mass_count"], 1)
                self.assertIn("missing_placement_mass", component["blockers"])
                quality = self.comparison(report)["placement_quality"]
                self.assertEqual(quality[kind], 1)
                self.assertEqual(quality["measured"], 0)

    def test_missing_cohort_and_invalid_role_quarantine_placement_measurement(self):
        for field in ("cell_id", "zone_id", "lift_id", "role"):
            with self.subTest(field=field):
                row = placement()
                del row[field]
                report = self.analyze(placements=[row])
                component = self.one_component(report)
                self.assertEqual(component["status"], "IncompleteObservations")
                self.assertIsNone(component["observed_difference_ug"])
                self.assertEqual(component["missing_placement_mass_count"], 1)
                self.assertEqual(self.comparison(report)["placement_quality"]["quarantined"], 1)
        report = self.analyze(placements=[placement(role="credit")])
        self.assertIsNone(self.one_component(report)["observed_difference_ug"])
        self.assertEqual(self.comparison(report)["placement_quality"]["quarantined"], 1)

    def test_unsupported_unit_and_nonintegral_microgram_quantum_are_quarantined(self):
        for changes in ({"unit": "ton"}, {"unit": "lb", "resolution": "0.01"},
                        {"mass": "-1"}, {"mass": "NaN"}):
            with self.subTest(changes=changes):
                report = self.analyze(placements=[placement(**changes)])
                component = self.one_component(report)
                self.assertIsNone(component["placement_mass_ug"])
                self.assertIsNone(component["observed_difference_ug"])
                self.assertEqual(component["missing_placement_mass_count"], 1)
                self.assertEqual(self.comparison(report)["placement_quality"]["quarantined"], 1)

    def test_mass_bases_remain_separate_and_cannot_produce_a_difference(self):
        report = self.analyze(placements=[placement(mass_basis="Dry")])
        component = self.one_component(report)
        self.assertEqual(component["status"], "IncompatibleMassBasis")
        self.assertIsNone(component["mass_basis"])
        self.assertIsNone(component["observed_difference_ug"])
        self.assertIn("incompatible_mass_basis", component["blockers"])
        self.assertEqual(component["ticket_mass_by_basis"], {"AsReceived": str(10 * SHORT_TON_UG)})
        self.assertEqual(component["placement_mass_by_basis"], {"Dry": str(10 * SHORT_TON_UG)})

    def test_inferred_links_do_not_merge_components_or_create_allocations(self):
        report = self.analyze(
            tickets=[ticket("T1", "10"), ticket("T2", "10")],
            placements=[placement("P1", "10")],
            links=[edge("L1", "T1", "P1"),
                   edge("candidate", "T2", "P1", method="inferred", candidate_set="C1")],
        )
        joined = self.join(report)
        self.assertEqual(joined["observed_pairs"], 1)
        self.assertEqual(joined["inferred_pairs"], 1)
        self.assertEqual(joined["component_count"], 2)
        for component in joined["components"]:
            self.assertEqual(component["status"], "AmbiguousRelationships")
            self.assertIsNone(component["observed_difference_ug"])
            self.assertIn("ambiguous_relationships", component["blockers"])
        self.assertEqual(sum(component["ticket_count"] for component in joined["components"]), 2)
        self.assertEqual(sum(component["placement_count"] for component in joined["components"]), 1)

    def test_direct_evidence_for_same_candidate_pair_removes_its_ambiguity(self):
        report = self.analyze(links=[
            edge("direct"), edge("candidate", method="inferred", candidate_set="C1"),
        ])
        self.assert_agree(self.one_component(report), 10 * SHORT_TON_UG)
        self.assertEqual(self.join(report)["inferred_pairs"], 0)

    def test_isolated_ticket_and_placement_are_not_compared_against_zero(self):
        report = self.analyze(links=[])
        joined = self.join(report)
        self.assertEqual(joined["unmatched_ticket_count"], 1)
        self.assertEqual(joined["unmatched_placement_count"], 1)
        self.assertEqual(joined["component_count"], 2)
        components = {(row["ticket_count"], row["placement_count"]): row
                      for row in joined["components"]}
        ticket_only, placement_only = components[(1, 0)], components[(0, 1)]
        self.assertIsNone(ticket_only["placement_mass_ug"])
        self.assertIsNone(placement_only["ticket_mass_ug"])
        for component in components.values():
            self.assertEqual(component["status"], "IncompleteObservations")
            self.assertIsNone(component["observed_difference_ug"])

    def test_embedded_ticket_reference_does_not_invent_relationship_evidence(self):
        report = self.analyze(placements=[placement(ticket_id="T1")], links=[])
        self.assertEqual(self.join(report)["observed_pairs"], 0)
        self.assertEqual(self.join(report)["component_count"], 2)
        self.assertTrue(all(row["observed_difference_ug"] is None
                            for row in self.join(report)["components"]))

    def test_supporting_cross_month_placement_stays_joinable_but_blocks_comparison(self):
        report = self.analyze(placements=[placement(
            scope_role="support", event_at="2025-12-20T00:00:00Z")])
        component = self.one_component(report)
        self.assertEqual(component["placement_count"], 1)
        self.assertEqual(component["placement_primary_count"], 0)
        self.assertEqual(component["status"], "IncompleteObservations")
        self.assertIn("supporting_records", component["blockers"])
        self.assertIsNone(component["observed_difference_ug"])
        self.assertEqual(self.comparison(report)["placement_quality"]["supporting"], 1)
        self.assertEqual(self.comparison(report)["placement_quality"]["active"], 0)

    def test_outbound_or_unqualified_in_motion_tickets_do_not_pass_comparison(self):
        cases = (
            (ticket(movement="outbound"), "non_inbound_ticket"),
            (ticket(scale_class="InMotion", tolerance_ppm="500"), "in_motion_qualification_unresolved"),
        )
        for row, blocker in cases:
            with self.subTest(blocker=blocker):
                report = self.analyze(tickets=[row])
                component = self.one_component(report)
                self.assertEqual(component["status"], "IncompleteObservations")
                self.assertIn(blocker, component["blockers"])
                self.assertIsNone(component["observed_difference_ug"])
                self.assertIs(component["conservation_claim"], False)

    def test_unqualified_ticket_mass_is_missing_even_when_link_is_observed(self):
        row = ticket()
        del row["lane_id"]
        report = self.analyze(tickets=[row])
        component = self.one_component(report)
        self.assertEqual(self.join(report)["observed_pairs"], 1)
        self.assertIsNone(component["ticket_mass_ug"])
        self.assertEqual(component["missing_ticket_mass_count"], 1)
        self.assertIsNone(component["observed_difference_ug"])

    def test_placement_revision_and_void_select_the_current_native_occurrence(self):
        corrected = placement(mass="12", revision="v2", supersedes="v1",
                              known_at="2026-01-20T00:00:00Z")
        report = self.analyze(placements=[placement(), corrected, deepcopy(corrected)])
        component = self.one_component(report)
        self.assertEqual(component["observed_difference_ug"], str(-2 * SHORT_TON_UG))
        self.assertEqual(component["placement_count"], 1)
        self.assertEqual(self.comparison(report)["placement_quality"]["active"], 1)
        void = placement(revision="v2", supersedes="v1", status="void",
                         known_at="2026-01-20T00:00:00Z")
        report = self.analyze(placements=[placement(), void])
        component = self.one_component(report)
        self.assertEqual(component["placement_count"], 0)
        self.assertIsNone(component["observed_difference_ug"])
        self.assertEqual(self.comparison(report)["placement_quality"]["active"], 0)

    def test_v2_link_retraction_changes_component_membership_only_when_known(self):
        original = edge(revision="v1", status="active", supersedes="")
        withdrawn = edge(revision="v2", status="void", supersedes="v1",
                         known_at="2026-02-03T00:00:00Z")
        earlier = self.analyze(links=[original, withdrawn], v2=True)
        self.assert_agree(self.one_component(earlier), 10 * SHORT_TON_UG)
        later = self.analyze(links=[original, withdrawn], v2=True,
                             cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.join(later)["observed_pairs"], 0)
        self.assertEqual(self.join(later)["component_count"], 2)
        self.assertTrue(all(row["observed_difference_ug"] is None
                            for row in self.join(later)["components"]))

    def test_future_bad_relationship_correction_does_not_poison_valid_comparison(self):
        original = edge(revision="v1", status="active", supersedes="")
        future = edge(placement_id="missing", revision="v2", status="active", supersedes="v1",
                      known_at="2026-02-03T00:00:00Z")
        earlier = self.analyze(links=[original, future], v2=True)
        self.assert_agree(self.one_component(earlier), 10 * SHORT_TON_UG)
        later = self.analyze(links=[original, future], v2=True,
                             cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.join(later)["observed_pairs"], 0)
        self.assertTrue(all(row["observed_difference_ug"] is None
                            for row in self.join(later)["components"]))

    def test_current_invalid_relationship_evidence_blocks_affected_comparison(self):
        report = self.analyze(links=[
            edge("valid"), edge("orphan", placement_id="missing"),
        ])
        component = self.one_component(report)
        self.assertEqual(component["status"], "IncompleteObservations")
        self.assertIn("invalid_relationship_evidence", component["blockers"])
        self.assertIsNone(component["observed_difference_ug"])

    def test_invalid_method_or_relation_kind_blocks_both_affected_components(self):
        for field, value in (("method", "invalid"), ("relation_kind", "wrong_kind")):
            with self.subTest(field=field):
                invalid = edge("invalid", placement_id="P2")
                invalid[field] = value
                report = self.analyze(
                    placements=[placement("P1"), placement("P2")],
                    links=[edge("valid"), invalid],
                )
                joined = self.join(report)
                self.assertEqual(joined["component_count"], 2)
                for component in joined["components"]:
                    self.assertEqual(component["status"], "IncompleteObservations")
                    self.assertIn("invalid_relationship_evidence", component["blockers"])
                    self.assertIsNone(component["observed_difference_ug"])

    def test_future_invalid_method_or_kind_cannot_block_current_comparison(self):
        for field, value in (("method", "invalid"), ("relation_kind", "wrong_kind")):
            with self.subTest(field=field):
                future = edge("future", placement_id="P2", known_at="2026-02-03T00:00:00Z")
                future[field] = value
                report = self.analyze(
                    placements=[placement("P1"), placement("P2")],
                    links=[edge("valid"), future],
                )
                joined = self.join(report)
                component = next(row for row in joined["components"]
                                 if row["ticket_count"] and row["placement_count"])
                self.assert_agree(component, 10 * SHORT_TON_UG)
                for row in joined["components"]:
                    self.assertNotIn("invalid_relationship_evidence", row["blockers"])

    def test_component_output_cap_does_not_truncate_population_or_status_counts(self):
        report = self.analyze(
            tickets=[ticket("T" + str(index), "1") for index in range(1005)],
            placements=[], links=[],
        )
        joined = self.join(report)
        self.assertEqual(joined["component_count"], 1005)
        self.assertEqual(len(joined["components"]), 1000)
        self.assertIs(joined["components_truncated"], True)
        self.assertEqual(joined["status_counts"], {"IncompleteObservations": 1005})
        self.assertEqual(joined["ticket_count"], 1005)
        self.assertEqual(joined["unmatched_ticket_count"], 1005)
        self.assertEqual(joined["placement_count"], 0)

    def test_row_reference_cap_does_not_truncate_component_mass(self):
        report = self.analyze(
            placements=[placement("P" + str(index), "0.05") for index in range(200)],
            links=[edge("L" + str(index), "T1", "P" + str(index)) for index in range(200)],
        )
        component = self.one_component(report)
        self.assert_agree(component, 10 * SHORT_TON_UG)
        self.assertEqual(component["placement_count"], 200)
        self.assertEqual(len(component["placement_rows"]), 128)
        self.assertEqual(component["ticket_rows"], [1])
        self.assertIs(component["row_refs_truncated"], True)
        self.assertEqual(self.comparison(report)["placement_quality"]["measured"], 200)

    def test_native_record_identifiers_are_not_emitted_in_component_diagnostics(self):
        report = self.analyze(
            tickets=[ticket("PRIVATE_TICKET_ALPHA")],
            placements=[placement("PRIVATE_PLACEMENT_BETA")],
            links=[edge("PRIVATE_EDGE_GAMMA", "PRIVATE_TICKET_ALPHA", "PRIVATE_PLACEMENT_BETA")],
        )
        encoded = json.dumps(self.comparison(report))
        for private_id in ("PRIVATE_TICKET_ALPHA", "PRIVATE_PLACEMENT_BETA", "PRIVATE_EDGE_GAMMA"):
            self.assertNotIn(private_id, encoded)
        self.assert_agree(self.one_component(report), 10 * SHORT_TON_UG)

    def test_shared_placement_dataset_is_qualified_once_across_join_requests(self):
        other_join = dict(PLACEMENT_JOIN, id="second-placement-view", left_dataset="other_tickets")
        data = sample(joins=[PLACEMENT_JOIN, other_join])
        other_tickets = deepcopy(data.datasets["tickets"])
        other_tickets.spec.update(dataset_id="other_tickets", source_system="other-source", path="other_tickets.csv")
        other_tickets.rows[0]["__dataset__"] = "other_tickets"
        data.datasets["other_tickets"] = other_tickets
        data.manifest["files"].append(other_tickets.spec)
        other_link = edge("other-source-edge")
        other_link.update(left_dataset="other_tickets", __row__="2", __dataset__="links")
        data.datasets["links"].rows.append(other_link)
        data.datasets["links"].spec["rows"] = 2
        comparison = self.comparison(analyze_package(data))
        self.assertEqual(len(comparison["joins"]), 2)
        self.assertEqual(comparison["placement_quality"]["active"], 1)
        self.assertEqual(comparison["placement_quality"]["measured"], 1)
        for joined in comparison["joins"]:
            self.assertEqual(joined["component_count"], 1)
            self.assert_agree(joined["components"][0], 10 * SHORT_TON_UG)

    def test_no_declared_placement_join_means_no_comparison_claim(self):
        report = self.analyze(joins=[], links=[])
        comparison = self.comparison(report)
        self.assertEqual(comparison["status"], "not_requested")
        self.assertEqual(comparison["joins"], [])
        self.assertIs(comparison["conservation_claim"], False)
        self.assertIs(comparison["airspace_claim"], False)

    def test_input_order_does_not_change_components_or_exact_totals(self):
        data = sample(
            tickets=[ticket("T1", "10"), ticket("T2", "20")],
            placements=[placement("P1", "6"), placement("P2", "4"), placement("P3", "20")],
            links=[edge("L1", "T1", "P1"), edge("L2", "T1", "P2"), edge("L3", "T2", "P3")],
        )
        first = analyze_package(data)
        for dataset in data.datasets.values():
            dataset.rows.reverse()
        second = analyze_package(data)
        self.assertEqual(first["placement_comparison"], second["placement_comparison"])


if __name__ == "__main__":
    unittest.main()
