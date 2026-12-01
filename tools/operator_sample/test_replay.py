"""Replay real CLI reports against synthetic inputs and adversarial saved evidence.

The independent digest implementation below follows the documented envelope
profile; tests never import the producer's hashing or verification functions.
All generated files remain in ignored scratch storage under repository policy.
"""

from __future__ import annotations

from copy import deepcopy
import hashlib
import importlib.util
import json
import marshal
import os
from pathlib import Path
import shutil
import subprocess
import struct
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
CLI = HERE / "inspect_sample.py"
EVIDENCE_FORMAT = "fwaste-operator-sample-evidence-v1"
EVIDENCE_KEYS = {
    "format", "manifest_sha256", "input_inventory", "semantic_manifest",
    "report_sha256", "derivation_sha256", "evidence_sha256",
}
SEMANTIC_MODULES = (
    "analysis.py", "billing.py", "contract.py", "evidence.py",
    "inspect_sample.py", "placement.py", "replay.py",
)
NO_CLAIM_KEYS = {
    "execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
    "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
    "competition_law_clearance_claim", "billing_entitlement_determination",
}
VERIFICATION_TRUE = (
    "artifact_integrity_verified", "semantics_match", "computational_replay_verified",
)
VERIFICATION_FALSE = (
    "independent_attestation", "original_consent_authenticated", "original_receipt_authenticated",
    "field_checkpoint_met", "m1_checkpoint_met", "production_admission_performed",
)


def canonical(value):
    return json.dumps(value, ensure_ascii=True, sort_keys=True, separators=(",", ":"),
                      allow_nan=False).encode("ascii")


def commitment(kind, value):
    domain = EVIDENCE_FORMAT.encode("ascii") + b":" + kind.encode("ascii") + b"\0"
    return hashlib.sha256(domain + canonical(value)).hexdigest()


def derivation(report):
    return {key: value for key, value in report.items()
            if key not in {"received_at", "authorization_sha256"}}


def reseal(saved):
    """Create an internally consistent forgery that recomputation must catch."""
    evidence = saved["evidence"]
    evidence["report_sha256"] = commitment("report", saved["report"])
    evidence["derivation_sha256"] = commitment("derivation", derivation(saved["report"]))
    evidence["evidence_sha256"] = commitment(
        "evidence", {key: value for key, value in evidence.items() if key != "evidence_sha256"},
    )


class ReplayCliTests(unittest.TestCase):
    def setUp(self):
        base = Path(os.environ.get("CARGO_TARGET_TMPDIR", HERE.parents[1] / "target" / "test-operator-sample"))
        base.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(prefix="replay-synthetic-", dir=base))
        self.evidence_path = self.root / "saved-inspection.json"
        self.use_fixture("synthetic-month")

    def use_fixture(self, name):
        self.fixture = self.root / name
        shutil.copytree(HERE / "fixtures" / name, self.fixture)
        self.manifest = self.fixture / "package" / "manifest.json"
        self.authorization = self.fixture / "authorization.json"

    def run_cli(self, *args, cwd=None, env=None, timeout=20, cli=None):
        result = subprocess.run(
            [sys.executable, "-I", str(cli or CLI), *args], cwd=cwd or self.root,
            env=env, capture_output=True, text=True, timeout=timeout,
        )
        self.assertEqual(result.stderr, "", result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 1, result.stdout)
        payload = json.loads(result.stdout)
        self.assertEqual(payload["format"], "fwaste-operator-sample-preflight-v1")
        for flag in ("field_checkpoint_met", "m1_checkpoint_met", "operator_consent_authenticated"):
            self.assertIs(payload[flag], False)
        self.assertEqual(set(payload["no_claims"]), NO_CLAIM_KEYS)
        self.assertTrue(all(value is False for value in payload["no_claims"].values()))
        return result.returncode, payload, result.stdout

    def command(self, operation, *, manifest=None, authorization=None, evidence=None, **options):
        arguments = [operation, "--manifest", str(manifest or self.manifest),
                     "--authorization", str(authorization or self.authorization)]
        if operation == "replay":
            arguments.extend(["--evidence", str(evidence or self.evidence_path)])
        return self.run_cli(*arguments, **options)

    def capture(self):
        code, saved, raw = self.command("inspect")
        self.assertEqual(code, 0)
        self.assertEqual(saved["status"], "completed")
        self.assertEqual(saved["operation"], "inspect")
        self.assertEqual(saved["evidence"]["format"], EVIDENCE_FORMAT)
        self.evidence_path.write_text(raw, encoding="utf-8")
        return saved

    def write_saved(self, saved):
        self.evidence_path.write_text(json.dumps(saved, ensure_ascii=True), encoding="utf-8")

    def change_grant(self, **changes):
        grant = json.loads(self.authorization.read_text(encoding="utf-8"))
        grant.update(changes)
        self.authorization.write_text(json.dumps(grant), encoding="utf-8")

    @staticmethod
    def snapshot(path):
        return {str(item.relative_to(path)): (item.read_bytes(), item.stat().st_mtime_ns)
                for item in path.rglob("*") if item.is_file()}

    def assert_replayed(self, saved, **options):
        code, payload, raw = self.command("replay", **options)
        self.assertEqual(code, 0, raw)
        self.assertEqual(payload["status"], "completed")
        self.assertEqual(payload["operation"], "replay")
        verification = payload["verification"]
        self.assertEqual(verification["status"], "verified")
        for flag in VERIFICATION_TRUE:
            self.assertIs(verification[flag], True)
        for flag in VERIFICATION_FALSE:
            self.assertIs(verification[flag], False)
        self.assertEqual(verification["original_received_at"], saved["received_at"])
        self.assertEqual(verification["original_authorization_sha256"], saved["authorization_sha256"])
        self.assertEqual(verification["current_authorization_sha256"], payload["authorization_sha256"])
        self.assertEqual(verification["current_received_at"], payload["received_at"])
        self.assertEqual(verification["manifest_sha256"], saved["manifest_sha256"])
        self.assertEqual(verification["report_sha256"], saved["evidence"]["report_sha256"])
        self.assertEqual(verification["derivation_sha256"], saved["evidence"]["derivation_sha256"])
        self.assertNotIn(str(self.root), raw)
        return payload

    def assert_refused(self, expected_exit, *, reason=None, code=None, **options):
        actual, payload, raw = self.command("replay", **options)
        self.assertEqual(actual, expected_exit, raw)
        self.assertEqual(payload["status"], "refused")
        self.assertEqual(payload["operation"], "replay")
        self.assertEqual(payload["error"]["exit_code"], expected_exit)
        if reason is not None:
            self.assertEqual(payload["error"]["reason"], reason)
        if code is not None:
            self.assertEqual(payload["error"]["code"], code)
        self.assertNotIn(str(self.root), raw)
        self.assertNotIn("PRIVATE_REPLAY_MARKER", raw)
        self.assertNotIn("report", payload)
        self.assertNotIn("verification", payload)
        return payload

    def test_real_v1_inspection_replays_without_upgrading_any_assurance_claim(self):
        saved = self.capture()
        payload = self.assert_replayed(saved)
        self.assertNotEqual(payload["verification"]["current_received_at"], saved["received_at"])
        self.assertIs(payload["operator_consent_authenticated"], False)
        self.assertIs(saved["report"]["financial_lift_claim"], False)
        self.assertIs(saved["report"]["production_admission_performed"], False)

    def test_real_v3_billing_inspection_replays_its_findings(self):
        self.use_fixture("synthetic-billing")
        saved = self.capture()
        self.assertEqual(saved["report"]["sample_format"], "fwaste-operator-sample-v3")
        self.assertTrue(saved["report"]["billing_comparison"]["candidate_totals"])
        self.assert_replayed(saved)

    def test_real_v4_later_postings_replay_with_separate_native_controls(self):
        self.use_fixture("synthetic-billing-window")
        saved = self.capture()
        report = saved["report"]
        self.assertEqual(report["sample_format"], "fwaste-operator-sample-v4")
        self.assertEqual(report["completeness"]["status"], "matched_declared_controls")
        billing = report["billing_comparison"]
        self.assertEqual(billing["billing_invoice_window"]["posting_end"], "2026-12-01T02:00:00Z")
        self.assertEqual(sum(case["included_late_posting_invoice_count"] for case in billing["cases"]), 3)
        self.assert_replayed(saved)

    def test_trusted_modules_ignore_timestamp_valid_bytecode_with_different_semantics(self):
        baseline = self.capture()
        copied = self.root / "source-only-inspector"
        copied.mkdir()
        for name in SEMANTIC_MODULES:
            destination = copied / name
            shutil.copy2(HERE / name, destination)
            if name == "inspect_sample.py":
                continue
            # A pyc header's mtime and size can match the current source even
            # though the cached code has different behavior. This is a valid
            # timestamp cache, independent of whether future writes are off.
            source = destination.read_bytes()
            stat = destination.stat()
            code = compile("raise RuntimeError('UNTRUSTED_BYTECODE_SENTINEL')\n", str(destination), "exec")
            raw = (importlib.util.MAGIC_NUMBER
                   + struct.pack("<III", 0, int(stat.st_mtime) & 0xFFFFFFFF, len(source))
                   + marshal.dumps(code))
            cache = Path(importlib.util.cache_from_source(str(destination)))
            cache.parent.mkdir(exist_ok=True)
            cache.write_bytes(raw)
        control = subprocess.run(
            [sys.executable, "-I", "-c", "import sys; sys.path.insert(0, sys.argv[1]); import contract", str(copied)],
            capture_output=True, text=True, timeout=20,
        )
        self.assertNotEqual(control.returncode, 0)
        self.assertIn("UNTRUSTED_BYTECODE_SENTINEL", control.stderr)
        before = self.snapshot(copied)
        code, inspected, _ = self.command("inspect", cli=copied / "inspect_sample.py")
        self.assertEqual(code, 0)
        self.assertEqual(derivation(inspected["report"]), derivation(baseline["report"]))
        self.assertEqual(inspected["evidence"]["semantic_manifest"], baseline["evidence"]["semantic_manifest"])
        self.assert_replayed(baseline, cli=copied / "inspect_sample.py")
        self.assertEqual(self.snapshot(copied), before)

    def test_source_loader_refuses_symlinks_and_nonregular_files_before_running_them(self):
        for kind in ("symlink", "fifo", "directory"):
            with self.subTest(kind=kind):
                copied = self.root / ("source-boundary-" + kind)
                copied.mkdir()
                shutil.copy2(CLI, copied / "inspect_sample.py")
                source = copied / "contract.py"
                if kind == "symlink":
                    source.symlink_to(HERE / "contract.py")
                elif kind == "fifo":
                    os.mkfifo(source)
                else:
                    source.mkdir()
                code, payload, raw = self.command("verify", cli=copied / "inspect_sample.py", timeout=3)
                self.assertEqual(code, 4, raw)
                self.assertEqual(payload["error"]["reason"], "inspection_incomplete")
                self.assertNotIn(str(copied), raw)

    def test_evidence_commitments_and_source_fingerprints_match_documented_profile(self):
        saved = self.capture()
        evidence = saved["evidence"]
        self.assertEqual(set(evidence), EVIDENCE_KEYS)
        self.assertEqual(evidence["manifest_sha256"], hashlib.sha256(self.manifest.read_bytes()).hexdigest())
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        expected_inventory = [{key: spec[key] for key in ("dataset_id", "kind", "rows", "sha256")}
                              for spec in sorted(manifest["files"], key=lambda row: row["dataset_id"])]
        self.assertEqual(evidence["input_inventory"], expected_inventory)
        self.assertEqual(evidence["report_sha256"], commitment("report", saved["report"]))
        self.assertEqual(evidence["derivation_sha256"], commitment("derivation", derivation(saved["report"])))
        self.assertEqual(evidence["evidence_sha256"], commitment(
            "evidence", {key: value for key, value in evidence.items() if key != "evidence_sha256"},
        ))
        semantics = evidence["semantic_manifest"]
        self.assertEqual(semantics["format"], "fwaste-operator-sample-semantics-v1")
        self.assertEqual(semantics["canonical_profile"], "json-ascii-sorted-compact-integer-v1")
        self.assertEqual(semantics["runtime"], {
            "implementation": sys.implementation.name, "version": list(sys.version_info),
        })
        self.assertEqual(semantics["source_files"], [
            {"path": name, "sha256": hashlib.sha256((HERE / name).read_bytes()).hexdigest()}
            for name in SEMANTIC_MODULES
        ])
        self.assertEqual(semantics["derivation_exclusions"], ["authorization_sha256", "received_at"])

    def test_saved_evidence_and_authorized_inputs_can_move_to_another_directory(self):
        saved = self.capture()
        moved = self.root / "relocated-inputs"
        shutil.copytree(self.fixture, moved)
        moved_evidence = self.root / "relocated-inspection.json"
        shutil.copyfile(self.evidence_path, moved_evidence)
        self.assert_replayed(saved, manifest=moved / "package" / "manifest.json",
                             authorization=moved / "authorization.json", evidence=moved_evidence)

    def test_evidence_json_whitespace_and_key_order_do_not_change_the_report(self):
        saved = self.capture()
        self.evidence_path.write_text(json.dumps(saved, indent=2, sort_keys=False) + "\n", encoding="utf-8")
        self.assert_replayed(saved)

    def test_renewed_current_grant_preserves_the_original_commitment(self):
        saved = self.capture()
        self.change_grant(grant_id="synthetic-renewed-grant", reviewed_by="synthetic-renewal-reviewer")
        new_digest = hashlib.sha256(self.authorization.read_bytes()).hexdigest()
        self.assertNotEqual(new_digest, saved["authorization_sha256"])
        payload = self.assert_replayed(saved)
        self.assertEqual(payload["authorization_sha256"], new_digest)
        self.assertEqual(payload["verification"]["original_authorization_sha256"], saved["authorization_sha256"])

    def test_expired_or_revoked_grant_wins_over_invalid_csv_and_invalid_evidence(self):
        saved = self.capture()
        original_grant = self.authorization.read_bytes()
        for revoked, expected, reason in (
            (False, 5, "authorization_expired"), (True, 7, "authorization_revoked"),
        ):
            with self.subTest(reason=reason):
                self.authorization.write_bytes(original_grant)
                self.change_grant(revoked=revoked, valid_from="2000-01-01T00:00:00Z",
                                  expires_at="2001-01-01T00:00:00Z")
                self.evidence_path.write_text("PRIVATE_REPLAY_MARKER malformed evidence", encoding="utf-8")
                (self.manifest.parent / "tickets.csv").write_text("PRIVATE_REPLAY_MARKER\n", encoding="utf-8")
                self.assert_refused(expected, reason=reason)
        self.assertTrue(saved["report"]["received_at"])

    def test_expired_grant_is_checked_before_a_fifo_evidence_path_is_opened(self):
        self.capture()
        self.change_grant(valid_from="2000-01-01T00:00:00Z", expires_at="2001-01-01T00:00:00Z")
        fifo = self.root / "denied-evidence.fifo"
        os.mkfifo(fifo)
        self.assert_refused(5, reason="authorization_expired", evidence=fifo, timeout=5)

    def test_replay_cli_cannot_backdate_the_authorization_clock(self):
        self.capture()
        self.change_grant(valid_from="2000-01-01T00:00:00Z", expires_at="2001-01-01T00:00:00Z")
        code, payload, raw = self.run_cli(
            "replay", "--manifest", str(self.manifest), "--authorization", str(self.authorization),
            "--evidence", str(self.evidence_path), "--now", "2000-06-01T00:00:00Z",
        )
        self.assertEqual(code, 2)
        self.assertEqual(payload["status"], "usage_error")
        self.assertNotIn(str(self.root), raw)

    def test_replay_cannot_use_package_supplied_authorization(self):
        self.capture()
        untrusted_grant = self.manifest.parent / "embedded-authorization.json"
        shutil.copyfile(self.authorization, untrusted_grant)
        self.assert_refused(7, reason="authorization_in_package", authorization=untrusted_grant)

    def test_cross_tenant_grant_refuses_before_payload_integrity_checks(self):
        self.capture()
        self.change_grant(tenant_id="another-synthetic-tenant")
        self.evidence_path.write_text("PRIVATE_REPLAY_MARKER", encoding="utf-8")
        (self.manifest.parent / "tickets.csv").write_text("PRIVATE_REPLAY_MARKER\n", encoding="utf-8")
        self.assert_refused(7, reason="tenant_mismatch", code="FWASTE-REF-705")

    def test_changed_source_bytes_fail_the_original_authorized_digest(self):
        self.capture()
        with (self.manifest.parent / "tickets.csv").open("a", encoding="utf-8") as stream:
            stream.write("PRIVATE_REPLAY_MARKER\n")
        self.assert_refused(8, reason="digest_mismatch", code="FWASTE-REF-530")

    def test_a_newly_authorized_manifest_cannot_substitute_for_the_saved_inputs(self):
        self.capture()
        manifest = json.loads(self.manifest.read_text(encoding="utf-8"))
        manifest["controls"][0]["amount"] = "1234567"
        self.manifest.write_text(json.dumps(manifest), encoding="utf-8")
        self.change_grant(manifest_sha256=hashlib.sha256(self.manifest.read_bytes()).hexdigest())
        self.assert_refused(8, code="FWASTE-REF-530")

    def test_saved_scope_cannot_be_rewritten_to_another_tenant_or_sample(self):
        original = self.capture()
        for field in ("tenant_id", "sample_id"):
            with self.subTest(field=field):
                saved = deepcopy(original)
                saved[field] = "another-synthetic-scope"
                saved["report"][field] = "another-synthetic-scope"
                reseal(saved)
                self.write_saved(saved)
                self.assert_refused(7, reason="evidence_scope_mismatch", code="FWASTE-REF-705")

    def test_outer_metadata_must_match_the_bound_report(self):
        original = self.capture()
        for field, value in (("authorization_sha256", "0" * 64), ("provenance", "operator")):
            with self.subTest(field=field):
                saved = deepcopy(original)
                saved[field] = value
                self.write_saved(saved)
                self.assert_refused(8, reason="evidence_metadata_mismatch", code="FWASTE-REF-530")

    def test_rehashed_input_inventory_cannot_claim_different_source_counts(self):
        saved = self.capture()
        saved["evidence"]["input_inventory"][0]["rows"] += 1
        reseal(saved)
        self.write_saved(saved)
        self.assert_refused(8, reason="evidence_input_mismatch", code="FWASTE-REF-530")

    def test_changed_report_without_new_commitments_fails_artifact_integrity(self):
        saved = self.capture()
        saved["report"]["issue_count"] += 1
        self.write_saved(saved)
        self.assert_refused(8, reason="report_digest_mismatch", code="FWASTE-REF-530")

    def test_rehashed_report_changes_still_fail_computational_replay(self):
        original = self.capture()
        for alteration in ("mass", "missing_section", "truncation", "false_to_zero", "nested_metadata"):
            with self.subTest(alteration=alteration):
                saved = deepcopy(original)
                report = saved["report"]
                if alteration == "mass":
                    report["ticket_totals"][0]["mass_ug"] = str(int(report["ticket_totals"][0]["mass_ug"]) + 1)
                elif alteration == "missing_section":
                    report.pop("placement_comparison")
                elif alteration == "truncation":
                    report["issues_truncated"] = not report["issues_truncated"]
                elif alteration == "false_to_zero":
                    report["no_claims"]["billing_entitlement_determination"] = 0
                else:
                    report["billing_comparison"]["authorization_sha256"] = "0" * 64
                reseal(saved)
                self.write_saved(saved)
                if alteration == "missing_section":
                    self.assert_refused(4, reason="evidence_schema", code="FWASTE-REF-254")
                else:
                    self.assert_refused(8, reason="computational_replay_mismatch", code="FWASTE-REF-531")

    def test_forged_billing_direction_cannot_pass_by_rehashing_the_report(self):
        self.use_fixture("synthetic-billing")
        saved = self.capture()
        case = next(row for row in saved["report"]["billing_comparison"]["cases"]
                    if row["direction"] is not None)
        case["direction"] = "OperatorOwes" if case["direction"] == "CustomerOwes" else "CustomerOwes"
        case["status"] = case["direction"] + "Candidate"
        reseal(saved)
        self.write_saved(saved)
        self.assert_refused(8, reason="computational_replay_mismatch", code="FWASTE-REF-531")

    def test_outer_assurance_flags_cannot_be_true_or_numeric_false(self):
        original = self.capture()
        for value in (True, 0):
            with self.subTest(value=value):
                saved = deepcopy(original)
                saved["operator_consent_authenticated"] = value
                self.write_saved(saved)
                self.assert_refused(4, reason="evidence_schema", code="FWASTE-REF-254")

    def test_wrong_runtime_or_source_semantics_require_a_compatible_verifier(self):
        original = self.capture()
        for alteration in ("runtime", "source", "missing_module", "exclusions"):
            with self.subTest(alteration=alteration):
                saved = deepcopy(original)
                semantics = saved["evidence"]["semantic_manifest"]
                if alteration == "runtime":
                    semantics["runtime"]["version"][0] += 1
                elif alteration == "source":
                    semantics["source_files"][0]["sha256"] = "0" * 64
                elif alteration == "missing_module":
                    semantics["source_files"].pop()
                else:
                    semantics["derivation_exclusions"].append("no_claims")
                reseal(saved)
                self.write_saved(saved)
                self.assert_refused(4, code="FWASTE-REF-254")

    def test_untrusted_semantic_paths_are_never_loaded_or_executed(self):
        saved = self.capture()
        sentinel = self.root / "untrusted-module-executed"
        malicious_module = self.root / "private-module.py"
        malicious_module.write_text(
            "from pathlib import Path\nPath(" + repr(str(sentinel)) + ").write_text('executed')\n",
            encoding="utf-8",
        )
        saved["evidence"]["semantic_manifest"]["source_files"].append({
            "path": str(malicious_module), "sha256": hashlib.sha256(malicious_module.read_bytes()).hexdigest(),
        })
        reseal(saved)
        self.write_saved(saved)
        self.assert_refused(4, code="FWASTE-REF-254")
        self.assertFalse(sentinel.exists())

    def test_saved_next_actions_are_data_and_never_executed(self):
        saved = self.capture()
        sentinel = self.root / "bundle-command-executed"
        saved["report"]["supportable"][0]["reason"] = "PRIVATE_REPLAY_MARKER; touch " + str(sentinel)
        reseal(saved)
        self.write_saved(saved)
        self.assert_refused(8, reason="computational_replay_mismatch", code="FWASTE-REF-531")
        self.assertFalse(sentinel.exists())

    def test_current_directory_and_pythonpath_cannot_replace_replay_modules(self):
        saved = self.capture()
        poisoned = self.root / "untrusted-cwd"
        poisoned.mkdir()
        for module in SEMANTIC_MODULES:
            (poisoned / module).write_text("raise RuntimeError('PRIVATE_REPLAY_MARKER')\n", encoding="utf-8")
        self.assert_replayed(saved, cwd=poisoned, env=dict(os.environ, PYTHONPATH=str(poisoned)))

    def test_malformed_saved_json_is_refused_without_private_parser_details(self):
        self.capture()
        malformed = {
            "duplicate": b'{"PRIVATE_REPLAY_MARKER":0,"PRIVATE_REPLAY_MARKER":1}',
            "nonfinite": b'{"PRIVATE_REPLAY_MARKER":NaN}',
            "float": b'{"PRIVATE_REPLAY_MARKER":1.0}',
            "invalid_utf8": b'{"PRIVATE_REPLAY_MARKER":"\xff"}',
            "deep": (b'{"PRIVATE_REPLAY_MARKER":' + b'[' * 1000 + b'0' + b']' * 1000 + b'}'),
        }
        for label, raw in malformed.items():
            with self.subTest(label=label):
                self.evidence_path.write_bytes(raw)
                self.assert_refused(4, code="FWASTE-REF-254")

    def test_oversized_evidence_is_refused_before_json_processing(self):
        self.capture()
        with self.evidence_path.open("wb") as stream:
            stream.truncate(64 * 1024 * 1024 + 1)
        self.assert_refused(4, code="FWASTE-REF-254")

    def test_fifo_evidence_refuses_promptly_instead_of_waiting_for_a_writer(self):
        self.capture()
        fifo = self.root / "evidence.fifo"
        os.mkfifo(fifo)
        self.assert_refused(4, evidence=fifo, timeout=5, code="FWASTE-REF-254")

    def test_evidence_symlinks_are_refused_at_leaf_and_parent_components(self):
        self.capture()
        leaf = self.root / "evidence-alias.json"
        leaf.symlink_to(self.evidence_path)
        self.assert_refused(4, evidence=leaf, code="FWASTE-REF-254")
        real_parent = self.root / "actual-evidence-directory"
        real_parent.mkdir()
        shutil.copyfile(self.evidence_path, real_parent / "saved.json")
        alias_parent = self.root / "aliased-evidence-directory"
        alias_parent.symlink_to(real_parent, target_is_directory=True)
        self.assert_refused(4, evidence=alias_parent / "saved.json", code="FWASTE-REF-254")

    def test_only_a_full_completed_inspection_is_a_replay_input(self):
        saved = self.capture()
        code, verified, raw = self.command("verify")
        self.assertEqual(code, 0)
        for candidate in (saved["report"], verified, {**saved, "operation": "replay"}):
            with self.subTest(operation=candidate.get("operation")):
                self.write_saved(candidate)
                self.assert_refused(4, code="FWASTE-REF-254")

    def test_replay_success_and_failure_preserve_inputs_and_create_no_code_cache(self):
        saved = self.capture()
        before = self.snapshot(self.fixture)
        code_cache = HERE / "__pycache__"
        cache_before = self.snapshot(code_cache) if code_cache.exists() else {}
        self.assert_replayed(saved)
        saved["report"]["issue_count"] += 1
        self.write_saved(saved)
        self.assert_refused(8, code="FWASTE-REF-530")
        self.assertEqual(self.snapshot(self.fixture), before)
        self.assertEqual(self.snapshot(code_cache) if code_cache.exists() else {}, cache_before)

    def test_saved_and_replayed_evidence_does_not_embed_grants_or_private_paths(self):
        self.change_grant(reviewed_by="PRIVATE_REPLAY_MARKER_REVIEWER",
                          consent_ref="PRIVATE_REPLAY_MARKER_CONSENT")
        saved = self.capture()
        encoded = json.dumps(saved, sort_keys=True)
        self.assertNotIn("PRIVATE_REPLAY_MARKER", encoded)
        self.assertNotIn(str(self.root), encoded)
        self.assertNotIn("account-1", encoded)
        payload = self.assert_replayed(saved)
        self.assertNotIn("PRIVATE_REPLAY_MARKER", json.dumps(payload))


if __name__ == "__main__":
    unittest.main()
