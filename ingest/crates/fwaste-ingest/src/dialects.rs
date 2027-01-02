//! Explicit dialect rules for every known source defect (ADR-DATA-03; BD-005; GATE-DATA-03).
//!
//! "Dialects are code, not cleanup." Every rule here pairs:
//! - a strict baseline parser (`strict_*`) that rejects the defective source bytes/rows when the rule is absent, and
//! - an explicit dialect parser (`apply_*` / `parse_*`) that handles the defect cleanly with typed provenance or a
//!   typed refusal.
//!
//! Covers all 9 ADR-DATA-03 defects:
//! 1. SWIS UTF-16LE with no BOM, and a header shifted one column after `"ZIP Code"`.
//! 2. NPRI Windows-1252 (`cp1252`).
//! 3. BC AMS positive longitudes and Excel 1900 serial dates.
//! 4. GA `(90, 0)` placeholder coordinates and duplicate capacity rows.
//! 5. TX 2-decimal-place coordinates (explicit horizontal uncertainty).
//! 6. NY mixed CRS (WGS84 decimal degrees mixed with projected UTM 18N / NY State Plane East).
//! 7. Closure years up to `3660 / 4158 / 4820` (extrapolation sentinel, never real calendar date).
//! 8. IN 60,000-row exports (exact truncation sentinel -> `FetchStatus::IncompleteExport` / `FWASTE-REF-256`).
//! 9. GHGRP duplicate method rows (`E609`: deduplicate `(facility_id, reporting_year)` across methods without
//!    double-counting).

use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use crate::sources::FetchStatus;
use fwaste_core::time::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Catalog of all 9 ADR-DATA-03 dialect rule identifiers (GATE-DATA-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialectRuleId {
    SwisUtf16LeShiftedHeader,
    NpriCp1252,
    BcAmsPositiveLonAndExcelDate,
    GaPlaceholderCoordsAndDupCapacity,
    TxTwoDpCoordinates,
    NyMixedCrs,
    ClosureYearExtrapolationSentinel,
    Indiana60kTruncationCheck,
    GhgrpDuplicateMethodRowsE609,
}

impl DialectRuleId {
    pub const ALL: [DialectRuleId; 9] = [
        DialectRuleId::SwisUtf16LeShiftedHeader,
        DialectRuleId::NpriCp1252,
        DialectRuleId::BcAmsPositiveLonAndExcelDate,
        DialectRuleId::GaPlaceholderCoordsAndDupCapacity,
        DialectRuleId::TxTwoDpCoordinates,
        DialectRuleId::NyMixedCrs,
        DialectRuleId::ClosureYearExtrapolationSentinel,
        DialectRuleId::Indiana60kTruncationCheck,
        DialectRuleId::GhgrpDuplicateMethodRowsE609,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DialectRuleId::SwisUtf16LeShiftedHeader => "swis_utf16le_shifted_header",
            DialectRuleId::NpriCp1252 => "npri_cp1252",
            DialectRuleId::BcAmsPositiveLonAndExcelDate => "bc_ams_positive_lon_and_excel_date",
            DialectRuleId::GaPlaceholderCoordsAndDupCapacity => {
                "ga_placeholder_coords_and_dup_capacity"
            }
            DialectRuleId::TxTwoDpCoordinates => "tx_two_dp_coordinates",
            DialectRuleId::NyMixedCrs => "ny_mixed_crs",
            DialectRuleId::ClosureYearExtrapolationSentinel => {
                "closure_year_extrapolation_sentinel"
            }
            DialectRuleId::Indiana60kTruncationCheck => "indiana_60k_truncation_check",
            DialectRuleId::GhgrpDuplicateMethodRowsE609 => "ghgrp_duplicate_method_rows_e609",
        }
    }
}

// ============================================================================
// Minimal RFC 4180 CSV / TSV line parser (no external crate needed)
// ============================================================================

/// Parse one RFC 4180 CSV/TSV table with configurable delimiter (`b','` or `b'\t'`).
pub fn parse_delimited(text: &str, delim: char) -> IngestResult<Vec<Vec<String>>> {
    parse_fields(text, delim, Layout::General)
}

/// State holdout exports use ordinary CSV quoting. A number such as
/// `"12"34` must never be joined into a different numeric value.
pub(crate) fn parse_holdout_csv(text: &str) -> IngestResult<Vec<Vec<String>>> {
    parse_fields(text, ',', Layout::Holdout)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    General,
    Holdout,
    Swis,
    JoinedZip(usize),
}

fn swis_error(reason: &str) -> IngestError {
    IngestRefusal::new(codes::REF_QUARANTINED, format!("SWIS {reason}")).into()
}

fn parse_fields(text: &str, delim: char, layout: Layout) -> IngestResult<Vec<Vec<String>>> {
    let quote_error = |reason: &str| {
        if layout == Layout::Holdout {
            IngestError::from(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("holdout CSV {reason}"),
            ))
        } else {
            swis_error(reason)
        }
    };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    // Only the merged header permits a dot between quoted
                    // fields. Periods and doubled quotes inside a field are data.
                    if layout == Layout::JoinedZip(row.len()) {
                        if chars.next() != Some('.') || chars.peek() != Some(&'"') {
                            return Err(swis_error(
                                "expected a quoted ZIP/reporting agency boundary",
                            ));
                        }
                        row.push(std::mem::take(&mut field));
                    } else if layout != Layout::General
                        && let Some(&next) = chars.peek()
                        && next != delim
                        && !matches!(next, '\r' | '\n')
                    {
                        return Err(quote_error("unexpected character after a closing quote"));
                    }
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == '"' && layout != Layout::General {
            return Err(quote_error("quote in an unquoted field"));
        } else if c == delim {
            if layout == Layout::JoinedZip(row.len()) {
                return Err(swis_error("unquoted ZIP/reporting agency boundary"));
            }
            row.push(std::mem::take(&mut field));
        } else if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            if !(row.len() == 1 && row[0].is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            if !(row.len() == 1 && row[0].is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            field.push(c);
        }
    }
    if in_quotes {
        return Err(
            IngestRefusal::new(codes::REF_QUARANTINED, "unterminated quoted CSV field").into(),
        );
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if !(row.len() == 1 && row[0].is_empty()) {
            rows.push(row);
        }
    }
    Ok(rows)
}

// ============================================================================
// 1. SWIS UTF-16LE with no BOM + shifted header after "ZIP Code"
// ============================================================================

/// Parsed SWIS row with corrected column alignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwisTable {
    pub headers: Vec<String>,
    pub rows: Vec<BTreeMap<String, String>>,
    pub header_shift_repaired: bool,
}

/// Strict UTF-8 parser with NO SWIS dialect: fails on UTF-16LE bytes (embedded NULs) or column count mismatch.
pub fn strict_parse_swis(bytes: &[u8]) -> IngestResult<SwisTable> {
    if bytes.contains(&0) {
        return Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            "strict UTF-8 parser rejected NUL bytes in SWIS export (requires UTF-16LE dialect)",
        )
        .into());
    }
    let text = std::str::from_utf8(bytes).map_err(|e| {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("strict UTF-8 parser rejected SWIS bytes: {e}"),
        )
    })?;
    let table = parse_fields(text, ',', Layout::Swis)?;
    if table.len() < 2 {
        return Err(IngestRefusal::new(codes::REF_QUARANTINED, "SWIS table has < 2 rows").into());
    }
    let headers = table[0].clone();
    let mut rows = Vec::with_capacity(table.len() - 1);
    for (idx, r) in table.iter().skip(1).enumerate() {
        if r.len() != headers.len() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "strict SWIS parser row {} has {} columns vs {} headers (shifted after ZIP Code)",
                    idx + 1,
                    r.len(),
                    headers.len()
                ),
            )
            .into());
        }
        let mut map = BTreeMap::new();
        for (h, v) in headers.iter().zip(r.iter()) {
            map.insert(h.clone(), v.clone());
        }
        rows.push(map);
    }
    Ok(SwisTable {
        headers,
        rows,
        header_shift_repaired: false,
    })
}

/// Decode UTF-16LE bytes with or without a BOM (`0xFF 0xFE`).
pub fn decode_utf16le_no_bom(bytes: &[u8]) -> IngestResult<String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("UTF-16LE input has odd byte length {}", bytes.len()),
        )
        .into());
    }
    let slice = if bytes.starts_with(&[0xFF, 0xFE]) {
        &bytes[2..]
    } else {
        bytes
    };
    let units: Vec<u16> = slice
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16(&units).map_err(|e| {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("invalid UTF-16LE surrogate sequence: {e}"),
        )
        .into()
    })
}

/// Apply ADR-DATA-03 Rule 1. The activity export joins ZIP and reporting
/// agency with a period in both the header and every record. An older
/// layout has a separate unlabelled field immediately after ZIP.
pub fn parse_swis_with_dialect(bytes: &[u8]) -> IngestResult<SwisTable> {
    let text = if bytes.contains(&0) || bytes.starts_with(&[0xFF, 0xFE]) {
        decode_utf16le_no_bom(bytes)?
    } else {
        std::str::from_utf8(bytes)
            .map_err(|e| {
                IngestRefusal::new(codes::REF_QUARANTINED, format!("invalid SWIS text: {e}"))
            })?
            .to_string()
    };

    let (heading, data) = text
        .split_once(['\r', '\n'])
        .ok_or_else(|| swis_error("expected a header and data rows"))?;
    let mut headers = parse_fields(heading, ',', Layout::Swis)?
        .pop()
        .ok_or_else(|| swis_error("missing header"))?;
    let layout = if let Some(index) = headers
        .iter()
        .position(|h| h == "ZIP Code.Reporting Agency Legal Name")
    {
        headers[index] = "ZIP Code".to_owned();
        headers.insert(index + 1, "Reporting Agency Legal Name".to_owned());
        Layout::JoinedZip(index)
    } else {
        Layout::Swis
    };
    let data = parse_fields(data, ',', layout)?;
    if data.is_empty() {
        return Err(swis_error("missing data rows"));
    }

    let mut header_shift_repaired = layout != Layout::Swis;
    if !header_shift_repaired
        && data[0].len() == headers.len() + 1
        && let Some(zip_idx) = headers
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case("ZIP Code"))
    {
        headers.insert(zip_idx + 1, "ZIP Code (unlabelled shift)".to_string());
        header_shift_repaired = true;
    }

    // A repeated key would let BTreeMap silently replace the earlier
    // value. The export's final comma is allowed only with an empty cell.
    let mut names = std::collections::BTreeSet::new();
    for (index, h) in headers.iter().enumerate() {
        let name = h.trim().to_ascii_lowercase();
        if name.starts_with("zip code.")
            || name.contains('\0')
            || (name.is_empty() && (index + 1 != headers.len() || !h.is_empty()))
            || !names.insert(name)
        {
            return Err(swis_error("missing, repeated or unrecognized header"));
        }
    }
    let trailing = headers.last().is_some_and(String::is_empty);
    let mut rows = Vec::with_capacity(data.len());
    for (idx, r) in data.into_iter().enumerate() {
        if r.len() != headers.len() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "SWIS row {} still has {} columns vs {} headers after dialect check",
                    idx + 1,
                    r.len(),
                    headers.len()
                ),
            )
            .into());
        }
        if trailing && r.last().is_some_and(|v| !v.is_empty()) {
            return Err(swis_error("data in an unnamed trailing field"));
        }
        rows.push(headers.iter().cloned().zip(r).collect());
    }

    Ok(SwisTable {
        headers,
        rows,
        header_shift_repaired,
    })
}

/// Helper to encode UTF-8 text as UTF-16LE with NO BOM (useful for fixtures and tests).
pub fn encode_utf16le_no_bom(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

// ============================================================================
// 2. NPRI cp1252
// ============================================================================

/// Windows-1252 mapping for `0x80..=0x9F` (bytes `0xA0..=0xFF` map directly to Unicode U+00A0..U+00FF).
const CP1252_80_9F: [char; 32] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}',
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
];

/// Strict UTF-8 decoder with NO NPRI dialect: fails on cp1252 bytes (`0x80..=0xFF` such as `Montréal` `0xE9`).
pub fn strict_decode_npri_utf8(bytes: &[u8]) -> IngestResult<String> {
    std::str::from_utf8(bytes).map(str::to_string).map_err(|e| {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("strict UTF-8 parser rejected NPRI bytes (requires cp1252 dialect): {e}"),
        )
        .into()
    })
}

/// Apply ADR-DATA-03 Rule 2: decode Windows-1252 (`cp1252`) bytes into UTF-8 cleanly.
pub fn decode_npri_cp1252(bytes: &[u8]) -> IngestResult<String> {
    let mut out = String::with_capacity(bytes.len());
    for (idx, &b) in bytes.iter().enumerate() {
        let ch = if b < 0x80 {
            b as char
        } else if b <= 0x9F {
            let mapped = CP1252_80_9F[(b - 0x80) as usize];
            if mapped == '\u{FFFD}' {
                return Err(IngestRefusal::new(
                    codes::REF_QUARANTINED,
                    format!("undefined cp1252 byte 0x{b:02X} at offset {idx}"),
                )
                .into());
            }
            mapped
        } else {
            char::from(b)
        };
        out.push(ch);
    }
    Ok(out)
}

// ============================================================================
// 3. BC AMS positive longitudes and Excel 1900 serial dates
// ============================================================================

/// Normalized BC AMS record after ADR-DATA-03 Rule 3.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BcAmsRecord {
    pub auth_number: String,
    pub lat: f64,
    pub lon: f64,
    pub lon_sign_flipped: bool,
    pub effective_date: String,
    pub date_from_excel_serial: bool,
}

/// Strict parser with NO BC AMS dialect: rejects positive BC longitude (`REF-903`) and non-ISO Excel serial date.
pub fn strict_parse_bc_ams(
    auth_number: &str,
    lat: f64,
    lon: f64,
    raw_date: &str,
) -> IngestResult<BcAmsRecord> {
    if !(-140.0..=-113.0).contains(&lon) || !(48.0..=61.0).contains(&lat) {
        return Err(IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("BC AMS coordinate ({lat}, {lon}) outside British Columbia bounds (positive longitude defect)"),
        )
        .into());
    }
    let parsed = Date::parse(raw_date.trim()).map_err(|e| {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("strict BC AMS parser rejected non-ISO date {raw_date:?}: {e}"),
        )
    })?;
    Ok(BcAmsRecord {
        auth_number: auth_number.to_string(),
        lat,
        lon,
        lon_sign_flipped: false,
        effective_date: parsed.to_string(),
        date_from_excel_serial: false,
    })
}

/// Convert an Excel 1900-system serial date integer (accounting for Lotus 1-2-3's phantom 1900-02-29 bug:
/// serial `1` = `1900-01-01`, serial `61` = `1900-03-01`, so for serial `>= 61`, Unix days = `serial - 25569`).
pub fn excel_1900_serial_to_date(serial: i64) -> IngestResult<Date> {
    if !(1..=100_000).contains(&serial) || serial == 60 {
        return Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("invalid Excel 1900 serial date {serial}"),
        )
        .into());
    }
    // 1970-01-01 is Excel serial 25569 (counting the phantom 1900-02-29 at serial 60).
    // For serials 1..=59 (1900-01-01..=1900-02-28), subtract 25568 instead.
    let days_since_unix_epoch = if serial >= 61 {
        serial - 25_569
    } else {
        serial - 25_568
    };
    let (y, m, d) = civil_from_days(days_since_unix_epoch);
    Date::new(y, m, d).map_err(|e| IngestError::Usage(format!("excel date overflow: {e}")))
}

/// Apply ADR-DATA-03 Rule 3: flip positive BC longitude into western hemisphere and decode Excel 1900 serial dates.
pub fn parse_bc_ams_with_dialect(
    auth_number: &str,
    lat: f64,
    lon: f64,
    raw_date: &str,
) -> IngestResult<BcAmsRecord> {
    let (fixed_lon, lon_sign_flipped) = if (113.0..=140.0).contains(&lon) {
        (-lon, true)
    } else {
        (lon, false)
    };
    if !(-140.0..=-113.0).contains(&fixed_lon) || !(48.0..=61.0).contains(&lat) {
        return Err(IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("BC AMS coordinate ({lat}, {fixed_lon}) outside British Columbia bounds even after sign rule"),
        )
        .into());
    }

    let trimmed = raw_date.trim();
    let (date, from_excel) = if let Ok(d) = Date::parse(trimmed) {
        (d, false)
    } else if let Ok(serial) = trimmed.parse::<i64>() {
        (excel_1900_serial_to_date(serial)?, true)
    } else if let Ok(serial_f) = trimmed.parse::<f64>()
        && serial_f.is_finite()
        && (1.0..=100_000.0).contains(&serial_f)
    {
        (excel_1900_serial_to_date(serial_f.floor() as i64)?, true)
    } else {
        return Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("unparseable BC AMS date {raw_date:?}"),
        )
        .into());
    };

    Ok(BcAmsRecord {
        auth_number: auth_number.to_string(),
        lat,
        lon: fixed_lon,
        lon_sign_flipped,
        effective_date: date.to_string(),
        date_from_excel_serial: from_excel,
    })
}

// ============================================================================
// 4. GA (90, 0) placeholders and duplicate capacity rows
// ============================================================================

/// Raw Georgia EPD landfill capacity row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaRawRow {
    pub permit_id: String,
    pub report_year: u16,
    pub lat: f64,
    pub lon: f64,
    pub remaining_cy: i64,
}

/// Coordinate status distinguishing valid WGS84 coordinates from known state placeholder sentinels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoordStatus {
    Valid { lat: f64, lon: f64 },
    PlaceholderMissing { raw_lat: f64, raw_lon: f64 },
}

/// Deduplicated GA capacity record with explicit contradiction tracking.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaNormalizedRow {
    pub permit_id: String,
    pub report_year: u16,
    pub coord: CoordStatus,
    pub remaining_cy: i64,
    pub identical_duplicates_collapsed: u32,
    pub conflicting_values: Vec<i64>,
}

/// Strict parser with NO GA dialect: fails on `(90, 0)` placeholder (`REF-903`) and on any duplicate `(permit_id, year)`.
pub fn strict_parse_ga_rows(rows: &[GaRawRow]) -> IngestResult<Vec<GaNormalizedRow>> {
    let mut seen = BTreeMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if !(30.0..=35.5).contains(&r.lat) || !(-86.0..=-80.5).contains(&r.lon) {
            return Err(IngestRefusal::new(
                codes::REF_COORD_DEFECT,
                format!(
                    "strict GA parser rejected coordinate ({}, {}) outside Georgia bounds",
                    r.lat, r.lon
                ),
            )
            .into());
        }
        let key = (r.permit_id.clone(), r.report_year);
        if seen.insert(key.clone(), r.remaining_cy).is_some() {
            return Err(IngestRefusal::new(
                codes::REF_SEMANTIC_DRIFT,
                format!("strict GA parser rejected duplicate capacity row for {key:?}"),
            )
            .with_arg("<src>", "ga.epd_capacity")
            .into());
        }
        out.push(GaNormalizedRow {
            permit_id: r.permit_id.clone(),
            report_year: r.report_year,
            coord: CoordStatus::Valid {
                lat: r.lat,
                lon: r.lon,
            },
            remaining_cy: r.remaining_cy,
            identical_duplicates_collapsed: 0,
            conflicting_values: Vec::new(),
        });
    }
    Ok(out)
}

/// Apply ADR-DATA-03 Rule 4: classify `(90, 0)` (or `(0, 0)`) as `PlaceholderMissing` instead of North Pole, collapse
/// exact duplicate `(permit_id, report_year)` rows, and surface differing duplicate values as explicit contradictions
/// (never silent sum or drop).
pub fn parse_ga_with_dialect(rows: &[GaRawRow]) -> IngestResult<Vec<GaNormalizedRow>> {
    let mut by_key: BTreeMap<(String, u16), GaNormalizedRow> = BTreeMap::new();
    for r in rows {
        let is_placeholder = ((r.lat - 90.0).abs() < 1e-6 && r.lon.abs() < 1e-6)
            || (r.lat.abs() < 1e-6 && r.lon.abs() < 1e-6);
        let coord = if is_placeholder {
            CoordStatus::PlaceholderMissing {
                raw_lat: r.lat,
                raw_lon: r.lon,
            }
        } else if (30.0..=35.5).contains(&r.lat) && (-86.0..=-80.5).contains(&r.lon) {
            CoordStatus::Valid {
                lat: r.lat,
                lon: r.lon,
            }
        } else {
            return Err(IngestRefusal::new(
                codes::REF_COORD_DEFECT,
                format!(
                    "GA row {} has out-of-state non-placeholder coordinate ({}, {})",
                    r.permit_id, r.lat, r.lon
                ),
            )
            .into());
        };

        let key = (r.permit_id.clone(), r.report_year);
        if let Some(existing) = by_key.get_mut(&key) {
            if existing.remaining_cy == r.remaining_cy {
                existing.identical_duplicates_collapsed += 1;
            } else if !existing.conflicting_values.contains(&r.remaining_cy) {
                existing.conflicting_values.push(r.remaining_cy);
            }
            if matches!(existing.coord, CoordStatus::PlaceholderMissing { .. })
                && matches!(coord, CoordStatus::Valid { .. })
            {
                existing.coord = coord;
            }
        } else {
            by_key.insert(
                key,
                GaNormalizedRow {
                    permit_id: r.permit_id.clone(),
                    report_year: r.report_year,
                    coord,
                    remaining_cy: r.remaining_cy,
                    identical_duplicates_collapsed: 0,
                    conflicting_values: Vec::new(),
                },
            );
        }
    }
    Ok(by_key.into_values().collect())
}

// ============================================================================
// 5. TX 2-dp coordinates
// ============================================================================

/// Precision-tagged Texas coordinate (ADR-DATA-03 Rule 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TxCoordinate {
    pub lat: f64,
    pub lon: f64,
    pub lat_decimal_places: u8,
    pub lon_decimal_places: u8,
    pub quantized_two_dp: bool,
    /// Conservative horizontal radius uncertainty in meters (`>= 750 m` for 2-dp quantization at ~30°N).
    pub horizontal_uncertainty_m: u32,
}

/// Strict sub-100m point matcher with NO TX 2-dp dialect: rejects 2-dp quantized coordinates (`REF-903`).
pub fn strict_parse_tx_coord(lat_str: &str, lon_str: &str) -> IngestResult<TxCoordinate> {
    let lat_dp = decimal_places(lat_str)?;
    let lon_dp = decimal_places(lon_str)?;
    let lat: f64 = lat_str.trim().parse().map_err(|_| {
        IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("invalid TX lat {lat_str:?}"),
        )
    })?;
    let lon: f64 = lon_str.trim().parse().map_err(|_| {
        IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("invalid TX lon {lon_str:?}"),
        )
    })?;
    if !lat.is_finite()
        || !lon.is_finite()
        || !(25.5..=36.8).contains(&lat)
        || !(-107.0..=-93.3).contains(&lon)
    {
        return Err(IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("TX coordinate ({lat}, {lon}) outside Texas bounds"),
        )
        .into());
    }
    if lat_dp <= 2 || lon_dp <= 2 {
        return Err(IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!(
                "strict high-precision matcher rejected 2-dp TX coordinate ({lat_str}, {lon_str}) without quantization dialect"
            ),
        )
        .into());
    }
    Ok(TxCoordinate {
        lat,
        lon,
        lat_decimal_places: lat_dp,
        lon_decimal_places: lon_dp,
        quantized_two_dp: false,
        horizontal_uncertainty_m: 15,
    })
}

/// Apply ADR-DATA-03 Rule 5: admit TX 2-dp coordinates with explicit `horizontal_uncertainty_m = 750` (preventing
/// false-precision sub-100m joins while preserving valid TX facilities).
pub fn parse_tx_coord_with_dialect(lat_str: &str, lon_str: &str) -> IngestResult<TxCoordinate> {
    let lat_dp = decimal_places(lat_str)?;
    let lon_dp = decimal_places(lon_str)?;
    let lat: f64 = lat_str.trim().parse().map_err(|_| {
        IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("invalid TX lat {lat_str:?}"),
        )
    })?;
    let lon: f64 = lon_str.trim().parse().map_err(|_| {
        IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("invalid TX lon {lon_str:?}"),
        )
    })?;
    if !lat.is_finite()
        || !lon.is_finite()
        || !(25.5..=36.8).contains(&lat)
        || !(-107.0..=-93.3).contains(&lon)
    {
        return Err(IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!("TX coordinate ({lat}, {lon}) outside Texas bounds"),
        )
        .into());
    }
    let quantized_two_dp = lat_dp <= 2 || lon_dp <= 2;
    let uncertainty = if lat_dp <= 1 || lon_dp <= 1 {
        7_500
    } else if quantized_two_dp {
        // At 30°N: 0.005° lat = 555 m, 0.005° lon = 481 m -> diagonal ~735 m; bound conservatively at 750 m.
        750
    } else if lat_dp == 3 || lon_dp == 3 {
        75
    } else {
        15
    };
    Ok(TxCoordinate {
        lat,
        lon,
        lat_decimal_places: lat_dp,
        lon_decimal_places: lon_dp,
        quantized_two_dp,
        horizontal_uncertainty_m: uncertainty,
    })
}

fn decimal_places(s: &str) -> IngestResult<u8> {
    let t = s.trim();
    let body = t
        .strip_prefix('-')
        .or_else(|| t.strip_prefix('+'))
        .unwrap_or(t);
    match body.split_once('.') {
        Some((int_part, frac)) => {
            if int_part.is_empty()
                || frac.is_empty()
                || !int_part.bytes().all(|b| b.is_ascii_digit())
                || !frac.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(IngestRefusal::new(
                    codes::REF_COORD_DEFECT,
                    format!("non-decimal TX coordinate {s:?}"),
                )
                .into());
            }
            Ok(frac.len().min(u8::MAX as usize) as u8)
        }
        None => {
            if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
                return Err(IngestRefusal::new(
                    codes::REF_COORD_DEFECT,
                    format!("non-decimal TX coordinate {s:?}"),
                )
                .into());
            }
            Ok(0)
        }
    }
}

// ============================================================================
// 6. NY mixed CRS (WGS84 mixed with UTM 18N EPSG:26918)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NySourceCrs {
    Wgs84DecimalDegrees,
    Utm18nEpsg26918,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NyCoordinate {
    pub lat: f64,
    pub lon: f64,
    pub detected_crs: NySourceCrs,
}

/// Strict WGS84-only parser with NO NY mixed-CRS dialect: fails on projected UTM Easting/Northing rows (`REF-903`).
pub fn strict_parse_ny_coord(x_or_lat: f64, y_or_lon: f64) -> IngestResult<NyCoordinate> {
    if !(40.4..=45.1).contains(&x_or_lat) || !(-79.9..=-71.7).contains(&y_or_lon) {
        return Err(IngestRefusal::new(
            codes::REF_COORD_DEFECT,
            format!(
                "strict WGS84 parser rejected projected NY coordinates ({x_or_lat}, {y_or_lon}) (mixed CRS)"
            ),
        )
        .into());
    }
    Ok(NyCoordinate {
        lat: x_or_lat,
        lon: y_or_lon,
        detected_crs: NySourceCrs::Wgs84DecimalDegrees,
    })
}

/// Apply ADR-DATA-03 Rule 6: detect WGS84 decimal degrees vs NAD83/WGS84 UTM Zone 18N (`EPSG:26918`, Easting
/// `100_000..=800_000 m`, Northing `4_450_000..=5_050_000 m`) within the same NY export and project UTM 18N rows
/// accurately into WGS84 `(lat, lon)`.
pub fn parse_ny_coord_with_dialect(a: f64, b: f64) -> IngestResult<NyCoordinate> {
    if (40.4..=45.1).contains(&a) && (-79.9..=-71.7).contains(&b) {
        return Ok(NyCoordinate {
            lat: a,
            lon: b,
            detected_crs: NySourceCrs::Wgs84DecimalDegrees,
        });
    }
    // Projected UTM Zone 18N (Easting, Northing in meters).
    if (100_000.0..=800_000.0).contains(&a) && (4_450_000.0..=5_050_000.0).contains(&b) {
        let (lat, lon) = utm18n_to_wgs84(a, b);
        if (40.4..=45.1).contains(&lat) && (-79.9..=-71.7).contains(&lon) {
            return Ok(NyCoordinate {
                lat,
                lon,
                detected_crs: NySourceCrs::Utm18nEpsg26918,
            });
        }
    }
    Err(IngestRefusal::new(
        codes::REF_COORD_DEFECT,
        format!(
            "NY coordinate ({a}, {b}) matches neither WGS84 nor UTM 18N within New York bounds"
        ),
    )
    .into())
}

/// Standard USGS Bulletin 1532 inverse Transverse Mercator for WGS84/NAD83 UTM Zone 18N (central meridian `-75°`).
fn utm18n_to_wgs84(easting: f64, northing: f64) -> (f64, f64) {
    let a: f64 = 6_378_137.0;
    let f: f64 = 1.0 / 298.257_223_563;
    let e2: f64 = f * (2.0 - f);
    let e_prime2: f64 = e2 / (1.0 - e2);
    let k0: f64 = 0.9996;
    let lon0: f64 = -75.0_f64.to_radians();

    let x = easting - 500_000.0;
    let y = northing;

    let m = y / k0;
    let e1 = (1.0 - (1.0 - e2).sqrt()) / (1.0 + (1.0 - e2).sqrt());
    let mu = m / (a * (1.0 - e2 / 4.0 - 3.0 * e2 * e2 / 64.0 - 5.0 * e2 * e2 * e2 / 256.0));

    let phi1 = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1 * e1 / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + (151.0 * e1.powi(3) / 96.0) * (6.0 * mu).sin()
        + (1097.0 * e1.powi(4) / 512.0) * (8.0 * mu).sin();

    let sin_p = phi1.sin();
    let cos_p = phi1.cos();
    let tan_p = phi1.tan();

    let n1 = a / (1.0 - e2 * sin_p * sin_p).sqrt();
    let t1 = tan_p * tan_p;
    let c1 = e_prime2 * cos_p * cos_p;
    let r1 = a * (1.0 - e2) / (1.0 - e2 * sin_p * sin_p).powf(1.5);
    let d = x / (n1 * k0);

    let lat = phi1
        - (n1 * tan_p / r1)
            * (d * d / 2.0
                - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * e_prime2) * d.powi(4) / 24.0
                + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1
                    - 252.0 * e_prime2
                    - 3.0 * c1 * c1)
                    * d.powi(6)
                    / 720.0);

    let lon = lon0
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 3.0 * c1 * c1 + 8.0 * e_prime2 + 24.0 * t1 * t1)
                * d.powi(5)
                / 120.0)
            / cos_p;

    (lat.to_degrees(), lon.to_degrees())
}

// ============================================================================
// 7. Closure years up to 3660 / 4158 / 4820
// ============================================================================

/// Parsed landfill closure year distinguishing calendar dates from extrapolation sentinels (ADR-DATA-03 Rule 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClosureYear {
    PlausibleCalendarYear {
        year: u16,
    },
    /// Years > 2200 (real state/LMOP files carry 3660, 4158, 4820 from tiny-denominator life extrapolation).
    /// Preserved explicitly so NPV/airspace models NEVER treat year 4820 as a 2,794-year life!
    ExtrapolatedSentinel {
        raw_year: u16,
    },
}

/// Strict calendar-year parser with NO closure-year dialect: rejects `year > 2200` (e.g. `3660`, `4158`, `4820`).
pub fn strict_parse_closure_year(raw: &str) -> IngestResult<u16> {
    let year: u16 = raw.trim().parse().map_err(|_| {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("unparseable closure year {raw:?}"),
        )
    })?;
    if !(1900..=2200).contains(&year) {
        return Err(IngestRefusal::new(
            codes::REF_SEMANTIC_DRIFT,
            format!(
                "strict closure-year parser rejected implausible year {year} (requires extrapolation-sentinel dialect)"
            ),
        )
        .with_arg("<src>", "state.closure_years")
        .into());
    }
    Ok(year)
}

/// Apply ADR-DATA-03 Rule 7: classify years in `2201..=9999` (such as `3660`, `4158`, `4820`) as
/// `ClosureYear::ExtrapolatedSentinel` instead of crashing or feeding absurd horizon years into valuation.
pub fn parse_closure_year_with_dialect(raw: &str) -> IngestResult<ClosureYear> {
    let year: u16 = raw.trim().parse().map_err(|_| {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("unparseable closure year {raw:?}"),
        )
    })?;
    if (1900..=2200).contains(&year) {
        Ok(ClosureYear::PlausibleCalendarYear { year })
    } else if (2201..=9999).contains(&year) {
        Ok(ClosureYear::ExtrapolatedSentinel { raw_year: year })
    } else {
        Err(IngestRefusal::new(
            codes::REF_SEMANTIC_DRIFT,
            format!("out-of-domain closure year {year}"),
        )
        .with_arg("<src>", "state.closure_years")
        .into())
    }
}

// ============================================================================
// 8. IN 60,000-row exports (truncation check)
// ============================================================================

pub const INDIANA_EXPORT_ROW_CAP: u64 = 60_000;

/// Strict reader with NO Indiana truncation dialect: falsely treats an exact 60,000-row export as `Admitted`.
pub fn strict_check_indiana_row_count(row_count: u64) -> FetchStatus {
    if row_count == 0 {
        FetchStatus::IncompleteExport
    } else {
        FetchStatus::Admitted
    }
}

/// Apply ADR-DATA-03 Rule 8: detect Indiana's silent 60,000-row portal cap and return `FetchStatus::IncompleteExport`
/// (raising `FWASTE-REF-256` if read as complete/absent).
pub fn check_indiana_truncation_with_dialect(row_count: u64) -> IngestResult<FetchStatus> {
    if row_count == 0 || row_count == INDIANA_EXPORT_ROW_CAP {
        return Err(IngestRefusal::new(
            codes::REF_FETCH_NOT_ABSENCE,
            format!(
                "Indiana export returned {row_count} rows (exact portal truncation cap {INDIANA_EXPORT_ROW_CAP}); \
                 marked IncompleteExport, never treated as complete or absent (INV-TWIN-8)"
            ),
        )
        .with_arg("<src>", "in.idem_export")
        .into());
    }
    Ok(FetchStatus::Admitted)
}

// ============================================================================
// 9. GHGRP duplicate method rows (E609)
// ============================================================================

/// One raw row from EPA GHGRP `hh_ann_waste_disposal_qty` or `hh_hist_yr_waste_qty` (E609).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GhgrpWasteMethodRow {
    pub facility_id: String,
    pub reporting_year: u16,
    /// e.g. `"HH-1"`, `"HH-2"`, `"HH-4"`, `"Historic"`.
    pub method: String,
    /// Metric tons disposed (exact integer tonnes).
    pub waste_disposed_t: i64,
}

/// Deduplicated `(facility_id, reporting_year)` GHGRP disposal total with full method provenance (E609).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GhgrpDeduplicatedYear {
    pub facility_id: String,
    pub reporting_year: u16,
    pub chosen_method: String,
    pub waste_disposed_t: i64,
    pub duplicate_method_rows: Vec<(String, i64)>,
    pub methods_disagreed: bool,
}

/// Naive GHGRP aggregator with NO E609 dialect: blindly sums every row per `(facility_id, reporting_year)`,
/// double-counting facilities that appear under multiple calculation methods!
pub fn strict_naive_ghgrp_sum(rows: &[GhgrpWasteMethodRow]) -> BTreeMap<(String, u16), i64> {
    let mut totals: BTreeMap<(String, u16), i64> = BTreeMap::new();
    for r in rows {
        let entry = totals
            .entry((r.facility_id.clone(), r.reporting_year))
            .or_insert(0);
        *entry = entry.saturating_add(r.waste_disposed_t);
    }
    totals
}

/// Apply ADR-DATA-03 Rule 9 (E609): collapse duplicate `(facility_id, reporting_year)` rows across GHGRP methods
/// without double-counting, selecting the deterministic canonical method order (`HH-1` scales > `HH-2` > `HH-4` >
/// lexicographic, with deterministic quantity tie-break) and recording every alternate method row + whether the
/// methods disagreed.
pub fn deduplicate_ghgrp_method_rows_e609(
    rows: &[GhgrpWasteMethodRow],
) -> Vec<GhgrpDeduplicatedYear> {
    let mut grouped: BTreeMap<(String, u16), Vec<&GhgrpWasteMethodRow>> = BTreeMap::new();
    for r in rows {
        grouped
            .entry((r.facility_id.clone(), r.reporting_year))
            .or_default()
            .push(r);
    }

    let mut out = Vec::with_capacity(grouped.len());
    for ((facility_id, reporting_year), mut group) in grouped {
        group.sort_by(|a, b| {
            method_rank(&a.method)
                .cmp(&method_rank(&b.method))
                .then_with(|| a.method.cmp(&b.method))
                .then_with(|| a.waste_disposed_t.cmp(&b.waste_disposed_t))
        });
        let primary = group[0];
        let mut duplicates = Vec::new();
        let mut methods_disagreed = false;
        for other in group.iter().skip(1) {
            if other.waste_disposed_t != primary.waste_disposed_t {
                methods_disagreed = true;
            }
            duplicates.push((other.method.clone(), other.waste_disposed_t));
        }
        out.push(GhgrpDeduplicatedYear {
            facility_id,
            reporting_year,
            chosen_method: primary.method.clone(),
            waste_disposed_t: primary.waste_disposed_t,
            duplicate_method_rows: duplicates,
            methods_disagreed,
        });
    }
    out
}

fn method_rank(method: &str) -> u8 {
    match method.trim() {
        "HH-1" => 0,
        "HH-2" => 1,
        "HH-3" => 2,
        "HH-4" => 3,
        _ => 10,
    }
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01 -> `(year, month, day)`).
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u8, d as u8)
}
