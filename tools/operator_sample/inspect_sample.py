#!/usr/bin/env python3
"""Read-only operator sample preflight; every command emits one JSON object.

Run with ``python3 -I`` so the caller's working directory and Python environment
cannot replace imports. Evaluator modules load directly from trusted source.
No output file, bytecode cache, sample correction or operator-side effect is
created. Shell redirection, when desired, is an explicit caller action.
"""

from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import argparse
import hashlib
from importlib.machinery import SourceFileLoader
from importlib.util import spec_from_file_location
import json
import os
from pathlib import Path
import stat
from typing import Any


CODE_DIRECTORY = Path(__file__).resolve().parent
TRUSTED_MODULES = frozenset({"analysis", "billing", "contract", "evidence", "placement", "replay"})


class _SourceOnlyLoader(SourceFileLoader):
    """Execute exactly the source bytes bound by the semantic manifest.

    dont_write_bytecode alone still permits reading stale timestamp-valid .pyc
    files. Bypass cache reads as well, and retain the digest of compiled bytes
    so a later fingerprint cannot silently describe a different source file.
    """

    def get_code(self, fullname):
        # Contract helpers are not available before contract.py itself loads.
        # Walk its fixed absolute path without following any symlink, and open
        # nonblocking so a replaced source FIFO cannot hang before a refusal.
        path = Path(self.path)
        close_exec = getattr(os, "O_CLOEXEC", 0)
        directory_flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | close_exec
        directory = os.open(path.anchor, directory_flags)
        leaf = None
        try:
            for part in path.parts[1:-1]:
                child = os.open(part, directory_flags, dir_fd=directory)
                os.close(directory)
                directory = child
            leaf = os.open(path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | close_exec,
                           dir_fd=directory)
            info = os.fstat(leaf)
            if not stat.S_ISREG(info.st_mode) or info.st_size > 1024 * 1024:
                raise ImportError("The trusted evaluator source is not a bounded regular file.")
            remaining = 1024 * 1024 + 1
            chunks = []
            while remaining:
                chunk = os.read(leaf, min(remaining, 64 * 1024))
                if not chunk:
                    break
                chunks.append(chunk)
                remaining -= len(chunk)
            raw = b"".join(chunks)
            if len(raw) > 1024 * 1024:
                raise ImportError("The trusted evaluator source exceeds its supported size.")
        finally:
            if leaf is not None:
                os.close(leaf)
            os.close(directory)
        self.loaded_source_sha256 = hashlib.sha256(raw).hexdigest()
        return self.source_to_code(raw, self.path, _optimize=0)


class _SourceOnlyFinder:
    def find_spec(self, fullname, path=None, target=None):
        if fullname not in TRUSTED_MODULES:
            return None
        location = str(CODE_DIRECTORY / (fullname + ".py"))
        return spec_from_file_location(fullname, location, loader=_SourceOnlyLoader(fullname, location))


# Resolve only the fixed local evaluator names here. Do not add their directory
# to the general import path, where extra files could shadow standard modules.
sys.meta_path.insert(0, _SourceOnlyFinder())

FORMAT = "fwaste-operator-sample-preflight-v1"
MAX_OUTPUT_BYTES = 64 * 1024 * 1024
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
    return ("verify", "inspect", "replay")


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
    encoded = json.dumps(payload, ensure_ascii=True, sort_keys=True, allow_nan=False, separators=(",", ":"))
    if len(encoded) + 1 > MAX_OUTPUT_BYTES:
        from contract import ContractError

        raise ContractError("FWASTE-REF-254", 4, "output_byte_limit",
                            "The report exceeds the supported portable evidence size.",
                            "Use a smaller explicitly declared sample population and obtain its reviewed authorization.")
    print(encoded)


def _usage(commands: tuple[str, ...]) -> dict[str, Any]:
    payload = _envelope(None, "help")
    payload.update({
        "commands": list(commands),
        "usage": "python3 -I tools/operator_sample/inspect_sample.py COMMAND --manifest PATH --authorization PATH",
        "required_arguments": ["--manifest", "--authorization"],
        "replay_required_arguments": ["--manifest", "--authorization", "--evidence"],
        "authorization": "A separately reviewed local authorization outside the package directory.",
        "output": "One bounded JSON object on stdout; inspect includes replay evidence and reports remain tenant-private.",
        "exit_codes": {
            "0": "Completed preflight or analysis, including reports with findings; not a field-gate pass.",
            "2": "Invalid command usage.",
            "4": "Input unavailable, schema/mapping problem, or inspection could not complete.",
            "5": "Authorization expired.",
            "7": "Authorization or tenant-boundary refusal.",
            "8": "Input, saved-report integrity, census or computational replay mismatch.",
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
        parser.add_argument("--evidence")
        parser.add_argument("-h", "--help", action="store_true")
        args = parser.parse_args(argv)
        if args.help:
            _emit(_usage(commands))
            return 0
        if args.command is None or not args.manifest or not args.authorization:
            raise UsageError
        if (args.command == "replay") != bool(args.evidence):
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
            elif operation == "inspect":
                from evidence import build_evidence, canonical_bytes, semantic_manifest

                semantics = semantic_manifest()
                from analysis import analyze_package

                payload["report"] = analyze_package(package)
                if canonical_bytes(semantics) != canonical_bytes(semantic_manifest()):
                    raise ContractError("FWASTE-REF-254", 4, "evaluator_changed",
                                        "The trusted evaluator changed during inspection.",
                                        "Run from a stable trusted inspector installation.")
                payload["evidence"] = build_evidence(package, payload["report"], semantics)
                payload["interpretation"] = (
                    "Analysis completed. Review row dispositions, residuals, ambiguity and unsupported "
                    "decisions; completion is not sample acceptance or a field-gate pass."
                )
            else:
                from evidence import read_evidence
                from replay import replay_inspection

                # Current authorization and input integrity have already passed.
                # The saved artifact never supplies a clock, grant or executable.
                payload["verification"] = replay_inspection(package, read_evidence(Path(args.evidence)))
                payload["interpretation"] = (
                    "The complete saved analysis was recomputed under matching supported semantics. "
                    "This does not authenticate historical consent, attest source completeness or close a gate."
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
