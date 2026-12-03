//! Endpoint and semantic sentinels, typed fetch status, quarantine evaluation, circular-validation guard, and
//! `GATE-DATA-04` drift fixtures (ADR-DATA-04, ADR-TWIN-10; BD-004, BD-006, BD-006b; IW-15; review A18).
//!
//! Every fetch or import passes through [`evaluate_sentinel`] and ends in exactly one [`FetchStatus`]:
//! - `FetchFailed` — transport/DNS/TLS/HTTP 4xx/5xx failure (never reads as absence: `FWASTE-REF-256`).
//! - `IncompleteExport` — repeated pagination page or exact row-cap truncation (never reads as absence: `FWASTE-REF-256`).
//! - `ParserIncompatible` — schema drift, shifted columns or unparseable rows (quarantined: `FWASTE-REF-254`).
//! - `SemanticChange` — unit/basis relabel on identical header, key duplication, control total breach, or bad coords
//!   (quarantined: `FWASTE-REF-257`).
//! - `ValidButContradictory` — valid raw export whose values genuinely contradict prior baseline (e.g. a legitimate
//!   landfill expansion or an authentic negative remaining-capacity figure). NOT quarantined; surfaced as a twin
//!   contradiction.
//! - `Admitted` — clean pass.

use crate::refusals::{IngestRefusal, IngestResult, codes};
use crate::sources::FetchStatus;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// One page of parsed tabular data emitted by a source endpoint/export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabularPage {
    pub page_index: u32,
    pub headers: Vec<String>,
    pub unit_declaration: Option<String>,
    pub basis_declaration: Option<String>,
    pub rows: Vec<Vec<String>>,
}

/// Raw observation from an endpoint or mirror import fed into [`evaluate_sentinel`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FetchObservation {
    /// Transport, DNS, TLS, timeout, or non-2xx HTTP status (e.g. P02 Envirofacts HTTP 500).
    TransportError {
        http_status: Option<u16>,
        reason: String,
    },
    /// Successful HTTP 200 payload decoded into one or more tabular pages.
    Pages { pages: Vec<TabularPage> },
}

/// Versioned endpoint + semantic sentinel specification for one source (ADR-DATA-04, ADR-TWIN-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentinelSpec {
    pub source: String,
    pub sentinel_version: String,
    /// Exact ordered column headers expected (schema digest is derived deterministically from this list).
    pub expected_headers: Vec<String>,
    /// Inclusive lower bound on total rows across all pages.
    pub min_rows: u64,
    /// Inclusive upper bound on normal baseline rows; exceeding it with valid schema/units indicates a legitimate
    /// expansion if `allow_legitimate_expansion` is true, or `SemanticChange` otherwise.
    pub baseline_max_rows: u64,
    /// Exact portal export row cap (e.g. Indiana `Some(60_000)`); hitting this exact count triggers `IncompleteExport`.
    pub truncation_row_cap: Option<u64>,
    /// Expected unit declaration (e.g. `"cubic_yards"` or `"short_tons"`).
    pub expected_unit: Option<String>,
    /// Expected measurement basis (e.g. `"in_place_volume"` or `"wet_mass"`).
    pub expected_basis: Option<String>,
    /// Column indices forming the primary key (duplicate keys trigger `SemanticChange`).
    pub primary_key_cols: Vec<usize>,
    /// Numeric column indices (e.g. remaining capacity or tonnage) whose values must parse as numbers and may be
    /// inspected for column shifts, control totals, and authentic negatives.
    pub numeric_cols: Vec<usize>,
    /// Optional control-total bounds `(col_idx, min_sum, max_sum)` (in integer scaled units) for baseline sanity.
    pub control_total_col: Option<usize>,
    pub baseline_total_min: Option<i64>,
    pub baseline_total_max: Option<i64>,
    /// Optional `(lat_col, lon_col)` coordinate columns for basic WGS84 sanity check (`-90..=90`, `-180..=180`).
    pub coord_cols: Option<(usize, usize)>,
    /// When true, a jump above `baseline_total_max` or `baseline_max_rows` (with valid schema, units and keys) is
    /// classified as `ValidButContradictory` (legitimate expansion, NOT quarantined; review A18).
    pub allow_legitimate_expansion: bool,
    /// Optional column where an authentic negative figure (e.g. over-filled/exhausted remaining capacity) is valid
    /// evidence that contradicts physical positive capacity (`ValidButContradictory`, NOT quarantined; review A18).
    pub authentic_negative_col: Option<usize>,
}

impl SentinelSpec {
    /// Deterministic SHA-256 hex digest of `expected_headers`.
    pub fn schema_digest(&self) -> String {
        headers_digest(&self.expected_headers)
    }
}

/// Deterministic SHA-256 hex digest of an ordered header list.
pub fn headers_digest(headers: &[String]) -> String {
    let mut h = Sha256::new();
    for col in headers {
        h.update((col.len() as u64).to_be_bytes());
        h.update(col.as_bytes());
    }
    hex_lower(&h.finalize())
}

/// Structured finding returned by [`evaluate_sentinel`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentinelVerdict {
    pub source: String,
    pub sentinel_version: String,
    pub status: FetchStatus,
    pub expected_schema_digest: String,
    pub observed_schema_digest: Option<String>,
    pub total_rows: u64,
    pub page_count: u32,
    pub should_quarantine: bool,
    pub refusal_code: Option<String>,
    pub findings: Vec<String>,
    pub contradiction_notes: Vec<String>,
}

impl SentinelVerdict {
    /// Convert a non-readable verdict into its authoritative typed refusal (`INV-TWIN-8`).
    pub fn refusal(&self) -> Option<IngestRefusal> {
        let mut r = self.status.refusal_on_read(&self.source)?;
        for f in &self.findings {
            r = r.with_evidence(f.clone());
        }
        Some(r)
    }
}

/// Evaluate an endpoint or mirror fetch observation against a versioned [`SentinelSpec`].
///
/// Order of evaluation strictly respects ADR-DATA-04 & review A18:
/// 1. Transport failure -> `FetchFailed` (`FWASTE-REF-256`, never absence).
/// 2. Empty page list -> `IncompleteExport` (`FWASTE-REF-256`, never absence).
/// 3. Header/schema mismatch or shifted column types -> `ParserIncompatible` (quarantined, `FWASTE-REF-254`).
/// 4. Repeated pagination page or exact truncation row cap or below `min_rows` -> `IncompleteExport` (`FWASTE-REF-256`).
/// 5. Unit/basis drift, duplicate primary key, bad coordinates, or below-floor control total -> `SemanticChange`
///    (quarantined, `FWASTE-REF-257`).
/// 6. Authentic negative source figure or legitimate expansion above baseline -> `ValidButContradictory` (NOT
///    quarantined; readable with contradiction notes).
/// 7. Otherwise -> `Admitted`.
pub fn evaluate_sentinel(spec: &SentinelSpec, obs: &FetchObservation) -> SentinelVerdict {
    let expected_digest = spec.schema_digest();
    match obs {
        FetchObservation::TransportError {
            http_status,
            reason,
        } => {
            let detail = match http_status {
                Some(code) => format!("transport failure (HTTP {code}): {reason}"),
                None => format!("transport failure: {reason}"),
            };
            SentinelVerdict {
                source: spec.source.clone(),
                sentinel_version: spec.sentinel_version.clone(),
                status: FetchStatus::FetchFailed,
                expected_schema_digest: expected_digest,
                observed_schema_digest: None,
                total_rows: 0,
                page_count: 0,
                should_quarantine: false,
                refusal_code: Some("FWASTE-REF-256".into()),
                findings: vec![detail],
                contradiction_notes: Vec::new(),
            }
        }
        FetchObservation::Pages { pages } => evaluate_pages(spec, expected_digest, pages),
    }
}

fn evaluate_pages(
    spec: &SentinelSpec,
    expected_digest: String,
    pages: &[TabularPage],
) -> SentinelVerdict {
    if pages.is_empty() {
        return make_verdict(
            spec,
            expected_digest,
            None,
            0,
            0,
            FetchStatus::IncompleteExport,
            vec!["export contained zero pages; never treated as absence (INV-TWIN-8)".into()],
            Vec::new(),
        );
    }

    let first_headers = &pages[0].headers;
    let observed_digest = headers_digest(first_headers);
    let total_rows: u64 = pages.iter().map(|p| p.rows.len() as u64).sum();
    let page_count = u32::try_from(pages.len()).unwrap_or(u32::MAX);

    // 0. Validate all column indices declared on SentinelSpec against expected_headers (never panic on OOB).
    let ncols = spec.expected_headers.len();
    for (&idx, role) in spec
        .numeric_cols
        .iter()
        .map(|i| (i, "numeric_cols"))
        .chain(
            spec.primary_key_cols
                .iter()
                .map(|i| (i, "primary_key_cols")),
        )
        .chain(
            spec.control_total_col
                .iter()
                .map(|i| (i, "control_total_col")),
        )
        .chain(
            spec.authentic_negative_col
                .iter()
                .map(|i| (i, "authentic_negative_col")),
        )
        .chain(
            spec.coord_cols
                .iter()
                .flat_map(|(lat, lon)| [(lat, "coord_cols.lat"), (lon, "coord_cols.lon")]),
        )
    {
        if idx >= ncols {
            return make_verdict(
                spec,
                expected_digest,
                Some(observed_digest),
                total_rows,
                page_count,
                FetchStatus::ParserIncompatible,
                vec![format!(
                    "sentinel spec {role} column index {idx} is out of bounds for {ncols} expected headers"
                )],
                Vec::new(),
            );
        }
    }

    // 1. Schema / header digest check across every page.
    if observed_digest != expected_digest {
        return make_verdict(
            spec,
            expected_digest,
            Some(observed_digest),
            total_rows,
            page_count,
            FetchStatus::ParserIncompatible,
            vec![format!(
                "header schema drift: expected {:?}, got {:?}",
                spec.expected_headers, first_headers
            )],
            Vec::new(),
        );
    }
    for page in pages {
        if page.headers != spec.expected_headers {
            return make_verdict(
                spec,
                expected_digest,
                Some(headers_digest(&page.headers)),
                total_rows,
                page_count,
                FetchStatus::ParserIncompatible,
                vec![format!(
                    "page {} header drift: expected {:?}, got {:?}",
                    page.page_index, spec.expected_headers, page.headers
                )],
                Vec::new(),
            );
        }
        for (row_idx, row) in page.rows.iter().enumerate() {
            if row.len() != spec.expected_headers.len() {
                return make_verdict(
                    spec,
                    expected_digest,
                    Some(observed_digest),
                    total_rows,
                    page_count,
                    FetchStatus::ParserIncompatible,
                    vec![format!(
                        "page {} row {} has {} columns, expected {} (possible unescaped delimiter or column shift)",
                        page.page_index,
                        row_idx,
                        row.len(),
                        spec.expected_headers.len()
                    )],
                    Vec::new(),
                );
            }
        }
    }

    // 2. Shifted column values check: expected numeric columns must actually parse as numbers!
    for page in pages {
        for (row_idx, row) in page.rows.iter().enumerate() {
            for &col_idx in &spec.numeric_cols {
                let raw = row[col_idx].trim();
                if raw.is_empty() {
                    continue;
                }
                if parse_decimal_f64(raw).is_none() {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::ParserIncompatible,
                        vec![format!(
                            "shifted column values on page {} row {} col {} ({:?}): expected numeric value, got {:?}",
                            page.page_index, row_idx, col_idx, spec.expected_headers[col_idx], raw
                        )],
                        Vec::new(),
                    );
                }
            }
        }
    }

    // 3. Pagination completeness check: repeated page hashes indicate broken cursor/offset pagination!
    let mut seen_page_hashes: BTreeMap<String, u32> = BTreeMap::new();
    for page in pages {
        if page.rows.is_empty() {
            continue;
        }
        let ph = page_rows_digest(&page.rows);
        if let Some(prev_page) = seen_page_hashes.insert(ph, page.page_index) {
            return make_verdict(
                spec,
                expected_digest,
                Some(observed_digest),
                total_rows,
                page_count,
                FetchStatus::IncompleteExport,
                vec![format!(
                    "repeated pagination page detected: page {} repeats exact content of page {}",
                    page.page_index, prev_page
                )],
                Vec::new(),
            );
        }
    }

    // 4. Exact truncation row-cap check (e.g., IN 60,000-row portal cap) and below-min row check.
    if let Some(cap) = spec.truncation_row_cap
        && total_rows == cap
    {
        return make_verdict(
            spec,
            expected_digest,
            Some(observed_digest),
            total_rows,
            page_count,
            FetchStatus::IncompleteExport,
            vec![format!(
                "export hit exact portal truncation cap of {cap} rows; treat as incomplete_export, never complete"
            )],
            Vec::new(),
        );
    }
    if total_rows < spec.min_rows {
        return make_verdict(
            spec,
            expected_digest,
            Some(observed_digest),
            total_rows,
            page_count,
            FetchStatus::IncompleteExport,
            vec![format!(
                "row count {total_rows} is below minimum expected band {} (possible truncated export)",
                spec.min_rows
            )],
            Vec::new(),
        );
    }

    // 5. Semantic expectations: unit & basis declarations (detects identical headers with cy -> tonnes relabel!).
    if let Some(want_unit) = &spec.expected_unit {
        for page in pages {
            match &page.unit_declaration {
                Some(got) if got.eq_ignore_ascii_case(want_unit) => {}
                Some(got) => {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "unit declaration drifted on identical header: expected {want_unit:?}, got {got:?}"
                        )],
                        Vec::new(),
                    );
                }
                None => {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "missing required unit declaration (expected {want_unit:?})"
                        )],
                        Vec::new(),
                    );
                }
            }
        }
    }
    if let Some(want_basis) = &spec.expected_basis {
        for page in pages {
            match &page.basis_declaration {
                Some(got) if got.eq_ignore_ascii_case(want_basis) => {}
                Some(got) => {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "basis declaration drifted: expected {want_basis:?}, got {got:?}"
                        )],
                        Vec::new(),
                    );
                }
                None => {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "missing required basis declaration (expected {want_basis:?})"
                        )],
                        Vec::new(),
                    );
                }
            }
        }
    }

    // 6. Primary key uniqueness check.
    if !spec.primary_key_cols.is_empty() {
        let mut seen_keys: BTreeSet<Vec<String>> = BTreeSet::new();
        for page in pages {
            for (row_idx, row) in page.rows.iter().enumerate() {
                let key: Vec<String> = spec
                    .primary_key_cols
                    .iter()
                    .map(|&idx| row[idx].trim().to_string())
                    .collect();
                if !seen_keys.insert(key.clone()) {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "duplicate primary key {key:?} on page {} row {}",
                            page.page_index, row_idx
                        )],
                        Vec::new(),
                    );
                }
            }
        }
    }

    // 7. Coordinate sanity check (WGS84 physical bounds).
    if let Some((lat_col, lon_col)) = spec.coord_cols {
        for page in pages {
            for (row_idx, row) in page.rows.iter().enumerate() {
                let lat_s = row[lat_col].trim();
                let lon_s = row[lon_col].trim();
                if lat_s.is_empty() && lon_s.is_empty() {
                    continue;
                }
                let Some(lat) = parse_decimal_f64(lat_s) else {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "non-numeric latitude {lat_s:?} on page {} row {}",
                            page.page_index, row_idx
                        )],
                        Vec::new(),
                    );
                };
                let Some(lon) = parse_decimal_f64(lon_s) else {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "non-numeric longitude {lon_s:?} on page {} row {}",
                            page.page_index, row_idx
                        )],
                        Vec::new(),
                    );
                };
                if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                    return make_verdict(
                        spec,
                        expected_digest,
                        Some(observed_digest),
                        total_rows,
                        page_count,
                        FetchStatus::SemanticChange,
                        vec![format!(
                            "out-of-range WGS84 coordinate ({lat}, {lon}) on page {} row {}",
                            page.page_index, row_idx
                        )],
                        Vec::new(),
                    );
                }
            }
        }
    }

    // 8. Control totals, authentic negatives and legitimate expansions.
    let mut contradictions = Vec::new();
    if let Some(neg_col) = spec.authentic_negative_col {
        for page in pages {
            for (row_idx, row) in page.rows.iter().enumerate() {
                if let Some(v) = parse_decimal_f64(row[neg_col].trim())
                    && v < 0.0
                {
                    contradictions.push(format!(
                        "authentic negative source value {v} in column {:?} on page {} row {} (preserved as contradiction, not quarantined)",
                        spec.expected_headers[neg_col], page.page_index, row_idx
                    ));
                }
            }
        }
    }

    if let Some(ctrl_col) = spec.control_total_col {
        let mut sum: f64 = 0.0;
        let mut non_neg_sum: f64 = 0.0;
        for page in pages {
            for row in &page.rows {
                if let Some(v) = parse_decimal_f64(row[ctrl_col].trim()) {
                    sum += v;
                    if v > 0.0 {
                        non_neg_sum += v;
                    }
                }
            }
        }
        if !sum.is_finite() || sum.abs() > (i64::MAX as f64) {
            return make_verdict(
                spec,
                expected_digest,
                Some(observed_digest),
                total_rows,
                page_count,
                FetchStatus::SemanticChange,
                vec![format!(
                    "control total for {:?} overflowed finite integer range ({sum})",
                    spec.expected_headers[ctrl_col]
                )],
                Vec::new(),
            );
        }
        let rounded = sum.round() as i64;
        let floor_explained_by_authentic_negative = spec.authentic_negative_col == Some(ctrl_col)
            && !contradictions.is_empty()
            && non_neg_sum.is_finite()
            && spec
                .baseline_total_min
                .is_some_and(|min_t| (non_neg_sum.round() as i64) >= min_t);
        if let Some(min_t) = spec.baseline_total_min
            && rounded < min_t
            && !floor_explained_by_authentic_negative
        {
            return make_verdict(
                spec,
                expected_digest,
                Some(observed_digest),
                total_rows,
                page_count,
                FetchStatus::SemanticChange,
                vec![format!(
                    "control total {rounded} for {:?} fell below baseline floor {min_t}",
                    spec.expected_headers[ctrl_col]
                )],
                Vec::new(),
            );
        }
        if let Some(max_t) = spec.baseline_total_max
            && rounded > max_t
        {
            if spec.allow_legitimate_expansion {
                contradictions.push(format!(
                    "legitimate expansion: control total {rounded} for {:?} exceeds prior baseline ceiling {max_t} with valid schema and units",
                    spec.expected_headers[ctrl_col]
                ));
            } else {
                return make_verdict(
                    spec,
                    expected_digest,
                    Some(observed_digest),
                    total_rows,
                    page_count,
                    FetchStatus::SemanticChange,
                    vec![format!(
                        "control total {rounded} for {:?} breached ceiling {max_t}",
                        spec.expected_headers[ctrl_col]
                    )],
                    Vec::new(),
                );
            }
        }
    }

    if total_rows > spec.baseline_max_rows {
        if spec.allow_legitimate_expansion {
            contradictions.push(format!(
                "legitimate expansion: row count {total_rows} exceeds prior baseline max {}",
                spec.baseline_max_rows
            ));
        } else {
            return make_verdict(
                spec,
                expected_digest,
                Some(observed_digest),
                total_rows,
                page_count,
                FetchStatus::SemanticChange,
                vec![format!(
                    "row count {total_rows} exceeded maximum baseline {}",
                    spec.baseline_max_rows
                )],
                Vec::new(),
            );
        }
    }

    if !contradictions.is_empty() {
        return make_verdict(
            spec,
            expected_digest,
            Some(observed_digest),
            total_rows,
            page_count,
            FetchStatus::ValidButContradictory,
            Vec::new(),
            contradictions,
        );
    }

    make_verdict(
        spec,
        expected_digest,
        Some(observed_digest),
        total_rows,
        page_count,
        FetchStatus::Admitted,
        Vec::new(),
        Vec::new(),
    )
}

#[allow(clippy::too_many_arguments)]
fn make_verdict(
    spec: &SentinelSpec,
    expected_schema_digest: String,
    observed_schema_digest: Option<String>,
    total_rows: u64,
    page_count: u32,
    status: FetchStatus,
    findings: Vec<String>,
    contradiction_notes: Vec<String>,
) -> SentinelVerdict {
    let refusal_code = status.refusal_on_read(&spec.source).map(|r| r.code_str());
    SentinelVerdict {
        source: spec.source.clone(),
        sentinel_version: spec.sentinel_version.clone(),
        status,
        expected_schema_digest,
        observed_schema_digest,
        total_rows,
        page_count,
        should_quarantine: status.is_quarantined(),
        refusal_code,
        findings,
        contradiction_notes,
    }
}

/// Evidence submission provenance checked for circular validation (`FWASTE-REF-251`, BD-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmissionProvenance {
    pub source_id: String,
    pub reporter_id: String,
    pub submission_id: String,
}

/// Enforce `FWASTE-REF-251`: refuse to treat two datasets as independent validation when they originate from the same
/// reporter and the same underlying submission (e.g. validating LMOP against GHGRP when LMOP simply echoes the same
/// GHGRP submission).
pub fn check_independent_validation(
    left: &SubmissionProvenance,
    right: &SubmissionProvenance,
) -> IngestResult<()> {
    if left.source_id.trim().is_empty()
        || left.reporter_id.trim().is_empty()
        || left.submission_id.trim().is_empty()
        || right.source_id.trim().is_empty()
        || right.reporter_id.trim().is_empty()
        || right.submission_id.trim().is_empty()
    {
        return Err(crate::refusals::IngestError::Usage(
            "submission provenance requires non-empty source_id, reporter_id and submission_id"
                .into(),
        ));
    }
    if left
        .reporter_id
        .trim()
        .eq_ignore_ascii_case(right.reporter_id.trim())
        && left
            .submission_id
            .trim()
            .eq_ignore_ascii_case(right.submission_id.trim())
    {
        return Err(IngestRefusal::new(
            codes::REF_CIRCULAR_VALIDATION,
            format!(
                "circular validation: {} and {} share reporter {:?} and submission {:?}",
                left.source_id, right.source_id, left.reporter_id, left.submission_id
            ),
        )
        .with_evidence(format!(
            "left={}:{}:{}",
            left.source_id, left.reporter_id, left.submission_id
        ))
        .with_evidence(format!(
            "right={}:{}:{}",
            right.source_id, right.reporter_id, right.submission_id
        ))
        .into());
    }
    Ok(())
}

/// One named `GATE-DATA-04` semantic drift fixture (BD-006b; review A18).
#[derive(Debug, Clone)]
pub struct GateData04Fixture {
    pub name: &'static str,
    pub spec: SentinelSpec,
    pub observation: FetchObservation,
    pub expected_status: FetchStatus,
    pub expected_refusal_code: Option<&'static str>,
}

/// Construct all six exact `GATE-DATA-04` planted drift fixtures named in plan §36.6 / BD-006b:
/// 1. Identical header with `cubic_yards` changed to `tonnes` -> `SemanticChange` (`FWASTE-REF-257`)
/// 2. Repeated final page -> `IncompleteExport` (`FWASTE-REF-256`)
/// 3. Exactly 60,000-row truncated export -> `IncompleteExport` (`FWASTE-REF-256`)
/// 4. Shifted column values -> `ParserIncompatible` (`FWASTE-REF-254`)
/// 5. Legitimate expansion -> `ValidButContradictory` (NOT quarantined, no refusal)
/// 6. Authentic negative source figure -> `ValidButContradictory` (NOT quarantined, no refusal)
pub fn gate_data_04_fixtures() -> Vec<GateData04Fixture> {
    let base_headers = vec![
        "site_id".to_string(),
        "site_name".to_string(),
        "remaining_capacity".to_string(),
        "lat".to_string(),
        "lon".to_string(),
    ];
    let base_spec = SentinelSpec {
        source: "state.capacity_panel".into(),
        sentinel_version: "sentinel-v1".into(),
        expected_headers: base_headers.clone(),
        min_rows: 2,
        baseline_max_rows: 100,
        truncation_row_cap: Some(60_000),
        expected_unit: Some("cubic_yards".into()),
        expected_basis: Some("in_place_volume".into()),
        primary_key_cols: vec![0],
        numeric_cols: vec![2, 3, 4],
        control_total_col: Some(2),
        baseline_total_min: Some(1_000_000),
        baseline_total_max: Some(25_000_000),
        coord_cols: Some((3, 4)),
        allow_legitimate_expansion: true,
        authentic_negative_col: Some(2),
    };

    // 1. Identical header, cy changed to tonnes -> SemanticChange (REF-257)
    let f1 = GateData04Fixture {
        name: "unit_relabel_cy_to_tonnes",
        spec: base_spec.clone(),
        observation: FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: base_headers.clone(),
                unit_declaration: Some("tonnes".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: vec![
                    vec![
                        "S1".into(),
                        "Oak Ridge".into(),
                        "4500000".into(),
                        "30.25".into(),
                        "-97.74".into(),
                    ],
                    vec![
                        "S2".into(),
                        "Pine Hollow".into(),
                        "3200000".into(),
                        "32.78".into(),
                        "-96.80".into(),
                    ],
                ],
            }],
        },
        expected_status: FetchStatus::SemanticChange,
        expected_refusal_code: Some("FWASTE-REF-257"),
    };

    // 2. Repeated final page -> IncompleteExport (REF-256)
    let page1_rows = vec![
        vec![
            "S3".into(),
            "Cedar Hill".into(),
            "2100000".into(),
            "31.50".into(),
            "-97.10".into(),
        ],
        vec![
            "S4".into(),
            "Elm Creek".into(),
            "1900000".into(),
            "29.76".into(),
            "-95.36".into(),
        ],
    ];
    let f2 = GateData04Fixture {
        name: "repeated_final_page",
        spec: base_spec.clone(),
        observation: FetchObservation::Pages {
            pages: vec![
                TabularPage {
                    page_index: 0,
                    headers: base_headers.clone(),
                    unit_declaration: Some("cubic_yards".into()),
                    basis_declaration: Some("in_place_volume".into()),
                    rows: vec![
                        vec![
                            "S1".into(),
                            "Oak Ridge".into(),
                            "4500000".into(),
                            "30.25".into(),
                            "-97.74".into(),
                        ],
                        vec![
                            "S2".into(),
                            "Pine Hollow".into(),
                            "3200000".into(),
                            "32.78".into(),
                            "-96.80".into(),
                        ],
                    ],
                },
                TabularPage {
                    page_index: 1,
                    headers: base_headers.clone(),
                    unit_declaration: Some("cubic_yards".into()),
                    basis_declaration: Some("in_place_volume".into()),
                    rows: page1_rows.clone(),
                },
                TabularPage {
                    page_index: 2,
                    headers: base_headers.clone(),
                    unit_declaration: Some("cubic_yards".into()),
                    basis_declaration: Some("in_place_volume".into()),
                    rows: page1_rows,
                },
            ],
        },
        expected_status: FetchStatus::IncompleteExport,
        expected_refusal_code: Some("FWASTE-REF-256"),
    };

    // 3. Exactly 60,000-row truncated export -> IncompleteExport (REF-256)
    let mut in_spec = base_spec.clone();
    in_spec.source = "in.idem_export".into();
    in_spec.baseline_max_rows = 100_000;
    in_spec.control_total_col = None;
    in_spec.coord_cols = None;
    in_spec.numeric_cols = vec![2];
    let truncated_rows: Vec<Vec<String>> = (0..60_000u32)
        .map(|i| {
            vec![
                format!("IN-{i:06}"),
                format!("Site {i}"),
                "1000".into(),
                "39.77".into(),
                "-86.16".into(),
            ]
        })
        .collect();
    let f3 = GateData04Fixture {
        name: "exact_60000_row_truncation",
        spec: in_spec,
        observation: FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: base_headers.clone(),
                unit_declaration: Some("cubic_yards".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: truncated_rows,
            }],
        },
        expected_status: FetchStatus::IncompleteExport,
        expected_refusal_code: Some("FWASTE-REF-256"),
    };

    // 4. Shifted column values -> ParserIncompatible (REF-254)
    let f4 = GateData04Fixture {
        name: "shifted_column_values",
        spec: base_spec.clone(),
        observation: FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: base_headers.clone(),
                unit_declaration: Some("cubic_yards".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: vec![
                    vec![
                        "S1".into(),
                        "92507".into(),
                        "Oak Ridge".into(),
                        "4500000".into(),
                        "30.25".into(),
                    ],
                    vec![
                        "S2".into(),
                        "92508".into(),
                        "Pine Hollow".into(),
                        "3200000".into(),
                        "32.78".into(),
                    ],
                ],
            }],
        },
        expected_status: FetchStatus::ParserIncompatible,
        expected_refusal_code: Some("FWASTE-REF-254"),
    };

    // 5. Legitimate expansion -> ValidButContradictory (NOT quarantined)
    let f5 = GateData04Fixture {
        name: "legitimate_expansion",
        spec: base_spec.clone(),
        observation: FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: base_headers.clone(),
                unit_declaration: Some("cubic_yards".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: vec![
                    // Major permitted vertical/lateral expansion pushes total to 48M cy (> 25M prior ceiling).
                    vec![
                        "S1".into(),
                        "Oak Ridge".into(),
                        "42000000".into(),
                        "30.25".into(),
                        "-97.74".into(),
                    ],
                    vec![
                        "S2".into(),
                        "Pine Hollow".into(),
                        "6000000".into(),
                        "32.78".into(),
                        "-96.80".into(),
                    ],
                ],
            }],
        },
        expected_status: FetchStatus::ValidButContradictory,
        expected_refusal_code: None,
    };

    // 6. Authentic negative source figure -> ValidButContradictory (NOT quarantined)
    let f6 = GateData04Fixture {
        name: "authentic_negative_source_figure",
        spec: base_spec,
        observation: FetchObservation::Pages {
            pages: vec![TabularPage {
                page_index: 0,
                headers: base_headers,
                unit_declaration: Some("cubic_yards".into()),
                basis_declaration: Some("in_place_volume".into()),
                rows: vec![
                    // Over-filled cell reported as authentic negative remaining airspace in state sheet.
                    vec![
                        "S1".into(),
                        "Oak Ridge".into(),
                        "-125000".into(),
                        "30.25".into(),
                        "-97.74".into(),
                    ],
                    vec![
                        "S2".into(),
                        "Pine Hollow".into(),
                        "3200000".into(),
                        "32.78".into(),
                        "-96.80".into(),
                    ],
                ],
            }],
        },
        expected_status: FetchStatus::ValidButContradictory,
        expected_refusal_code: None,
    };

    vec![f1, f2, f3, f4, f5, f6]
}

fn parse_decimal_f64(raw: &str) -> Option<f64> {
    if raw.starts_with(',') || raw.ends_with(',') || raw.contains(",,") {
        return None;
    }
    let cleaned = raw.replace(',', "");
    let v: f64 = cleaned.parse().ok()?;
    if v.is_finite() { Some(v) } else { None }
}

fn page_rows_digest(rows: &[Vec<String>]) -> String {
    let mut h = Sha256::new();
    for row in rows {
        h.update((row.len() as u64).to_be_bytes());
        for cell in row {
            h.update((cell.len() as u64).to_be_bytes());
            h.update(cell.as_bytes());
        }
    }
    hex_lower(&h.finalize())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
