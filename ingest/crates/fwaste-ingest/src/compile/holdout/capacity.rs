//! Michigan EGLE Table 4 is a volume survey. Its two year columns are
//! independent observations. Only the EGLE column is defined by A / B.

use super::grouped_number;
use crate::dialects::parse_holdout_csv;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_wire::canonical::to_canonical_bytes;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use unicode_normalization::is_nfc;

const COLUMNS: [&str; 5] = [
    "facility_name",
    "remaining_capacity_cy",
    "capacity_used_cy",
    "facility_years",
    "egle_years",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MiCapacityRow {
    /// A label local to this report, not a crosswalk to a permit or a site.
    pub facility_name: String,
    pub remaining_capacity_cy: u64,
    pub capacity_used_cy: u64,
    pub facility_years: u64,
    pub egle_years: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MiCapacityTable {
    pub records: Vec<MiCapacityRow>,
    pub total_remaining_cy: u64,
    pub total_used_cy: u64,
    pub differing_projections: usize,
    pub input_sha256: String,
    /// Hash of sorted [name, remaining, used, facility years, EGLE years]
    /// tuples. Does not commit to the raw CSV framing or order.
    pub rows_sha256: String,
}

fn schema(reason: &str) -> IngestError {
    IngestRefusal::new(codes::REF_QUARANTINED, format!("MI EGLE Table 4: {reason}")).into()
}

fn drift(reason: &str) -> IngestError {
    IngestRefusal::new(
        codes::REF_SEMANTIC_DRIFT,
        format!("MI EGLE Table 4: {reason}"),
    )
    .with_arg("<src>", "mi.rswl")
    .into()
}

fn count(cell: &str, column: &str) -> IngestResult<u64> {
    let value = grouped_number(cell.trim(), "MI EGLE Table 4", column)?;
    if value.scale() != 0 {
        return Err(schema("expected whole cubic yards and years"));
    }
    u64::try_from(value.mantissa()).map_err(|_| schema("count outside the table range"))
}

/// Read one complete noncaptive-facility table in the documented CSV
/// transcription. Retain the source's totals as independent controls.
pub fn parse_mi_capacity_table(text: &str) -> IngestResult<MiCapacityTable> {
    let rows = parse_holdout_csv(text)?;
    if rows.len() < 3 || rows[0] != COLUMNS || rows.iter().any(|r| r.len() != COLUMNS.len()) {
        return Err(schema(
            "expected five named columns, facility rows and a final TOTAL",
        ));
    }
    let (control, data) = rows[1..].split_last().expect("checked nonempty table");
    if control[0] != "TOTAL" || !control[3].is_empty() || !control[4].is_empty() {
        return Err(schema(
            "TOTAL must end the table with both year columns blank",
        ));
    }
    let mut by_name = BTreeMap::new();
    let (mut remaining, mut used) = (0u64, 0u64);
    for (i, row) in data.iter().enumerate() {
        let name = row[0].as_str();
        if name.trim().is_empty()
            || name.trim() != name
            || name.eq_ignore_ascii_case("TOTAL")
            || !is_nfc(name)
            || name.chars().any(char::is_control)
        {
            return Err(schema("expected an unambiguous facility label"));
        }
        let a = count(&row[1], COLUMNS[1])?;
        let b = count(&row[2], COLUMNS[2])?;
        let c = count(&row[3], COLUMNS[3])?;
        let d = count(&row[4], COLUMNS[4])?;
        // |A/B - D| <= 1/2. Check with widened integers, without
        // converting the printed 0 years to a missing observation.
        if b == 0 || (u128::from(d) * u128::from(b)).abs_diff(u128::from(a)) > u128::from(b) / 2 {
            return Err(drift(&format!(
                "cannot reproduce the EGLE years at facility row {}",
                i + 1
            )));
        }
        let cell = MiCapacityRow {
            facility_name: name.to_owned(),
            remaining_capacity_cy: a,
            capacity_used_cy: b,
            facility_years: c,
            egle_years: d,
        };
        if by_name.insert(name, cell).is_some() {
            return Err(drift("repeated facility label"));
        }
        remaining = remaining
            .checked_add(a)
            .ok_or_else(|| drift("remaining capacity overflow"))?;
        used = used
            .checked_add(b)
            .ok_or_else(|| drift("capacity used overflow"))?;
    }
    if remaining != count(&control[1], COLUMNS[1])? || used != count(&control[2], COLUMNS[2])? {
        return Err(drift("facility sums disagree with the printed totals"));
    }
    let records: Vec<_> = by_name.into_values().collect();
    let cells: Vec<_> = records
        .iter()
        .map(|r| {
            (
                &r.facility_name,
                r.remaining_capacity_cy,
                r.capacity_used_cy,
                r.facility_years,
                r.egle_years,
            )
        })
        .collect();
    let normalized =
        to_canonical_bytes(&cells).map_err(|_| schema("unrepresentable table cells"))?;
    Ok(MiCapacityTable {
        total_remaining_cy: remaining,
        total_used_cy: used,
        differing_projections: records
            .iter()
            .filter(|r| r.facility_years != r.egle_years)
            .count(),
        input_sha256: format!("{:x}", Sha256::digest(text.as_bytes())),
        rows_sha256: format!("{:x}", Sha256::digest(normalized)),
        records,
    })
}
