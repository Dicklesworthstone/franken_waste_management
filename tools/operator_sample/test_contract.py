"""Synthetic package tests; retained scratch fixtures never contain operator data."""

from __future__ import annotations

import copy
import csv
import hashlib
import io
import json
import os
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from unittest.mock import patch

try:
    from . import contract
except ImportError:
    import contract


NOW = datetime(2026, 4, 2, 12, 0, tzinfo=timezone.utc)


class PackageContractTests(unittest.TestCase):
    def setUp(self) -> None:
        base = Path(os.environ.get("CARGO_TARGET_TMPDIR", str(
            Path(__file__).resolve().parents[2] / "target" / "test-operator-sample")))
        base.mkdir(parents=True, exist_ok=True)
        # Repository policy forbids automatic deletion. Keep generated fixtures
        # in the ignored target directory instead of TemporaryDirectory cleanup.
        self.scratch = Path(tempfile.mkdtemp(prefix="contract-", dir=base))
        self.root = self.scratch / "sample"
        self.root.mkdir()
        self.manifest_path = self.root / "manifest.json"
        self.authorization_path = self.scratch / "owner-authorization.json"
        self.csv_path = self.root / "tickets.csv"
        self.headers = ["Ticket No", "Revision", "When", "State", "Net", "Weight Unit", "Notes"]
        self.native_row = ["fixture-ticket-1", "1", "2026-03-02T10:00:00Z", "A", "5", "KG", "fixture"]
        self.manifest = {
            "format": "fwaste-operator-sample-v1", "sample_id": "fixture-march",
            "tenant_id": "fixture-tenant", "provenance": "synthetic",
            "period_start": "2026-03-01T00:00:00Z", "period_end": "2026-04-01T00:00:00Z",
            "as_known_at": "2026-04-01T12:00:00Z", "extracted_at": "2026-04-02T00:00:00Z",
            "files": [{
                "dataset_id": "scale", "kind": "tickets", "source_system": "fixture-weighbridge",
                "path": "tickets.csv", "sha256": "0" * 64, "rows": 1,
                "columns": {"id": "Ticket No", "revision": "Revision", "event_at": "When",
                            "status": "State", "net": "Net", "unit": "Weight Unit"},
                "defaults": {"mass_basis": "AsReceived", "scope_role": "primary"},
                "ignored_columns": ["Notes"],
                "value_maps": {"status": {"A": "active", "V": "void"}, "unit": {"KG": "kg"}},
            }],
        }
        self.grant = {
            "format": "fwaste-operator-authorization-v1", "grant_id": "fixture-grant",
            "tenant_id": "fixture-tenant", "sample_id": "fixture-march",
            "manifest_sha256": "0" * 64, "consent_ref": "fixture-consent-reference",
            "reviewed_by": "fixture-reviewer", "purpose": "sample_feasibility",
            "capabilities": ["read_files"], "valid_from": "2026-03-01T00:00:00Z",
            "expires_at": "2026-05-01T00:00:00Z", "revoked": False,
        }
        self.replace_csv(self.make_csv())
        self.seal()

    def make_csv(self, *, headers: list[str] | None = None,
                 rows: list[list[str]] | None = None, bom: bool = False) -> bytes:
        buffer = io.StringIO(newline="")
        writer = csv.writer(buffer, lineterminator="\r\n")
        writer.writerow(self.headers if headers is None else headers)
        writer.writerows([self.native_row] if rows is None else rows)
        return ("\ufeff" if bom else "").encode("utf-8") + buffer.getvalue().encode("utf-8")

    def replace_csv(self, raw: bytes) -> None:
        self.csv_path.write_bytes(raw)
        self.manifest["files"][0]["sha256"] = hashlib.sha256(raw).hexdigest()

    def write_grant(self) -> None:
        self.authorization_path.write_text(json.dumps(self.grant), encoding="utf-8")

    def seal(self, raw: bytes | None = None) -> None:
        if raw is None:
            raw = json.dumps(self.manifest, sort_keys=True).encode("utf-8")
        self.manifest_path.write_bytes(raw)
        self.grant["manifest_sha256"] = hashlib.sha256(raw).hexdigest()
        self.write_grant()

    def load(self) -> contract.Package:
        return contract.load_package(self.manifest_path, self.authorization_path, now=NOW)

    def test_v4_billing_window_preserves_the_explicit_service_and_posting_scopes(self):
        self.manifest["format"] = "fwaste-operator-sample-v4"
        window = {"posting_start": "2026-02-20T00:00:00Z", "posting_end": "2026-04-01T12:00:00Z"}
        self.manifest["billing_invoice_window"] = window
        self.seal()
        package = self.load()
        self.assertEqual(package.manifest["billing_invoice_window"], window)
        self.assertEqual(package.manifest["period_start"], "2026-03-01T00:00:00Z")
        self.assertEqual(package.manifest["period_end"], "2026-04-01T00:00:00Z")

    def test_v4_without_a_billing_window_keeps_legacy_population_selection(self):
        self.manifest["format"] = "fwaste-operator-sample-v4"
        self.seal()
        self.assertNotIn("billing_invoice_window", self.load().manifest)

    def test_legacy_formats_cannot_opt_into_later_billing_postings(self):
        for profile in contract.SAMPLE_FORMATS[:3]:
            with self.subTest(profile=profile):
                self.manifest["format"] = profile
                self.manifest["billing_invoice_window"] = {
                    "posting_start": "2026-03-01T00:00:00Z", "posting_end": "2026-04-01T12:00:00Z",
                }
                self.seal()
                self.refused(reason="unsupported_billing_window")

    def test_billing_window_cannot_select_only_part_of_the_native_month_or_future_postings(self):
        self.manifest["format"] = "fwaste-operator-sample-v4"
        for start, end in (
                ("2026-03-02T00:00:00Z", "2026-04-01T12:00:00Z"),
                ("2026-02-20T00:00:00Z", "2026-03-31T23:59:59.999999Z"),
                ("2026-03-01T00:00:00Z", "2026-04-01T12:00:00.000001Z"),
                ("2026-04-01T00:00:00Z", "2026-03-01T00:00:00Z")):
            with self.subTest(start=start, end=end):
                self.manifest["billing_invoice_window"] = {"posting_start": start, "posting_end": end}
                self.seal()
                self.refused(reason="invalid_billing_window")

    def test_billing_window_uses_instants_with_explicit_offsets(self):
        self.manifest["format"] = "fwaste-operator-sample-v4"
        self.manifest["billing_invoice_window"] = {
            "posting_start": "2026-02-28T19:00:00-05:00", "posting_end": "2026-04-01T08:00:00-04:00",
        }
        self.seal()
        self.load()

    def test_billing_window_is_a_closed_typed_object(self):
        self.manifest["format"] = "fwaste-operator-sample-v4"
        good = {"posting_start": "2026-03-01T00:00:00Z", "posting_end": "2026-04-01T12:00:00Z"}
        for invalid in (None, True, [], {}, {"posting_start": good["posting_start"]},
                        {**good, "ignore_credits": True}, {**good, "posting_end": 1},
                        {**good, "posting_start": "2026-03-01T00:00:00"}):
            with self.subTest(invalid=invalid):
                self.manifest["billing_invoice_window"] = invalid
                self.seal()
                self.refused()

    def refused(self, code: str = "FWASTE-REF-254", exit_code: int = 4,
                reason: str | None = None) -> contract.ContractError:
        with self.assertRaises(contract.ContractError) as caught:
            self.load()
        error = caught.exception
        self.assertEqual((error.code, error.exit_code), (code, exit_code))
        if reason is not None:
            self.assertEqual(error.reason, reason)
        self.assertEqual(error.to_dict()["message"], str(error))
        self.assertTrue(error.next_action)
        return error

    def add_link_export(self, *, versioned: bool = True) -> dict:
        headers = ["Link No", "Known"]
        rows = [["fixture-link-1", "2026-03-02T12:00:00Z"]]
        columns = {"id": "Link No", "known_at": "Known"}
        defaults = {
            "left_dataset": "scale", "left_id": "fixture-ticket-1",
            "right_dataset": "scale", "right_id": "fixture-ticket-1",
            "relation_kind": "fixture_relation", "method": "direct",
        }
        if versioned:
            headers += ["Revision", "State", "Previous"]
            rows = [rows[0] + ["r2", "RETRACTED", "r1"]]
            columns.update(revision="Revision", status="State", supersedes="Previous")
        raw = self.make_csv(headers=headers, rows=rows)
        (self.root / "links.csv").write_bytes(raw)
        spec = {
            "dataset_id": "relationships", "kind": "links", "source_system": "fixture-relations",
            "path": "links.csv", "sha256": hashlib.sha256(raw).hexdigest(), "rows": 1,
            "columns": columns, "defaults": defaults,
        }
        if versioned:
            spec["value_maps"] = {"status": {"RETRACTED": "void"}}
        self.manifest["files"].append(spec)
        return spec

    def add_clause_export(self) -> dict:
        columns = {
            "id": "Clause No", "revision": "Revision", "event_at": "Effective From",
            "status": "State", "known_at": "Known", "account_id": "Account",
            "agreement_id": "Agreement", "rule_edition": "Rule Edition",
            "service_kind": "Service", "service_unit": "Measure", "rate": "Rate",
            "currency": "Currency", "effective_to": "Effective Until",
            "dispute_state": "Dispute", "line_kind": "Charge Type",
        }
        values = [
            "fixture-clause-1", "original", "2026-01-01T00:00:00Z", "LIVE",
            "2026-01-02T00:00:00Z", "fixture-account", "fixture-agreement",
            "fixture-rule-edition", "container_pull", "PULL", "20.00", "USD",
            "2027-01-01T00:00:00Z", "CLEAR", "service",
        ]
        raw = self.make_csv(headers=list(columns.values()), rows=[values])
        (self.root / "clauses.csv").write_bytes(raw)
        spec = {
            "dataset_id": "agreements", "kind": "clauses", "source_system": "fixture-contracts",
            "path": "clauses.csv", "sha256": hashlib.sha256(raw).hexdigest(), "rows": 1,
            "columns": columns,
            "defaults": {"scope_role": "support", "clause_kind": "fixed_unit", "price_basis": "Contracted"},
            "value_maps": {"status": {"LIVE": "active"}, "service_unit": {"PULL": "Pull"},
                           "dispute_state": {"CLEAR": "undisputed"}},
        }
        self.manifest["files"].append(spec)
        return spec

    def add_service_export(self) -> dict:
        columns = {"id": "Service No", "agreement_id": "Agreement"}
        raw = self.make_csv(headers=list(columns.values()),
                            rows=[["fixture-service-1", "fixture-agreement"]])
        (self.root / "services.csv").write_bytes(raw)
        spec = {
            "dataset_id": "services", "kind": "stops", "source_system": "fixture-dispatch",
            "path": "services.csv", "sha256": hashlib.sha256(raw).hexdigest(), "rows": 1,
            "columns": columns,
            "defaults": {
                "revision": "original", "event_at": "2026-03-02T10:00:00Z", "status": "active",
                "account_id": "fixture-account", "service_kind": "container_pull",
                "service_unit": "Pull", "service_quantity": "1", "planned_or_actual": "actual",
            },
        }
        self.manifest["files"].append(spec)
        return spec

    def test_v3_clause_mapping_preserves_terms_and_external_authorization(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        self.add_clause_export()
        self.seal()
        package = self.load()
        self.assertEqual(package.datasets["agreements"].rows, [{
            "id": "fixture-clause-1", "revision": "original", "status": "active",
            "event_at": "2026-01-01T00:00:00Z", "known_at": "2026-01-02T00:00:00Z",
            "effective_to": "2027-01-01T00:00:00Z", "account_id": "fixture-account",
            "agreement_id": "fixture-agreement", "rule_edition": "fixture-rule-edition",
            "service_kind": "container_pull", "service_unit": "Pull", "rate": "20.00",
            "currency": "USD", "dispute_state": "undisputed", "line_kind": "service",
            "scope_role": "support", "clause_kind": "fixed_unit", "price_basis": "Contracted",
            "__row__": "1", "__dataset__": "agreements",
        }])
        self.assertEqual(package.manifest["format"], "fwaste-operator-sample-v3")
        self.assertEqual(self.grant["format"], "fwaste-operator-authorization-v1")
        self.assertEqual(package.manifest_sha256, self.grant["manifest_sha256"])
        self.assertEqual(package.datasets["scale"].rows[0]["net"], "5")

    def test_v1_and_v2_refuse_clause_exports(self) -> None:
        self.add_clause_export()
        for profile in ("fwaste-operator-sample-v1", "fwaste-operator-sample-v2"):
            with self.subTest(profile=profile):
                self.manifest["format"] = profile
                self.seal()
                self.refused(reason="unsupported_kind")

    def test_v3_clauses_require_each_identity_and_term_mapping(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        spec = self.add_clause_export()
        original_columns = dict(spec["columns"])
        original_defaults = dict(spec["defaults"])
        for field in (
            "id", "revision", "event_at", "status", "scope_role", "account_id",
            "agreement_id", "rule_edition", "clause_kind", "service_kind", "service_unit",
            "rate", "currency", "price_basis", "effective_to", "dispute_state", "line_kind",
        ):
            with self.subTest(field=field):
                spec["columns"] = {key: value for key, value in original_columns.items() if key != field}
                spec["defaults"] = {key: value for key, value in original_defaults.items() if key != field}
                self.seal()
                self.refused(reason="missing_identity_mapping")

    def test_v3_clause_defaults_are_canonical_and_history_fields_are_optional(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        spec = self.add_clause_export()
        spec["ignored_columns"] = [spec["columns"].pop(field) for field in ("known_at", "service_unit", "rate")]
        spec["defaults"].update(service_unit="Pull", rate="20.00", supersedes="prior-revision")
        self.seal()
        row = self.load().datasets["agreements"].rows[0]
        self.assertEqual((row["service_unit"], row["rate"]), ("Pull", "20.00"))
        self.assertEqual(row["supersedes"], "prior-revision")
        self.assertNotIn("known_at", row)

    def test_v3_clause_semantic_values_remain_available_for_quality_analysis(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        spec = self.add_clause_export()
        spec["defaults"]["scope_role"] = "primary"
        spec["defaults"]["clause_kind"] = "unsupported-fixture-rule"
        spec["value_maps"]["dispute_state"]["CLEAR"] = ""
        spec["ignored_columns"] = [spec["columns"].pop("effective_to")]
        spec["defaults"]["effective_to"] = "invalid-fixture-time"
        self.seal()
        row = self.load().datasets["agreements"].rows[0]
        self.assertEqual(row["scope_role"], "primary")
        self.assertEqual(row["clause_kind"], "unsupported-fixture-rule")
        self.assertEqual(row["dispute_state"], "")
        self.assertEqual(row["effective_to"], "invalid-fixture-time")

    def test_v3_stops_accept_mapped_or_defaulted_agreement_reference(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        spec = self.add_service_export()
        self.seal()
        row = self.load().datasets["services"].rows[0]
        self.assertEqual(row["agreement_id"], "fixture-agreement")
        spec["ignored_columns"] = [spec["columns"].pop("agreement_id")]
        spec["defaults"]["agreement_id"] = "fixture-default-agreement"
        self.seal()
        self.assertEqual(self.load().datasets["services"].rows[0]["agreement_id"], "fixture-default-agreement")
        del spec["defaults"]["agreement_id"]
        self.seal()
        self.assertNotIn("agreement_id", self.load().datasets["services"].rows[0])

    def test_v1_and_v2_stops_refuse_agreement_mapping_and_default(self) -> None:
        spec = self.add_service_export()
        original_columns = dict(spec["columns"])
        original_defaults = dict(spec["defaults"])
        for profile in ("fwaste-operator-sample-v1", "fwaste-operator-sample-v2"):
            for mapping in ("columns", "defaults"):
                with self.subTest(profile=profile, mapping=mapping):
                    self.manifest["format"] = profile
                    spec["columns"] = {key: value for key, value in original_columns.items() if key != "agreement_id"}
                    spec["defaults"] = dict(original_defaults)
                    spec[mapping]["agreement_id"] = "fixture-agreement"
                    self.seal()
                    self.refused(reason="invalid_mapping")

    def test_v3_explicit_clause_join_declarations_are_accepted(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        self.add_clause_export()
        self.add_service_export()
        raw = self.make_csv(headers=["Invoice No"], rows=[["fixture-invoice-line-1"]])
        (self.root / "invoices.csv").write_bytes(raw)
        self.manifest["files"].append({
            "dataset_id": "billing", "kind": "invoices", "source_system": "fixture-billing",
            "path": "invoices.csv", "sha256": hashlib.sha256(raw).hexdigest(), "rows": 1,
            "columns": {"id": "Invoice No"},
            "defaults": {"revision": "original", "event_at": "2026-03-02T12:00:00Z", "status": "active"},
        })
        self.manifest["joins"] = [
            {"id": "service-terms", "left_dataset": "services", "right_dataset": "agreements",
             "kind": "service_clause"},
            {"id": "invoice-terms", "left_dataset": "billing", "right_dataset": "agreements",
             "kind": "invoice_clause"},
        ]
        self.seal()
        self.assertEqual(self.load().manifest["joins"], self.manifest["joins"])

    def test_v3_links_keep_revision_and_retraction_mappings(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        self.add_link_export()
        self.seal()
        row = self.load().datasets["relationships"].rows[0]
        self.assertEqual((row["revision"], row["status"], row["supersedes"]), ("r2", "void", "r1"))

    def test_v3_links_require_revision_and_status_mapping_or_default(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v3"
        spec = self.add_link_export(versioned=False)
        for defaults in ({}, {"revision": "original"}, {"status": "active"}):
            with self.subTest(defaults=defaults):
                spec["defaults"].pop("revision", None)
                spec["defaults"].pop("status", None)
                spec["defaults"].update(defaults)
                self.seal()
                self.refused(reason="missing_identity_mapping")
        spec["defaults"].update(revision="original", status="active")
        self.seal()
        row = self.load().datasets["relationships"].rows[0]
        self.assertEqual((row["revision"], row["status"]), ("original", "active"))

    def test_v2_link_history_fields_and_native_status_mapping_are_preserved(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v2"
        self.add_link_export()
        self.seal()
        package = self.load()
        row = package.datasets["relationships"].rows[0]
        self.assertEqual((row["revision"], row["status"], row["supersedes"]), ("r2", "void", "r1"))
        self.assertEqual(row["known_at"], "2026-03-02T12:00:00Z")
        self.assertEqual(package.manifest["format"], "fwaste-operator-sample-v2")
        self.assertEqual(self.grant["format"], "fwaste-operator-authorization-v1")
        self.assertEqual(package.manifest_sha256, self.grant["manifest_sha256"])

    def test_v2_link_history_requires_revision_and_status_mapping(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v2"
        spec = self.add_link_export()
        original = dict(spec["columns"])
        for field in ("revision", "status"):
            with self.subTest(field=field):
                spec["columns"] = {key: value for key, value in original.items() if key != field}
                self.seal()
                self.refused(reason="missing_identity_mapping")
        spec["columns"] = original

    def test_v2_link_history_allows_canonical_defaults_and_optional_known_time(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v2"
        spec = self.add_link_export(versioned=False)
        spec["ignored_columns"] = [spec["columns"].pop("known_at")]
        spec["defaults"].update(revision="original", status="active")
        # Defaults are already canonical; a native map must not transform them.
        spec["value_maps"] = {"status": {"POSTED": "active"}}
        self.seal()
        row = self.load().datasets["relationships"].rows[0]
        self.assertEqual((row["revision"], row["status"]), ("original", "active"))
        self.assertNotIn("known_at", row)
        self.assertNotIn("supersedes", row)

    def test_v1_links_reject_each_history_field_in_columns_and_defaults(self) -> None:
        spec = self.add_link_export(versioned=False)
        for field in ("revision", "status", "supersedes"):
            for mapping in ("columns", "defaults"):
                with self.subTest(field=field, mapping=mapping):
                    spec[mapping][field] = "unexpected-history"
                    self.seal()
                    self.refused(reason="invalid_mapping")
                    del spec[mapping][field]

    def test_v2_links_do_not_adopt_entity_event_time_or_scope_fields(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v2"
        spec = self.add_link_export()
        for field in ("event_at", "scope_role"):
            with self.subTest(field=field):
                spec["defaults"][field] = "unsupported"
                self.seal()
                self.refused(reason="invalid_mapping")
                del spec["defaults"][field]

    def test_v1_immutable_link_export_remains_accepted_without_history_fields(self) -> None:
        self.add_link_export(versioned=False)
        self.seal()
        row = self.load().datasets["relationships"].rows[0]
        self.assertNotIn("revision", row)
        self.assertNotIn("status", row)
        self.assertEqual(row["method"], "direct")

    def test_v2_entity_only_export_keeps_existing_mapping_behavior(self) -> None:
        self.manifest["format"] = "fwaste-operator-sample-v2"
        self.seal()
        row = self.load().datasets["scale"].rows[0]
        self.assertEqual((row["revision"], row["status"], row["net"]), ("1", "active", "5"))

    def test_unsupported_profile_is_a_typed_schema_refusal(self) -> None:
        for profile in ("fwaste-operator-sample-v0", "fwaste-operator-sample-v5", "v2", None, []):
            with self.subTest(profile=profile):
                self.manifest["format"] = profile
                self.seal()
                self.refused(reason="unsupported_format")

    def test_valid_mapping_bom_and_multiline_record_preserve_census(self) -> None:
        row = self.native_row.copy()
        row[-1] = 'fixture note, with "quotes"\nand a second line'
        raw = self.make_csv(rows=[row], bom=True)
        self.replace_csv(raw)
        self.seal()
        package = self.load()
        dataset = package.datasets["scale"]
        self.assertEqual(dataset.sha256, hashlib.sha256(raw).hexdigest())
        self.assertEqual(package.manifest_sha256, self.grant["manifest_sha256"])
        self.assertEqual(package.authorization_sha256,
                         hashlib.sha256(self.authorization_path.read_bytes()).hexdigest())
        self.assertEqual(package.received_at, "2026-04-02T12:00:00Z")
        self.assertEqual(dataset.rows, [{
            "id": "fixture-ticket-1", "revision": "1", "event_at": "2026-03-02T10:00:00Z",
            "status": "active", "net": "5", "unit": "kg", "mass_basis": "AsReceived",
            "scope_role": "primary", "__row__": "1", "__dataset__": "scale",
        }])
        self.assertNotIn("lane_id", dataset.rows[0])

    def test_defaults_are_canonical_and_not_passed_through_value_maps(self) -> None:
        self.manifest["files"][0]["value_maps"]["mass_basis"] = {"W": "AsReceived"}
        self.seal()
        self.assertEqual(self.load().datasets["scale"].rows[0]["mass_basis"], "AsReceived")

    def test_blank_mapped_values_remain_available_for_quality_analysis(self) -> None:
        row = self.native_row.copy()
        row[3] = ""
        self.replace_csv(self.make_csv(rows=[row]))
        self.seal()
        self.assertEqual(self.load().datasets["scale"].rows[0]["status"], "")

    def test_nonblank_unknown_native_code_is_schema_drift(self) -> None:
        row = self.native_row.copy()
        row[3] = "fixture-secret-native-state"
        self.replace_csv(self.make_csv(rows=[row]))
        self.seal()
        error = self.refused(reason="schema_drift")
        self.assertNotIn(row[3], json.dumps(error.to_dict()))

    def test_value_maps_cannot_name_unmapped_fields_or_nonstrings(self) -> None:
        original = copy.deepcopy(self.manifest["files"][0]["value_maps"])
        for value_maps in ({"lane_id": {"a": "b"}}, {"status": {"A": 1}},
                           {"status": []}, {"status": {}}):
            with self.subTest(value_maps=value_maps):
                self.manifest["files"][0]["value_maps"] = value_maps
                self.seal()
                self.refused(reason="invalid_value_mapping")
        self.manifest["files"][0]["value_maps"] = original

    def test_revoked_authorization_is_checked_before_csv_is_opened(self) -> None:
        self.grant["revoked"] = True
        self.write_grant()
        original = contract._read_relative
        with patch.object(contract, "_read_relative", wraps=original) as reader:
            self.refused("FWASTE-REF-250", 7, "authorization_revoked")
        self.assertEqual([call.args[1] for call in reader.call_args_list], ["manifest.json"])

    def test_missing_authorization_is_not_inferred_from_package_contents(self) -> None:
        self.authorization_path = self.scratch / "never-created.json"
        self.refused("FWASTE-REF-250", 7, "authorization_missing")

    def test_expired_authorization_does_not_use_historical_as_known_at(self) -> None:
        self.grant["expires_at"] = "2026-04-02T12:00:00Z"
        self.write_grant()
        self.refused("FWASTE-REF-511", 5, "authorization_expired")

    def test_future_authorization_refuses(self) -> None:
        self.grant["valid_from"] = "2026-04-03T00:00:00Z"
        self.write_grant()
        self.refused("FWASTE-REF-250", 7, "authorization_not_active")

    def test_stale_authorization_binds_exact_manifest_bytes(self) -> None:
        self.manifest_path.write_bytes(self.manifest_path.read_bytes() + b"\n")
        self.refused("FWASTE-REF-250", 7, "authorization_scope_mismatch")

    def test_self_packaged_authorization_refuses(self) -> None:
        self.authorization_path = self.root / "authorization.json"
        self.write_grant()
        self.refused("FWASTE-REF-250", 7, "authorization_in_package")

    def test_symlink_to_self_packaged_authorization_refuses(self) -> None:
        inside = self.root / "authorization.json"
        inside.write_bytes(self.authorization_path.read_bytes())
        self.authorization_path = self.scratch / "authorization-alias.json"
        self.authorization_path.symlink_to(inside)
        self.refused("FWASTE-REF-250", 7, "authorization_in_package")

    def test_package_owned_alias_cannot_choose_an_external_authorization(self) -> None:
        alias = self.root / "authorization-alias.json"
        alias.symlink_to(self.authorization_path)
        self.authorization_path = alias
        self.refused("FWASTE-REF-250", 7, "authorization_in_package")

    def test_authorization_tenant_and_write_scope_have_distinct_refusals(self) -> None:
        self.grant["tenant_id"] = "other-fixture-tenant"
        self.write_grant()
        self.refused("FWASTE-REF-705", 7, "tenant_mismatch")
        self.grant["tenant_id"] = "fixture-tenant"
        self.grant["capabilities"].append("write_records")
        self.write_grant()
        self.refused("FWASTE-REF-303", 7, "write_capability")

    def test_changed_csv_has_integrity_refusal_before_parsing(self) -> None:
        self.csv_path.write_bytes(b'not even a valid "CSV')
        self.refused("FWASTE-REF-530", 8, "digest_mismatch")

    def test_count_mismatch_has_source_census_refusal(self) -> None:
        self.manifest["files"][0]["rows"] = 2
        self.seal()
        self.refused("FWASTE-REF-509", 8, "row_count_mismatch")

    def test_duplicate_manifest_json_keys_refuse(self) -> None:
        raw = json.dumps(self.manifest).encode("utf-8")
        self.seal(b'{"sample_id":"ambiguous",' + raw[1:])
        self.refused(reason="duplicate_json_key")

    def test_duplicate_authorization_json_keys_refuse(self) -> None:
        raw = json.dumps(self.grant)
        self.authorization_path.write_text('{"revoked":true,' + raw[1:], encoding="utf-8")
        self.refused("FWASTE-REF-250", 7, "duplicate_json_key")

    def test_nonfinite_json_and_overflowed_float_refuse(self) -> None:
        raw = json.dumps(self.manifest).encode("utf-8")
        for number in (b"NaN", b"Infinity", b"-Infinity", b"1e9999"):
            with self.subTest(number=number):
                self.seal(b'{"invalid_number":' + number + b"," + raw[1:])
                self.refused(reason="nonfinite_json")

    def test_duplicate_csv_header_refuses(self) -> None:
        self.replace_csv(self.make_csv(headers=self.headers + ["Notes"],
                                       rows=[self.native_row + ["fixture"]]))
        self.seal()
        self.refused(reason="invalid_csv_header")

    def test_unmapped_header_drift_refuses(self) -> None:
        self.replace_csv(self.make_csv(headers=self.headers + ["New Native Column"],
                                       rows=[self.native_row + ["fixture"]]))
        self.seal()
        self.refused(reason="schema_drift")

    def test_wrong_width_and_unterminated_quotes_refuse(self) -> None:
        raw_header = self.make_csv(rows=[])
        cases = [(raw_header + b"only,two\r\n", "csv_width"),
                 (raw_header + b'"unterminated\r\n', "invalid_csv"),
                 (raw_header + b'bare"quote,1,2026-03-02T10:00:00Z,A,5,KG,fixture\r\n', "invalid_csv"),
                 (raw_header + b'"closed"trailing,1,2026-03-02T10:00:00Z,A,5,KG,fixture\r\n', "invalid_csv")]
        for raw, reason in cases:
            with self.subTest(reason=reason):
                self.replace_csv(raw)
                self.seal()
                self.refused(reason=reason)

    def test_path_traversal_absolute_and_aliases_refuse(self) -> None:
        for path in ("../tickets.csv", "/tmp/tickets.csv", "./tickets.csv", "a//b.csv",
                     "a/../tickets.csv", "a\\tickets.csv", "file:export.csv"):
            with self.subTest(path=path):
                self.manifest["files"][0]["path"] = path
                self.seal()
                self.refused(reason="unsafe_path")

    def test_leaf_and_directory_symlinks_refuse(self) -> None:
        (self.root / "alias.csv").symlink_to(self.csv_path)
        (self.root / "alias-directory").symlink_to(self.root, target_is_directory=True)
        for path in ("alias.csv", "alias-directory/tickets.csv"):
            with self.subTest(path=path):
                self.manifest["files"][0]["path"] = path
                self.seal()
                self.refused(reason="input_unavailable")

    def test_fifo_refuses_without_waiting_for_writer(self) -> None:
        fifo = self.root / "pipe.csv"
        os.mkfifo(fifo)
        self.manifest["files"][0]["path"] = fifo.name
        self.seal()
        self.refused(reason="non_regular_file")

    def test_nested_regular_export_is_allowed(self) -> None:
        nested = self.root / "native-exports"
        nested.mkdir()
        (nested / "tickets.csv").write_bytes(self.csv_path.read_bytes())
        self.manifest["files"][0]["path"] = "native-exports/tickets.csv"
        self.seal()
        self.assertEqual(len(self.load().datasets["scale"].rows), 1)

    def test_duplicate_redelivery_path_or_dataset_refuses(self) -> None:
        duplicate = copy.deepcopy(self.manifest["files"][0])
        duplicate["dataset_id"] = "scale-redelivery"
        self.manifest["files"].append(duplicate)
        self.seal()
        self.refused(reason="duplicate_file")
        duplicate["path"] = "other-file.csv"
        duplicate["dataset_id"] = "scale"
        self.seal()
        self.refused(reason="duplicate_file")

    def test_large_cell_and_byte_budget_refuse(self) -> None:
        row = self.native_row.copy()
        row[-1] = "x" * (contract.MAX_CELL_CHARS + 1)
        self.replace_csv(self.make_csv(rows=[row]))
        self.seal()
        self.refused(reason="cell_limit")
        with patch.object(contract, "MAX_FILE_BYTES", 32):
            self.refused(reason="byte_limit")

    def test_total_byte_budget_is_enforced_across_files(self) -> None:
        raw = self.csv_path.read_bytes()
        duplicate = copy.deepcopy(self.manifest["files"][0])
        duplicate.update(dataset_id="scale-second", path="second.csv", source_system="fixture-second-weighbridge")
        (self.root / "second.csv").write_bytes(raw)
        self.manifest["files"].append(duplicate)
        self.seal()
        with patch.object(contract, "MAX_TOTAL_BYTES", len(raw) + 1):
            self.refused(reason="byte_limit")

    def test_same_source_kind_cannot_be_split_into_overlapping_datasets(self) -> None:
        duplicate = copy.deepcopy(self.manifest["files"][0])
        duplicate.update(dataset_id="scale-second", path="second.csv")
        (self.root / "second.csv").write_bytes(self.csv_path.read_bytes())
        self.manifest["files"].append(duplicate)
        self.seal()
        self.refused(reason="duplicate_source_kind")

        # A distinct source has its own identity namespace. The contract still
        # requires owners to establish that primary populations are disjoint.
        row = self.native_row.copy()
        row[0] = "fixture-second-source-ticket-1"
        raw = self.make_csv(rows=[row])
        (self.root / "second.csv").write_bytes(raw)
        duplicate.update(source_system="fixture-second-weighbridge", sha256=hashlib.sha256(raw).hexdigest())
        self.seal()
        self.assertEqual(set(self.load().datasets), {"scale", "scale-second"})

    def test_row_and_file_limits_refuse_before_data_reads(self) -> None:
        self.manifest["files"][0]["rows"] = contract.MAX_ROWS + 1
        self.seal()
        self.refused(reason="row_limit")
        self.manifest["files"] *= contract.MAX_FILES + 1
        self.seal()
        self.refused(reason="file_limit")

    def test_ambiguous_mapping_unknown_field_and_nonstrings_refuse(self) -> None:
        spec = self.manifest["files"][0]
        original = copy.deepcopy(spec)
        cases = [
            ("defaults", {"id": "collides"}),
            ("columns", {**spec["columns"], "lane_id": "Net"}),
            ("columns", {**spec["columns"], "invented_field": "Notes"}),
            ("defaults", {"scope_role": 1}),
            ("ignored_columns", [{}]),
        ]
        for field, value in cases:
            with self.subTest(field=field, value=value):
                self.manifest["files"][0] = {**original, field: value}
                self.seal()
                self.refused(reason="invalid_mapping")

    def test_missing_identity_mapping_is_structural_refusal(self) -> None:
        del self.manifest["files"][0]["columns"]["revision"]
        self.seal()
        self.refused(reason="missing_identity_mapping")

    def test_join_endpoints_and_unique_ids_are_validated(self) -> None:
        join = {"id": "fixture-join", "left_dataset": "scale", "right_dataset": "missing",
                "kind": "ticket_membership"}
        self.manifest["joins"] = [join]
        self.seal()
        self.refused(reason="invalid_joins")
        join["right_dataset"] = "scale"
        self.manifest["joins"].append(copy.deepcopy(join))
        self.seal()
        self.refused(reason="invalid_joins")

    def test_control_totals_are_preserved_and_population_is_unambiguous(self) -> None:
        control = {"dataset_id": "scale", "kind": "net_mass", "amount": "5",
                   "unit": "kg", "basis": "AsReceived", "movement": "inbound"}
        self.manifest["controls"] = [control]
        self.seal()
        self.assertEqual(self.load().manifest["controls"], [control])
        self.manifest["controls"].append(copy.deepcopy(control))
        self.seal()
        self.refused(reason="invalid_controls")

    def test_duplicate_join_population_with_different_identifiers_refuses(self) -> None:
        join = {"id": "first", "left_dataset": "scale", "right_dataset": "scale",
                "kind": "ticket_membership"}
        self.manifest["joins"] = [join, {**join, "id": "second"}]
        self.seal()
        self.refused(reason="invalid_joins")

    def test_zero_mass_control_cannot_reconcile_an_unknown_movement(self) -> None:
        control = {"dataset_id": "scale", "kind": "net_mass", "amount": "0",
                   "unit": "kg", "basis": "AsReceived", "movement": "unknown"}
        self.manifest["controls"] = [control]
        self.seal()
        self.refused(reason="invalid_controls")
        for movement in ("inbound", "outbound", "internal"):
            with self.subTest(movement=movement):
                control["movement"] = movement
                self.seal()
                self.assertEqual(self.load().manifest["controls"][0]["movement"], movement)

    def test_mass_control_requires_nonnegative_bounded_plain_decimal(self) -> None:
        control = {"dataset_id": "scale", "kind": "net_mass", "amount": "5",
                   "unit": "kg", "basis": "AsReceived", "movement": "inbound"}
        self.manifest["controls"] = [control]
        for amount in ("-1", "-0.000000000000000001", "1e3", "NaN", "Infinity", ".5", "5.",
                       " 5", "5 ", "1,000", "1_000", "9" * 129):
            with self.subTest(amount=amount):
                control["amount"] = amount
                self.seal()
                self.refused(reason="invalid_controls")
        control["amount"] = "+0.000000000000000001"
        self.seal()
        self.assertEqual(self.load().manifest["controls"][0]["amount"], control["amount"])

    def test_invoice_control_retains_signed_exact_amount_and_known_price_basis(self) -> None:
        spec = self.manifest["files"][0]
        spec["kind"] = "invoices"
        spec["columns"] = {"id": "Ticket No", "revision": "Revision", "event_at": "When",
                           "status": "State", "amount": "Net"}
        spec["defaults"] = {"currency": "USD", "price_basis": "Contracted"}
        spec["ignored_columns"] = ["Weight Unit", "Notes"]
        spec["value_maps"] = {"status": {"A": "active"}}
        control = {"dataset_id": "scale", "kind": "invoice_amount", "amount": "0",
                   "unit": "USD", "basis": "nominal", "price_basis": "Unknown"}
        self.manifest["controls"] = [control]
        self.seal()
        self.refused(reason="invalid_controls")
        for price_basis in ("PostedSchedule", "PostedQuote", "Contracted", "Internal", "NetOfIntercompany"):
            with self.subTest(price_basis=price_basis):
                control.update(price_basis=price_basis, amount="-12345678901234567890.000000000000000001")
                self.seal()
                self.assertEqual(self.load().manifest["controls"][0]["amount"], control["amount"])

    def test_invalid_control_basis_and_unknown_dataset_refuse(self) -> None:
        control = {"dataset_id": "scale", "kind": "net_mass", "amount": "5",
                   "unit": "kg", "basis": "nominal", "movement": "inbound"}
        self.manifest["controls"] = [control]
        self.seal()
        self.refused(reason="invalid_controls")
        control.update(basis="AsReceived", dataset_id="missing")
        self.seal()
        self.refused(reason="invalid_controls")

    def test_invalid_time_order_and_naive_timestamps_refuse(self) -> None:
        original = copy.deepcopy(self.manifest)
        for field, value in (("period_end", "2026-03-01T00:00:00Z"),
                             ("extracted_at", "2026-04-03T00:00:00Z"),
                             ("as_known_at", "2026-04-02T01:00:00Z"),
                             ("period_start", "2026-03-01T00:00:00")):
            with self.subTest(field=field):
                self.manifest = {**original, field: value}
                self.seal()
                self.refused()


class TimestampTests(unittest.TestCase):
    def test_offsets_normalize_and_preserve_subseconds(self) -> None:
        self.assertEqual(contract.parse_time("2026-04-02T14:00:00.123456+02:00"),
                         datetime(2026, 4, 2, 12, 0, 0, 123456, tzinfo=timezone.utc))

    def test_naive_date_only_and_bad_offsets_are_typed_refusals(self) -> None:
        for value in (None, 123, "2026-04-02", "2026-04-02T12:00:00",
                      "2026-04-02T12:00:00+99:00", "2026-04-02T12:00:00+01:99",
                      "2026-02-30T12:00:00Z"):
            with self.subTest(value=value), self.assertRaises(contract.ContractError) as caught:
                contract.parse_time(value)
            self.assertEqual((caught.exception.code, caught.exception.exit_code), ("FWASTE-REF-254", 4))


if __name__ == "__main__":
    unittest.main()
