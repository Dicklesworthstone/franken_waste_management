//! State adapters (`TX TCEQ AS-187`, `CA CalRecycle SWIS + RDRS`), `KA-WST-66` exact metric-to-short-ton
//! conversion, `KA-WST-76` CA benchmark evaluator (Units Restatement rev 2), and the end-to-end MVC-0
//! [`TwinCard`] compiler (`BD-043`, `ADR-DATA-03`, `ADR-DATA-05`, `ADR-TWIN-12/14/15`, `OPEN-TWIN-1`,
//! `KA-WST-66`, `KA-WST-76`, `KA-WST-89`, `KA-WST-92`).
//!
//! Key guarantees:
//! - **TX `AS-187`:** Parses tabular TCEQ AS-187 rows with TX 2-dp coordinate uncertainty (`ADR-DATA-03` Rule 5)
//!   and explicit short-ton (`st`) / cubic-yard (`cy`) units.
//! - **CA `SWIS` + `RDRS`:** Reuses `crate::dialects::parse_swis_with_dialect` (UTF-16LE no-BOM + shifted
//!   header after `"ZIP Code"`), applies `OPEN-TWIN-1` fail-closed default (`[0.40, 0.90]` st/cy airspace AUF),
//!   detects weekly SWIS capacity diffs as `EnvelopeEventKind::SwisSnapshotDiff` (`KA-WST-89`), and parses
//!   RDRS disposal tonnage in short tons (`st`).
//! - **`KA-WST-76` (Units Restatement rev 2):** Refuses stale rev-1 metric queries even when the raw number
//!   matches, refuses metric `t/cy` readings (`FWASTE-REF-906`), reproduces `n = 21`, `p50 = 0.78 st/cy`,
//!   `95/136` robust order pairs across `17` non-empty survivors, and `3/20` (`3/17` in B4) empty intersections.
//! - **MVC-0 [`TwinCard`]:** Propagates `FWASTE-REF-231` unchanged on stale sources, enforces `INV-P13`
//!   bitemporal `as_known_at` cuts, carries `NoClaimFlags::NONE` (`capacity_disclosure_claim = false`),
//!   and checks summary wording against `FWASTE-REF-492`.

use crate::compile::cumulative::{
    AnnualTableInput, ContradictionKind, CumulativeCompilation, FacilityYearTotal, IntervalOrder,
    MethodMember, MethodScope, ObservationLineage, QtyMethod, QuantityInterval, RationalInterval,
    TwinContradiction, compare_life_intervals, compile_cumulative_disposal,
    compute_remaining_and_life, convert_volume_to_mass_with_auf, validate_closure_year_claim,
};
use crate::compile::identity::{Country, GeoPoint, Site};
use crate::compile::owners::{DatedOwnerEdge, OwnerAliasTable};
use crate::compile::quantity_set::{
    CapacityEnvelope, CoverageTier, EnvelopeEvent, EnvelopeEventKind, EnvelopeSnapshot,
    LineageClass, QuantitySet, SetInterpretation, SetMember, SetResult, SetSemantics,
    TwinMeasurand, check_capacity_wording, compile_quantity_set_intersect,
};
use crate::compile::{check_staleness_clock, ratio_to_decimal, tx_time_rfc3339};
use crate::dialects::{parse_delimited, parse_swis_with_dialect, parse_tx_coord_with_dialect};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Exact NIST conversion factor: `1 metric tonne = 1,000 kg / 907.18474 kg/st = 100_000_000 / 90_718_474 st`
/// (`KA-WST-66`: `1 t -> 1.10231131 st`; `10.6 Mt -> 11.6845 M st`).
pub fn metric_tonnes_to_short_tons(metric_t: Ratio) -> IngestResult<Ratio> {
    let factor =
        Ratio::new(100_000_000, 90_718_474).map_err(|e| IngestError::Usage(e.to_string()))?;
    metric_t
        .checked_mul(factor)
        .map_err(|e| IngestError::Usage(e.to_string()))
}

/// Exact inverse conversion: `1 short ton = 0.90718474 metric tonnes`.
pub fn short_tons_to_metric_tonnes(short_t: Ratio) -> IngestResult<Ratio> {
    let factor =
        Ratio::new(90_718_474, 100_000_000).map_err(|e| IngestError::Usage(e.to_string()))?;
    short_t
        .checked_mul(factor)
        .map_err(|e| IngestError::Usage(e.to_string()))
}

/// `OPEN-TWIN-1` fail-closed default AUF interval (`[0.40, 0.90]` st/cy) for SWIS airspace conversion.
pub fn open_twin_1_default_auf_st_per_cy() -> RationalInterval {
    RationalInterval::new(
        Ratio::new(40, 100).expect("0.40"),
        Ratio::new(90, 100).expect("0.90"),
    )
    .expect("[0.40, 0.90]")
}

// ============================================================================
// TX TCEQ AS-187 Adapter
// ============================================================================

/// One parsed row from a Texas TCEQ `AS-187` annual MSW landfill report (`BD-043`, `ADR-DATA-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TxAs187Record {
    pub permit_id: String,
    pub site_name: String,
    pub county: String,
    pub fiscal_year: u16,
    /// Annual disposal reported in short tons (`st`).
    pub annual_tons_st: Decimal,
    /// Reported remaining capacity in cubic yards (`cy`).
    pub remaining_cy: Decimal,
    /// Operator-reported remaining life in years (for diagnostic comparison only; never emitted as point life!).
    pub reported_years_remaining: Decimal,
    /// Operator-reported compaction density in `lb/cy` (if reported; latent prior, never fixed fact!).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_compaction_lb_cy: Option<Decimal>,
    /// Exact integer-microdegree location validated via TX 2-dp dialect (`ADR-DATA-03` Rule 5).
    pub location: GeoPoint,
    /// Conservative horizontal uncertainty radius in meters (`>= 750 m` when 2-dp quantized).
    pub horizontal_uncertainty_m: u32,
    pub quantized_two_dp: bool,
    pub owner_name: String,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Parse a Texas TCEQ `AS-187` CSV table into typed [`TxAs187Record`]s.
///
/// Expected header columns:
/// `permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_cy,remaining_years,compaction_lb_per_cy,latitude,longitude,owner_name`
pub fn parse_tx_as187_csv(
    csv_text: &str,
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<TxAs187Record>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    let table = parse_delimited(csv_text, ',')?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "TX AS-187 CSV requires a header row and at least one data row".into(),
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
                format!("TX AS-187 CSV missing required column {name:?}"),
            )
            .into()
        })
    };

    let i_permit = col("permit_id")?;
    let i_name = col("site_name")?;
    let i_county = col("county")?;
    let i_fy = col("fiscal_year")?;
    let i_ann = col("annual_tons_st")?;
    let i_rem_cy = col("remaining_cy")?;
    let i_rem_yr = col("remaining_years")?;
    let i_comp = col("compaction_lb_per_cy")?;
    let i_lat = col("latitude")?;
    let i_lon = col("longitude")?;
    let i_owner = col("owner_name")?;

    let mut out = Vec::with_capacity(table.len() - 1);
    for (row_idx, r) in table.iter().skip(1).enumerate() {
        if r.len() != table[0].len() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "TX AS-187 row {} has {} columns vs {} headers",
                    row_idx + 1,
                    r.len(),
                    table[0].len()
                ),
            )
            .into());
        }
        let permit_id = r[i_permit].trim().to_string();
        let site_name = r[i_name].trim().to_string();
        let county = r[i_county].trim().to_string();
        if permit_id.is_empty() || site_name.is_empty() {
            return Err(IngestError::Usage(format!(
                "TX AS-187 row {} has empty permit_id or site_name",
                row_idx + 1
            )));
        }
        let fiscal_year: u16 = r[i_fy].trim().parse().map_err(|e| {
            IngestError::Usage(format!(
                "TX AS-187 row {} invalid fiscal_year {:?}: {e}",
                row_idx + 1,
                r[i_fy]
            ))
        })?;
        let annual_tons_st = parse_nonneg_decimal("annual_tons_st", &r[i_ann])?;
        let remaining_cy = parse_nonneg_decimal("remaining_cy", &r[i_rem_cy])?;
        let reported_years_remaining = parse_nonneg_decimal("remaining_years", &r[i_rem_yr])?;
        let comp_raw = r[i_comp].trim();
        let reported_compaction_lb_cy = if comp_raw.is_empty() {
            None
        } else {
            Some(parse_nonneg_decimal("compaction_lb_per_cy", comp_raw)?)
        };
        let tx_coord = parse_tx_coord_with_dialect(r[i_lat].trim(), r[i_lon].trim())?;
        let location = GeoPoint::new(
            parse_deg_to_microdeg(r[i_lat].trim())?,
            parse_deg_to_microdeg(r[i_lon].trim())?,
            Country::Us,
        )?;
        let owner_name = r[i_owner].trim().to_string();

        out.push(TxAs187Record {
            permit_id,
            site_name,
            county,
            fiscal_year,
            annual_tons_st,
            remaining_cy,
            reported_years_remaining,
            reported_compaction_lb_cy,
            location,
            horizontal_uncertainty_m: tx_coord.horizontal_uncertainty_m,
            quantized_two_dp: tx_coord.quantized_two_dp,
            owner_name,
            valid_from,
            known_from,
            source_snapshot: source_snapshot.to_string(),
        });
    }
    Ok(out)
}

impl TxAs187Record {
    /// Convert this TX AS-187 record's remaining airspace (`cy`) into a [`SetMember`] in short tons (`st`)
    /// strictly via a declared AUF interval (`st/cy`) (`INV-TWIN-2`, `ADR-TWIN-01`).
    pub fn to_remaining_capacity_member(
        &self,
        site_id: &str,
        auf_st_per_cy: RationalInterval,
        assumption_set: &str,
        scale: u8,
    ) -> IngestResult<SetMember> {
        let vol = RationalInterval::exact_decimal(self.remaining_cy)?;
        let mass_st = convert_volume_to_mass_with_auf(vol, Some(auf_st_per_cy), false)?;
        let interval = mass_st.to_quantity_interval(scale, "st", "as_disposed")?;
        Ok(SetMember {
            member: MethodMember {
                site_id: site_id.to_string(),
                interval,
                lineage: ObservationLineage {
                    reporter: "tx.tceq".into(),
                    submission_id: format!("as187-fy{}-{}", self.fiscal_year, self.permit_id),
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
                dependence_model: "independent_state_survey".into(),
            },
            lineage_class: LineageClass::StateRemaining,
            is_tenant_overlay: false,
        })
    }
}

// ============================================================================
// CA CalRecycle SWIS + RDRS Adapters
// ============================================================================

/// One parsed site row from a CalRecycle `SWIS` export (`BD-043`, `ADR-DATA-03` Rule 1, `OPEN-TWIN-1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaSwisRecord {
    pub swis_number: String,
    pub site_name: String,
    pub county: String,
    pub owner_name: String,
    pub operator_name: String,
    /// Remaining airspace capacity in cubic yards (`cy`; `OPEN-TWIN-1` fail-closed default!).
    pub remaining_capacity_cy: Decimal,
    /// Permitted design capacity in cubic yards (`cy`), if published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permitted_capacity_cy: Option<Decimal>,
    /// Plausible calendar closure year (if present and ≤ 2200); outliers > 2200 refuse with `FWASTE-REF-905`!
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure_year: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    pub header_shift_repaired: bool,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Parse raw CalRecycle `SWIS` bytes (UTF-16LE no-BOM + shifted header after `"ZIP Code"` via `ADR-DATA-03` Rule 1)
/// into typed [`CaSwisRecord`]s (`BD-043`).
pub fn parse_ca_swis_export(
    raw_bytes: &[u8],
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<CaSwisRecord>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    let table = parse_swis_with_dialect(raw_bytes)?;
    if table.rows.is_empty() {
        return Err(IngestError::Usage(
            "SWIS export contains zero data rows".into(),
        ));
    }

    let mut out = Vec::with_capacity(table.rows.len());
    for (idx, row) in table.rows.iter().enumerate() {
        let get = |keys: &[&str]| -> Option<String> {
            for k in keys {
                if let Some(v) = row.get(*k) {
                    let t = v.trim();
                    if !t.is_empty() {
                        return Some(t.to_string());
                    }
                }
            }
            None
        };
        let swis_number = get(&["SWIS Number", "SWIS No", "swis_number"]).ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("SWIS row {} missing SWIS Number column", idx + 1),
            )
        })?;
        let site_name = get(&["Site Name", "Name", "site_name"]).ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("SWIS row {} missing Site Name column", idx + 1),
            )
        })?;
        let county = get(&["County", "county"]).unwrap_or_default();
        let owner_name = get(&["Owner", "Owner Name", "owner_name"]).unwrap_or_default();
        let operator_name = get(&["Operator", "Operator Name", "operator_name"])
            .unwrap_or_else(|| owner_name.clone());

        let rem_raw = get(&[
            "Remaining Capacity",
            "Remaining Capacity (cu yds)",
            "remaining_capacity_cy",
        ])
        .ok_or_else(|| {
            IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "SWIS row {} ({swis_number}) missing Remaining Capacity",
                    idx + 1
                ),
            )
        })?;
        let remaining_capacity_cy = parse_nonneg_decimal("remaining_capacity_cy", &rem_raw)?;

        let permitted_capacity_cy = match get(&[
            "Capacity",
            "Permitted Capacity",
            "Max Permitted Capacity (cu yds)",
            "permitted_capacity_cy",
        ]) {
            Some(v) => Some(parse_nonneg_decimal("permitted_capacity_cy", &v)?),
            None => None,
        };

        let closure_year = match get(&["Closure Year", "Estimated Closure Year", "closure_year"]) {
            Some(raw_yr) => {
                let yr: u16 = raw_yr.parse().map_err(|e| {
                    IngestError::Usage(format!(
                        "SWIS row {} ({swis_number}) invalid closure year {raw_yr:?}: {e}",
                        idx + 1
                    ))
                })?;
                Some(validate_closure_year_claim(
                    &format!("swis:{swis_number}:closure"),
                    yr,
                )?)
            }
            None => None,
        };

        let location = match (
            get(&["Latitude", "latitude"]),
            get(&["Longitude", "longitude"]),
        ) {
            (Some(lat_s), Some(lon_s)) => {
                let lat_e6 = parse_deg_to_microdeg(&lat_s)?;
                let lon_e6 = parse_deg_to_microdeg(&lon_s)?;
                Some(GeoPoint::new(lat_e6, lon_e6, Country::Us)?)
            }
            _ => None,
        };

        out.push(CaSwisRecord {
            swis_number,
            site_name,
            county,
            owner_name,
            operator_name,
            remaining_capacity_cy,
            permitted_capacity_cy,
            closure_year,
            location,
            header_shift_repaired: table.header_shift_repaired,
            valid_from,
            known_from,
            source_snapshot: source_snapshot.to_string(),
        });
    }
    Ok(out)
}

impl CaSwisRecord {
    /// Convert SWIS remaining airspace (`cy`) to a [`SetMember`] in short tons (`st`) using `auf_st_per_cy`
    /// (defaults to `OPEN-TWIN-1` `[0.40, 0.90]` st/cy when `None`).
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
        let interval = mass_st.to_quantity_interval(scale, "st", "as_disposed")?;
        Ok(SetMember {
            member: MethodMember {
                site_id: site_id.to_string(),
                interval,
                lineage: ObservationLineage {
                    reporter: "ca.calrecycle.swis".into(),
                    submission_id: format!("swis-{}-{}", self.swis_number, self.valid_from),
                    source_snapshot: self.source_snapshot.clone(),
                    method: QtyMethod::StateReported,
                    scope: MethodScope::SiteDirect,
                    vintage_year: self.valid_from.year() as u16,
                    t3_isolated: false,
                },
            },
            semantics: SetSemantics {
                target: "remaining_capacity".into(),
                interpretation: SetInterpretation::PartialIdentification,
                assumption_set: assumption_set.to_string(),
                dependence_model: "independent_state_registry".into(),
            },
            lineage_class: LineageClass::StateRemaining,
            is_tenant_overlay: false,
        })
    }
}

/// Detect capacity envelope changes between two weekly CalRecycle SWIS snapshots (`ADR-TWIN-14`, `KA-WST-89`, `IW-02`).
pub fn diff_swis_snapshots(
    older: &[CaSwisRecord],
    newer: &[CaSwisRecord],
    known_from: TxTime,
    source_snapshot: &str,
) -> IngestResult<Vec<EnvelopeEvent>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    let old_map: BTreeMap<&str, &CaSwisRecord> =
        older.iter().map(|r| (r.swis_number.as_str(), r)).collect();
    let mut events = Vec::new();
    for new_rec in newer {
        if let Some(old_rec) = old_map.get(new_rec.swis_number.as_str()) {
            let old_r = Ratio::from_decimal(old_rec.remaining_capacity_cy)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            let new_r = Ratio::from_decimal(new_rec.remaining_capacity_cy)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            let delta = new_r
                .checked_sub(old_r)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            if delta != Ratio::ZERO {
                events.push(EnvelopeEvent {
                    event_id: format!(
                        "swis-diff:{}:{}->{}",
                        new_rec.swis_number, old_rec.valid_from, new_rec.valid_from
                    ),
                    site_id: format!("site:ca-swis:{}", new_rec.swis_number),
                    kind: EnvelopeEventKind::SwisSnapshotDiff,
                    delta_capacity: ratio_to_decimal(delta, 2, Rounding::HalfEven)?,
                    effective: new_rec.valid_from,
                    known_from,
                    source_snapshot: source_snapshot.to_string(),
                });
            }
        }
    }
    Ok(events)
}

/// One parsed disposal row from California CalRecycle `RDRS` (`BD-043`, short tons `st`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaRdrsDisposalRecord {
    pub swis_number: String,
    pub reporting_year: u16,
    pub quarter: u8,
    pub disposal_tons_st: Decimal,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Parse CalRecycle `RDRS` quarterly disposal CSV (`swis_number,reporting_year,quarter,disposal_tons_st`).
pub fn parse_ca_rdrs_csv(
    csv_text: &str,
    source_snapshot: &str,
    valid_from: Date,
    known_from: TxTime,
) -> IngestResult<Vec<CaRdrsDisposalRecord>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    let table = parse_delimited(csv_text, ',')?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "CA RDRS CSV requires header + at least one row".into(),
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
                format!("CA RDRS CSV missing required column {name:?}"),
            )
            .into()
        })
    };
    let i_swis = col("swis_number")?;
    let i_yr = col("reporting_year")?;
    let i_q = col("quarter")?;
    let i_tons = col("disposal_tons_st")?;

    let mut out = Vec::with_capacity(table.len() - 1);
    for (idx, r) in table.iter().skip(1).enumerate() {
        if r.len() != table[0].len() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "CA RDRS row {} has {} columns vs {} headers",
                    idx + 1,
                    r.len(),
                    table[0].len()
                ),
            )
            .into());
        }
        let swis_number = r[i_swis].trim().to_string();
        if swis_number.is_empty() {
            return Err(IngestError::Usage(format!(
                "CA RDRS row {} has empty swis_number",
                idx + 1
            )));
        }
        let reporting_year: u16 = r[i_yr].trim().parse().map_err(|e| {
            IngestError::Usage(format!(
                "CA RDRS row {} invalid reporting_year: {e}",
                idx + 1
            ))
        })?;
        let quarter: u8 = r[i_q].trim().parse().map_err(|e| {
            IngestError::Usage(format!("CA RDRS row {} invalid quarter: {e}", idx + 1))
        })?;
        if !(1..=4).contains(&quarter) {
            return Err(IngestError::Usage(format!(
                "CA RDRS row {} quarter {quarter} must be in 1..=4",
                idx + 1
            )));
        }
        let disposal_tons_st = parse_nonneg_decimal("disposal_tons_st", &r[i_tons])?;
        out.push(CaRdrsDisposalRecord {
            swis_number,
            reporting_year,
            quarter,
            disposal_tons_st,
            valid_from,
            known_from,
            source_snapshot: source_snapshot.to_string(),
        });
    }
    Ok(out)
}

/// Aggregate RDRS quarterly disposal records to exact annual short-ton totals per `(swis_number, year)`.
/// Rejects duplicate `(swis_number, reporting_year, quarter)` rows to prevent double-counting.
pub fn aggregate_rdrs_annual_st(
    rows: &[CaRdrsDisposalRecord],
) -> IngestResult<BTreeMap<(String, u16), Decimal>> {
    let mut seen_quarters = std::collections::BTreeSet::new();
    let mut totals: BTreeMap<(String, u16), Ratio> = BTreeMap::new();
    for r in rows {
        if !seen_quarters.insert((r.swis_number.as_str(), r.reporting_year, r.quarter)) {
            return Err(IngestError::Usage(format!(
                "duplicate CA RDRS quarter ({}, {}, Q{}) would double-count disposal",
                r.swis_number, r.reporting_year, r.quarter
            )));
        }
        let v = Ratio::from_decimal(r.disposal_tons_st)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let entry = totals
            .entry((r.swis_number.clone(), r.reporting_year))
            .or_insert(Ratio::ZERO);
        *entry = entry
            .checked_add(v)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
    }
    let mut out = BTreeMap::new();
    for (k, v) in totals {
        out.insert(k, ratio_to_decimal(v, 2, Rounding::HalfEven)?);
    }
    Ok(out)
}

// ============================================================================
// KA-WST-76: CA Bench Evaluator (Units Restatement rev 2)
// ============================================================================

/// Revision selector for `KA-WST-76` (`ADR-VER-06`, Units Restatement rev 2).
///
/// Selecting the superseded `Rev1StaleMetric` revision is ALWAYS refused even if numeric values match!
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KaWst76Revision {
    /// Superseded rev-1 reading that wrote `"t/cy"` ambiguously as metric tonnes — REFUSED!
    Rev1StaleMetric,
    /// Active rev-2 reading under Units Restatement (`st` and `st/cy` short tons).
    Rev2ShortTonRestated,
}

/// One site in the California `KA-WST-76` benchmark fixture (`BD-043`, B4 §1.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaBenchKa76Site {
    pub site_id: String,
    /// Implied in-place density (`st/cy` under rev 2).
    pub implied_density: Decimal,
    /// Explicit unit string — MUST be `"st/cy"` under rev 2 (metric `"t/cy"` is refused!).
    pub density_unit: String,
    /// Optional two-method remaining capacity inputs for the 20 intersection-eligible sites (in M st).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_remaining_mcy: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghgrp_remaining_lo_mst: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghgrp_remaining_hi_mst: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_rate_mst: Option<Decimal>,
}

/// Summary of the `KA-WST-76` California benchmark (`BD-043`, B4 §1.0, X1 cross-exam).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaBenchKa76Summary {
    pub revision: KaWst76Revision,
    pub density_unit: String,
    pub density_site_count: u64,
    pub implied_density_p10: Decimal,
    pub implied_density_p50: Decimal,
    pub implied_density_p90: Decimal,
    pub intersection_eligible_count: u64,
    pub surviving_nonempty_count: u64,
    pub empty_intersection_count: u64,
    pub total_unordered_pairs: u64,
    pub robust_ordered_pairs: u64,
    pub indeterminate_pairs: u64,
    pub empty_site_ids: Vec<String>,
}

/// Evaluate a supplied California interval fixture (`BD-043`, Units Restatement rev 2).
/// These decimal inputs do not establish the provenance or units of the B4 archive.
/// See [`super::known_answers`] for the independent signed reconstruction from disposal rows.
///
/// Enforces:
/// - Active revision must be [`KaWst76Revision::Rev2ShortTonRestated`] (stale rev 1 is refused even when numbers match!);
/// - Every site's `density_unit` must be `"st/cy"` (metric `"t/cy"` is refused with `FWASTE-REF-906`!).
/// - Intersects `StateReported` (`state_remaining_mcy × [0.50, 0.90] st/cy`) with `GhgrpCapacityMinusCumulative`
///   via `compile_quantity_set_intersect`, counts empty contradictions (`FWASTE-REF-904`), and counts exact
///   pairwise robust life ordering across all `C(surviving, 2)` unordered pairs.
pub fn evaluate_ca_bench_ka76(
    revision: KaWst76Revision,
    sites: &[CaBenchKa76Site],
) -> IngestResult<CaBenchKa76Summary> {
    if revision != KaWst76Revision::Rev2ShortTonRestated {
        return Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            "KA-WST-76 rev 1 is superseded by Units Restatement rev 2 (short tons st/cy); stale revision refused (ADR-VER-06)",
        )
        .with_evidence(format!("requested_revision={revision:?}"))
        .into());
    }
    if sites.is_empty() {
        return Err(IngestError::Usage(
            "KA-WST-76 bench requires at least one CA site".into(),
        ));
    }

    let auf_ca = RationalInterval::new(
        Ratio::new(50, 100).map_err(|e| IngestError::Usage(e.to_string()))?,
        Ratio::new(90, 100).map_err(|e| IngestError::Usage(e.to_string()))?,
    )?;

    let mut densities: Vec<Ratio> = Vec::with_capacity(sites.len());
    let mut eligible = 0u64;
    let mut empty_sites: Vec<String> = Vec::new();
    let mut surviving_lives: Vec<(String, RationalInterval)> = Vec::new();

    for s in sites {
        if s.density_unit.trim() != "st/cy" {
            return Err(IngestRefusal::new(
                codes::REF_NO_AUF_CONVERSION,
                format!(
                    "KA-WST-76 rev 2 requires short-ton density unit \"st/cy\", got {:?} on site {} \
                     (metric tonnes t/cy fail Units Restatement rev 2)",
                    s.density_unit, s.site_id
                ),
            )
            .with_evidence(format!("site_id={}, density_unit={}", s.site_id, s.density_unit))
            .into());
        }
        let d = Ratio::from_decimal(s.implied_density)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if d <= Ratio::ZERO {
            return Err(IngestError::Usage(format!(
                "site {} implied_density must be > 0",
                s.site_id
            )));
        }
        densities.push(d);

        if let (Some(st_mcy), Some(g_lo), Some(g_hi), Some(a_mst)) = (
            s.state_remaining_mcy,
            s.ghgrp_remaining_lo_mst,
            s.ghgrp_remaining_hi_mst,
            s.annual_rate_mst,
        ) {
            eligible += 1;
            let state_mass = convert_volume_to_mass_with_auf(
                RationalInterval::exact_decimal(st_mcy)?,
                Some(auf_ca),
                false,
            )?;
            let state_mem = SetMember {
                member: MethodMember {
                    site_id: s.site_id.clone(),
                    interval: state_mass.to_quantity_interval(4, "Mst", "as_disposed")?,
                    lineage: ObservationLineage {
                        reporter: "ca.calrecycle.swis".into(),
                        submission_id: format!("swis-2026-{}", s.site_id),
                        source_snapshot: "snap:ca-swis-2026-11-30".into(),
                        method: QtyMethod::StateReported,
                        scope: MethodScope::SiteDirect,
                        vintage_year: 2026,
                        t3_isolated: false,
                    },
                },
                semantics: SetSemantics {
                    target: "remaining_capacity".into(),
                    interpretation: SetInterpretation::PartialIdentification,
                    assumption_set: "ca-bench-rev2".into(),
                    dependence_model: "independent_state_registry".into(),
                },
                lineage_class: LineageClass::StateRemaining,
                is_tenant_overlay: false,
            };
            let ghgrp_mem = SetMember {
                member: MethodMember {
                    site_id: s.site_id.clone(),
                    interval: QuantityInterval::new(g_lo, g_hi, "Mst", "as_disposed")?,
                    lineage: ObservationLineage {
                        reporter: "epa.ghgrp".into(),
                        submission_id: format!("ghgrp-2023-{}", s.site_id),
                        source_snapshot: "snap:ghgrp-2023".into(),
                        method: QtyMethod::GhgrpCapacityMinusCumulative,
                        scope: MethodScope::SiteDirect,
                        vintage_year: 2023,
                        t3_isolated: false,
                    },
                },
                semantics: SetSemantics {
                    target: "remaining_capacity".into(),
                    interpretation: SetInterpretation::CertifiedEnclosure,
                    assumption_set: "ca-bench-rev2".into(),
                    dependence_model: "independent_federal_registry".into(),
                },
                lineage_class: LineageClass::GhgrpCapacityMinusCumulative,
                is_tenant_overlay: false,
            };

            let qset = compile_quantity_set_intersect(
                &s.site_id,
                TwinMeasurand::RemainingCapacity,
                vec![state_mem, ghgrp_mem],
                4,
            )?;
            match qset.require_non_empty_interval() {
                Ok(inter) => {
                    let life = inter
                        .as_rational()?
                        .checked_div_positive(RationalInterval::exact_decimal(a_mst)?)?;
                    surviving_lives.push((s.site_id.clone(), life));
                }
                Err(IngestError::Refused(r)) if r.code == codes::REF_EMPTY_INTERSECTION => {
                    empty_sites.push(s.site_id.clone());
                }
                Err(other) => return Err(other),
            }
        }
    }

    densities.sort();
    let p10 = exact_quantile(&densities, 1, 10)?;
    let p50 = exact_quantile(&densities, 1, 2)?;
    let p90 = exact_quantile(&densities, 9, 10)?;

    let mut total_pairs = 0u64;
    let mut robust_pairs = 0u64;
    let mut indet_pairs = 0u64;
    for i in 0..surviving_lives.len() {
        for j in (i + 1)..surviving_lives.len() {
            total_pairs += 1;
            match compare_life_intervals(surviving_lives[i].1, surviving_lives[j].1) {
                IntervalOrder::StrictlyLess | IntervalOrder::StrictlyGreater => robust_pairs += 1,
                IntervalOrder::Indeterminate => indet_pairs += 1,
            }
        }
    }

    Ok(CaBenchKa76Summary {
        revision,
        density_unit: "st/cy".into(),
        density_site_count: sites.len() as u64,
        implied_density_p10: ratio_to_decimal(p10, 2, Rounding::HalfEven)?,
        implied_density_p50: ratio_to_decimal(p50, 2, Rounding::HalfEven)?,
        implied_density_p90: ratio_to_decimal(p90, 2, Rounding::HalfEven)?,
        intersection_eligible_count: eligible,
        surviving_nonempty_count: surviving_lives.len() as u64,
        empty_intersection_count: empty_sites.len() as u64,
        total_unordered_pairs: total_pairs,
        robust_ordered_pairs: robust_pairs,
        indeterminate_pairs: indet_pairs,
        empty_site_ids: empty_sites,
    })
}

// ============================================================================
// End-to-End MVC-0 TwinCard Compiler (BD-043, §37)
// ============================================================================

/// Source freshness descriptor checked prior to compiling a [`TwinCard`] (`ADR-TWIN-12`, `FWASTE-REF-231`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFreshness<'a> {
    pub source_id: &'a str,
    pub last_valid: Date,
    pub max_age_days: i64,
}

/// Input bundle for compiling one MVC-0 [`TwinCard`] (`BD-043`).
pub struct TwinCardInputs<'a> {
    pub site: Site,
    pub owners: &'a OwnerAliasTable,
    pub raw_owner_fallback: &'a str,
    pub envelope: &'a CapacityEnvelope,
    pub ghgrp_hist: &'a [FacilityYearTotal],
    pub ghgrp_annual: AnnualTableInput<'a>,
    pub ghgrp_submission_id: &'a str,
    pub ghgrp_snapshot: &'a str,
    pub ghgrp_vintage_year: u16,
    /// Additional non-GHGRP remaining-capacity members (e.g. TX AS-187 or CA SWIS, plus optional third lineage).
    pub extra_capacity_members: Vec<SetMember>,
    pub annual_tons_st: QuantityInterval,
    pub density_prior_st_per_cy: QuantityInterval,
    pub assumption_set: &'a str,
    pub source_freshness: &'a [SourceFreshness<'a>],
    pub as_of_valid: Date,
    pub as_known_at: TxTime,
}

/// A contradiction on a card and the evidence that would settle it (`ADR-TWIN-16`).
///
/// It carries no cost, delay or score, because compiling a card estimates none of them. Someone who has
/// estimated them adds the task to the work queue as a [`ProcurementTask`](super::quantity_set::ProcurementTask).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenTask {
    pub id: String,
    pub kind: ContradictionKind,
    pub site: String,
    pub resolver: String,
}

/// Complete MVC-0 per-landfill twin card (`BD-043`, plan §37.1–§37.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwinCard {
    pub site: Site,
    pub as_of_valid: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub as_known_at: TxTime,
    pub dated_owners: Vec<DatedOwnerEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_owner_entity: Option<String>,
    pub envelope_snapshot: EnvelopeSnapshot,
    pub cumulative_disposal: CumulativeCompilation,
    pub remaining_capacity: QuantitySet,
    pub annual_tons: QuantityInterval,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_years: Option<QuantityInterval>,
    pub density_prior: QuantityInterval,
    pub coverage_tier: CoverageTier,
    pub contradictions: Vec<TwinContradiction>,
    pub procurement_tasks: Vec<OpenTask>,
    /// Disclosure-safe summary line checked against `FWASTE-REF-492`.
    pub summary_statement: String,
    /// Always `NoClaimFlags::NONE` (`capacity_disclosure_claim = false`, §37.7).
    pub no_claim: NoClaimFlags,
}

/// Compile one MVC-0 [`TwinCard`] end-to-end (`BD-043`), integrating `BD-040` (`Site`), `BD-046` (dated owners),
/// `BD-041` (`W(t) = hist ∪ annual` in short tons `st`), `BD-042` (`QuantitySet` + `CapacityEnvelope`), and
/// TX/CA state members — propagating `FWASTE-REF-231` unchanged on stale sources and enforcing `INV-P13`.
pub fn compile_mvc0_twin_card(inputs: TwinCardInputs<'_>) -> IngestResult<TwinCard> {
    inputs.site.validate()?;
    if inputs.envelope.site_id != inputs.site.id {
        return Err(IngestError::Usage(format!(
            "envelope site_id {:?} does not match site {:?}",
            inputs.envelope.site_id, inputs.site.id
        )));
    }
    if inputs.annual_tons_st.unit.trim() != "st" {
        return Err(IngestRefusal::new(
            codes::REF_NO_AUF_CONVERSION,
            format!(
                "site {}: annual_tons_st requires short-ton unit \"st\", got {:?}",
                inputs.site.id, inputs.annual_tons_st.unit
            ),
        )
        .into());
    }
    if inputs.density_prior_st_per_cy.unit.trim() != "st/cy" {
        return Err(IngestRefusal::new(
            codes::REF_NO_AUF_CONVERSION,
            format!(
                "site {}: density_prior_st_per_cy requires unit \"st/cy\", got {:?}",
                inputs.site.id, inputs.density_prior_st_per_cy.unit
            ),
        )
        .into());
    }

    // 1. Check all source staleness clocks (propagates FWASTE-REF-231 unchanged!).
    for sf in inputs.source_freshness {
        check_staleness_clock(
            sf.source_id,
            sf.last_valid,
            inputs.as_of_valid,
            sf.max_age_days,
        )?;
    }

    // 2. Bitemporal owner lookup (INV-P13) + alias fallback.
    let dated_owners: Vec<DatedOwnerEdge> = inputs
        .owners
        .owners_as_of(&inputs.site.id, inputs.as_of_valid, inputs.as_known_at)
        .into_iter()
        .cloned()
        .collect();
    let fallback_owner_entity = if dated_owners.is_empty() {
        inputs
            .owners
            .resolve_alias(inputs.raw_owner_fallback)
            .map(|r| r.entity_id)
    } else {
        None
    };

    // 3. Evaluate capacity envelope at bitemporal cut (ADR-TWIN-14, INV-P13, KA-WST-89).
    let env_snap = inputs
        .envelope
        .evaluate_as_of(inputs.as_of_valid, inputs.as_known_at, 2)?;
    let env_c_st = if env_snap.staleness_widened_capacity.unit == "st" {
        env_snap.staleness_widened_capacity.as_rational()?
    } else if env_snap.staleness_widened_capacity.unit == "t" {
        let r = env_snap.staleness_widened_capacity.as_rational()?;
        RationalInterval::new(
            metric_tonnes_to_short_tons(r.lo)?,
            metric_tonnes_to_short_tons(r.hi)?,
        )?
    } else if env_snap.staleness_widened_capacity.unit == "cy" {
        let r = env_snap.staleness_widened_capacity.as_rational()?;
        let auf = inputs.density_prior_st_per_cy.as_rational()?;
        convert_volume_to_mass_with_auf(r, Some(auf), false)?
    } else {
        return Err(IngestRefusal::new(
            codes::REF_NO_AUF_CONVERSION,
            format!(
                "unsupported envelope unit {:?} on site {}",
                env_snap.staleness_widened_capacity.unit, inputs.site.id
            ),
        )
        .into());
    };

    // 4. Compile cumulative disposal W(t) = hist ∪ annual (enforces FWASTE-REF-260 & duplicate quarantine!).
    let (cum_comp, w_metric_t) =
        compile_cumulative_disposal(&inputs.site.id, inputs.ghgrp_hist, inputs.ghgrp_annual)?;
    let w_st = RationalInterval::new(
        metric_tonnes_to_short_tons(w_metric_t.lo)?,
        metric_tonnes_to_short_tons(w_metric_t.hi)?,
    )?;

    let a_st = inputs.annual_tons_st.as_rational()?;
    let (ghgrp_eval, _raw_r, _ghgrp_life) = compute_remaining_and_life(
        &inputs.site.id,
        env_c_st,
        w_st,
        a_st,
        "st",
        "as_disposed",
        2,
    )?;

    let mut contradictions = cum_comp.contradictions.clone();
    contradictions.extend(ghgrp_eval.contradictions.clone());

    // 5. Build QuantitySet for remaining capacity (GHGRP C - W member + state/third-lineage members).
    let mut members: Vec<SetMember> = Vec::with_capacity(1 + inputs.extra_capacity_members.len());
    if let Some(phys_r) = ghgrp_eval.physical_remaining {
        members.push(SetMember {
            member: MethodMember {
                site_id: inputs.site.id.clone(),
                interval: phys_r,
                lineage: ObservationLineage {
                    reporter: "epa.ghgrp".into(),
                    submission_id: inputs.ghgrp_submission_id.to_string(),
                    source_snapshot: inputs.ghgrp_snapshot.to_string(),
                    method: QtyMethod::GhgrpCapacityMinusCumulative,
                    scope: MethodScope::SiteDirect,
                    vintage_year: inputs.ghgrp_vintage_year,
                    t3_isolated: false,
                },
            },
            semantics: SetSemantics {
                target: "remaining_capacity".into(),
                interpretation: SetInterpretation::PartialIdentification,
                assumption_set: inputs.assumption_set.to_string(),
                dependence_model: "independent_federal_registry".into(),
            },
            lineage_class: LineageClass::GhgrpCapacityMinusCumulative,
            is_tenant_overlay: false,
        });
    }
    members.extend(inputs.extra_capacity_members);

    if members.is_empty() {
        return Err(IngestError::Usage(format!(
            "site {}: no non-negative remaining-capacity members available to construct QuantitySet",
            inputs.site.id
        )));
    }

    let remaining_capacity = compile_quantity_set_intersect(
        &inputs.site.id,
        TwinMeasurand::RemainingCapacity,
        members,
        2,
    )?;
    contradictions.extend(remaining_capacity.contradictions.clone());

    let life_years = match &remaining_capacity.result {
        SetResult::SingleMember { interval } | SetResult::Intersection { interval } => {
            let l = interval.as_rational()?.checked_div_positive(a_st)?;
            Some(l.to_quantity_interval(2, "yr", "interval_life")?)
        }
        SetResult::Fused { hull, .. } => {
            let l = hull.as_rational()?.checked_div_positive(a_st)?;
            Some(l.to_quantity_interval(2, "yr", "interval_life")?)
        }
        SetResult::EmptyContradiction { .. } => None,
    };

    // 6. Name the evidence that would settle each contradiction (ADR-TWIN-16).
    let mut procurement_tasks = Vec::with_capacity(contradictions.len());
    for (idx, c) in contradictions.iter().enumerate() {
        let resolver = match c.kind {
            ContradictionKind::EmptyIntersection => "obtain_permit_document_or_dem_epoch",
            ContradictionKind::NegativeRemaining | ContradictionKind::CapacityBelowCumulative => {
                "pull_state_permit_expansion_and_swis_diff"
            }
            ContradictionKind::DuplicateYearDisagreement => "reconcile_ghgrp_subpart_hh_submission",
            ContradictionKind::UnitAsRateField => "audit_reported_compaction_unit_vs_rate",
            ContradictionKind::CoordinateDefect => "verify_facility_footprint_geometry",
            ContradictionKind::OwnerMismatch => "check_sec_8k_and_doj_decree",
        };
        procurement_tasks.push(OpenTask {
            id: format!("task:{}:{:02}", inputs.site.id, idx + 1),
            kind: c.kind,
            site: inputs.site.id.clone(),
            resolver: resolver.into(),
        });
    }

    let summary_statement = match &remaining_capacity.result {
        SetResult::SingleMember { interval } | SetResult::Intersection { interval } => format!(
            "admissible set [{}..{}] {} ({}); not a capacity disclosure",
            interval.lo, interval.hi, interval.unit, interval.basis
        ),
        SetResult::Fused { hull, .. } => format!(
            "admissible fused set [{}..{}] {} ({}); not a capacity disclosure",
            hull.lo, hull.hi, hull.unit, hull.basis
        ),
        SetResult::EmptyContradiction { .. } => {
            "admissible set empty (typed contradiction with conflicting members preserved); not a capacity disclosure".into()
        }
    };
    check_capacity_wording(&summary_statement)?;

    let coverage_tier = remaining_capacity.coverage_tier;
    Ok(TwinCard {
        site: inputs.site,
        as_of_valid: inputs.as_of_valid,
        as_known_at: inputs.as_known_at,
        dated_owners,
        fallback_owner_entity,
        envelope_snapshot: env_snap,
        cumulative_disposal: cum_comp,
        remaining_capacity,
        annual_tons: inputs.annual_tons_st,
        life_years,
        density_prior: inputs.density_prior_st_per_cy,
        coverage_tier,
        contradictions,
        procurement_tasks,
        summary_statement,
        no_claim: NoClaimFlags::NONE,
    })
}

fn parse_nonneg_decimal(field: &str, raw: &str) -> IngestResult<Decimal> {
    let cleaned = raw.trim().replace(',', "");
    let d = Decimal::parse(&cleaned)
        .map_err(|e| IngestError::Usage(format!("invalid decimal for {field} ({raw:?}): {e}")))?;
    let r = Ratio::from_decimal(d).map_err(|e| IngestError::Usage(e.to_string()))?;
    if r < Ratio::ZERO {
        return Err(IngestError::Usage(format!(
            "negative value {raw:?} rejected for {field}"
        )));
    }
    Ok(d)
}

fn parse_deg_to_microdeg(raw: &str) -> IngestResult<i32> {
    let d = Decimal::parse(raw.trim())
        .map_err(|e| IngestError::Usage(format!("invalid coordinate {raw:?}: {e}")))?;
    let r = Ratio::from_decimal(d).map_err(|e| IngestError::Usage(e.to_string()))?;
    let scaled = r
        .checked_mul(Ratio::int(1_000_000).map_err(|e| IngestError::Usage(e.to_string()))?)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    let v = scaled.round(Rounding::HalfEven);
    i32::try_from(v).map_err(|_| IngestError::Usage(format!("coordinate {raw:?} overflows i32")))
}

fn exact_quantile(sorted: &[Ratio], p_num: i128, p_den: i128) -> IngestResult<Ratio> {
    if sorted.is_empty() {
        return Err(IngestError::Usage("empty slice".into()));
    }
    if p_den <= 0 || p_num < 0 || p_num > p_den {
        return Err(IngestError::Usage(format!(
            "invalid quantile {p_num}/{p_den}"
        )));
    }
    if sorted.len() == 1 {
        return Ok(sorted[0]);
    }
    let n_minus_1 = (sorted.len() - 1) as i128;
    let pos_num = p_num * n_minus_1;
    let lo_idx = (pos_num / p_den) as usize;
    let rem = pos_num % p_den;
    if rem == 0 || lo_idx + 1 >= sorted.len() {
        Ok(sorted[lo_idx])
    } else {
        let frac = Ratio::new(rem, p_den).map_err(|e| IngestError::Usage(e.to_string()))?;
        let diff = sorted[lo_idx + 1]
            .checked_sub(sorted[lo_idx])
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let step = diff
            .checked_mul(frac)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        sorted[lo_idx]
            .checked_add(step)
            .map_err(|e| IngestError::Usage(e.to_string()))
    }
}
