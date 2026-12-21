#!/usr/bin/env python3
"""Compare a saved, replayable inspection with the read-only Rust field reader.

Run locally with python3 -I -B. All inputs, outputs and fingerprints stay in
the approved compartment. The saved inspection never selects an executable.
"""
from __future__ import annotations

from collections import defaultdict
from datetime import datetime, timezone
import hashlib
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import runpy
import stat
import subprocess
import sys

# Install the inspector's source-only loader, without adding the sample or
# tool directory to sys.path. Reuse its closed parser and all access checks.
INSPECTOR = runpy.run_path(str(Path(__file__).resolve().with_name("inspect_sample.py")))
from contract import (ContractError, _check_authorization, _read_authorization,
                      _strict_json, _unique_object, load_package)
from evidence import canonical_bytes, read_evidence, semantic_manifest
from replay import replay_inspection
import analysis

PROFILE = "fwaste-mapped-comparison-v1"
MAX_BYTES = 32 * 1024 * 1024
MAX_ROWS = 100_000
UNSUPPORTED = {
    "owner_report": ["account_mass_intervals"],
    "mapped_reader": ["estimated_or_unscaled_ticket_mass", "ambiguous_billing_allocation",
                      "non_fixed_unit_terms", "mixed_basis_placement_components",
                      "non_inbound_or_in_motion_placement_comparison", "unqualified_placement_mass"],
    "both": ["weighed_account_mass_from_link_evidence", "billed_lifts_from_line_count",
             "collected_cash", "billing_entitlement", "causal_lift", "airspace_consumption"],
}


def require(condition, reason):
    if not condition:
        raise ContractError("FWASTE-REF-530", 8, reason,
                            "The approved inputs, evaluator or comparison do not agree.",
                            "Check the original inspection, executable pin and source mapping privately.")


def supported(condition):
    if not condition:
        raise ContractError("FWASTE-REF-254", 4, "unsupported_comparison",
                            "The package exceeds the shared comparison profile.",
                            "Review the unsupported fields and the owner report in the authorized compartment.")


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def receipt_digest(body):
    return digest(b"fwaste-mapped-comparison-v1:receipt\0" + canonical_bytes(body))


def previous_body(path):
    prior = read_evidence(path)
    seal = prior.pop("receipt_sha256", None)
    grant = prior.get("authorization_sha256")
    require(isinstance(seal, str) and compare_digest(seal, receipt_digest(prior))
            and isinstance(grant, str) and re.fullmatch("[0-9a-f]{64}", grant),
            "comparison_integrity")
    return prior


def binary_pin(path):
    # Require a trusted local executable, never one inside the untrusted drop.
    with open(path, "rb", opener=lambda p, f: os.open(p, f | os.O_NOFOLLOW | os.O_NONBLOCK)) as stream:
        meta = os.fstat(stream.fileno())
        require(stat.S_ISREG(meta.st_mode) and 0 < meta.st_size <= 512 * 1024**2, "invalid_reader")
        os.set_blocking(stream.fileno(), True)
        return hashlib.file_digest(stream, "sha256").hexdigest()


def request(package):
    """Pass mapped physical occurrences. Do not send a projected row or an expected answer."""
    manifest = package.manifest
    supported(sum(len(d.rows) for d in package.datasets.values()) <= MAX_ROWS)
    return {
        "profile": PROFILE, "manifest_sha256": package.manifest_sha256,
        **{k: manifest[k] for k in ("format", "provenance", "period_start", "period_end",
                                   "as_known_at", "extracted_at")},
        "billing_invoice_window": manifest.get("billing_invoice_window"),
        "joins": manifest.get("joins", []), "controls": manifest.get("controls", []),
        "datasets": {key: {"kind": d.spec["kind"],
                           "rows": [dict(analysis._payload(r)) for r in d.rows]}
                     for key, d in package.datasets.items()},
    }


def micro(value):
    if value is None:
        return None
    amount = analysis._number(value) * 1_000_000
    supported(amount.denominator == 1)
    return str(int(amount))


def refs(rows):
    return sorted([[r["dataset_id"], r["row"]] for r in rows])


def owner_cases(report):
    billing = report["billing_comparison"]
    placement = report["placement_comparison"]
    supported(not billing["cases_truncated"] and not placement["components_truncated"]
              and not placement["unsupported_joins"])
    cases, components = [], []
    for c in billing["cases"]:
        supported(not c["row_refs_truncated"] and set(c["blockers"]) <= {
            "disputed_clause", "missing_service_evidence", "missing_invoice_evidence",
            "billing_period_not_closed", "unassigned_invoice_evidence", "unassigned_service_evidence"})
        cases.append([c["clause_dataset"], c["clause_row"], refs(c["service_rows"]),
                      refs(c["invoice_rows"]), micro(c["expected_amount"]), micro(c["net_billed_amount"]),
                      micro(c["difference"]), c["status"], c["included_late_posting_invoice_count"],
                      c["currency"], c["price_basis"], c["blockers"]])
    for c in placement["components"]:
        supported(not c["row_refs_truncated"] and set(c["blockers"]) <= {
            "missing_ticket_records", "missing_placement_records"})
        components.append([refs(c["ticket_rows"]), refs(c["placement_rows"]), c["ticket_mass_ug"],
                           c["placement_mass_ug"], c["observed_difference_ug"], c["status"], c["mass_basis"]])
    return sorted(cases), sorted(components)


def owner_facts(package, report):
    """Compare published aggregates AND the underlying selected observations.

    Reuse the inspector's folds for facts omitted from the public-facing
    summary. In particular, a degree histogram cannot identify swapped links.
    """
    issues = analysis.Issues()
    selected = {key: analysis._project(d, package.manifest, issues)
                for key, d in package.datasets.items() if d.spec["kind"] != "links"}
    _, _, graphs = analysis._joins(package, selected, issues)
    counts = {s["dataset_id"]: s["row_accounting"] for s in report["datasets"]}
    supported(not any(c["quarantined"] for c in counts.values())
              and report["ticket_quality"]["active"] == report["ticket_quality"]["measured"]
              and report["invoice_quality"]["active"] == report["invoice_quality"]["admitted"])
    # A primary occurrence may be inside a wider posting window but outside
    # the native month. Keep its amount available without adding it to controls.
    rows, observations, tickets = {}, {}, {}
    for key, p in sorted(selected.items()):
        kind = p.dataset.spec["kind"]
        rows[key] = {k: [int(r["__row__"]), k in p.primary] for k, r in p.active.items()}
        values = {}
        for identifier, r in p.active.items():
            if kind in ("tickets", "placements"):
                supported(identifier in p.primary)
            if kind == "tickets":
                gross, tare, net = analysis._exact_mass(r, ("gross", "tare", "net"))
                values[identifier] = [str(net), str(gross - tare - net)]
                tickets[key, identifier] = net
            elif kind == "placements":
                supported(r.get("measurement_kind") == "measured")
                values[identifier] = [str(analysis._exact_mass(r, ("mass",))[0]), None]
            elif kind == "invoices":
                supported(r.get("scope_role", "primary") in ("", "primary"))
                values[identifier] = [str(analysis._exact_invoice_amount(r)), None]
        if values:
            observations[key] = values

    edges, loads = {}, defaultdict(set)
    for key, graph in graphs.items():
        direct = graph["direct"]
        observed = direct | graph["attested"]
        edges[key] = [sorted(map(list, pairs)) for pairs in
                      (direct, graph["attested"] - direct, graph["inferred"] - observed)]
        decl = graph["declaration"]
        if decl["kind"] == "stop_ticket":
            left, right = decl["left_dataset"], decl["right_dataset"]
            for stop, ticket in observed:
                account = selected[left].active[stop].get("account_id")
                r = selected[right].active[ticket]
                supported(account and (right, ticket) in tickets)
                loads[account, r["mass_basis"], r["movement"]].add((right, ticket))
    # This is a separate reference bound derived from owner-selected links.
    # Nothing in the interchange proves a weighed, dedicated disposition.
    intervals = [[*group, "0", str(sum(tickets[t] for t in keys)), sorted(map(list, keys))]
                 for group, keys in sorted(loads.items())]
    controls = []
    for c in report["controls"]:
        supported(c["status"] in ("matched", "mismatch"))
        convert = str if c["kind"] == "net_mass" else micro
        controls.append([convert(c["expected"]), convert(c["actual"]), convert(c["residual"]), c["status"]])
    billing, placements = owner_cases(report)
    return {
        "counts": counts, "selected": rows, "observations": observations,
        "tickets": [[r["mass_basis"], r["movement"], r["tickets"], r["mass_ug"],
                     r["gross_minus_tare_minus_net_ug"]] for r in report["ticket_totals"]],
        "invoices": [[r["currency"], r["price_basis"], r["line_kind"], r["lines"], micro(r["amount"])]
                     for r in report["invoice_totals"]],
        "controls": controls, "edges": edges, "joins": report["joins"],
        "intervals": intervals, "placements": placements, "billing": billing,
    }


def recheck_grant(args, package):
    """Check the independent grant against this exact mapping at the moment of use."""
    raw = _read_authorization(args.authorization, args.manifest.parent.resolve(strict=True))
    _check_authorization(_strict_json(raw, authorization=True), package.manifest,
                         package.manifest_sha256, datetime.now(timezone.utc))
    require(compare_digest(digest(raw), package.authorization_sha256), "scope_changed")


def run_reader(args, package, payload):
    reader, pin = args.reader.absolute(), args.reader_sha256
    require(not reader.resolve().is_relative_to(args.manifest.resolve().parent), "reader_inside_drop")
    require(compare_digest(binary_pin(reader), pin), "reader_pin_mismatch")
    recheck_grant(args, package)
    with subprocess.Popen([str(reader)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, env={"LC_ALL": "C", "TZ": "UTC"}) as child:
        try:
            # Launch may block. Keep the pipe empty until authority is current
            # on this side of the handoff as well.
            recheck_grant(args, package)
            raw, _ = child.communicate(input=payload, timeout=90)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=10)
    require(compare_digest(binary_pin(reader), pin), "reader_changed")
    if child.returncode == 4:
        supported(False)
    require(child.returncode == 0 and len(raw) <= 2 * MAX_BYTES, "reader_failed")
    # Do not accept a partial response or a response for another request.
    try:
        answer = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_object)
    except (UnicodeError, json.JSONDecodeError) as exc:
        raise ValueError("invalid reader response") from exc
    require(isinstance(answer, dict) and set(answer) == {
                "profile", "facts", "request_sha256", "production_admission_performed",
                "field_checkpoint_met", "validates_financial_lift"}
            and isinstance(answer["facts"], dict) and answer["profile"] == PROFILE
            and compare_digest(answer["request_sha256"], digest(payload))
            and answer["production_admission_performed"] is False
            and answer["field_checkpoint_met"] is False and answer["validates_financial_lift"] is False,
            "reader_scope")
    return answer["facts"]


def labeled(rows, fields):
    return [dict(zip(fields.split(), row, strict=True)) for row in rows]


def comparison(args):
    # Neither an old inspection nor a previous comparison can revive access.
    package = load_package(args.manifest, args.authorization)
    recheck_grant(args, package)
    saved = read_evidence(args.evidence)
    replay = replay_inspection(package, saved)
    prior = None
    if args.replay:
        recheck_grant(args, package)
        prior = previous_body(args.replay)
    evaluator = Path(__file__).resolve()
    own_pin = digest(evaluator.read_bytes())
    raw = canonical_bytes(request(package))
    supported(len(raw) <= MAX_BYTES)
    if prior is not None:
        require(prior.get("profile") == PROFILE and compare_digest(prior["reader_sha256"], args.reader_sha256)
                and compare_digest(prior["comparator_sha256"], own_pin)
                and compare_digest(prior["request_sha256"], digest(raw))
                and compare_digest(prior["inspection_sha256"], replay["evidence_sha256"]),
                "comparison_scope_changed")
    expected = owner_facts(package, saved["report"])
    actual = run_reader(args, package, raw)
    require(set(actual) == set(expected), "comparison_fields")
    for field in expected:
        require(canonical_bytes(expected[field]) == canonical_bytes(actual[field]), "different_" + field)
    require(compare_digest(own_pin, digest(evaluator.read_bytes())) and
            semantic_manifest() == saved["evidence"]["semantic_manifest"], "evaluator_changed")
    # Re-open only after evaluation. A file or grant withdrawn while the
    # reader ran must not yield an agreement receipt.
    current = load_package(args.manifest, args.authorization)
    require(compare_digest(current.manifest_sha256, package.manifest_sha256) and
            compare_digest(current.authorization_sha256, package.authorization_sha256), "scope_changed")
    receipt = {
        "profile": PROFILE, "status": "agreed", "scope": "tenant_only",
        "provenance": package.manifest["provenance"], "as_known_at": package.manifest["as_known_at"],
        "manifest_sha256": package.manifest_sha256, "authorization_sha256": current.authorization_sha256,
        "original_authorization_sha256": replay["original_authorization_sha256"],
        "inspection_sha256": replay["evidence_sha256"], "comparator_sha256": own_pin,
        "reader_sha256": args.reader_sha256, "request_sha256": digest(raw),
        "comparison_sha256": digest(canonical_bytes(expected)),
        "compared": sorted(expected), "unsupported": UNSUPPORTED,
        "physical_rows": sum(c["input"] for c in actual["counts"].values()),
        "row_accounting": actual["counts"],
        "controls": [{**spec, **dict(zip(("expected", "actual", "residual", "status"), values, strict=True)),
                      "comparison_unit": "ug" if spec["kind"] == "net_mass" else "microcurrency"}
                     for spec, values in zip(package.manifest.get("controls", []), actual["controls"], strict=True)],
        "tickets": labeled(actual["tickets"], "basis movement count mass_ug scale_residual_ug"),
        "invoices": labeled(actual["invoices"], "currency price_basis line_kind count amount_micro"),
        "joins": actual["joins"],
        "billing": labeled(actual["billing"], "clause_dataset clause_row services invoices expected_micro "
                           "net_billed_micro difference_micro status late_postings currency price_basis blockers"),
        "placements": labeled(actual["placements"], "tickets placements ticket_ug placement_ug difference_ug "
                              "status mass_basis"),
        "intervals": labeled(actual["intervals"], "account basis movement lo_ug hi_ug tickets"),
        "interval_source": "observed_links_only",
        "controls_reconciled": bool(actual["controls"]) and all(c[-1] == "matched" for c in actual["controls"]),
        "field_checkpoint_met": False, "production_admission_performed": False,
        "owner_consent_verified": False, "independent_attestation": False, "validates_financial_lift": False,
        "no_claim": INSPECTOR["NO_CLAIMS"],
    }
    if prior is not None:
        # A renewal can change only the current grant. Its historical digest
        # never establishes access. The original inspection pin stays fixed.
        expected_prior = dict(receipt, authorization_sha256=prior["authorization_sha256"])
        require(canonical_bytes(prior) == canonical_bytes(expected_prior), "comparison_replay_mismatch")
    receipt["receipt_sha256"] = receipt_digest(receipt)
    # load_package checks access before opening the CSV files. Withdrawal
    # during that last read or receipt construction must also win.
    recheck_grant(args, package)
    return receipt


def main():
    parser = INSPECTOR["JsonParser"](allow_abbrev=False, description=__doc__)
    for flag in ("manifest", "authorization", "evidence", "reader", "replay"):
        parser.add_argument("--" + flag, type=Path, required=flag != "replay")
    parser.add_argument("--reader-sha256", required=True)
    try:
        args = parser.parse_args()
        if not sys.flags.isolated:
            raise INSPECTOR["UsageError"]
        result = comparison(args)
        code = 0
    except INSPECTOR["UsageError"]:
        result = {"status": "usage", "next": "Run python3 -I -B compare_readers.py --help."}
        code = 2
    except ContractError as err:
        result = {"status": "refused", "code": err.code, "reason": err.reason, "next": err.next_action}
        code = err.exit_code
    except (KeyError, TypeError, ValueError, OSError, RecursionError, subprocess.SubprocessError):
        result = {"status": "refused", "code": "FWASTE-REF-530", "reason": "unverifiable_comparison",
                  "next": "Verify the local inputs and pinned reader in the approved compartment."}
        code = 8
    if result["status"] == "refused":
        result["refusals"] = [{"code": result["code"], "exit": code}]
        result["next_actions"] = [result["next"]]
    print(json.dumps(result, separators=(",", ":"), sort_keys=True, allow_nan=False))
    return code


if __name__ == "__main__":
    sys.exit(main())
