"""Read a bounded, explicitly authorized operator sample without writing any data.

The caller chooses the trusted authorization file outside the untrusted package.
This module checks its scope and lifetime; it does not authenticate the person
who reviewed consent or replace the signed agreement. CSV files are opened only
after that check, and the bytes parsed are the bytes whose hashes were checked.
"""

from __future__ import annotations

import csv
import hashlib
import io
import json
import math
import os
import re
import stat
from dataclasses import dataclass
from datetime import datetime, timezone
from decimal import Decimal
from pathlib import Path, PurePosixPath
from typing import Any


MAX_FILE_BYTES = 64 * 1024 * 1024
MAX_TOTAL_BYTES = 256 * 1024 * 1024
MAX_FILES = 256
MAX_ROWS = 1_000_000
MAX_CELL_CHARS = 4096
MAX_COLUMNS = 128
MAX_MANIFEST_BYTES = 1024 * 1024
MAX_AUTHORIZATION_BYTES = 64 * 1024
MAX_CONTROLS = 4096
MAX_VALUE_MAP_ENTRIES = 4096
SAMPLE_FORMATS = (
    "fwaste-operator-sample-v1", "fwaste-operator-sample-v2",
    "fwaste-operator-sample-v3", "fwaste-operator-sample-v4",
)
HISTORY_FORMATS = SAMPLE_FORMATS[1:]
CLAUSE_FORMATS = SAMPLE_FORMATS[2:]

_TOKEN = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}\Z")
_SHA256 = re.compile(r"[0-9a-f]{64}\Z")
_CONTROL_DECIMAL = re.compile(r"[+-]?[0-9]+(?:\.[0-9]+)?\Z")
_TIME = re.compile(
    r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}"
    r"(?:\.[0-9]{1,6})?(?:Z|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])\Z"
)

_ENTITY_REQUIRED = {"id", "revision", "event_at", "status"}
_ENTITY_FIELDS = _ENTITY_REQUIRED | {"known_at", "supersedes", "scope_role"}
_CLAUSE_REQUIRED = _ENTITY_REQUIRED | {
    "scope_role", "account_id", "agreement_id", "rule_edition", "clause_kind",
    "service_kind", "service_unit", "rate", "currency", "price_basis",
    "effective_to", "dispute_state", "line_kind",
}
_LINK_REQUIRED = {
    "id", "left_dataset", "left_id", "right_dataset", "right_id",
    "relation_kind", "method",
}
_LINK_HISTORY_REQUIRED = {"revision", "status"}
_LINK_HISTORY_FIELDS = _LINK_HISTORY_REQUIRED | {"supersedes"}
_FIELDS = {
    "tickets": _ENTITY_FIELDS | {
        "gross", "tare", "net", "unit", "resolution", "mass_basis", "scale_class",
        "tare_source", "lane_id", "site_id", "truck_id", "movement", "material_code",
        "profile_id", "load_id", "trip_id", "account_id", "role", "tolerance_ppm",
    },
    "stops": _ENTITY_FIELDS | {
        "route_id", "route_day_id", "truck_id", "stop_sequence", "arrival_at",
        "departure_at", "account_id", "container_id", "service_kind", "service_quantity",
        "service_unit", "planned_or_actual", "load_id", "trip_id", "exception_kind",
    },
    "invoices": _ENTITY_FIELDS | {
        "account_id", "invoice_id", "line_kind", "amount", "currency", "billed_quantity",
        "billed_unit", "unit_rate", "price_basis", "agreement_id", "service_start", "service_end",
    },
    "placements": _ENTITY_FIELDS | {
        "ticket_id", "cell_id", "zone_id", "lift_id", "role", "mass", "unit",
        "resolution", "mass_basis", "measurement_kind",
    },
    "clauses": _ENTITY_FIELDS | _CLAUSE_REQUIRED,
    "links": _LINK_REQUIRED | {"known_at", "candidate_set", "confidence", "evidence_ref"},
}


class ContractError(Exception):
    """A typed refusal whose message never includes untrusted cell contents."""

    def __init__(self, code: str, exit_code: int, reason: str, message: str,
                 next_action: str = "Correct the package or mapping and rerun the sample inspector.") -> None:
        super().__init__(message)
        self.code = code
        self.exit_code = exit_code
        self.reason = reason
        self.message = message
        self.next_action = next_action

    def to_dict(self) -> dict[str, Any]:
        return {
            "code": self.code, "exit_code": self.exit_code, "reason": self.reason,
            "message": self.message, "next_action": self.next_action,
        }


@dataclass
class Dataset:
    spec: dict[str, Any]
    rows: list[dict[str, str]]
    sha256: str


@dataclass
class Package:
    manifest: dict[str, Any]
    manifest_sha256: str
    authorization_sha256: str
    datasets: dict[str, Dataset]
    received_at: str


def _refuse(reason: str, message: str) -> None:
    raise ContractError("FWASTE-REF-254", 4, reason, message)


def _authorization_error(reason: str, message: str) -> None:
    raise ContractError(
        "FWASTE-REF-250", 7, reason, message,
        "Have the authorized owner review consent and supply a separate, current authorization file.",
    )


def parse_time(value: str) -> datetime:
    """Parse an explicit-offset ISO timestamp without truncating subsecond precision."""
    if not isinstance(value, str) or not _TIME.fullmatch(value):
        _refuse("invalid_timestamp", "A timestamp needs an ISO8601 date, time and explicit UTC offset.")
    try:
        result = datetime.fromisoformat(value.replace("Z", "+00:00"))
        if result.utcoffset() is None:
            raise ValueError
        return result.astimezone(timezone.utc)
    except (ValueError, OverflowError):
        _refuse("invalid_timestamp", "A timestamp is not a valid explicit-offset ISO8601 instant.")


class _JsonSyntax(ValueError):
    pass


def _unique_object(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise _JsonSyntax("duplicate_json_key")
        result[key] = value
    return result


def _nonfinite(_: str) -> None:
    raise _JsonSyntax("nonfinite_json")


def _finite_float(value: str) -> float:
    result = float(value)
    if not math.isfinite(result):
        raise _JsonSyntax("nonfinite_json")
    return result


def _strict_json(raw: bytes, *, authorization: bool = False) -> dict[str, Any]:
    reason = "invalid_json"
    try:
        result = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_object,
                            parse_constant=_nonfinite, parse_float=_finite_float)
        if not isinstance(result, dict):
            raise _JsonSyntax("json_object_required")
        return result
    except _JsonSyntax as error:
        reason = str(error)
    except (UnicodeError, ValueError, RecursionError):
        pass
    if authorization:
        _authorization_error(reason, "The authorization is not an unambiguous UTF-8 JSON object.")
    _refuse(reason, "The manifest is not an unambiguous UTF-8 JSON object.")


def _shape(value: Any, required: set[str], optional: set[str], name: str) -> None:
    if not isinstance(value, dict) or not required <= value.keys() or value.keys() - required - optional:
        _refuse("invalid_schema", f"The {name} does not match the declared contract format.")


def _text(value: Any, *, limit: int = MAX_CELL_CHARS, empty: bool = False) -> bool:
    return (isinstance(value, str) and (empty or bool(value)) and len(value) <= limit
            and not any(ord(char) < 32 or ord(char) == 127 for char in value))


def _is_token(value: Any) -> bool:
    return isinstance(value, str) and _TOKEN.fullmatch(value) is not None


def _is_digest(value: Any) -> bool:
    return isinstance(value, str) and _SHA256.fullmatch(value) is not None


def _relative_parts(value: Any) -> tuple[str, ...]:
    if (not _text(value, limit=1024) or "\\" in value or ":" in value
            or value.startswith("/") or any(part in {"", ".", ".."} for part in value.split("/"))):
        _refuse("unsafe_path", "Package paths must be relative local paths without traversal or aliases.")
    parts = PurePosixPath(value).parts
    if not parts:
        _refuse("unsafe_path", "An export path is empty.")
    return parts


def _directory_flags() -> int:
    if not hasattr(os, "O_NOFOLLOW") or not hasattr(os, "O_DIRECTORY"):
        _refuse("unsupported_filesystem", "This platform cannot safely open untrusted package paths.")
    return os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | getattr(os, "O_CLOEXEC", 0)


def _read_fd(fd: int, maximum: int) -> bytes:
    info = os.fstat(fd)
    if not stat.S_ISREG(info.st_mode):
        _refuse("non_regular_file", "Only regular local files may be read from a sample package.")
    if info.st_size > maximum:
        _refuse("byte_limit", "A package input exceeds the permitted byte limit.")
    chunks: list[bytes] = []
    remaining = maximum + 1
    while remaining:
        chunk = os.read(fd, min(1024 * 1024, remaining))
        if not chunk:
            break
        chunks.append(chunk)
        remaining -= len(chunk)
    raw = b"".join(chunks)
    if len(raw) > maximum:
        _refuse("byte_limit", "A package input exceeds the permitted byte limit.")
    return raw


def _read_relative(root_fd: int, relative: str, maximum: int) -> bytes:
    """Walk beneath an already-open directory, refusing every symlink component."""
    parts = _relative_parts(relative)
    directory = os.dup(root_fd)
    leaf: int | None = None
    try:
        for part in parts[:-1]:
            child = os.open(part, _directory_flags(), dir_fd=directory)
            os.close(directory)
            directory = child
        # NONBLOCK prevents a malicious FIFO from hanging before fstat rejects it.
        leaf = os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | getattr(os, "O_NONBLOCK", 0)
                       | getattr(os, "O_CLOEXEC", 0), dir_fd=directory)
        return _read_fd(leaf, maximum)
    except OSError:
        _refuse("input_unavailable", "An input is missing, inaccessible, or uses a symlink path.")
    finally:
        if leaf is not None:
            os.close(leaf)
        os.close(directory)


def _read_authorization(path: Path, root: Path) -> bytes:
    # Reject even a package-owned alias to an otherwise external grant. The
    # owner must select the trusted file independently of package contents.
    if Path(os.path.abspath(path)).is_relative_to(root):
        _authorization_error("authorization_in_package", "The sample package cannot supply its own authorization.")
    try:
        resolved = path.resolve(strict=True)
    except (OSError, RuntimeError):
        _authorization_error("authorization_missing", "A separate readable authorization file is required.")
    if resolved.is_relative_to(root):
        _authorization_error("authorization_in_package", "The sample package cannot supply its own authorization.")
    fd: int | None = None
    try:
        fd = os.open(resolved, os.O_RDONLY | os.O_NOFOLLOW | getattr(os, "O_NONBLOCK", 0)
                     | getattr(os, "O_CLOEXEC", 0))
        return _read_fd(fd, MAX_AUTHORIZATION_BYTES)
    except (OSError, ContractError):
        _authorization_error("authorization_unreadable", "The authorization must be a bounded regular local file.")
    finally:
        if fd is not None:
            os.close(fd)


def _check_authorization(grant: dict[str, Any], manifest: dict[str, Any], digest: str,
                         now: datetime) -> None:
    required = {
        "format", "grant_id", "tenant_id", "sample_id", "manifest_sha256", "consent_ref",
        "reviewed_by", "purpose", "capabilities", "valid_from", "expires_at", "revoked",
    }
    if grant.keys() != required or grant.get("format") != "fwaste-operator-authorization-v1":
        _authorization_error("invalid_authorization", "The authorization does not match its declared format.")
    if not all(_is_token(grant[key]) for key in ("grant_id", "tenant_id", "sample_id", "reviewed_by")):
        _authorization_error("invalid_authorization", "The authorization needs bounded reviewer and scope identifiers.")
    if not _text(grant["consent_ref"], limit=512) or not _is_digest(grant["manifest_sha256"]):
        _authorization_error("invalid_authorization", "The authorization needs a consent reference and manifest digest.")
    caps = grant["capabilities"]
    if isinstance(caps, list) and any(isinstance(cap, str) and "write" in cap.lower() for cap in caps):
        raise ContractError("FWASTE-REF-303", 7, "write_capability",
                            "Write-scoped capabilities are not permitted for sample inspection.",
                            "Supply an owner-reviewed authorization limited to read_files.")
    if caps != ["read_files"] or grant["purpose"] != "sample_feasibility":
        _authorization_error("unauthorized_purpose", "Only the sample-feasibility file-read scope is supported.")
    if grant["revoked"] is not False:
        _authorization_error("authorization_revoked", "The authorization is revoked or its revocation state is invalid.")
    if grant["tenant_id"] != manifest.get("tenant_id"):
        raise ContractError("FWASTE-REF-705", 7, "tenant_mismatch",
                            "The authorization and package belong to different tenant compartments.",
                            "Use the reviewed authorization for this tenant; never combine tenant packages.")
    if grant["sample_id"] != manifest.get("sample_id") or grant["manifest_sha256"] != digest:
        _authorization_error("authorization_scope_mismatch", "The authorization does not bind this exact sample manifest.")
    try:
        valid_from = parse_time(grant["valid_from"])
        expires = parse_time(grant["expires_at"])
    except ContractError:
        _authorization_error("invalid_authorization_time", "The authorization validity interval is malformed.")
    if valid_from >= expires or now < valid_from:
        _authorization_error("authorization_not_active", "The authorization has no active validity interval.")
    if now >= expires:
        raise ContractError("FWASTE-REF-511", 5, "authorization_expired",
                            "The sample authorization has expired; its contents cannot be read.",
                            "Obtain a newly reviewed authorization before accessing retained sample payloads.")


def _validate_manifest(manifest: dict[str, Any], now: datetime) -> None:
    _shape(manifest, {"format", "sample_id", "tenant_id", "provenance", "period_start",
                     "period_end", "as_known_at", "extracted_at", "files"},
           {"joins", "controls", "billing_invoice_window"}, "manifest")
    profile = manifest["format"]
    if profile not in SAMPLE_FORMATS:
        _refuse("unsupported_format", "The sample format is unsupported.")
    if not _is_token(manifest["sample_id"]) or not _is_token(manifest["tenant_id"]):
        _refuse("invalid_scope", "The sample needs bounded sample and tenant identifiers.")
    if manifest["provenance"] not in ("operator", "synthetic"):
        _refuse("invalid_provenance", "The sample provenance must be operator or synthetic.")
    start, end, cutoff, extracted = (parse_time(manifest[key]) for key in
                                    ("period_start", "period_end", "as_known_at", "extracted_at"))
    if start >= end or cutoff > extracted or extracted > now:
        _refuse("invalid_time_window", "The sample period or extraction/evidence time ordering is invalid.")
    if "billing_invoice_window" in manifest:
        if profile != "fwaste-operator-sample-v4":
            _refuse("unsupported_billing_window", "A billing invoice window requires sample format v4.")
        window = manifest["billing_invoice_window"]
        _shape(window, {"posting_start", "posting_end"}, set(), "billing invoice window")
        posting_start, posting_end = (parse_time(window[key])
                                      for key in ("posting_start", "posting_end"))
        if not posting_start <= start < end <= posting_end <= cutoff:
            _refuse("invalid_billing_window",
                    "The billing posting window must include the full sample period and end no later than the knowledge cut.")
    files = manifest["files"]
    if not isinstance(files, list) or not 1 <= len(files) <= MAX_FILES:
        _refuse("file_limit", "A sample must contain between one and 256 declared files.")
    datasets: dict[str, dict[str, Any]] = {}
    paths: set[str] = set()
    source_exports: set[tuple[str, str]] = set()
    declared_rows = 0
    for spec in files:
        _shape(spec, {"dataset_id", "kind", "source_system", "path", "sha256", "rows", "columns"},
               {"defaults", "ignored_columns", "value_maps"}, "file specification")
        if not _is_token(spec["dataset_id"]) or not _is_token(spec["source_system"]):
            _refuse("invalid_dataset_id", "Datasets and source systems need bounded namespace identifiers.")
        kind = spec["kind"]
        if (not isinstance(kind, str) or kind not in _FIELDS
                or (kind == "clauses" and profile not in CLAUSE_FORMATS)):
            _refuse("unsupported_kind", "An export kind is unsupported.")
        _relative_parts(spec["path"])
        if spec["dataset_id"] in datasets or spec["path"] in paths:
            _refuse("duplicate_file", "Dataset identifiers and export paths must be unique in a package.")
        source_export = (spec["source_system"], kind)
        if source_export in source_exports:
            _refuse("duplicate_source_kind", "Each source system must provide one merged export per dataset kind.")
        datasets[spec["dataset_id"]] = spec
        paths.add(spec["path"])
        source_exports.add(source_export)
        if not _is_digest(spec["sha256"]):
            _refuse("invalid_digest", "A file digest must be a lowercase SHA-256 hex string.")
        if type(spec["rows"]) is not int or not 0 <= spec["rows"] <= MAX_ROWS:
            _refuse("row_limit", "A declared row count must be a bounded nonnegative integer.")
        declared_rows += spec["rows"]
        if declared_rows > MAX_ROWS:
            _refuse("row_limit", "The package exceeds the one-million-row limit.")
        columns, defaults, ignored = spec["columns"], spec.get("defaults", {}), spec.get("ignored_columns", [])
        if not isinstance(columns, dict) or not isinstance(defaults, dict) or not isinstance(ignored, list):
            _refuse("invalid_mapping", "Column mappings, defaults or ignored-column declarations are malformed.")
        fields = _FIELDS[kind]
        required = _LINK_REQUIRED if kind == "links" else _ENTITY_REQUIRED
        if kind == "clauses":
            required = _CLAUSE_REQUIRED
        elif kind == "stops" and profile in CLAUSE_FORMATS:
            fields = fields | {"agreement_id"}
        elif kind == "links" and profile in HISTORY_FORMATS:
            # V1 links are immutable observations. A later format explicitly
            # opts every link dataset into source revision and retraction history.
            fields = fields | _LINK_HISTORY_FIELDS
            required = required | _LINK_HISTORY_REQUIRED
        if (not all(key in fields and _text(value) for key, value in columns.items())
                or not all(key in fields and _text(value, empty=True) for key, value in defaults.items())
                or columns.keys() & defaults.keys() or len(set(columns.values())) != len(columns)
                or not all(_text(value) for value in ignored) or len(set(ignored)) != len(ignored)
                or set(ignored) & set(columns.values())):
            _refuse("invalid_mapping", "The mapping contains unknown, duplicate, overlapping or non-string fields.")
        if not required <= columns.keys() | defaults.keys():
            _refuse("missing_identity_mapping", "The mapping omits a required identity, relationship or clause field.")
        value_maps = spec.get("value_maps", {})
        if not isinstance(value_maps, dict) or not value_maps.keys() <= columns.keys() | defaults.keys():
            _refuse("invalid_value_mapping", "Value maps must name a mapped or defaulted canonical field.")
        for value_map in value_maps.values():
            if (not isinstance(value_map, dict) or not 1 <= len(value_map) <= MAX_VALUE_MAP_ENTRIES
                    or not all(_text(native) and _text(canonical, empty=True)
                               for native, canonical in value_map.items())):
                _refuse("invalid_value_mapping", "Value maps must be bounded, explicit string-to-string mappings.")
    joins = manifest.get("joins", [])
    if not isinstance(joins, list) or len(joins) > MAX_CONTROLS:
        _refuse("invalid_joins", "Join declarations must be a bounded list.")
    join_ids: set[str] = set()
    join_populations: set[tuple[str, str, str]] = set()
    for join in joins:
        _shape(join, {"id", "left_dataset", "right_dataset", "kind"}, set(), "join declaration")
        if not all(_is_token(value) for value in join.values()) or join["id"] in join_ids:
            _refuse("invalid_joins", "Join identifiers must be bounded and unique.")
        if any(endpoint not in datasets or datasets[endpoint]["kind"] == "links"
               for endpoint in (join["left_dataset"], join["right_dataset"])):
            _refuse("invalid_joins", "Join endpoints must name declared entity datasets.")
        population = (join["left_dataset"], join["right_dataset"], join["kind"])
        if population in join_populations:
            _refuse("invalid_joins", "A join relationship population is declared more than once.")
        join_ids.add(join["id"])
        join_populations.add(population)
    controls = manifest.get("controls", [])
    if not isinstance(controls, list) or len(controls) > MAX_CONTROLS:
        _refuse("invalid_controls", "Source control totals must be a bounded list.")
    control_keys: set[tuple[str, ...]] = set()
    for control in controls:
        _shape(control, {"dataset_id", "kind", "amount", "unit", "basis"},
               {"movement", "price_basis"}, "control total")
        if not all(_text(value, limit=128) for value in control.values()):
            _refuse("invalid_controls", "Source control fields must be bounded strings.")
        if not _CONTROL_DECIMAL.fullmatch(control["amount"]):
            _refuse("invalid_controls", "Source control amounts must be bounded plain decimal strings.")
        target = datasets.get(control["dataset_id"])
        if target is None:
            _refuse("invalid_controls", "A source control total names an undeclared dataset.")
        if control["kind"] == "net_mass":
            if (target["kind"] != "tickets" or "movement" not in control or "price_basis" in control
                    or control["movement"] not in {"inbound", "outbound", "internal"}
                    or control["unit"] not in {"lb", "kg", "st", "t"}
                    or control["basis"] not in {"AsReceived", "Dry", "VolatileSolids", "Doc", "Carbon"}):
                _refuse("invalid_controls", "A net-mass control needs a ticket dataset, mass basis, unit and movement.")
            if Decimal(control["amount"]) < 0:
                _refuse("invalid_controls", "A net-mass control amount must be nonnegative.")
        elif control["kind"] == "invoice_amount":
            if (target["kind"] != "invoices" or "price_basis" not in control or "movement" in control
                    or control["price_basis"] not in {
                        "PostedSchedule", "PostedQuote", "Contracted", "Internal", "NetOfIntercompany"}
                    or control["basis"] != "nominal" or not re.fullmatch(r"[A-Z]{3}", control["unit"])):
                _refuse("invalid_controls", "An invoice control needs an invoice dataset, currency and price basis.")
        else:
            _refuse("invalid_controls", "A source control kind is unsupported.")
        key = tuple(control.get(name, "") for name in
                    ("dataset_id", "kind", "unit", "basis", "movement", "price_basis"))
        if key in control_keys:
            _refuse("invalid_controls", "A source control population is declared more than once.")
        control_keys.add(key)


def _check_csv_quotes(text: str) -> None:
    """Reject bare quotes that the stdlib reader accepts even in strict mode."""
    start, unquoted, quoted, closed = range(4)
    state = start
    for char in text:
        if state == quoted:
            if char == '"':
                state = closed
        elif state == closed:
            if char == '"':
                state = quoted
            elif char in ",\r\n":
                state = start
            else:
                _refuse("invalid_csv", "CSV quoting is malformed.")
        elif char == '"':
            if state != start:
                _refuse("invalid_csv", "CSV quoting is malformed.")
            state = quoted
        elif char in ",\r\n":
            state = start
        else:
            state = unquoted
    if state == quoted:
        _refuse("invalid_csv", "CSV quoting is malformed.")


def _parse_csv(raw: bytes, spec: dict[str, Any], remaining_rows: int) -> list[dict[str, str]]:
    try:
        text = raw.decode("utf-8-sig")
    except UnicodeError:
        _refuse("invalid_csv_encoding", "CSV exports must be UTF-8, optionally with a leading BOM.")
    if '"' in text:
        _check_csv_quotes(text)
    source = io.StringIO(text, newline="")
    rows: list[dict[str, str]] = []
    try:
        reader = csv.reader(source, strict=True)
        headers = next(reader, None)
        if (not headers or len(headers) > MAX_COLUMNS or len(set(headers)) != len(headers)
                or not all(_text(header) for header in headers)):
            _refuse("invalid_csv_header", "CSV headers must be unique, nonempty and within the column limit.")
        columns = spec["columns"]
        ignored = set(spec.get("ignored_columns", []))
        if set(headers) != set(columns.values()) | ignored:
            _refuse("schema_drift", "CSV headers differ from the mapped and explicitly ignored columns.")
        indexes = {canonical: headers.index(native) for canonical, native in columns.items()}
        for number, cells in enumerate(reader, 1):
            if len(cells) != len(headers):
                _refuse("csv_width", "A CSV record has a different number of fields from its header.")
            if any(len(cell) > MAX_CELL_CHARS for cell in cells):
                _refuse("cell_limit", "A CSV cell exceeds the 4096-character limit.")
            if len(rows) >= remaining_rows:
                _refuse("row_limit", "The package exceeds the one-million-row limit.")
            row = {key: cells[index] for key, index in indexes.items()}
            for key, value_map in spec.get("value_maps", {}).items():
                # Defaults are canonical values, never native codes. A blank
                # sourced value stays blank so analysis can report missing data.
                if key in row and row[key].strip():
                    if row[key] not in value_map:
                        _refuse("schema_drift", "A sourced value has no entry in its declared value map.")
                    row[key] = value_map[row[key]]
            row.update(spec.get("defaults", {}))
            row["__row__"] = str(number)
            row["__dataset__"] = spec["dataset_id"]
            rows.append(row)
    except csv.Error:
        _refuse("invalid_csv", "CSV quoting is malformed or a field exceeds the parser limit.")
    if len(rows) != spec["rows"]:
        raise ContractError("FWASTE-REF-509", 8, "row_count_mismatch",
                            "A CSV record count differs from its declared source census.",
                            "Reconcile the export population and update the reviewed manifest before retrying.")
    return rows


def load_package(manifest_path: Path, authorization_path: Path, *,
                 now: datetime | None = None) -> Package:
    """Validate and read one package. No CSV is opened before its grant is checked.

    ``now`` exists for deterministic tests; production callers should leave it
    unset so expired authorizations cannot be revived with an evidence cutoff.
    """
    instant = datetime.now(timezone.utc) if now is None else now
    if not isinstance(instant, datetime) or instant.tzinfo is None or instant.utcoffset() is None:
        _refuse("invalid_clock", "The receipt clock must be an aware datetime.")
    instant = instant.astimezone(timezone.utc)
    manifest_path, authorization_path = Path(manifest_path), Path(authorization_path)
    root_fd: int | None = None
    try:
        root = manifest_path.parent.resolve(strict=True)
        root_fd = os.open(root, _directory_flags())
        raw_manifest = _read_relative(root_fd, manifest_path.name, MAX_MANIFEST_BYTES)
        manifest = _strict_json(raw_manifest)
        _validate_manifest(manifest, instant)
        digest = hashlib.sha256(raw_manifest).hexdigest()
        raw_authorization = _read_authorization(authorization_path, root)
        authorization = _strict_json(raw_authorization, authorization=True)
        _check_authorization(authorization, manifest, digest, instant)
        datasets: dict[str, Dataset] = {}
        total_bytes = 0
        total_rows = 0
        for spec in manifest["files"]:
            raw = _read_relative(root_fd, spec["path"], min(MAX_FILE_BYTES, MAX_TOTAL_BYTES - total_bytes))
            total_bytes += len(raw)
            actual_digest = hashlib.sha256(raw).hexdigest()
            if actual_digest != spec["sha256"]:
                raise ContractError("FWASTE-REF-530", 8, "digest_mismatch",
                                    "An export does not match its reviewed file digest.",
                                    "Re-export or reconcile the file and obtain authorization for its new manifest.")
            rows = _parse_csv(raw, spec, MAX_ROWS - total_rows)
            total_rows += len(rows)
            datasets[spec["dataset_id"]] = Dataset(spec, rows, actual_digest)
        return Package(manifest, digest, hashlib.sha256(raw_authorization).hexdigest(), datasets,
                       instant.isoformat().replace("+00:00", "Z"))
    except (OSError, RuntimeError):
        _refuse("input_unavailable", "The sample root or manifest is unavailable.")
    finally:
        if root_fd is not None:
            os.close(root_fd)
