"""Commit sample reports to exact inputs and a fixed local interpretation.

Evidence is data, never an executable command or an authorization. The caller
must check the current external grant before reading a saved inspection. Replay
validation and recomputation live in ``replay.py``; this module supplies bounded
canonical encoding, commitments, and a read-only evidence reader.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import sys
from typing import Any

from contract import (
    ContractError, Package, _JsonSyntax, _directory_flags, _read_relative,
    _unique_object,
)


FORMAT = "fwaste-operator-sample-evidence-v1"
SEMANTIC_FORMAT = "fwaste-operator-sample-semantics-v1"
CANONICAL_PROFILE = "json-ascii-sorted-compact-integer-v1"
MAX_EVIDENCE_BYTES = 64 * 1024 * 1024
MAX_SOURCE_BYTES = 1024 * 1024
MAX_JSON_DEPTH = 64
MAX_JSON_NODES = 4_000_000
MAX_INTEGER_DIGITS = 128
DERIVATION_EXCLUSIONS = ("authorization_sha256", "received_at")
SOURCE_FILES = (
    "analysis.py", "billing.py", "contract.py", "evidence.py",
    "inspect_sample.py", "placement.py", "replay.py",
)
DIGEST_KINDS = frozenset({"report", "derivation", "evidence"})
CODE_DIRECTORY = Path(__file__).absolute().parent


def _refuse(reason: str, message: str) -> None:
    raise ContractError(
        "FWASTE-REF-254", 4, reason, message,
        "Use a bounded saved inspection and the matching trusted inspector with current authorization.",
    )


def _string_size(value: str, remaining: int) -> int:
    """Count the canonical ASCII representation without allocating its escapes."""
    size = 2
    if len(value) > remaining - size:
        _refuse("evidence_byte_limit", "The canonical evidence exceeds its byte limit.")
    for char in value:
        point = ord(char)
        if 0xD800 <= point <= 0xDFFF:
            _refuse("invalid_evidence_json", "Evidence strings must contain valid Unicode scalar values.")
        if char in {'"', "\\"} or point in {8, 9, 10, 12, 13}:
            size += 2
        elif 0x20 <= point <= 0x7E:
            size += 1
        elif point <= 0xFFFF:
            size += 6
        else:
            size += 12
        if size > remaining:
            _refuse("evidence_byte_limit", "The canonical evidence exceeds its byte limit.")
    return size


def _validate_json(value: Any) -> None:
    """Accept only plain JSON types and bound the eventual canonical encoding."""
    nodes = size = 0

    def visit(item: Any, depth: int) -> None:
        nonlocal nodes, size
        nodes += 1
        if nodes > MAX_JSON_NODES:
            _refuse("evidence_node_limit", "The evidence exceeds its JSON node limit.")
        kind = type(item)
        if kind in {dict, list}:
            if depth >= MAX_JSON_DEPTH:
                _refuse("evidence_depth_limit", "The evidence exceeds its JSON nesting limit.")
            size += 2 + max(0, len(item) - 1)
            if kind is dict:
                size += len(item)
                for key, child in item.items():
                    if type(key) is not str:
                        _refuse("invalid_evidence_json", "Evidence object keys must be strings.")
                    visit(key, depth + 1)
                    visit(child, depth + 1)
            else:
                for child in item:
                    visit(child, depth + 1)
        elif kind is str:
            size += _string_size(item, MAX_EVIDENCE_BYTES - size)
        elif kind is bool:
            size += 4 if item else 5
        elif item is None:
            size += 4
        elif kind is int:
            if abs(item) >= 10 ** MAX_INTEGER_DIGITS:
                _refuse("evidence_integer_limit", "An evidence integer exceeds the supported decimal width.")
            size += len(str(item))
        else:
            _refuse("invalid_evidence_json", "Evidence supports only objects, arrays, strings, integers, booleans and null.")
        if size > MAX_EVIDENCE_BYTES:
            _refuse("evidence_byte_limit", "The canonical evidence exceeds its byte limit.")

    visit(value, 0)


def canonical_bytes(value: Any) -> bytes:
    """Encode typed JSON exactly; floats and implicit Python coercions refuse."""
    _validate_json(value)
    try:
        result = json.dumps(value, ensure_ascii=True, sort_keys=True,
                            separators=(",", ":"), allow_nan=False).encode("ascii")
    except (TypeError, ValueError, UnicodeError, RecursionError):
        _refuse("invalid_evidence_json", "The evidence cannot be encoded under the canonical profile.")
    if len(result) > MAX_EVIDENCE_BYTES:
        _refuse("evidence_byte_limit", "The canonical evidence exceeds its byte limit.")
    return result


def digest(kind: str, value: Any) -> str:
    """Commit canonical bytes under a fixed artifact-kind and format domain."""
    if type(kind) is not str or kind not in DIGEST_KINDS:
        _refuse("unsupported_evidence_digest", "The evidence digest domain is unsupported.")
    prefix = (FORMAT + ":" + kind).encode("ascii") + b"\0"
    return hashlib.sha256(prefix + canonical_bytes(value)).hexdigest()


def derivation_report(report: dict[str, Any]) -> dict[str, Any]:
    """Separate only the two top-level execution fields from reproducible data."""
    if type(report) is not dict:
        _refuse("invalid_evidence_report", "The saved report must be a JSON object.")
    return {key: value for key, value in report.items() if key not in DERIVATION_EXCLUSIONS}


def _read_regular_path(path: Path, maximum: int) -> bytes:
    """Walk from the filesystem root without resolving any symlink component."""
    root_fd: int | None = None
    try:
        location = Path(path)
        if not location.is_absolute():
            location = Path.cwd() / location
        if location.anchor != "/":
            _refuse("unsafe_evidence_path", "Evidence needs a supported local filesystem path.")
        root_fd = os.open(location.anchor, _directory_flags())
        return _read_relative(root_fd, location.relative_to(location.anchor).as_posix(), maximum)
    except (OSError, RuntimeError, ValueError, TypeError):
        _refuse("evidence_unavailable", "An evidence input is missing, inaccessible, or not a supported local file.")
    finally:
        if root_fd is not None:
            os.close(root_fd)


def semantic_manifest() -> dict[str, Any]:
    """Identify only the installed, fixed source closure; input data pick no code."""
    if sys.implementation.name != "cpython":
        _refuse("unsupported_evidence_runtime", "Sample replay currently requires the CPython runtime profile.")
    fingerprints = []
    for name in SOURCE_FILES:
        fingerprint = hashlib.sha256(_read_regular_path(CODE_DIRECTORY / name, MAX_SOURCE_BYTES)).hexdigest()
        module = sys.modules.get(name[:-3])
        loader = getattr(getattr(module, "__spec__", None), "loader", None)
        loaded = getattr(loader, "loaded_source_sha256", None)
        if loaded is not None and loaded != fingerprint:
            _refuse("evaluator_changed", "A trusted evaluator source differs from the bytes compiled for this process.")
        fingerprints.append({"path": name, "sha256": fingerprint})
    return {
        "format": SEMANTIC_FORMAT,
        "canonical_profile": CANONICAL_PROFILE,
        "runtime": {"implementation": "cpython", "version": list(sys.version_info)},
        "source_files": fingerprints,
        "derivation_exclusions": list(DERIVATION_EXCLUSIONS),
    }


def build_evidence(package: Package, report: dict[str, Any], semantics: dict[str, Any]) -> dict[str, Any]:
    """Bind one completed analysis to its physical inputs and interpretation."""
    evidence = {
        "format": FORMAT,
        "manifest_sha256": package.manifest_sha256,
        "input_inventory": [
            {"dataset_id": identifier, "kind": dataset.spec["kind"],
             "rows": len(dataset.rows), "sha256": dataset.sha256}
            for identifier, dataset in sorted(package.datasets.items())
        ],
        "semantic_manifest": semantics,
        "report_sha256": digest("report", report),
        "derivation_sha256": digest("derivation", derivation_report(report)),
    }
    evidence["evidence_sha256"] = digest("evidence", evidence)
    return evidence


def _scan_json_limits(text: str) -> None:
    """Bound nesting and token population before the JSON decoder allocates them."""
    depth = nodes = 0
    in_string = escaped = in_scalar = False
    for char in text:
        if in_string:
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                in_string = False
            continue
        if char == '"':
            in_string, in_scalar = True, False
            nodes += 1
        elif char in "{[":
            in_scalar = False
            depth += 1
            nodes += 1
            if depth > MAX_JSON_DEPTH:
                _refuse("evidence_depth_limit", "The evidence exceeds its JSON nesting limit.")
        elif char in "}]":
            in_scalar = False
            depth -= 1
            if depth < 0:
                _refuse("invalid_evidence_json", "The saved inspection is not an unambiguous JSON object.")
        elif char in ",: \t\r\n":
            in_scalar = False
        elif not in_scalar:
            in_scalar = True
            nodes += 1
        if nodes > MAX_JSON_NODES:
            _refuse("evidence_node_limit", "The evidence exceeds its JSON node limit.")


def _parse_integer(value: str) -> int:
    if len(value.lstrip("-")) > MAX_INTEGER_DIGITS:
        _refuse("evidence_integer_limit", "An evidence integer exceeds the supported decimal width.")
    return int(value)


def _reject_number(_: str) -> None:
    _refuse("invalid_evidence_json", "Floating-point and nonfinite numbers are unsupported in evidence.")


def read_evidence(path: Path) -> dict[str, Any]:
    """Read full saved inspect stdout after the caller checks current authority.

    This parser establishes resource and syntax safety, not report validity.
    The replay consumer validates the closed envelope and all commitments.
    """
    raw = _read_regular_path(path, MAX_EVIDENCE_BYTES)
    try:
        text = raw.decode("utf-8")
        _scan_json_limits(text)
        result = json.loads(text, object_pairs_hook=_unique_object,
                            parse_int=_parse_integer, parse_float=_reject_number,
                            parse_constant=_reject_number)
        if type(result) is not dict:
            _refuse("invalid_evidence_json", "The saved inspection must be a JSON object.")
        _validate_json(result)
        return result
    except _JsonSyntax:
        _refuse("duplicate_evidence_key", "The saved inspection contains duplicate JSON object keys.")
    except (UnicodeError, ValueError, RecursionError):
        _refuse("invalid_evidence_json", "The saved inspection is not an unambiguous UTF-8 JSON object.")
