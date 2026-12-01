"""Exercise the real command process using entirely synthetic files."""

from __future__ import annotations

import csv
import hashlib
import json
from decimal import Decimal
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
CLI = HERE / "inspect_sample.py"
FIXTURE = HERE / "fixtures" / "synthetic-month"
NO_CLAIM_KEYS = {
    "execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
    "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
    "competition_law_clearance_claim", "billing_entitlement_determination",
}


class CliTests(unittest.TestCase):
    def setUp(self):
        temporary_root = Path(os.environ.get("CARGO_TARGET_TMPDIR", HERE.parents[1] / "target" / "test-operator-sample"))
        temporary_root.mkdir(parents=True, exist_ok=True)
        # Repository policy preserves test-created files; do not remove on drop.
        self.root = Path(tempfile.mkdtemp(prefix="cli-synthetic-", dir=temporary_root))
        self.fixture = self.root / "fixture"
        shutil.copytree(FIXTURE, self.fixture)
        self.manifest = self.fixture / "package" / "manifest.json"
        self.authorization = self.fixture / "authorization.json"

    def run_cli(self, *args, cwd=None, env=None):
        result = subprocess.run(
            [sys.executable, "-I", str(CLI), *args],
            cwd=cwd or self.root, env=env, capture_output=True, text=True, timeout=60,
        )
        self.assertEqual(result.stderr, "", result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 1, result.stdout)
        payload = json.loads(result.stdout)
        self.assertEqual(payload["format"], "fwaste-operator-sample-preflight-v1")
        self.assertIs(payload["field_checkpoint_met"], False)
        self.assertIs(payload["m1_checkpoint_met"], False)
        self.assertIs(payload["operator_consent_authenticated"], False)
        self.assertEqual(set(payload["no_claims"]), NO_CLAIM_KEYS)
        self.assertTrue(all(value is False for value in payload["no_claims"].values()))
        return result.returncode, payload

    def command(self, operation="verify", **options):
        return self.run_cli(operation, "--manifest", str(self.manifest),
                            "--authorization", str(self.authorization), **options)

    def change_grant(self, **changes):
        grant = json.loads(self.authorization.read_text(encoding="utf-8"))
        grant.update(changes)
        self.authorization.write_text(json.dumps(grant), encoding="utf-8")

    def review_manifest_change(self, manifest):
        # Only the test author controls these synthetic files. Real grants must
        # be re-reviewed externally, not rewritten by the sample inspector.
        self.manifest.write_text(json.dumps(manifest), encoding="utf-8")
        self.change_grant(manifest_sha256=hashlib.sha256(self.manifest.read_bytes()).hexdigest())

    @staticmethod
    def snapshot(path):
        return {str(item.relative_to(path)): (item.read_bytes(), item.stat().st_mtime_ns)
                for item in path.rglob("*") if item.is_file()}

    def test_verify_real_fixture_has_only_inventory_and_no_gate_claim(self):
        code, payload = self.command()
        self.assertEqual(code, 0)
        self.assertEqual(payload["status"], "completed")
        self.assertEqual(payload["operation"], "verify")
        self.assertEqual(payload["provenance"], "synthetic")
        self.assertIs(payload["authorization_scope_checked"], True)
        self.assertEqual({entry["dataset_id"]: entry["rows"] for entry in payload["datasets"]},
                         {"tickets": 7, "stops": 4, "invoices": 4, "placements": 3, "links": 13})
        self.assertNotIn("report", payload)
        self.assertNotIn("account-1", json.dumps(payload))

    def test_verify_preserves_inputs_and_creates_no_local_bytecode(self):
        before = self.snapshot(self.fixture)
        cache = HERE / "__pycache__"
        before_cache = self.snapshot(cache) if cache.exists() else {}
        code, _ = self.command()
        self.assertEqual(code, 0)
        self.assertEqual(self.snapshot(self.fixture), before)
        self.assertEqual(self.snapshot(cache) if cache.exists() else {}, before_cache)

    def test_inspect_keeps_native_totals_across_many_to_many_relations(self):
        before = self.snapshot(self.fixture)
        code, payload = self.command("inspect")
        self.assertEqual(code, 0)
        self.assertEqual(payload["status"], "completed")
        report = payload["report"]
        self.assertEqual(sum(int(row["mass_ug"]) for row in report["ticket_totals"]),
                         35 * 907_184_740_000)
        self.assertEqual(sum(Decimal(row["amount"]) for row in report["invoice_totals"]),
                         Decimal("165.00"))
        tickets = next(row for row in report["datasets"] if row["dataset_id"] == "tickets")
        self.assertEqual(tickets["row_accounting"]["duplicate"], 1)
        self.assertEqual(tickets["row_accounting"]["superseded"], 2)
        self.assertEqual(tickets["row_accounting"]["voided"], 1)
        self.assertEqual(tickets["row_accounting"]["active"], 3)
        relation = next(row for row in report["joins"] if row["id"] == "stop_ticket")
        self.assertEqual(relation["observed_pairs"], 4)
        self.assertEqual(relation["inferred_pairs"], 2)
        self.assertEqual(relation["left"]["unmatched"], 1)
        self.assertEqual(relation["right"]["unmatched"], 1)
        comparison = report["placement_comparison"]
        self.assertEqual(comparison["component_count"], 3)
        self.assertEqual(comparison["placement_quality"]["measured"], 3)
        self.assertEqual(comparison["format"], "fwaste-operator-placement-comparison-v2")
        self.assertEqual(comparison["status_counts"],
                         {"IncompleteObservations": 1, "RecordedAmountsAgree": 2})
        unmatched = next(row for row in comparison["components"] if row["placement_count"] == 0)
        self.assertEqual(unmatched["ticket_mass_ug"], str(5 * 907_184_740_000))
        self.assertIsNone(unmatched["placement_mass_ug"])
        self.assertIsNone(unmatched["observed_difference_ug"])
        self.assertIs(comparison["conservation_claim"], False)
        self.assertIs(comparison["airspace_claim"], False)
        self.assertIs(report["field_checkpoint_met"], False)
        self.assertIs(report["production_admission_performed"], False)
        self.assertIs(report["financial_lift_claim"], False)
        self.assertIs(report["per_account_mass_claim"], False)
        self.assertEqual(self.snapshot(self.fixture), before)

    def test_completed_inspection_with_discrepancy_does_not_become_a_pass(self):
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["controls"][0]["amount"] = "36"
        self.review_manifest_change(manifest)
        code, payload = self.command("inspect")
        self.assertEqual(code, 0)
        report = payload["report"]
        self.assertGreater(report["issue_count"], 0)
        self.assertEqual(report["completeness"]["status"], "mismatch")
        self.assertTrue(any(issue["code"] == "FWASTE-REF-509" for issue in report["issues"]))
        self.assertIs(report["field_checkpoint_met"], False)

    def test_v2_csv_relationship_void_changes_current_report_but_not_old_cut(self):
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["format"] = "fwaste-operator-sample-v2"
        spec = next(entry for entry in manifest["files"] if entry["kind"] == "links")
        path = self.manifest.parent / spec["path"]
        with path.open(encoding="utf-8", newline="") as source:
            reader = csv.DictReader(source)
            headers = list(reader.fieldnames) + ["revision", "status", "supersedes"]
            rows = [dict(row, revision="v1", status="active", supersedes="") for row in reader]
        rows.append(dict(rows[0], revision="v2", status="void", supersedes="v1",
                         known_at="2026-11-20T00:00:00Z"))
        with path.open("w", encoding="utf-8", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=headers, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
        spec["columns"].update({field: field for field in ("revision", "status", "supersedes")})
        spec["rows"] = len(rows)
        spec["sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
        for cutoff, observed, voided, future in (
            # Four billing links become known on Nov 30; the new void is also future.
            ("2026-11-15T00:00:00Z", 4, 0, 5),
            ("2026-12-01T00:00:00Z", 3, 1, 0),
        ):
            with self.subTest(cutoff=cutoff):
                manifest["as_known_at"] = cutoff
                self.review_manifest_change(manifest)
                code, payload = self.command("inspect")
                self.assertEqual(code, 0)
                report = payload["report"]
                self.assertEqual(report["sample_format"], "fwaste-operator-sample-v2")
                join = next(row for row in report["joins"] if row["id"] == "stop_ticket")
                self.assertEqual(join["observed_pairs"], observed)
                counts = next(row["row_accounting"] for row in report["datasets"]
                              if row["dataset_id"] == "links")
                self.assertEqual(counts["voided"], voided)
                self.assertEqual(counts["future"], future)
                self.assertEqual(sum(int(row["mass_ug"]) for row in report["ticket_totals"]),
                                 35 * 907_184_740_000)
        self.assertNotIn("T1", json.dumps(report["issues"]))

    def test_expiry_uses_current_clock_not_the_evidence_cut(self):
        self.change_grant(valid_from="2020-01-01T00:00:00Z", expires_at="2021-01-01T00:00:00Z")
        code, payload = self.command()
        self.assertEqual(code, 5)
        self.assertEqual(payload["error"]["code"], "FWASTE-REF-511")
        self.assertEqual(payload["error"]["reason"], "authorization_expired")

    def test_revoked_grant_is_refused_before_bad_csv_is_opened(self):
        self.change_grant(revoked=True)
        (self.manifest.parent / "tickets.csv").write_text("PRIVATE_RAW_CELL_ALPHA\n", encoding="utf-8")
        code, payload = self.command()
        self.assertEqual(code, 7)
        self.assertEqual(payload["error"]["reason"], "authorization_revoked")
        self.assertNotIn("PRIVATE_RAW_CELL_ALPHA", json.dumps(payload))
        self.assertNotIn(str(self.root), json.dumps(payload))

    def test_digest_failure_is_integrity_exit_and_does_not_echo_source(self):
        with (self.manifest.parent / "tickets.csv").open("a", encoding="utf-8") as stream:
            stream.write("PRIVATE_RAW_CELL_ALPHA\n")
        code, payload = self.command()
        self.assertEqual(code, 8)
        self.assertEqual(payload["error"]["reason"], "digest_mismatch")
        self.assertNotIn("PRIVATE_RAW_CELL_ALPHA", json.dumps(payload))
        self.assertNotIn(str(self.root), json.dumps(payload))

    def test_declared_row_mismatch_is_a_census_failure(self):
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["files"][0]["rows"] += 1
        self.review_manifest_change(manifest)
        code, payload = self.command()
        self.assertEqual(code, 8)
        self.assertEqual(payload["error"]["code"], "FWASTE-REF-509")
        self.assertEqual(payload["error"]["reason"], "row_count_mismatch")

    def test_reviewed_manifest_rejects_unknown_mapping(self):
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["files"][0]["columns"]["unknown_field"] = "PRIVATE_RAW_COLUMN_ALPHA"
        self.review_manifest_change(manifest)
        code, payload = self.command()
        self.assertEqual(code, 4)
        self.assertEqual(payload["error"]["reason"], "invalid_mapping")
        self.assertNotIn("PRIVATE_RAW_COLUMN_ALPHA", json.dumps(payload))

    def test_package_cannot_supply_its_own_grant(self):
        in_package = self.manifest.parent / "authorization.json"
        shutil.copyfile(self.authorization, in_package)
        code, payload = self.run_cli("verify", "--manifest", str(self.manifest),
                                     "--authorization", str(in_package))
        self.assertEqual(code, 7)
        self.assertEqual(payload["error"]["reason"], "authorization_in_package")

    def test_environment_and_current_directory_cannot_replace_modules(self):
        poisoned = self.root / "untrusted-cwd"
        poisoned.mkdir()
        for module in ("contract.py", "analysis.py"):
            (poisoned / module).write_text("raise RuntimeError('UNTRUSTED_MODULE_IMPORTED')\n", encoding="utf-8")
        env = dict(os.environ, PYTHONPATH=str(poisoned))
        code, payload = self.command(cwd=poisoned, env=env)
        self.assertEqual(code, 0)
        self.assertEqual(payload["operation"], "verify")

    def test_usage_error_is_json_and_never_echoes_private_arguments(self):
        code, payload = self.run_cli("verify", "--unknown", "PRIVATE_ARGUMENT_ALPHA")
        self.assertEqual(code, 2)
        self.assertEqual(payload["status"], "usage_error")
        self.assertNotIn("PRIVATE_ARGUMENT_ALPHA", json.dumps(payload))

    def test_cli_cannot_override_authorization_clock(self):
        code, payload = self.run_cli("verify", "--manifest", str(self.manifest),
                                     "--authorization", str(self.authorization),
                                     "--now", "2020-01-01T00:00:00Z")
        self.assertEqual(code, 2)
        self.assertEqual(payload["error"]["reason"], "invalid_usage")

    def test_help_is_json_and_describes_available_commands(self):
        code, payload = self.run_cli("--help")
        self.assertEqual(code, 0)
        self.assertEqual(payload["status"], "help")
        self.assertEqual(payload["commands"], ["verify", "inspect", "replay"])


class BillingCliTests(unittest.TestCase):
    """Drive the v3 billing fixture through the same isolated, read-only CLI."""

    run_cli = CliTests.run_cli
    command = CliTests.command
    change_grant = CliTests.change_grant
    review_manifest_change = CliTests.review_manifest_change
    snapshot = staticmethod(CliTests.snapshot)

    def setUp(self):
        temporary_root = Path(os.environ.get("CARGO_TARGET_TMPDIR", HERE.parents[1] / "target" / "test-operator-sample"))
        temporary_root.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(prefix="billing-cli-", dir=temporary_root))
        self.fixture = self.root / "fixture"
        shutil.copytree(HERE / "fixtures" / "synthetic-billing", self.fixture)
        self.manifest = self.fixture / "package" / "manifest.json"
        self.authorization = self.fixture / "authorization.json"

    def use_window_fixture(self):
        self.fixture = self.root / "window-fixture"
        shutil.copytree(HERE / "fixtures" / "synthetic-billing-window", self.fixture)
        self.manifest = self.fixture / "package" / "manifest.json"
        self.authorization = self.fixture / "authorization.json"

    def test_v4_later_postings_net_into_billing_but_not_native_month_controls(self):
        self.use_window_fixture()
        before = self.snapshot(self.fixture)
        code, inventory = self.command()
        self.assertEqual(code, 0)
        self.assertEqual(sum(row["rows"] for row in inventory["datasets"]), 27)
        code, payload = self.command("inspect")
        self.assertEqual(code, 0)
        report = payload["report"]
        self.assertEqual(report["sample_format"], "fwaste-operator-sample-v4")
        self.assertEqual(sum(Decimal(row["amount"]) for row in report["invoice_totals"]), Decimal("198"))
        self.assertEqual(report["completeness"]["status"], "matched_declared_controls")
        billing = report["billing_comparison"]
        self.assertEqual(billing["billing_invoice_window"], {
            "posting_start": "2026-11-01T00:00:00Z", "posting_end": "2026-12-01T02:00:00Z",
        })
        self.assertEqual(billing["service_period"], billing["native_invoice_period"])
        self.assertEqual({(row["currency"], row["direction"]): row["amount"]
                          for row in billing["candidate_totals"]},
                         {("USD", "CustomerOwes"): "20", ("USD", "OperatorOwes"): "15"})
        under = next(row for row in billing["cases"] if row["status"] == "CustomerOwesCandidate")
        over = next(row for row in billing["cases"] if row["status"] == "OperatorOwesCandidate")
        self.assertEqual((under["expected_amount"], under["net_billed_amount"]), ("60", "40"))
        self.assertEqual((under["native_primary_invoice_count"], under["included_late_posting_invoice_count"]), (0, 1))
        self.assertEqual((over["expected_amount"], over["net_billed_amount"]), ("40", "55"))
        self.assertEqual((over["native_primary_invoice_count"], over["included_late_posting_invoice_count"]), (1, 2))
        invoices = next(row for row in report["datasets"] if row["kind"] == "invoices")
        self.assertEqual((invoices["row_accounting"]["active"], invoices["row_accounting"]["supporting"]), (3, 3))
        self.assertEqual(self.snapshot(self.fixture), before)

    def test_v4_known_refund_outside_window_withholds_candidate_instead_of_dropping_it(self):
        self.use_window_fixture()
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["billing_invoice_window"]["posting_end"] = "2026-12-01T01:15:00Z"
        self.review_manifest_change(manifest)
        code, payload = self.command("inspect")
        self.assertEqual(code, 0)
        billing = payload["report"]["billing_comparison"]
        self.assertEqual([(row["direction"], row["amount"]) for row in billing["candidate_totals"]],
                         [("CustomerOwes", "20")])
        blocked = next(row for row in billing["cases"] if "unassigned_invoice_evidence" in row["blockers"])
        self.assertEqual(blocked["status"], "IncompleteEvidence")
        self.assertIsNone(blocked["difference"])

    def test_v4_window_change_cannot_reuse_the_original_authorization(self):
        self.use_window_fixture()
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["billing_invoice_window"]["posting_end"] = "2026-12-01T01:15:00Z"
        self.manifest.write_text(json.dumps(manifest), encoding="utf-8")
        code, payload = self.command("inspect")
        self.assertEqual(code, 7)
        self.assertEqual(payload["error"]["reason"], "authorization_scope_mismatch")
        self.assertNotIn("report", payload)

    def test_v3_inventory_and_bidirectional_comparison_from_real_csv(self):
        before = self.snapshot(self.fixture)
        code, inventory = self.command()
        self.assertEqual(code, 0)
        self.assertEqual({row["dataset_id"]: row["rows"] for row in inventory["datasets"]},
                         {"clauses": 5, "stops": 5, "invoices": 6, "links": 11})
        code, payload = self.command("inspect")
        self.assertEqual(code, 0)
        report = payload["report"]
        self.assertEqual(report["sample_format"], "fwaste-operator-sample-v3")
        self.assertEqual(sum(Decimal(row["amount"]) for row in report["invoice_totals"]), Decimal("223"))
        self.assertEqual(report["completeness"]["status"], "matched_declared_controls")
        billing = report["billing_comparison"]
        self.assertEqual(billing["status"], "reported")
        self.assertEqual({status: count for status, count in billing["status_counts"].items() if count},
                         {"CustomerOwesCandidate": 1, "OperatorOwesCandidate": 1,
                          "Disputed": 1, "IncompleteEvidence": 2})
        totals = {(row["currency"], row["direction"]): row["amount"] for row in billing["candidate_totals"]}
        self.assertEqual(totals, {("USD", "CustomerOwes"): "20", ("USD", "OperatorOwes"): "15"})
        disputed = next(case for case in billing["cases"] if case["status"] == "Disputed")
        self.assertEqual((disputed["expected_amount"], disputed["net_billed_amount"], disputed["difference"]),
                         ("100", "120", "20"))
        incomplete = [case for case in billing["cases"] if case["status"] == "IncompleteEvidence"]
        self.assertTrue(all(case["difference"] is None for case in incomplete))
        self.assertIn("24", [case["expected_amount"] for case in incomplete])
        self.assertIn("8", [case["net_billed_amount"] for case in incomplete])
        clauses = next(row for row in report["datasets"] if row["dataset_id"] == "clauses")
        self.assertEqual(clauses["row_accounting"]["supporting"], 5)
        for private_id in ("account-under", "agreement-under", "C-under", "I-over", "S-over"):
            self.assertNotIn(private_id, json.dumps(payload))
        self.assertEqual(self.snapshot(self.fixture), before)

    def test_v3_link_retraction_cannot_turn_unassigned_charge_into_underbilling(self):
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        path = self.manifest.parent / "links.csv"
        with path.open(newline="", encoding="utf-8") as source:
            rows = list(csv.DictReader(source))
        original = next(row for row in rows if row["id"] == "L-I-over")
        for row in rows:
            row.update(revision="v1", status="active", supersedes="", known_at="2026-11-30T12:02:00Z")
        rows.append({**original, "revision": "v2", "status": "void", "supersedes": "v1",
                     "known_at": "2026-12-01T01:00:00Z"})
        with path.open("w", newline="", encoding="utf-8") as destination:
            writer = csv.DictWriter(destination, fieldnames=list(rows[0]), lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
        spec = next(row for row in manifest["files"] if row["dataset_id"] == "links")
        for key in ("revision", "status", "supersedes", "known_at"):
            spec["defaults"].pop(key, None)
            spec["columns"][key] = key
        spec["rows"] = len(rows)
        spec["sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
        manifest["as_known_at"] = "2026-12-01T00:00:00Z"
        manifest["extracted_at"] = "2026-12-01T02:00:00Z"
        self.review_manifest_change(manifest)
        code, earlier = self.command("inspect")
        self.assertEqual(code, 0)
        self.assertEqual(earlier["report"]["billing_comparison"]["status_counts"]["OperatorOwesCandidate"], 1)
        manifest["as_known_at"] = manifest["extracted_at"]
        self.review_manifest_change(manifest)
        code, later = self.command("inspect")
        self.assertEqual(code, 0)
        billing = later["report"]["billing_comparison"]
        self.assertEqual({status: count for status, count in billing["status_counts"].items() if count},
                         {"CustomerOwesCandidate": 1, "Disputed": 1, "IncompleteEvidence": 3})
        self.assertEqual([(row["direction"], row["amount"]) for row in billing["candidate_totals"]],
                         [("CustomerOwes", "20")])
        self.assertEqual(sum(Decimal(row["amount"]) for row in later["report"]["invoice_totals"]), Decimal("223"))
        links = next(row for row in later["report"]["datasets"] if row["dataset_id"] == "links")
        self.assertEqual(links["row_accounting"]["voided"], 1)

    def test_v3_profile_cannot_reuse_a_grant_for_changed_terms(self):
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        clauses = next(row for row in manifest["files"] if row["dataset_id"] == "clauses")
        clauses["defaults"]["rule_edition"] = "unreviewed-replacement"
        self.manifest.write_text(json.dumps(manifest), encoding="utf-8")
        code, payload = self.command("inspect")
        self.assertEqual(code, 7)
        self.assertEqual(payload["error"]["reason"], "authorization_scope_mismatch")
        self.assertNotIn("report", payload)


if __name__ == "__main__":
    unittest.main()
