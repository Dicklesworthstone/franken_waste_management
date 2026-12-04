//! Holdout-state adapters (`Michigan EGLE` + `North Carolina DEQ`) with explicit `ADR-DATA-03`
//! dialect fixtures and capacity-table reproduction bench (`BD-140a`, `ADR-DATA-05`, `E207`, `E208`,
//! `E209`, `INV-P13`, boundary `FWASTE-REF-231`).
//!
//! Key guarantees:
//! - **Michigan EGLE (`strict_parse_mi_egle_csv` vs `parse_mi_egle_with_dialect`):**
//!   - Strict parser fails on MI EGLE's real format quirks: `"FY2025"` fiscal-year strings, comma-formatted
//!     gate cubic yards (`"1,450,000"`), `"N/A"`/`"Unreported"` blanks, and unconfirmed volume-basis
//!     unit annotations (`gate_cy [U]` — Michigan FY25 reports 22.6M cubic yards with 18% imported,
//!     14% from Canada; E209).
//!   - Explicit MI dialect parser repairs all of those deterministically while preserving explicit `cy`
//!     units (`volume_basis_confirmed = false` `[U]` fail-closed until verified), origin-of-waste import
//!     shares (in-state, out-of-state US, Canada), and rejecting closure-year outliers > 2200 (`FWASTE-REF-905`).
//! - **North Carolina DEQ (`parse_nc_deq_csv`):**
//!   - Parses NC per-facility remaining capacity + **posted per-facility tipping fee schedules** (`E208`:
//!     OH and NC are the only two states with public per-site posted tip schedules!).
//! - **Holdout table bench (`reproduce_mi_capacity_table`):**
//!   - Reproduces Michigan EGLE's own published capacity table (total landfilled volume, remaining
//!     airspace, total import share %, Canada import share %), propagates **`FWASTE-REF-231`** unchanged
//!     on stale snapshots, and supports bitemporal `INV-P13` reads!

use crate::compile::adapters::open_twin_1_default_auf_st_per_cy;
use crate::compile::cumulative::{
    MethodMember, MethodScope, ObservationLineage, QtyMethod, RationalInterval,
    convert_volume_to_mass_with_auf, validate_closure_year_claim,
};
use crate::compile::quantity_set::{LineageClass, SetInterpretation, SetMember, SetSemantics};
use crate::compile::{check_staleness_clock, ratio_to_decimal, tx_time_rfc3339};
use crate::dialects::parse_delimited;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    let table = parse_delimited(csv_text, ',')?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "MI EGLE CSV requires a header row and at least one data row".into(),
        ));
    }
    let headers: BTreeMap<String, usize> = table[0]
        .iter()
        .enumerate()
        .map(|(i, h)| (h.trim().to_ascii_lowercase(), i))
        .collect();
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
        let fiscal_year: u16 = fy_clean.parse().map_err(|e| {
            IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "MI EGLE row {} invalid fiscal_year {fy_raw:?}: {e}",
                    idx + 1
                ),
            )
        })?;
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
                cleaned = cleaned.trim().replace(',', "");
            }
            let d = Decimal::parse(&cleaned).map_err(|e| {
                IngestRefusal::new(
                    codes::REF_QUARANTINED,
                    format!("MI EGLE invalid decimal for {field} ({raw:?}): {e}"),
                )
            })?;
            let rv = Ratio::from_decimal(d).map_err(|e| IngestError::Usage(e.to_string()))?;
            if rv < Ratio::ZERO {
                return Err(IngestError::Usage(format!(
                    "MI EGLE negative volume {raw:?} for {field}"
                )));
            }
            Ok(d)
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

/// Summary reproducing Michigan EGLE's published FY capacity & origin-of-waste table (`BD-140a`, `E209`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MiCapacityTableSummary {
    pub fiscal_year: u16,
    pub site_count: u64,
    pub total_disposal_cy: Decimal,
    pub total_remaining_cy: Decimal,
    pub total_import_cy: Decimal,
    pub canada_import_cy: Decimal,
    /// Exact total import share (`(other_us + canada) / total * 100`, 2 dp; E209 FY25 = 18%).
    pub import_share_pct: Decimal,
    /// Exact Canada share (`canada / total * 100`, 2 dp; E209 FY25 = 14%).
    pub canada_share_pct: Decimal,
    pub dialect_repairs_total: u64,
    pub as_of_valid: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub as_known_at: TxTime,
}

/// Reproduce the Michigan EGLE state capacity table as known at `as_known_at` (`BD-140a`, `INV-P13`),
/// propagating `FWASTE-REF-231` unchanged if the latest admitted snapshot is stale!
pub fn reproduce_mi_capacity_table(
    records: &[MiEgleRecord],
    as_of_valid: Date,
    as_known_at: TxTime,
    max_age_days: i64,
) -> IngestResult<MiCapacityTableSummary> {
    // Filter bitemporally: only records known at `as_known_at` and valid <= `as_of_valid` (`INV-P13`)!
    // Keep latest revision per `(facility_id, fiscal_year)` known at `as_known_at`.
    let mut latest_by_fac: BTreeMap<(&str, u16), &MiEgleRecord> = BTreeMap::new();
    for r in records {
        if r.known_from <= as_known_at && r.valid_from <= as_of_valid {
            latest_by_fac
                .entry((r.facility_id.as_str(), r.fiscal_year))
                .and_modify(|prev| {
                    if r.known_from >= prev.known_from {
                        *prev = r;
                    }
                })
                .or_insert(r);
        }
    }
    if latest_by_fac.is_empty() {
        return Err(IngestError::Missing(format!(
            "no MI EGLE records known at {} valid by {as_of_valid}",
            as_known_at.unix_seconds()
        )));
    }

    let latest_valid = latest_by_fac
        .values()
        .map(|r| r.valid_from)
        .max()
        .expect("non-empty");
    check_staleness_clock(
        "mi.egle_solid_waste",
        latest_valid,
        as_of_valid,
        max_age_days,
    )?;

    let mut tot_disp = Ratio::ZERO;
    let mut tot_rem = Ratio::ZERO;
    let mut tot_imp = Ratio::ZERO;
    let mut tot_can = Ratio::ZERO;
    let mut repairs = 0u64;
    let mut fiscal_year = 0u16;

    for r in latest_by_fac.values() {
        fiscal_year = fiscal_year.max(r.fiscal_year);
        repairs += r.dialect_repairs_applied;
        let d = Ratio::from_decimal(r.annual_disposal_cy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let rem = Ratio::from_decimal(r.remaining_capacity_cy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let us = Ratio::from_decimal(r.other_us_import_cy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let ca = Ratio::from_decimal(r.canada_import_cy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        tot_disp = tot_disp
            .checked_add(d)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        tot_rem = tot_rem
            .checked_add(rem)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        tot_imp = tot_imp
            .checked_add(us)
            .map_err(|e| IngestError::Usage(e.to_string()))?
            .checked_add(ca)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        tot_can = tot_can
            .checked_add(ca)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
    }

    let hundred = Ratio::int(100).map_err(|e| IngestError::Usage(e.to_string()))?;
    let (imp_pct, can_pct) = if tot_disp == Ratio::ZERO {
        (Ratio::ZERO, Ratio::ZERO)
    } else {
        (
            tot_imp
                .checked_mul(hundred)
                .map_err(|e| IngestError::Usage(e.to_string()))?
                .checked_div(tot_disp)
                .map_err(|e| IngestError::Usage(e.to_string()))?,
            tot_can
                .checked_mul(hundred)
                .map_err(|e| IngestError::Usage(e.to_string()))?
                .checked_div(tot_disp)
                .map_err(|e| IngestError::Usage(e.to_string()))?,
        )
    };

    Ok(MiCapacityTableSummary {
        fiscal_year,
        site_count: latest_by_fac.len() as u64,
        total_disposal_cy: ratio_to_decimal(tot_disp, 0, Rounding::HalfEven)?,
        total_remaining_cy: ratio_to_decimal(tot_rem, 0, Rounding::HalfEven)?,
        total_import_cy: ratio_to_decimal(tot_imp, 0, Rounding::HalfEven)?,
        canada_import_cy: ratio_to_decimal(tot_can, 0, Rounding::HalfEven)?,
        import_share_pct: ratio_to_decimal(imp_pct, 2, Rounding::HalfEven)?,
        canada_share_pct: ratio_to_decimal(can_pct, 2, Rounding::HalfEven)?,
        dialect_repairs_total: repairs,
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
    let table = parse_delimited(csv_text, ',')?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "NC DEQ CSV requires header + at least one row".into(),
        ));
    }
    let headers: BTreeMap<String, usize> = table[0]
        .iter()
        .enumerate()
        .map(|(i, h)| (h.trim().to_ascii_lowercase(), i))
        .collect();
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
        let fiscal_year: u16 = r[i_fy]
            .trim()
            .strip_prefix("FY")
            .unwrap_or(r[i_fy].trim())
            .parse()
            .map_err(|e| IngestError::Usage(format!("NC DEQ invalid fiscal_year: {e}")))?;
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

        let parse_d = |field: &str, raw: &str| -> IngestResult<Decimal> {
            let cleaned = raw.trim().replace(['$', ','], "");
            let d = Decimal::parse(&cleaned).map_err(|e| {
                IngestError::Usage(format!("NC DEQ invalid {field} ({raw:?}): {e}"))
            })?;
            let rv = Ratio::from_decimal(d).map_err(|e| IngestError::Usage(e.to_string()))?;
            if rv < Ratio::ZERO {
                return Err(IngestError::Usage(format!("NC DEQ negative {field}")));
            }
            Ok(d)
        };
        let annual_tons_st = parse_d("annual_tons_st", &r[i_ann])?;
        let remaining_tons_st = parse_d("remaining_tons_st", &r[i_rem])?;
        let tip_raw = r[i_tip].trim();
        let posted_tip_usd_per_st = if tip_raw.is_empty() || tip_raw.eq_ignore_ascii_case("N/A") {
            None
        } else {
            Some(parse_d("posted_tip_usd_per_st", tip_raw)?)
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
