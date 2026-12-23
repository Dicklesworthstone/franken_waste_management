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
    /// Remaining capacity as the state prints it in short tons: its cubic yards at the operator's own density.
    pub reported_remaining_st: Decimal,
    /// Operator-reported remaining life in years, where one is given. The table writes the state's "<1" as 0.5. For
    /// comparison only: it is never emitted as a life.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_years_remaining: Option<Decimal>,
    /// Operator-reported compaction density in `lb/cy`: a prior, never a fact.
    pub reported_compaction_lb_cy: Decimal,
    /// The state's regulated-entity number, where its facility list has the permit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regulated_entity: Option<String>,
    /// The list has this permit number under another amendment letter only.
    pub listed_under_other_amendment: bool,
    /// Integer-microdegree location, read under the TX 2-dp dialect (`ADR-DATA-03` Rule 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    /// Horizontal uncertainty of `location` in metres (at least 750 m at two decimal places).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizontal_uncertainty_m: Option<u32>,
    pub quantized_two_dp: bool,
    /// Why there is no `location`. The state's list has longitudes without their minus sign, and they are not mended here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_missing: Option<String>,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Read the table of Texas landfills that the P02 step cuts from the state's AS-187 report and its facility list.
///
/// The state publishes AS-187 as a PDF. The table has one row a permit, with the columns `permit, site_name, county,
/// tons_fyYYYY_st, rem_cy, rate_lb_cy, rem_tons_st, rem_yrs, list_match, rn, list_lat, list_lon` among others, and its
/// fiscal year is in the tonnage column's name. It names no owner. A row whose coordinate is missing or outside Texas
/// keeps its figures and says why it has no location; anything else that does not read refuses the whole table.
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
    let quarantined = |cause: String| -> IngestError {
        IngestRefusal::new(codes::REF_QUARANTINED, format!("TX AS-187 {cause}")).into()
    };
    let table = parse_delimited(csv_text, ',')?;
    if table.len() < 2 {
        return Err(IngestError::Usage(
            "TX AS-187 CSV requires a header row and at least one data row".into(),
        ));
    }
    let headers: Vec<String> = table[0]
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();
    let col = |name: &str| -> IngestResult<usize> {
        let mut at = headers.iter().enumerate().filter(|(_, h)| *h == name);
        match (at.next(), at.next()) {
            (Some((i, _)), None) => Ok(i),
            (None, _) => Err(quarantined(format!(
                "table has no column {name:?}; it reads the one cut from the state's report and facility list"
            ))),
            _ => Err(quarantined(format!("table repeats the column {name:?}"))),
        }
    };
    let years: Vec<(usize, u16)> = headers
        .iter()
        .enumerate()
        .filter_map(|(i, h)| {
            let year = h.strip_prefix("tons_fy")?.strip_suffix("_st")?;
            (year.len() == 4).then(|| year.parse().ok().map(|y| (i, y)))?
        })
        .collect();
    let [(i_tons, fiscal_year)] = years[..] else {
        return Err(quarantined(format!(
            "table needs one tonnage column named tons_fyYYYY_st and has {}",
            years.len()
        )));
    };
    let i_permit = col("permit")?;
    let i_name = col("site_name")?;
    let i_county = col("county")?;
    let i_cy = col("rem_cy")?;
    let i_rate = col("rate_lb_cy")?;
    let i_st = col("rem_tons_st")?;
    let i_years = col("rem_yrs")?;
    let i_match = col("list_match")?;
    let i_rn = col("rn")?;
    let i_lat = col("list_lat")?;
    let i_lon = col("list_lon")?;

    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(table.len() - 1);
    for (n, r) in table.iter().enumerate().skip(1) {
        if r.len() != headers.len() {
            return Err(quarantined(format!(
                "row {n} has {} columns under {} headers",
                r.len(),
                headers.len()
            )));
        }
        let permit_id = r[i_permit].trim().to_string();
        let site_name = r[i_name].trim().to_string();
        if permit_id.is_empty() || site_name.is_empty() {
            return Err(quarantined(format!("row {n} has no permit or no name")));
        }
        if !seen.insert(permit_id.to_ascii_uppercase()) {
            return Err(quarantined(format!(
                "row {n} repeats the permit {permit_id}"
            )));
        }
        let listed_under_other_amendment = match r[i_match].trim() {
            "exact" | "none" => false,
            "base_permit" => true,
            other => {
                return Err(quarantined(format!(
                    "row {n} has an unknown list match {other:?}"
                )));
            }
        };
        let (lat, lon) = (r[i_lat].trim(), r[i_lon].trim());
        let placed = if lat.is_empty() || lon.is_empty() {
            Err("the state's facility list gives no coordinate for this permit".to_string())
        } else {
            match parse_tx_coord_with_dialect(lat, lon) {
                Ok(at) => Ok((
                    GeoPoint::new(
                        parse_deg_to_microdeg(lat)?,
                        parse_deg_to_microdeg(lon)?,
                        Country::Us,
                    )?,
                    at,
                )),
                Err(e) => Err(e.to_string()),
            }
        };
        let (location, horizontal_uncertainty_m, quantized_two_dp, location_missing) = match placed
        {
            Ok((point, at)) => (
                Some(point),
                Some(at.horizontal_uncertainty_m),
                at.quantized_two_dp,
                None,
            ),
            Err(why) => (None, None, false, Some(why)),
        };
        let given = |i: usize| Some(r[i].trim()).filter(|v| !v.is_empty());
        out.push(TxAs187Record {
            permit_id,
            site_name,
            county: r[i_county].trim().to_string(),
            fiscal_year,
            annual_tons_st: parse_nonneg_decimal(&headers[i_tons], &r[i_tons])?,
            remaining_cy: parse_nonneg_decimal("rem_cy", &r[i_cy])?,
            reported_remaining_st: parse_nonneg_decimal("rem_tons_st", &r[i_st])?,
            reported_years_remaining: given(i_years)
                .map(|v| parse_nonneg_decimal("rem_yrs", v))
                .transpose()?,
            reported_compaction_lb_cy: parse_nonneg_decimal("rate_lb_cy", &r[i_rate])?,
            regulated_entity: given(i_rn).map(str::to_string),
            listed_under_other_amendment,
            location,
            horizontal_uncertainty_m,
            quantized_two_dp,
            location_missing,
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

/// One disposal activity of a site, from CalRecycle's SWIS site-activity export (`BD-043`, `ADR-DATA-03` Rule 1). A
/// site can have several.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaSwisRecord {
    pub swis_number: String,
    pub site_name: String,
    /// What the state calls the activity, such as "Solid Waste Landfill".
    pub activity: String,
    /// Its operational status, such as "Active" or "Closed".
    pub status: String,
    pub county: String,
    /// EPA's Facility Registry number, where the state gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frs_id: Option<String>,
    /// Remaining airspace in cubic yards, only where the state gives it in cubic yards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining_capacity_cy: Option<Decimal>,
    /// Why there is no `remaining_capacity_cy`: none is given, or it has another unit or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity_missing: Option<String>,
    /// The day the state gives for the remaining capacity. It can be years before the export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured_on: Option<Date>,
    /// Permitted design capacity in cubic yards, under the same rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permitted_capacity_cy: Option<Decimal>,
    /// The year the activity ceased or is expected to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure_year: Option<u16>,
    /// The state's word for that year: "Actual" or "Estimated".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure_basis: Option<String>,
    /// Why a closing date in the export is not in `closure_year` (`FWASTE-REF-905` past 2200).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure_missing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<GeoPoint>,
    pub header_shift_repaired: bool,
    pub valid_from: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// A day as SWIS writes it: `6/30/2023`, or `6/30/2023 12:00:00 AM`.
fn swis_date(raw: &str) -> Option<Date> {
    let mut parts = raw.split_whitespace().next()?.split('/');
    let (m, d, y) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?).ok()
}

/// Read CalRecycle's SWIS site-activity export (`SiteActivityExports`: UTF-16LE without a byte-order mark, and at times
/// a header shifted after "ZIP Code", `ADR-DATA-03` Rule 1).
///
/// It lists every permitted activity in the state. This keeps those in the "Disposal" category and leaves out
/// transfer, composting and the rest. Most disposal rows give no capacity, or a number with no unit, and a few give a
/// rate: those rows stay, without a capacity, and say why. A table without the columns read here is refused, as is one
/// that lists an activity of a site twice.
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
    let quarantined = |cause: String| -> IngestError {
        IngestRefusal::new(codes::REF_QUARANTINED, format!("SWIS {cause}")).into()
    };
    let table = parse_swis_with_dialect(raw_bytes)?;
    if table.rows.is_empty() {
        return Err(IngestError::Usage(
            "SWIS export contains zero data rows".into(),
        ));
    }
    for name in [
        "SWIS Number",
        "Site Name",
        "Activity",
        "Activity Category",
        "Activity Operational Status",
        "Remaining Capacity",
        "Remaining Capacity Date",
        "Max Permit Capacity",
        "Capacity UoM",
        "Cease Operation",
        "Cease Operation Type",
        "EPA Federal RegistryID",
        "Latitude",
        "Longitude",
        "County",
    ] {
        if !table.headers.iter().any(|h| h == name) {
            return Err(quarantined(format!(
                "export has no column {name:?}: this reads the site-activity export (SiteActivityExports)"
            )));
        }
    }

    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (n, row) in table.rows.iter().enumerate() {
        let n = n + 1;
        let get = |name: &str| row[name].trim();
        let given = |name: &str| Some(get(name)).filter(|v| !v.is_empty());
        if get("Activity Category") != "Disposal" {
            continue;
        }
        let need = |name: &str| -> IngestResult<String> {
            given(name)
                .map(str::to_string)
                .ok_or_else(|| quarantined(format!("row {n} has an empty {name:?}")))
        };
        let swis_number = need("SWIS Number")?;
        let site_name = need("Site Name")?;
        let activity = need("Activity")?;
        if !seen.insert((swis_number.clone(), activity.clone())) {
            return Err(quarantined(format!(
                "row {n} lists {activity:?} at {swis_number} again"
            )));
        }

        let in_cubic_yards = get("Capacity UoM") == "Cubic Yards";
        let volume = |name: &str| -> IngestResult<Option<Decimal>> {
            match given(name) {
                Some(v) if in_cubic_yards => parse_nonneg_decimal(name, v).map(Some),
                _ => Ok(None),
            }
        };
        let remaining_capacity_cy = volume("Remaining Capacity")?;
        let capacity_missing = match (
            remaining_capacity_cy,
            given("Remaining Capacity"),
            given("Capacity UoM"),
        ) {
            (Some(_), _, _) => None,
            (None, None, _) => Some("the state gives no remaining capacity".to_string()),
            (None, Some(v), None) => Some(format!("the state gives {v} without a unit")),
            (None, Some(v), Some(unit)) => Some(format!("the state gives {v} in {unit:?}")),
        };
        let day = |name: &str| -> IngestResult<Option<Date>> {
            given(name)
                .map(|v| {
                    swis_date(v)
                        .ok_or_else(|| quarantined(format!("row {n} has {v:?} for {name:?}")))
                })
                .transpose()
        };
        let (closure_year, closure_missing) = match day("Cease Operation")? {
            None => (None, None),
            Some(d) => match validate_closure_year_claim(
                &format!("swis:{swis_number}:closure"),
                d.year() as u16,
            ) {
                Ok(y) => (Some(y), None),
                Err(e) => (None, Some(e.to_string())),
            },
        };
        let location = match (given("Latitude"), given("Longitude")) {
            (Some(lat), Some(lon)) => Some(GeoPoint::new(
                parse_deg_to_microdeg(lat)?,
                parse_deg_to_microdeg(lon)?,
                Country::Us,
            )?),
            _ => None,
        };

        out.push(CaSwisRecord {
            swis_number,
            site_name,
            activity,
            status: get("Activity Operational Status").to_string(),
            county: get("County").to_string(),
            frs_id: given("EPA Federal RegistryID").map(str::to_string),
            remaining_capacity_cy,
            capacity_missing,
            measured_on: day("Remaining Capacity Date")?,
            permitted_capacity_cy: volume("Max Permit Capacity")?,
            closure_year,
            closure_basis: given("Cease Operation Type").map(str::to_string),
            closure_missing,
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
    /// (defaults to `OPEN-TWIN-1` `[0.40, 0.90]` st/cy when `None`). Its vintage is the year the capacity was measured,
    /// where the state gives a day. A row without a capacity in cubic yards has nothing to convert and is refused.
    pub fn to_remaining_capacity_member(
        &self,
        site_id: &str,
        auf_st_per_cy: Option<RationalInterval>,
        assumption_set: &str,
        scale: u8,
    ) -> IngestResult<SetMember> {
        let auf = auf_st_per_cy.unwrap_or_else(open_twin_1_default_auf_st_per_cy);
        let Some(cy) = self.remaining_capacity_cy else {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "{} at {} has no capacity in cubic yards: {}",
                    self.activity,
                    self.swis_number,
                    self.capacity_missing.as_deref().unwrap_or("none is given")
                ),
            )
            .into());
        };
        let vol = RationalInterval::exact_decimal(cy)?;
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
                    vintage_year: self.measured_on.unwrap_or(self.valid_from).year() as u16,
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
///
/// Each activity of a site is compared with itself. The changes are in cubic yards, so they belong in an envelope kept in
/// cubic yards. A capacity that appears or goes between the two is no change in airspace and gives no event.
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
    let old_map: BTreeMap<(&str, &str), &CaSwisRecord> = older
        .iter()
        .map(|r| ((r.swis_number.as_str(), r.activity.as_str()), r))
        .collect();
    let mut events = Vec::new();
    for new_rec in newer {
        let same = old_map.get(&(new_rec.swis_number.as_str(), new_rec.activity.as_str()));
        if let Some(old_rec) = same
            && let (Some(old_cy), Some(new_cy)) =
                (old_rec.remaining_capacity_cy, new_rec.remaining_capacity_cy)
        {
            let old_r =
                Ratio::from_decimal(old_cy).map_err(|e| IngestError::Usage(e.to_string()))?;
            let new_r =
                Ratio::from_decimal(new_cy).map_err(|e| IngestError::Usage(e.to_string()))?;
            let delta = new_r
                .checked_sub(old_r)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            if delta != Ratio::ZERO {
                events.push(EnvelopeEvent {
                    event_id: format!(
                        "swis-diff:{}:{}:{}->{}",
                        new_rec.swis_number,
                        new_rec.activity,
                        old_rec.valid_from,
                        new_rec.valid_from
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

/// The material streams of CalRecycle's RDRS report 3, and whether each is disposal. The rest is
/// material a landfill puts to use, as daily cover, in roads or on slopes, and is not disposal.
const CA_RDRS_STREAMS: [(&str, bool); 14] = [
    ("Landfill Disposal", true),
    ("Disaster Debris Disposal", true),
    ("Designated Waste Disposal", true),
    ("Transformation Disposal", true),
    ("EMSW Conversion Disposal", true),
    ("Other Disposal", true),
    ("Total Green Material ADC", false),
    ("Total Green Material AIC", false),
    ("Total Green Material Construction", false),
    (
        "Total Green Material Landscaping and Erosion Control",
        false,
    ),
    ("Total Non-Green Material ADC", false),
    ("Total Non-Green Material AIC", false),
    ("Total Non-Green Material Construction", false),
    (
        "Total Non-Green Material Landscaping and Erosion Control",
        false,
    ),
];

/// One material stream at one facility over a year, from CalRecycle's RDRS report 3, "Disposal
/// Facility Summary of Total Tons". The report knows a facility by its RDRS number and never gives
/// a SWIS number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaRdrsRecord {
    /// `RD` and the number, as in the facility's label.
    pub rdrs_id: String,
    pub facility: String,
    pub stream: String,
    pub is_disposal: bool,
    pub reporting_year: u16,
    /// Short tons in each quarter. Nothing is there where nothing was reported, which is not zero.
    pub quarters_st: [Option<Decimal>; 4],
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

/// Reads RDRS report 3 as its Export To Excel button gives it by quarter, saved as CSV.
///
/// <https://www2.calrecycle.ca.gov/RecyclingDisposalReporting/Reports/DisposalFacilitesAllocationTons>
pub fn parse_ca_rdrs_export(
    export: &[u8],
    source_snapshot: &str,
    known_from: TxTime,
) -> IngestResult<Vec<CaRdrsRecord>> {
    if source_snapshot.trim().is_empty() {
        return Err(IngestError::Usage(
            "source_snapshot must not be empty".into(),
        ));
    }
    if export.starts_with(b"PK") {
        return Err(IngestError::Usage(
            "the CA RDRS export is still an Excel workbook: save its first sheet as CSV UTF-8"
                .into(),
        ));
    }
    let text = std::str::from_utf8(export)
        .map_err(|e| IngestError::Usage(format!("the CA RDRS export is not UTF-8: {e}")))?;
    let quarantined = |why: String| -> IngestError {
        IngestRefusal::new(codes::REF_QUARANTINED, format!("CA RDRS export {why}")).into()
    };
    let table = parse_delimited(text.trim_start_matches('\u{feff}'), ',')?;
    let Some((header, rows)) = table.split_first().filter(|(_, rows)| !rows.is_empty()) else {
        return Err(quarantined("holds no rows".into()));
    };
    let col = |name: &str| -> IngestResult<usize> {
        header
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(name))
            .ok_or_else(|| quarantined(format!("has no column {name:?}")))
    };
    let label = col("Reporting Entity ( RDRS #)")?;
    let stream = col("Total Tons by Material Stream")?;
    let id = col("RDRSID")?;
    let year = col("Year")?;
    let quarters = [col("Q1")?, col("Q2")?, col("Q3")?, col("Q4")?];

    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(rows.len());
    for (idx, r) in rows.iter().enumerate() {
        let row = idx + 1;
        if r.len() != header.len() {
            return Err(quarantined(format!(
                "row {row} has {} columns against {} in the header",
                r.len(),
                header.len()
            )));
        }
        let rdrs_id = format!("RD{}", r[id].trim());
        // The label ends in the same number, which shows the columns still line up.
        let facility = r[label]
            .trim()
            .strip_suffix(')')
            .and_then(|l| l.strip_suffix(rdrs_id.as_str()))
            .and_then(|l| l.strip_suffix('('))
            .map(str::trim)
            .filter(|name| !name.is_empty() && rdrs_id.len() > 2)
            .ok_or_else(|| {
                quarantined(format!(
                    "row {row} labels its facility {:?} but numbers it {:?}",
                    r[label], r[id]
                ))
            })?;
        let name = r[stream].trim();
        let Some((_, is_disposal)) = CA_RDRS_STREAMS.iter().find(|(known, _)| *known == name)
        else {
            return Err(quarantined(format!(
                "row {row} has a material stream not known to be disposal or reuse: {name:?}"
            )));
        };
        let reporting_year: u16 = r[year]
            .trim()
            .parse()
            .map_err(|e| quarantined(format!("row {row} has the year {:?}: {e}", r[year])))?;
        if !seen.insert((rdrs_id.clone(), name.to_string(), reporting_year)) {
            return Err(quarantined(format!(
                "row {row} repeats {rdrs_id}, {name}, {reporting_year}, which would count its tons twice"
            )));
        }
        let mut quarters_st = [None; 4];
        for (slot, &at) in quarters_st.iter_mut().zip(&quarters) {
            if !r[at].trim().is_empty() {
                *slot = Some(parse_nonneg_decimal(&header[at], &r[at])?);
            }
        }
        out.push(CaRdrsRecord {
            rdrs_id,
            facility: facility.to_string(),
            stream: name.to_string(),
            is_disposal: *is_disposal,
            reporting_year,
            quarters_st,
            known_from,
            source_snapshot: source_snapshot.to_string(),
        });
    }
    Ok(out)
}

/// What one facility reported over one year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaRdrsYear {
    pub facility: String,
    /// Short tons disposed of, over every disposal stream.
    pub disposal_st: Decimal,
    /// Short tons put to use at the facility instead.
    pub reused_st: Decimal,
    /// Quarters with a disposal figure. Under four, `disposal_st` is less than a year's.
    pub disposal_quarters: u8,
}

/// Adds each facility's streams up by year.
pub fn ca_rdrs_years(rows: &[CaRdrsRecord]) -> IngestResult<BTreeMap<(String, u16), CaRdrsYear>> {
    let mut by_year: BTreeMap<(String, u16), Vec<&CaRdrsRecord>> = BTreeMap::new();
    for r in rows {
        by_year
            .entry((r.rdrs_id.clone(), r.reporting_year))
            .or_default()
            .push(r);
    }
    let total = |streams: &[&CaRdrsRecord], disposal: bool| -> IngestResult<Decimal> {
        let mut sum = Ratio::ZERO;
        for r in streams.iter().filter(|r| r.is_disposal == disposal) {
            for st in r.quarters_st.iter().flatten() {
                sum = Ratio::from_decimal(*st)
                    .and_then(|st| sum.checked_add(st))
                    .map_err(|e| IngestError::Usage(e.to_string()))?;
            }
        }
        ratio_to_decimal(sum, 2, Rounding::HalfEven)
    };
    by_year
        .into_iter()
        .map(|(key, streams)| {
            let reported = |q: &usize| {
                streams
                    .iter()
                    .any(|r| r.is_disposal && r.quarters_st[*q].is_some())
            };
            let year = CaRdrsYear {
                facility: streams[0].facility.clone(),
                disposal_st: total(&streams, true)?,
                reused_st: total(&streams, false)?,
                disposal_quarters: (0..4).filter(reported).count() as u8,
            };
            Ok((key, year))
        })
        .collect()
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
    cum_comp
        .coverage
        .require_t1_vintage(inputs.ghgrp_vintage_year)?;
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
