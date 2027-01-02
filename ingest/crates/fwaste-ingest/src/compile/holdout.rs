//! Michigan and North Carolina holdout inputs (BD-140a).
//!
//! Keep unit-labelled Michigan volume extracts separate from the state's
//! disposal totals in tons. The volume dialect accepts FY prefixes, grouped
//! counts, cubic-yard suffixes and missing closure years. Its unconfirmed
//! basis cannot establish a conversion to mass. A North Carolina gate fee
//! is a dated posted schedule in USD per short ton, never a paid price.

use crate::compile::adapters::open_twin_1_default_auf_st_per_cy;
use crate::compile::cumulative::{
    MethodMember, MethodScope, ObservationLineage, QtyMethod, RationalInterval,
    convert_volume_to_mass_with_auf, validate_closure_year_claim,
};
use crate::compile::quantity_set::{LineageClass, SetInterpretation, SetMember, SetSemantics};
use crate::compile::{check_staleness_clock, ratio_to_decimal, tx_time_rfc3339};
use crate::dialects::parse_holdout_csv;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod capacity;
pub use capacity::{MiCapacityRow, MiCapacityTable, parse_mi_capacity_table};

fn headers(row: &[String], source: &str) -> IngestResult<BTreeMap<String, usize>> {
    let mut names = BTreeMap::new();
    for (index, name) in row.iter().enumerate() {
        let key = name.trim().to_ascii_lowercase();
        if key.is_empty() || names.insert(key, index).is_some() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "{source} has a blank or repeated column at position {}",
                    index + 1
                ),
            )
            .into());
        }
    }
    Ok(names)
}

fn fiscal_year(raw: &str, source: &str, row: usize) -> IngestResult<u16> {
    if raw.len() == 4
        && raw.bytes().all(|c| c.is_ascii_digit())
        && !raw.starts_with('0')
        && let Ok(year) = raw.parse()
    {
        return Ok(year);
    }
    Err(IngestRefusal::new(
        codes::REF_QUARANTINED,
        format!("{source} row {row} requires a four-digit fiscal year"),
    )
    .into())
}

// Removing punctuation first would turn a decimal comma or a misplaced
// currency symbol into a different, valid-looking capacity.
fn grouped_number(raw: &str, source: &str, field: &str) -> IngestResult<Decimal> {
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    let mut groups = whole.split(',');
    let first = groups.next().unwrap_or_default();
    let invalid = || {
        IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!("{source} requires a decimal with optional groups of three digits for {field}"),
        )
    };
    if fraction.contains(',')
        || whole.contains(',')
            && (!(1..=3).contains(&first.len())
                || !first.bytes().all(|c| c.is_ascii_digit())
                || groups.any(|g| g.len() != 3 || !g.bytes().all(|c| c.is_ascii_digit())))
    {
        return Err(invalid().into());
    }
    let number = Decimal::parse(&raw.replace(',', "")).map_err(|_| invalid())?;
    if number.mantissa() < 0 {
        return Err(IngestError::Usage(format!("{source} negative {field}")));
    }
    Ok(number)
}

// ============================================================================
// Michigan EGLE Holdout Adapter + Dialect Rule (BD-140a)
// ============================================================================

/// One parsed Michigan EGLE solid-waste landfill annual report row (`BD-140a`, `E209`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MiEgleRecord {
    pub facility_id: String,
    pub site_name: String,
    pub county: String,
    pub fiscal_year: u16,
    /// Annual disposal volume in reported cubic yards (`cy`; basis `[U]` gate vs compacted flagged explicitly).
    pub annual_disposal_cy: Decimal,
    /// In-state Michigan disposal volume (`cy`).
    pub in_state_cy: Decimal,
    /// Out-of-state US imported volume (`cy`).
    pub other_us_import_cy: Decimal,
    /// Canadian imported volume (`cy`; E209: ~14% of MI total, ~78% of imports).
    pub canada_import_cy: Decimal,
    /// Reported remaining permitted airspace (`cy`).
    pub remaining_capacity_cy: Decimal,
    /// Explicit `[U]` confirmation marker per §39.1 ("EGLE reports volumes; unit/basis to confirm [U]").
    pub volume_basis_unconfirmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure_year: Option<u16>,
    pub owner_name: String,
    pub dialect_repairs_applied: u64,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Strict parser with NO Michigan EGLE dialect rule: rejects `"FY2025"` fiscal-year prefixes,
/// comma-formatted numbers (`"1,450,000"`), and `"N/A"`/`"Unreported"` sentinel strings (`FWASTE-REF-254`).
pub fn strict_parse_mi_egle_csv(
    csv_text: &str,
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<MiEgleRecord>> {
    parse_mi_egle_inner(csv_text, source_snapshot, valid_from, known_from, false)
}

/// Explicit Michigan EGLE dialect parser (`ADR-DATA-03` + `BD-140a`):
/// - Strips `"FY"` prefix on fiscal years (e.g. `"FY2025"` -> `2025`);
/// - Strips thousands commas and trailing `" cy"` / `" gate cy"` unit tags on volume fields;
/// - Maps explicit `"N/A"` / `"Unreported"` optional closure-year tokens cleanly to `None`;
/// - Validates closure years ≤ 2200 (`FWASTE-REF-905` on extrapolation sentinels);
/// - Verifies exact origin-of-waste conservation: `in_state_cy + other_us_import_cy + canada_import_cy == annual_disposal_cy`!
pub fn parse_mi_egle_with_dialect(
    csv_text: &str,
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<MiEgleRecord>> {
    parse_mi_egle_inner(csv_text, source_snapshot, valid_from, known_from, true)
}

fn parse_mi_egle_inner(
    csv_text: &str,
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
    use_dialect: bool,
) -> IngestResult<Vec<MiEgleRecord>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    let table = parse_holdout_csv(csv_text)?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "MI EGLE CSV requires a header row and at least one data row".into(),
        ));
    }
    let headers = headers(&table[0], "MI EGLE")?;
    let col = |name: &str| -> IngestResult<usize> {
        headers.get(name).copied().ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("MI EGLE CSV missing required column {name:?}"),
            )
            .into()
        })
    };

    let i_id = col("facility_id")?;
    let i_name = col("site_name")?;
    let i_county = col("county")?;
    let i_fy = col("fiscal_year")?;
    let i_ann = col("annual_disposal_cy")?;
    let i_in = col("in_state_cy")?;
    let i_us = col("other_us_import_cy")?;
    let i_ca = col("canada_import_cy")?;
    let i_rem = col("remaining_capacity_cy")?;
    let i_close = col("closure_year")?;
    let i_owner = col("owner_name")?;

    let mut seen_keys = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(table.len() - 1);
    for (idx, r) in table.iter().skip(1).enumerate() {
        if r.len() != table[0].len() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "MI EGLE row {} has {} columns vs {} headers",
                    idx + 1,
                    r.len(),
                    table[0].len()
                ),
            )
            .into());
        }
        let mut repairs = 0u64;

        let facility_id = r[i_id].trim().to_string();
        let site_name = r[i_name].trim().to_string();
        let county = r[i_county].trim().to_string();
        let owner_name = r[i_owner].trim().to_string();
        if facility_id.is_empty() || site_name.is_empty() {
            return Err(IngestError::Usage(format!(
                "MI EGLE row {} has empty facility_id or site_name",
                idx + 1
            )));
        }

        let fy_raw = r[i_fy].trim();
        let fy_clean = if let Some(stripped) = fy_raw
            .strip_prefix("FY")
            .or_else(|| fy_raw.strip_prefix("fy"))
        {
            if !use_dialect {
                return Err(IngestRefusal::new(
                    codes::REF_QUARANTINED,
                    format!(
                        "strict MI EGLE parser rejected fiscal_year prefix {fy_raw:?} (requires MI dialect)"
                    ),
                )
                .into());
            }
            repairs += 1;
            stripped.trim()
        } else {
            fy_raw
        };
        let fiscal_year = fiscal_year(fy_clean, "MI EGLE", idx + 1)?;
        if !seen_keys.insert((facility_id.clone(), fiscal_year)) {
            return Err(IngestRefusal::new(
                codes::REF_SEMANTIC_DRIFT,
                format!(
                    "MI EGLE duplicate (facility_id, fiscal_year) key ({facility_id}, {fiscal_year}) in single snapshot"
                ),
            )
            .with_arg("<src>", "mi.egle_solid_waste")
            .into());
        }

        let parse_vol = |field: &str, raw: &str, repairs: &mut u64| -> IngestResult<Decimal> {
            let trimmed = raw.trim();
            let has_comma_or_tag = trimmed.contains(',')
                || trimmed.to_ascii_lowercase().ends_with(" cy")
                || trimmed.to_ascii_lowercase().ends_with(" gate cy");
            if has_comma_or_tag && !use_dialect {
                return Err(IngestRefusal::new(
                    codes::REF_QUARANTINED,
                    format!(
                        "strict MI EGLE parser rejected formatted {field} {raw:?} (requires MI dialect)"
                    ),
                )
                .into());
            }
            let mut cleaned = trimmed.to_string();
            if has_comma_or_tag {
                *repairs += 1;
                let lower = cleaned.to_ascii_lowercase();
                if lower.ends_with(" gate cy") {
                    cleaned.truncate(cleaned.len() - " gate cy".len());
                } else if lower.ends_with(" cy") {
                    cleaned.truncate(cleaned.len() - " cy".len());
                }
            }
            grouped_number(cleaned.trim(), "MI EGLE", field)
        };

        let annual_disposal_cy = parse_vol("annual_disposal_cy", &r[i_ann], &mut repairs)?;
        let in_state_cy = parse_vol("in_state_cy", &r[i_in], &mut repairs)?;
        let other_us_import_cy = parse_vol("other_us_import_cy", &r[i_us], &mut repairs)?;
        let canada_import_cy = parse_vol("canada_import_cy", &r[i_ca], &mut repairs)?;
        let remaining_capacity_cy = parse_vol("remaining_capacity_cy", &r[i_rem], &mut repairs)?;

        // Verify origin-of-waste conservation: in_state + other_us + canada == annual_disposal!
        let sum_origin = Ratio::from_decimal(in_state_cy)
            .map_err(|e| IngestError::Usage(e.to_string()))?
            .checked_add(
                Ratio::from_decimal(other_us_import_cy)
                    .map_err(|e| IngestError::Usage(e.to_string()))?,
            )
            .map_err(|e| IngestError::Usage(e.to_string()))?
            .checked_add(
                Ratio::from_decimal(canada_import_cy)
                    .map_err(|e| IngestError::Usage(e.to_string()))?,
            )
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let ann_r = Ratio::from_decimal(annual_disposal_cy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if sum_origin != ann_r {
            return Err(IngestRefusal::new(
                codes::REF_SEMANTIC_DRIFT,
                format!(
                    "MI EGLE row {} ({facility_id}): origin volumes ({in_state_cy} + {other_us_import_cy} + {canada_import_cy}) \
                     do not sum to annual_disposal_cy ({annual_disposal_cy})",
                    idx + 1
                ),
            )
            .with_arg("<src>", "mi.egle_solid_waste")
            .into());
        }

        let close_raw = r[i_close].trim();
        let closure_year = if close_raw.is_empty() {
            None
        } else if close_raw.eq_ignore_ascii_case("N/A")
            || close_raw.eq_ignore_ascii_case("UNREPORTED")
            || close_raw == "-"
        {
            if !use_dialect {
                return Err(IngestRefusal::new(
                    codes::REF_QUARANTINED,
                    format!(
                        "strict MI EGLE parser rejected sentinel closure_year {close_raw:?} (requires MI dialect)"
                    ),
                )
                .into());
            }
            repairs += 1;
            None
        } else {
            let yr: u16 = close_raw.parse().map_err(|e| {
                IngestRefusal::new(
                    codes::REF_QUARANTINED,
                    format!("MI EGLE invalid closure_year {close_raw:?}: {e}"),
                )
            })?;
            Some(validate_closure_year_claim(
                &format!("mi:{facility_id}:closure"),
                yr,
            )?)
        };

        out.push(MiEgleRecord {
            facility_id,
            site_name,
            county,
            fiscal_year,
            annual_disposal_cy,
            in_state_cy,
            other_us_import_cy,
            canada_import_cy,
            remaining_capacity_cy,
            volume_basis_unconfirmed: true, // E209 [U]: gate vs compacted cy basis flagged explicitly
            closure_year,
            owner_name,
            dialect_repairs_applied: repairs,
            valid_from,
            known_from,
            source_snapshot: source_snapshot.to_string(),
        });
    }
    Ok(out)
}

impl MiEgleRecord {
    /// Convert MI EGLE remaining airspace (`cy`) into a short-ton [`SetMember`] using a declared AUF interval
    /// (defaults to `OPEN-TWIN-1` `[0.40, 0.90]` st/cy when `None`, `INV-TWIN-2`).
    pub fn to_remaining_capacity_member(
        &self,
        site_id: &str,
        auf_st_per_cy: Option<RationalInterval>,
        assumption_set: &str,
        scale: u8,
    ) -> IngestResult<SetMember> {
        let auf = auf_st_per_cy.unwrap_or_else(open_twin_1_default_auf_st_per_cy);
        let vol = RationalInterval::exact_decimal(self.remaining_capacity_cy)?;
        let mass_st = convert_volume_to_mass_with_auf(vol, Some(auf), false)?;
        Ok(SetMember {
            member: MethodMember {
                site_id: site_id.to_string(),
                interval: mass_st.to_quantity_interval(scale, "st", "as_disposed")?,
                lineage: ObservationLineage {
                    reporter: "mi.egle".into(),
                    submission_id: format!("egle-fy{}-{}", self.fiscal_year, self.facility_id),
                    source_snapshot: self.source_snapshot.clone(),
                    method: QtyMethod::StateReported,
                    scope: MethodScope::SiteDirect,
                    vintage_year: self.fiscal_year,
                    t3_isolated: false,
                },
            },
            semantics: SetSemantics {
                target: "remaining_capacity".into(),
                interpretation: SetInterpretation::PartialIdentification,
                assumption_set: assumption_set.to_string(),
                dependence_model: "independent_holdout_state".into(),
            },
            lineage_class: LineageClass::StateRemaining,
            is_tenant_overlay: false,
        })
    }
}

/// Summary for one fiscal year of the volume extract. Do not substitute annual tons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MiCapacityTableSummary {
    pub fiscal_year: u16,
    pub site_count: u64,
    pub total_disposal_cy: Decimal,
    pub total_remaining_cy: Decimal,
    pub total_import_cy: Decimal,
    pub canada_import_cy: Decimal,
    /// Total import share (`(other_us + canada) / total * 100`, 2 dp).
    pub import_share_pct: Decimal,
    /// Canada share (`canada / total * 100`, 2 dp).
    pub canada_share_pct: Decimal,
    pub dialect_repairs_total: u64,
    pub as_of_valid: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub as_known_at: TxTime,
}

/// Select a single visible fiscal year. Never fill a hole in that year
/// with a prior year's disposal or count two years of capacity at once.
fn latest_year<'a, T: Eq>(
    source: &str,
    records: &'a [T],
    as_of: Date,
    cut: TxTime,
    max_age_days: i64,
    fields: impl Fn(&T) -> (&str, u16, Date, TxTime),
) -> IngestResult<(u16, Vec<&'a T>)> {
    let visible = records.iter().filter_map(|row| {
        let (id, year, valid, known) = fields(row);
        (known <= cut && valid <= as_of).then_some((id, year, known, row))
    });
    let year = visible
        .clone()
        .map(|(_, year, _, _)| year)
        .max()
        .ok_or_else(|| {
            IngestError::Missing(format!(
                "no {source} records known at {} valid by {as_of}",
                cut.unix_seconds()
            ))
        })?;
    let mut latest = BTreeMap::new();
    for (id, fy, known, row) in visible {
        if fy != year {
            continue;
        }
        let (when, previous, disputed) = latest.entry(id).or_insert((known, row, false));
        if known > *when {
            (*when, *previous, *disputed) = (known, row, false);
        } else if known == *when && row != *previous {
            // Report only unresolved ties. A later revision supersedes both.
            *disputed = true;
        }
    }
    let mut selected = Vec::with_capacity(latest.len());
    for (_, row, disputed) in latest.into_values() {
        if disputed {
            return Err(IngestRefusal::new(
                codes::REF_SEMANTIC_DRIFT,
                format!("{source} has conflicting FY{year} revisions at one knowledge time"),
            )
            .with_arg("<src>", source)
            .into());
        }
        check_staleness_clock(source, fields(row).2, as_of, max_age_days)?;
        selected.push(row);
    }
    Ok((year, selected))
}

/// Preserve the reported precision, including fractional tons or cubic yards.
fn total(values: impl Iterator<Item = Decimal>) -> IngestResult<Decimal> {
    let mut result = Ratio::ZERO;
    let mut scale = 0;
    for value in values {
        scale = scale.max(value.scale());
        result = Ratio::from_decimal(value)
            .and_then(|v| result.checked_add(v))
            .map_err(|e| IngestError::Usage(e.to_string()))?;
    }
    ratio_to_decimal(result, scale, Rounding::HalfEven)
}

/// Summarize the latest visible year of a Michigan volume extract.
/// Every selected facility has to meet the staleness clock.
pub fn reproduce_mi_capacity_table(
    records: &[MiEgleRecord],
    as_of_valid: Date,
    as_known_at: TxTime,
    max_age_days: i64,
) -> IngestResult<MiCapacityTableSummary> {
    let (fiscal_year, rows) = latest_year(
        "mi.egle_solid_waste",
        records,
        as_of_valid,
        as_known_at,
        max_age_days,
        |r| (&r.facility_id, r.fiscal_year, r.valid_from, r.known_from),
    )?;
    let total_disposal_cy = total(rows.iter().map(|r| r.annual_disposal_cy))?;
    let total_remaining_cy = total(rows.iter().map(|r| r.remaining_capacity_cy))?;
    let total_import_cy = total(
        rows.iter()
            .flat_map(|r| [r.other_us_import_cy, r.canada_import_cy]),
    )?;
    let canada_import_cy = total(rows.iter().map(|r| r.canada_import_cy))?;
    let share = |imported: Decimal| {
        if total_disposal_cy.mantissa() == 0 {
            return ratio_to_decimal(Ratio::ZERO, 2, Rounding::HalfEven);
        }
        let fraction = Ratio::from_decimal(imported)
            .and_then(|n| n.checked_div(Ratio::from_decimal(total_disposal_cy)?))
            .and_then(|r| r.checked_mul(Ratio::int(100)?))
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        ratio_to_decimal(fraction, 2, Rounding::HalfEven)
    };
    Ok(MiCapacityTableSummary {
        fiscal_year,
        site_count: rows.len() as u64,
        total_disposal_cy,
        total_remaining_cy,
        total_import_cy,
        canada_import_cy,
        import_share_pct: share(total_import_cy)?,
        canada_share_pct: share(canada_import_cy)?,
        dialect_repairs_total: rows.iter().map(|r| r.dialect_repairs_applied).sum(),
        as_of_valid,
        as_known_at,
    })
}

// ============================================================================
// North Carolina DEQ Holdout Adapter (per-site capacity + posted tip fees E208)
// ============================================================================

/// One parsed North Carolina DEQ landfill row (`BD-140a`, `E208`: posted per-site tipping fee schedule).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NcDeqRecord {
    pub permit_id: String,
    pub site_name: String,
    pub county: String,
    pub fiscal_year: u16,
    pub annual_tons_st: Decimal,
    pub remaining_tons_st: Decimal,
    /// Posted per-facility gate tipping fee (`USD/st`, `E208` — dated posted schedule, NOT realized contract price!).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted_tip_usd_per_st: Option<Decimal>,
    pub owner_name: String,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Parse a North Carolina DEQ CSV (`permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_tons_st,posted_tip_usd_per_st,owner_name`).
pub fn parse_nc_deq_csv(
    csv_text: &str,
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<NcDeqRecord>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    let table = parse_holdout_csv(csv_text)?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "NC DEQ CSV requires header + at least one row".into(),
        ));
    }
    let headers = headers(&table[0], "NC DEQ")?;
    let col = |name: &str| -> IngestResult<usize> {
        headers.get(name).copied().ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("NC DEQ CSV missing required column {name:?}"),
            )
            .into()
        })
    };
    let i_id = col("permit_id")?;
    let i_name = col("site_name")?;
    let i_county = col("county")?;
    let i_fy = col("fiscal_year")?;
    let i_ann = col("annual_tons_st")?;
    let i_rem = col("remaining_tons_st")?;
    let i_tip = col("posted_tip_usd_per_st")?;
    let i_owner = col("owner_name")?;

    let mut seen_keys = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(table.len() - 1);
    for (idx, r) in table.iter().skip(1).enumerate() {
        if r.len() != table[0].len() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("NC DEQ row {} column count mismatch", idx + 1),
            )
            .into());
        }
        let permit_id = r[i_id].trim().to_string();
        let site_name = r[i_name].trim().to_string();
        if permit_id.is_empty() || site_name.is_empty() {
            return Err(IngestError::Usage(format!(
                "NC DEQ row {} empty permit_id or site_name",
                idx + 1
            )));
        }
        let year = r[i_fy].trim();
        let fiscal_year = fiscal_year(
            year.strip_prefix("FY").unwrap_or(year).trim(),
            "NC DEQ",
            idx + 1,
        )?;
        if !seen_keys.insert((permit_id.clone(), fiscal_year)) {
            return Err(IngestRefusal::new(
                codes::REF_SEMANTIC_DRIFT,
                format!(
                    "NC DEQ duplicate (permit_id, fiscal_year) key ({permit_id}, {fiscal_year}) in single snapshot"
                ),
            )
            .with_arg("<src>", "nc.deq_solid_waste")
            .into());
        }

        let annual_tons_st = grouped_number(r[i_ann].trim(), "NC DEQ", "annual_tons_st")?;
        let remaining_tons_st = grouped_number(r[i_rem].trim(), "NC DEQ", "remaining_tons_st")?;
        let tip_raw = r[i_tip].trim();
        let posted_tip_usd_per_st = if tip_raw.is_empty() || tip_raw.eq_ignore_ascii_case("N/A") {
            None
        } else {
            let amount = tip_raw.strip_prefix('$').unwrap_or(tip_raw).trim();
            Some(grouped_number(amount, "NC DEQ", "posted_tip_usd_per_st")?)
        };

        out.push(NcDeqRecord {
            permit_id,
            site_name,
            county: r[i_county].trim().to_string(),
            fiscal_year,
            annual_tons_st,
            remaining_tons_st,
            posted_tip_usd_per_st,
            owner_name: r[i_owner].trim().to_string(),
            valid_from,
            known_from,
            source_snapshot: source_snapshot.to_string(),
        });
    }
    Ok(out)
}

/// North Carolina annual survey fields are in short tons. Missing posted
/// schedules contribute to neither the fee count nor any realized price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NcCapacityTableSummary {
    pub fiscal_year: u16,
    pub permit_count: u64,
    pub total_annual_tons_st: Decimal,
    pub total_remaining_tons_st: Decimal,
    pub permits_with_posted_tip: u64,
    pub as_of_valid: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub as_known_at: TxTime,
}

pub fn reproduce_nc_capacity_table(
    records: &[NcDeqRecord],
    as_of_valid: Date,
    as_known_at: TxTime,
    max_age_days: i64,
) -> IngestResult<NcCapacityTableSummary> {
    let (fiscal_year, rows) = latest_year(
        "nc.deq_solid_waste",
        records,
        as_of_valid,
        as_known_at,
        max_age_days,
        |r| (&r.permit_id, r.fiscal_year, r.valid_from, r.known_from),
    )?;
    Ok(NcCapacityTableSummary {
        fiscal_year,
        permit_count: rows.len() as u64,
        total_annual_tons_st: total(rows.iter().map(|r| r.annual_tons_st))?,
        total_remaining_tons_st: total(rows.iter().map(|r| r.remaining_tons_st))?,
        permits_with_posted_tip: rows
            .iter()
            .filter(|r| r.posted_tip_usd_per_st.is_some())
            .count() as u64,
        as_of_valid,
        as_known_at,
    })
}
