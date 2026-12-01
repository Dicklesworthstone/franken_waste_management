"""Independent synthetic cases for versioned relationship evidence.

These assertions exercise the public report, including the historical cutoff
and physical row accounting. No fixture establishes real operator authority.
"""

from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from analysis import analyze_package  # noqa: E402
from contract import Dataset  # noqa: E402
from test_analysis import CUT, EXTRACTED, SHORT_TON_UG, link, package, stop, ticket  # noqa: E402


def revision(identifier="L1", left_id="S1", right_id="T1", **changes):
    row = link(identifier, left_id, right_id, revision="v1", status="active", supersedes="")
    row.update(changes)
    return row


def relation_package(rows, *, cut=CUT, version="v2"):
    sample = package(
        tickets=[ticket("T1", "10"), ticket("T2", "20")],
        stops=[stop("S1"), stop("S2")],
        links=rows, as_known_at=cut,
    )
    sample.manifest["format"] = "fwaste-operator-sample-" + version
    return sample


class RelationHistoryTests(unittest.TestCase):
    def report(self, rows, **options):
        return analyze_package(relation_package(rows, **options))

    def join(self, report):
        return next(row for row in report["joins"] if row["id"] == "stop_ticket")

    def counts(self, report):
        return next(row["row_accounting"] for row in report["datasets"]
                    if row["dataset_id"] == "links")

    def assert_partition(self, report):
        counts = self.counts(report)
        self.assertEqual(
            sum(counts[key] for key in ("active", "supporting", "out_of_scope",
                                       "superseded", "voided", "future",
                                       "duplicate", "quarantined")),
            counts["input"],
        )

    def assert_history_refused(self, rows):
        report = self.report(rows)
        self.assertEqual(self.join(report)["observed_pairs"], 0)
        self.assertEqual(self.counts(report)["quarantined"], len(rows))
        self.assertEqual(self.join(report)["invalid_edges"], len(rows))
        self.assertIn("FWASTE-REF-532", {issue["code"] for issue in report["issues"]})
        self.assert_partition(report)

    def test_endpoint_correction_replaces_old_edge_only_after_knowledge_cut(self):
        rows = [
            revision(),
            revision(right_id="T2", revision="v2", supersedes="v1",
                     known_at="2026-02-03T00:00:00Z"),
            revision("L2", "S2", "T1"),
        ]
        earlier = self.report(rows)
        later = self.report(rows, cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.join(earlier)["observed_pairs"], 2)
        self.assertEqual(self.join(earlier)["right"]["degree_histogram"], {"0": 1, "2": 1})
        self.assertEqual(self.join(earlier)["future_edges"], 1)
        self.assertEqual(self.join(later)["observed_pairs"], 2)
        self.assertEqual(self.join(later)["right"]["degree_histogram"], {"1": 2})
        self.assertEqual(self.counts(later)["superseded"], 1)
        self.assertEqual(self.counts(later)["active"], 2)
        for report in (earlier, later):
            self.assertEqual(sum(int(total["mass_ug"]) for total in report["ticket_totals"]),
                             30 * SHORT_TON_UG)
            self.assert_partition(report)

    def test_future_void_keeps_earlier_link_and_then_removes_it(self):
        rows = [
            revision(),
            revision(revision="v2", supersedes="v1", status="void",
                     known_at="2026-02-03T00:00:00Z"),
        ]
        earlier = self.report(rows)
        later = self.report(rows, cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.join(earlier)["observed_pairs"], 1)
        self.assertEqual(self.counts(earlier)["future"], 1)
        self.assertEqual(self.join(later)["observed_pairs"], 0)
        self.assertEqual(self.counts(later)["superseded"], 1)
        self.assertEqual(self.counts(later)["voided"], 1)
        self.assertEqual(self.join(later)["left"]["unmatched"], 2)
        self.assertEqual(self.join(later)["right"]["unmatched"], 2)

    def test_future_conflicting_payloads_cannot_poison_earlier_edge(self):
        rows = [
            revision(),
            revision(revision="v2", supersedes="v1", right_id="T1",
                     known_at="2026-02-03T00:00:00Z"),
            revision(revision="v2", supersedes="v1", right_id="T2",
                     known_at="2026-02-03T00:00:00Z"),
        ]
        earlier = self.report(rows)
        later = self.report(rows, cut="2026-02-04T00:00:00Z")
        self.assertEqual(self.join(earlier)["observed_pairs"], 1)
        self.assertEqual(self.counts(earlier)["future"], 2)
        self.assertEqual(self.counts(earlier)["quarantined"], 0)
        self.assertEqual(self.join(later)["observed_pairs"], 0)
        self.assertEqual(self.counts(later)["quarantined"], 3)

    def test_method_correction_can_demote_direct_evidence_to_inferred(self):
        rows = [
            revision(),
            revision(revision="v2", supersedes="v1", method="inferred",
                     candidate_set="synthetic-candidates", known_at="2026-01-20T00:00:00Z"),
        ]
        report = self.report(rows)
        joined = self.join(report)
        self.assertEqual(joined["direct_pairs"], 0)
        self.assertEqual(joined["observed_pairs"], 0)
        self.assertEqual(joined["inferred_pairs"], 1)
        self.assertEqual(joined["left"]["matched"], 0)
        self.assertEqual(joined["left"]["ambiguous"], 1)
        self.assertEqual(self.counts(report)["superseded"], 1)

    def test_method_correction_can_replace_inference_with_attestation(self):
        rows = [
            revision(method="inferred", candidate_set="synthetic-candidates"),
            revision(revision="v2", supersedes="v1", method="attested",
                     known_at="2026-01-20T00:00:00Z"),
        ]
        report = self.report(rows)
        joined = self.join(report)
        self.assertEqual(joined["observed_pairs"], 1)
        self.assertEqual(joined["attested_pairs"], 1)
        self.assertEqual(joined["direct_pairs"], 0)
        self.assertEqual(joined["inferred_pairs"], 0)
        self.assertEqual(joined["duplicate_evidence"], 0)

    def test_superseded_bad_endpoint_does_not_leave_an_orphan(self):
        rows = [
            revision(right_id="missing"),
            revision(revision="v2", supersedes="v1",
                     known_at="2026-01-20T00:00:00Z"),
        ]
        report = self.report(rows)
        self.assertEqual(self.join(report)["observed_pairs"], 1)
        self.assertEqual(self.join(report)["orphan_edges"], 0)
        self.assertEqual(self.join(report)["invalid_edges"], 0)
        self.assertEqual(self.counts(report)["superseded"], 1)
        self.assertEqual(self.counts(report)["quarantined"], 0)

    def test_bad_corrected_endpoint_does_not_fall_back_to_old_valid_edge(self):
        rows = [
            revision(),
            revision(revision="v2", supersedes="v1", right_id="missing",
                     known_at="2026-01-20T00:00:00Z"),
        ]
        report = self.report(rows)
        self.assertEqual(self.join(report)["observed_pairs"], 0)
        self.assertEqual(self.join(report)["orphan_edges"], 1)
        self.assertEqual(self.counts(report)["superseded"], 1)
        self.assertEqual(self.counts(report)["quarantined"], 1)
        self.assert_partition(report)

    def test_void_does_not_require_a_currently_resolvable_endpoint(self):
        rows = [
            revision(),
            revision(revision="v2", supersedes="v1", status="void",
                     right_id="missing", known_at="2026-01-20T00:00:00Z"),
        ]
        report = self.report(rows)
        self.assertEqual(self.join(report)["observed_pairs"], 0)
        self.assertEqual(self.join(report)["orphan_edges"], 0)
        self.assertEqual(self.counts(report)["voided"], 1)
        self.assertEqual(self.counts(report)["superseded"], 1)

    def test_exact_redelivery_of_corrected_revision_is_counted_once(self):
        corrected = revision(revision="v2", supersedes="v1", right_id="T2",
                             known_at="2026-01-20T00:00:00Z")
        report = self.report([revision(), corrected, deepcopy(corrected)])
        self.assertEqual(self.join(report)["observed_pairs"], 1)
        self.assertEqual(self.counts(report)["active"], 1)
        self.assertEqual(self.counts(report)["duplicate"], 1)
        self.assertEqual(self.counts(report)["superseded"], 1)
        self.assertEqual(self.join(report)["duplicate_evidence"], 0)
        self.assert_partition(report)

    def test_reused_revision_with_changed_payload_is_a_conflict(self):
        self.assert_history_refused([revision(), revision(right_id="T2")])

    def test_branching_history_does_not_choose_the_last_arrival(self):
        self.assert_history_refused([
            revision(),
            revision(revision="v2a", supersedes="v1", right_id="T2",
                     known_at="2026-01-20T00:00:00Z"),
            revision(revision="v2b", supersedes="v1", status="void",
                     known_at="2026-01-21T00:00:00Z"),
        ])

    def test_cyclic_history_is_quarantined(self):
        self.assert_history_refused([
            revision(revision="a", supersedes="b"),
            revision(revision="b", supersedes="a"),
        ])

    def test_missing_predecessor_is_quarantined(self):
        self.assert_history_refused([revision(revision="v2", supersedes="missing")])

    def test_backward_correction_knowledge_time_is_quarantined(self):
        self.assert_history_refused([
            revision(known_at="2026-01-25T00:00:00Z"),
            revision(revision="v2", supersedes="v1", known_at="2026-01-20T00:00:00Z"),
        ])

    def test_parent_chain_controls_revision_order_not_revision_spelling(self):
        report = self.report([
            revision(revision="z-original"),
            revision(revision="a-corrected", supersedes="z-original", method="attested",
                     known_at="2026-01-20T00:00:00Z"),
        ])
        self.assertEqual(self.join(report)["attested_pairs"], 1)
        self.assertEqual(self.join(report)["direct_pairs"], 0)
        self.assertEqual(self.counts(report)["superseded"], 1)

    def test_missing_knowledge_time_uses_extraction_and_preserves_old_view(self):
        corrected = revision(revision="v2", supersedes="v1", status="void")
        del corrected["known_at"]
        earlier = self.report([revision(), corrected])
        extracted = self.report([revision(), corrected], cut=EXTRACTED)
        self.assertEqual(self.join(earlier)["observed_pairs"], 1)
        self.assertEqual(self.counts(earlier)["future"], 1)
        self.assertEqual(self.join(extracted)["observed_pairs"], 0)
        self.assertEqual(self.counts(extracted)["voided"], 1)
        summary = next(row for row in extracted["datasets"] if row["dataset_id"] == "links")
        self.assertEqual(summary["missing_known_at_rows"], 1)

    def test_cutoff_is_inclusive_and_timestamp_offsets_are_instants(self):
        rows = [
            revision(),
            revision(revision="v2", supersedes="v1", status="void",
                     known_at="2026-01-31T19:00:00-05:00"),
        ]
        before = self.report(rows, cut="2026-01-31T23:59:59Z")
        at_cut = self.report(rows, cut=CUT)
        self.assertEqual(self.join(before)["observed_pairs"], 1)
        self.assertEqual(self.join(at_cut)["observed_pairs"], 0)
        self.assertEqual(self.counts(at_cut)["voided"], 1)

    def test_native_link_ids_are_scoped_to_their_source_dataset(self):
        sample = relation_package([revision()])
        other_row = revision(left_id="S2", right_id="T2")
        other_row.update(__row__="1", __dataset__="other_links")
        spec = dict(sample.datasets["links"].spec, dataset_id="other_links",
                    source_system="other-synthetic-source", path="other_links.csv", rows=1)
        sample.datasets["other_links"] = Dataset(spec, [other_row], "d" * 64)
        sample.manifest["files"].append(spec)
        report = analyze_package(sample)
        self.assertEqual(self.join(report)["observed_pairs"], 2)
        self.assertEqual(self.join(report)["right"]["matched"], 2)
        self.assertEqual(self.join(report)["invalid_edges"], 0)

    def test_input_order_cannot_change_the_projected_graph_or_accounting(self):
        sample = relation_package([
            revision(),
            revision(revision="v2", supersedes="v1", right_id="T2",
                     known_at="2026-01-20T00:00:00Z"),
            revision("L2", "S2", "T1"),
            revision("future", "S1", "T1", known_at="2026-02-03T00:00:00Z"),
        ])
        original = analyze_package(sample)
        sample.datasets["links"].rows.reverse()
        reordered = analyze_package(sample)
        self.assertEqual(original["joins"], reordered["joins"])
        self.assertEqual(self.counts(original), self.counts(reordered))
        self.assertEqual(original["ticket_totals"], reordered["ticket_totals"])

    def test_physical_row_accounting_partitions_mixed_relation_history(self):
        rows = [
            revision("duplicate"), revision("duplicate"),
            revision("corrected"),
            revision("corrected", revision="v2", supersedes="v1", right_id="T2",
                     known_at="2026-01-20T00:00:00Z"),
            revision("voided", status="void"),
            revision("future", known_at="2026-02-03T00:00:00Z"),
            revision("broken", revision="v2", supersedes="missing"),
            revision("orphan", right_id="missing"),
            revision("invalid", status="invalid"),
        ]
        report = self.report(rows)
        self.assertEqual(self.counts(report), {
            "input": 9, "active": 2, "duplicate": 1, "superseded": 1,
            "voided": 1, "future": 1, "quarantined": 3,
            "supporting": 0, "out_of_scope": 0,
        })
        self.assertEqual(self.join(report)["invalid_edges"], 2)
        self.assertEqual(self.join(report)["orphan_edges"], 1)
        self.assertEqual(self.join(report)["future_edges"], 1)
        self.assert_partition(report)

    def test_v1_still_treats_changed_link_payload_as_immutable_conflict(self):
        report = self.report(
            [link("L1", "S1", "T1"), link("L1", "S1", "T2")], version="v1",
        )
        self.assertEqual(self.join(report)["observed_pairs"], 0)
        self.assertEqual(self.counts(report)["quarantined"], 2)
        self.assertIn("FWASTE-REF-532", {issue["code"] for issue in report["issues"]})

    def test_v2_link_history_needs_no_fabricated_event_timestamp(self):
        row = revision()
        self.assertNotIn("event_at", row)
        report = self.report([row])
        self.assertEqual(self.join(report)["observed_pairs"], 1)
        self.assertEqual(self.counts(report)["active"], 1)
        self.assertEqual(self.counts(report)["quarantined"], 0)


if __name__ == "__main__":
    unittest.main()
