#!/usr/bin/env python3
"""Read-only operator sample preflight; every command emits one JSON object.

Run with ``python3 -I`` so the caller's working directory and Python environment
cannot replace imports. This script adds only its own trusted code directory.
No output file, bytecode cache, sample correction or operator-side effect is
created. Shell redirection, when desired, is an explicit caller action.
"""

from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import argparse
import json
from pathlib import Path
from typing import Any


CODE_DIRECTORY = Path(__file__).resolve().parent
sys.path.insert(0, str(CODE_DIRECTORY))

FORMAT = "fwaste-operator-sample-preflight-v1"
NO_CLAIMS = {
    "execution_authorized": False,
    "regulatory_compliance_claim": False,
    "engineering_signoff": False,
    "capacity_disclosure_claim": False,
    "emissions_report_claim": False,
    "waste_acceptance_determination": False,
    "competition_law_clearance_claim": False,
    "billing_entitlement_determination": False,
}


class UsageError(Exception):
    """Usage failure without echoing potentially private argument values."""


class JsonParser(argparse.ArgumentParser):
    def error(self, message: str) -> None:
        # argparse's message may contain paths, customer names or unexpected
        # option values. The caller gets a fixed description instead.
        raise UsageError


def _commands() -> tuple[str, ...]:
    return ("verify", "inspect")


def _envelope(operation: str | None, status: str) -> dict[str, Any]:
    return {
        "format": FORMAT,
        "operation": operation,
        "status": status,
        "field_checkpoint_met": False,
        "m1_checkpoint_met": False,
        "operator_consent_authenticated": False,
        "no_claims": dict(NO_CLAIMS),
    }


def _emit(payload: dict[str, Any]) -> None:
    print(json.dumps(payload, ensure_ascii=True, sort_keys=True, allow_nan=False))


def _usage(commands: tuple[str, ...]) -> dict[str, Any]:
    payload = _envelope(None, "help")
    payload.update({
        "commands": list(commands),
        "usage": "python3 -I tools/operator_sample/inspect_sample.py COMMAND --manifest PATH --authorization PATH",
        "required_arguments": ["--manifest", "--authorization"],
        "authorization": "A separately reviewed local authorization outside the package directory.",
        "output": "One JSON object on stdout; reports are tenant-private.",
        "exit_codes": {
            "0": "Completed preflight or analysis, including reports with findings; not a field-gate pass.",
            "2": "Invalid command usage.",
            "4": "Input unavailable, schema/mapping problem, or inspection could not complete.",
            "5": "Authorization expired.",
            "7": "Authorization or tenant-boundary refusal.",
            "8": "Input integrity or declared census mismatch.",
        },
    })
    return payload


def main(argv: list[str] | None = None) -> int:
    operation: str | None = None
    try:
        commands = _commands()
        parser = JsonParser(add_help=False, allow_abbrev=False)
        parser.add_argument("command", choices=commands, nargs="?")
        parser.add_argument("--manifest")
        parser.add_argument("--authorization")
        parser.add_argument("-h", "--help", action="store_true")
        args = parser.parse_args(argv)
        if args.help:
            _emit(_usage(commands))
            return 0
        if args.command is None or not args.manifest or not args.authorization:
            raise UsageError
        operation = args.command

        from contract import ContractError, load_package

        try:
            package = load_package(Path(args.manifest), Path(args.authorization))
            payload = _envelope(operation, "completed")
            payload.update({
                "sample_id": package.manifest["sample_id"],
                "tenant_id": package.manifest["tenant_id"],
                "provenance": package.manifest["provenance"],
                "manifest_sha256": package.manifest_sha256,
                "authorization_sha256": package.authorization_sha256,
                "received_at": package.received_at,
                "authorization_scope_checked": True,
            })
            if operation == "verify":
                payload["datasets"] = [
                    {"dataset_id": identifier, "kind": dataset.spec["kind"],
                     "rows": len(dataset.rows), "sha256": dataset.sha256}
                    for identifier, dataset in sorted(package.datasets.items())
                ]
                payload["interpretation"] = (
                    "File integrity, mapped CSV structure and authorization scope were checked. "
                    "Record semantics, join completeness and decision support were not assessed."
                )
            else:
                from analysis import analyze_package

                payload["report"] = analyze_package(package)
                payload["interpretation"] = (
                    "Analysis completed. Review row dispositions, residuals, ambiguity and unsupported "
                    "decisions; completion is not sample acceptance or a field-gate pass."
                )
            _emit(payload)
            return 0
        except ContractError as error:
            payload = _envelope(operation, "refused")
            payload["error"] = error.to_dict()
            _emit(payload)
            return error.exit_code
    except UsageError:
        payload = _envelope(operation, "usage_error")
        payload["error"] = {
            "exit_code": 2,
            "reason": "invalid_usage",
            "message": "Use a listed command with --manifest and --authorization, or request --help.",
            "next_action": "Run python3 -I tools/operator_sample/inspect_sample.py --help.",
        }
        _emit(payload)
        return 2
    except Exception:
        # Never print a traceback or exception string: either can contain a
        # private pathname or source record. Inputs were opened read-only.
        payload = _envelope(operation, "refused")
        payload["error"] = {
            "code": "FWASTE-REF-254", "exit_code": 4, "reason": "inspection_incomplete",
            "message": "Inspection could not complete. No sample data was modified.",
            "next_action": "Check the trusted inspector installation and review the inputs privately before retrying.",
        }
        _emit(payload)
        return 4


if __name__ == "__main__":
    raise SystemExit(main())
