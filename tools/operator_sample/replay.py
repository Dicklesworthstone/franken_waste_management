"""Recompute a saved operator inspection under its bound input semantics.

The caller supplies a package already loaded under a current independent grant.
Saved evidence is data only: it cannot choose files, imports, commands or code.
The original grant and receipt time remain integrity-bound, but are not evidence
that the original consent or receipt was authenticated.
"""

from __future__ import annotations

import re

from contract import ContractError, parse_time
from evidence import canonical_bytes, derivation_report, digest, semantic_manifest


INSPECTION_INTERPRETATION = (
    "Analysis completed. Review row dispositions, residuals, ambiguity and unsupported "
    "decisions; completion is not sample acceptance or a field-gate pass."
)
ENVELOPE_FIELDS = {
    "format", "operation", "status", "field_checkpoint_met", "m1_checkpoint_met",
    "operator_consent_authenticated", "no_claims", "sample_id", "tenant_id", "provenance",
    "manifest_sha256", "authorization_sha256", "received_at", "authorization_scope_checked",
    "report", "interpretation", "evidence",
}
REPORT_FIELDS = {
    "format", "tool_version", "sample_format", "sample_id", "tenant_id", "provenance",
    "as_known_at", "period_start", "period_end", "manifest_sha256", "authorization_sha256",
    "received_at", "report_scope", "datasets", "ticket_totals", "ticket_quality",
    "invoice_totals", "invoice_quality", "placement_comparison", "billing_comparison",
    "joins", "controls", "completeness", "issues", "issue_count", "issues_truncated",
    "issues_by_reason", "supportable", "no_claims", "field_checkpoint_met",
    "production_admission_performed", "financial_lift_claim", "per_account_mass_claim",
}
EVIDENCE_FIELDS = {
    "format", "manifest_sha256", "input_inventory", "semantic_manifest",
    "report_sha256", "derivation_sha256", "evidence_sha256",
}
NO_CLAIM_FIELDS = {
    "execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
    "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
    "competition_law_clearance_claim", "billing_entitlement_determination",
}
INVENTORY_FIELDS = {"dataset_id", "kind", "rows", "sha256"}
SHA256 = re.compile(r"[0-9a-f]{64}\Z")


def _schema(message="The saved inspection has an unsupported or malformed schema."):
    raise ContractError(
        "FWASTE-REF-254", 4, "evidence_schema", message,
        "Use complete inspect output and the trusted inspector version that produced its evidence.",
    )


def _integrity(reason, message):
    raise ContractError(
        "FWASTE-REF-530", 8, reason, message,
        "Keep the conflicting artifacts and reconcile the original inspection with the reviewed source package.",
    )


def _scope():
    raise ContractError(
        "FWASTE-REF-705", 7, "evidence_scope_mismatch",
        "The saved inspection does not belong to the authorized tenant and sample scope.",
        "Supply the inspection for the currently authorized tenant and sample; do not combine tenant evidence.",
    )


def _closed(value, fields):
    if not isinstance(value, dict) or set(value) != fields:
        _schema()


def _text(value):
    return isinstance(value, str) and bool(value) and len(value) <= 4096


def _is_digest(value):
    return isinstance(value, str) and SHA256.fullmatch(value) is not None


def _same(left, right):
    # Canonical bytes preserve JSON types: Python equality conflates False and 0.
    return canonical_bytes(left) == canonical_bytes(right)


def _validate_envelope(saved):
    _closed(saved, ENVELOPE_FIELDS)
    if (saved["format"] != "fwaste-operator-sample-preflight-v1"
            or saved["operation"] != "inspect" or saved["status"] != "completed"
            or saved["interpretation"] != INSPECTION_INTERPRETATION):
        _schema()
    if any(saved[field] is not False for field in
           ("field_checkpoint_met", "m1_checkpoint_met", "operator_consent_authenticated")):
        _schema("A saved inspection must retain its false checkpoint and authentication flags.")
    if saved["authorization_scope_checked"] is not True:
        _schema("A saved inspection must record that its separate authorization scope was checked.")
    _closed(saved["no_claims"], NO_CLAIM_FIELDS)
    if any(value is not False for value in saved["no_claims"].values()):
        _schema("A saved inspection must retain the exact false no-claim flags.")
    for field in ("sample_id", "tenant_id", "provenance", "received_at"):
        if not _text(saved[field]):
            _schema()
    for field in ("manifest_sha256", "authorization_sha256"):
        if not _is_digest(saved[field]):
            _schema()
    try:
        parse_time(saved["received_at"])
    except ContractError:
        _schema("A saved inspection needs a valid explicit-offset receipt timestamp.")

    report = saved["report"]
    _closed(report, REPORT_FIELDS)
    if (report["format"] != "fwaste-operator-sample-report-v1"
            or not isinstance(report["sample_format"], str)
            or report["sample_format"] not in {
                "fwaste-operator-sample-v1", "fwaste-operator-sample-v2", "fwaste-operator-sample-v3"}
            or not _text(report["tool_version"])):
        _schema()
    _closed(report["no_claims"], NO_CLAIM_FIELDS)
    evidence = saved["evidence"]
    _closed(evidence, EVIDENCE_FIELDS)
    if evidence["format"] != "fwaste-operator-sample-evidence-v1":
        _schema()
    for field in ("manifest_sha256", "report_sha256", "derivation_sha256", "evidence_sha256"):
        if not _is_digest(evidence[field]):
            _schema()
    inventory = evidence["input_inventory"]
    if not isinstance(inventory, list):
        _schema()
    for item in inventory:
        _closed(item, INVENTORY_FIELDS)
        if (not _text(item["dataset_id"]) or not _text(item["kind"])
                or type(item["rows"]) is not int or item["rows"] < 0
                or not _is_digest(item["sha256"])):
            _schema()
    # This also checks callers using the Python API directly rather than the
    # bounded JSON reader. No floating values or non-JSON types are accepted.
    canonical_bytes(saved)
    return report, evidence


def _validate_scope_and_metadata(package, saved, report, evidence):
    manifest = package.manifest
    for field in ("tenant_id", "sample_id"):
        if not _same(saved[field], manifest[field]) or not _same(report[field], manifest[field]):
            _scope()
    if report["report_scope"] != "tenant_only":
        _scope()
    for field in ("sample_id", "tenant_id", "provenance", "manifest_sha256",
                  "authorization_sha256", "received_at"):
        if not _same(saved[field], report[field]):
            _integrity("evidence_metadata_mismatch",
                       "The saved envelope contradicts its integrity-bound report metadata.")
    for field in ("provenance", "as_known_at", "period_start", "period_end"):
        if not _same(report[field], manifest[field]):
            _integrity("evidence_input_mismatch",
                       "The saved inspection uses a different declared input population or evidence cut.")
    if (report["sample_format"] != manifest["format"]
            or saved["manifest_sha256"] != package.manifest_sha256
            or evidence["manifest_sha256"] != package.manifest_sha256):
        _integrity("evidence_input_mismatch",
                   "The saved inspection is not bound to the currently reviewed manifest.")


def _validate_artifact(report, evidence):
    content = {key: value for key, value in evidence.items() if key != "evidence_sha256"}
    if digest("evidence", content) != evidence["evidence_sha256"]:
        _integrity("evidence_digest_mismatch", "The saved evidence descriptor fails its content digest.")
    if digest("report", report) != evidence["report_sha256"]:
        _integrity("report_digest_mismatch", "The saved report fails its bound content digest.")
    if digest("derivation", derivation_report(report)) != evidence["derivation_sha256"]:
        _integrity("derivation_digest_mismatch", "The saved derivation fails its bound content digest.")


def _validate_inventory(package, report, evidence):
    expected = [
        {"dataset_id": identifier, "kind": dataset.spec["kind"],
         "rows": len(dataset.rows), "sha256": dataset.sha256}
        for identifier, dataset in sorted(package.datasets.items())
    ]
    if not _same(evidence["input_inventory"], expected):
        _integrity("evidence_input_mismatch",
                   "The saved evidence inventory differs from the authorized source files and census.")
    if not isinstance(report["datasets"], list):
        _schema()
    recorded = []
    for summary in report["datasets"]:
        if (not isinstance(summary, dict)
                or not {"dataset_id", "kind", "sha256", "row_accounting"}.issubset(summary)
                or not isinstance(summary["row_accounting"], dict)
                or "input" not in summary["row_accounting"]):
            _schema()
        recorded.append({"dataset_id": summary["dataset_id"], "kind": summary["kind"],
                         "rows": summary["row_accounting"]["input"], "sha256": summary["sha256"]})
    if not _same(recorded, expected):
        _integrity("evidence_input_mismatch",
                   "The saved report's source inventory contradicts the authorized package.")


def replay_inspection(package, saved: dict) -> dict:
    """Verify artifact binding and reproduce every substantive report field.

    Current authorization must be checked by ``load_package`` before the caller
    opens saved evidence. Original receipt metadata is not a new access grant.
    """
    report, evidence = _validate_envelope(saved)
    _validate_scope_and_metadata(package, saved, report, evidence)
    _validate_artifact(report, evidence)
    _validate_inventory(package, report, evidence)
    semantics_before = semantic_manifest()
    if not _same(evidence["semantic_manifest"], semantics_before):
        raise ContractError(
            "FWASTE-REF-254", 4, "evidence_semantics_mismatch",
            "The saved inspection uses evaluator or runtime semantics different from this trusted installation.",
            "Use the matching trusted inspector and runtime; do not silently reinterpret historical evidence.",
        )

    from analysis import analyze_package

    recomputed = analyze_package(package)
    if not _same(semantics_before, semantic_manifest()):
        raise ContractError(
            "FWASTE-REF-254", 4, "semantics_changed_during_replay",
            "The trusted evaluator changed while replay was running.",
            "Use a stable trusted inspector installation and rerun the verification.",
        )
    if not _same(derivation_report(report), derivation_report(recomputed)):
        raise ContractError(
            "FWASTE-REF-531", 8, "computational_replay_mismatch",
            "Recomputation did not reproduce the saved report's substantive results.",
            "Preserve both results and investigate the source, evaluator and report discrepancy privately.",
        )
    return {
        "format": "fwaste-operator-sample-replay-v1", "status": "verified",
        "manifest_sha256": package.manifest_sha256,
        "evidence_sha256": evidence["evidence_sha256"],
        "report_sha256": evidence["report_sha256"],
        "replayed_report_sha256": digest("report", recomputed),
        "derivation_sha256": evidence["derivation_sha256"],
        "original_authorization_sha256": report["authorization_sha256"],
        "current_authorization_sha256": package.authorization_sha256,
        "original_received_at": report["received_at"], "current_received_at": package.received_at,
        "artifact_integrity_verified": True, "semantics_match": True,
        "computational_replay_verified": True,
        "independent_attestation": False, "original_consent_authenticated": False,
        "original_receipt_authenticated": False,
        "field_checkpoint_met": False, "m1_checkpoint_met": False,
        "production_admission_performed": False,
    }
