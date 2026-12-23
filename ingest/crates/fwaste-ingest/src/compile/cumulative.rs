//! Cumulative disposal `W(t) = hist ∪ annual`, duplicate quarantine, exact interval `R = C − W`,
//! and remaining life `Life = R / A` (`BD-041`, `GATE-TWIN-07`, `KA-WST-63`, `KA-WST-64..64c`,
//! `KA-WST-65`, `KA-WST-92`, `ADR-TWIN-01..03`, `ADR-TWIN-13`, `INV-TWIN-1..3`, `INV-TWIN-7`).
//!
//! Key guarantees:
//! - **`FWASTE-REF-260` (exit 3, `GATE-TWIN-07`):** Hist-only cumulative disposal is ALWAYS refused;
//!   callers must union `hh_hist_yr_waste_qty ∪ hh_ann_waste_disposal_qty` deduplicated per `(facility_id, year)`.
//! - **Duplicate quarantine (`ADR-TWIN-13`, E609):** Identical repeated `(facility_id, year)` totals are
//!   deduplicated once; disagreeing repeated totals are **quarantined** into `[min, max]` intervals and a
//!   typed contradiction — NEVER resolved with `max`.
//! - **`INV-TWIN-1` (`FWASTE-REF-230`, `FWASTE-REF-904`):** No twin quantity is emitted as a point; an empty
//!   intersection between method members refuses with `FWASTE-REF-904` showing BOTH member intervals.
//! - **`INV-TWIN-2` (`FWASTE-REF-906`, `FWASTE-REF-110`):** Life comes from exact interval arithmetic only;
//!   `t ↔ cy` conversion requires a declared AUF interval (fixed-density scalars are refused).
//! - **`INV-TWIN-3` (`FWASTE-REF-251`):** Members sharing `(reporter, submission_id)` never validate each other.
//! - **`INV-TWIN-7` (`FWASTE-REF-907`):** Joined-site error scales widen, never narrow, priors on unjoined or
//!   sub-threshold sites.
//! - **`FWASTE-REF-901`, `902`, `905`, `232`:** Aggregate-fit site claims, rescinded GHGRP HH RY2024+ vintages,
//!   closure-year outliers > 2200, and `METHOD=OTHER` back-casts cited as measured are all refused.

use crate::compile::ratio_to_decimal;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Exact rational closed interval `[lo, hi]` with `lo <= hi`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalInterval {
    pub lo: Ratio,
    pub hi: Ratio,
}

impl RationalInterval {
    pub fn new(lo: Ratio, hi: Ratio) -> IngestResult<Self> {
        if lo > hi {
            return Err(IngestError::Usage(format!(
                "interval lower bound ({lo:?}) exceeds upper bound ({hi:?})"
            )));
        }
        Ok(Self { lo, hi })
    }

    pub fn from_decimals(lo: Decimal, hi: Decimal) -> IngestResult<Self> {
        let r_lo = Ratio::from_decimal(lo).map_err(|e| IngestError::Usage(e.to_string()))?;
        let r_hi = Ratio::from_decimal(hi).map_err(|e| IngestError::Usage(e.to_string()))?;
        Self::new(r_lo, r_hi)
    }

    pub fn exact_decimal(v: Decimal) -> IngestResult<Self> {
        let r = Ratio::from_decimal(v).map_err(|e| IngestError::Usage(e.to_string()))?;
        Ok(Self { lo: r, hi: r })
    }

    pub fn exact_ratio(v: Ratio) -> Self {
        Self { lo: v, hi: v }
    }

    /// Interval addition: `[a.lo + b.lo, a.hi + b.hi]`.
    pub fn checked_add(self, other: Self) -> IngestResult<Self> {
        let lo = self
            .lo
            .checked_add(other.lo)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let hi = self
            .hi
            .checked_add(other.hi)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        Self::new(lo, hi)
    }

    /// Exact interval subtraction: `[a.lo - b.hi, a.hi - b.lo]`.
    pub fn checked_sub(self, other: Self) -> IngestResult<Self> {
        let lo = self
            .lo
            .checked_sub(other.hi)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let hi = self
            .hi
            .checked_sub(other.lo)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        Self::new(lo, hi)
    }

    /// Exact interval multiplication for non-negative intervals (`lo >= 0`).
    pub fn checked_mul_nonneg(self, other: Self) -> IngestResult<Self> {
        if self.lo < Ratio::ZERO || other.lo < Ratio::ZERO {
            return Err(IngestError::Usage(
                "checked_mul_nonneg requires non-negative intervals".into(),
            ));
        }
        let lo = self
            .lo
            .checked_mul(other.lo)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let hi = self
            .hi
            .checked_mul(other.hi)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        Self::new(lo, hi)
    }

    /// Exact interval division `self / other` for `self.lo >= 0` and strictly positive divisor `other.lo > 0`.
    pub fn checked_div_positive(self, other: Self) -> IngestResult<Self> {
        if self.lo < Ratio::ZERO {
            return Err(IngestError::Usage(
                "checked_div_positive requires non-negative numerator interval".into(),
            ));
        }
        if other.lo <= Ratio::ZERO {
            return Err(IngestError::Usage(
                "checked_div_positive requires strictly positive denominator interval (lo > 0)"
                    .into(),
            ));
        }
        let lo = self
            .lo
            .checked_div(other.hi)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let hi = self
            .hi
            .checked_div(other.lo)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        Self::new(lo, hi)
    }

    /// Exact interval intersection `self ∩ other`, returning `None` when disjoint.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let lo = self.lo.max(other.lo);
        let hi = self.hi.min(other.hi);
        if lo <= hi {
            Some(Self { lo, hi })
        } else {
            None
        }
    }

    /// Exact midpoint `(lo + hi) / 2`.
    pub fn midpoint(self) -> IngestResult<Ratio> {
        let sum = self
            .lo
            .checked_add(self.hi)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let two = Ratio::int(2).map_err(|e| IngestError::Usage(e.to_string()))?;
        sum.checked_div(two)
            .map_err(|e| IngestError::Usage(e.to_string()))
    }

    /// Soundly enclose `[lo, hi]` as a wire-serializable [`QuantityInterval`] using outward rounding
    /// (`Floor` on `lo`, `Ceiling` on `hi`) at `scale` decimal places.
    pub fn to_quantity_interval(
        self,
        scale: u8,
        unit: impl Into<String>,
        basis: impl Into<String>,
    ) -> IngestResult<QuantityInterval> {
        let lo = ratio_to_decimal(self.lo, scale, Rounding::Floor)?;
        let hi = ratio_to_decimal(self.hi, scale, Rounding::Ceiling)?;
        QuantityInterval::new(lo, hi, unit, basis)
    }
}

/// Wire-serializable twin quantity interval (`INV-TWIN-1`: never emitted as a bare point).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuantityInterval {
    pub lo: Decimal,
    pub hi: Decimal,
    pub unit: String,
    pub basis: String,
}

impl QuantityInterval {
    pub fn new(
        lo: Decimal,
        hi: Decimal,
        unit: impl Into<String>,
        basis: impl Into<String>,
    ) -> IngestResult<Self> {
        let unit = unit.into();
        let basis = basis.into();
        if unit.trim().is_empty() || basis.trim().is_empty() {
            return Err(IngestError::Usage(
                "QuantityInterval unit and basis must not be empty".into(),
            ));
        }
        let r_lo = Ratio::from_decimal(lo).map_err(|e| IngestError::Usage(e.to_string()))?;
        let r_hi = Ratio::from_decimal(hi).map_err(|e| IngestError::Usage(e.to_string()))?;
        if r_lo > r_hi {
            return Err(IngestError::Usage(format!(
                "QuantityInterval lo ({lo}) exceeds hi ({hi})"
            )));
        }
        Ok(Self {
            lo,
            hi,
            unit,
            basis,
        })
    }

    /// Convert back to an exact [`RationalInterval`].
    pub fn as_rational(&self) -> IngestResult<RationalInterval> {
        RationalInterval::from_decimals(self.lo, self.hi)
    }

    /// Attempting to extract a point scalar from a set-only twin quantity ALWAYS refuses with
    /// `FWASTE-REF-230` (exit 3, `INV-TWIN-1`).
    pub fn require_point(&self, site_id: &str) -> IngestResult<Decimal> {
        Err(IngestRefusal::new(
            codes::REF_POINT_OF_SET,
            format!(
                "site {site_id}: twin quantity [{}..{}] {} ({}) is set-only and cannot be emitted as a point (INV-TWIN-1)",
                self.lo, self.hi, self.unit, self.basis
            ),
        )
        .with_arg("<id>", site_id)
        .into())
    }
}

/// Robust ordering verdict between two life intervals (`KA-WST-65`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntervalOrder {
    /// `a.hi < b.lo`: `a` is strictly shorter than `b` across every admissible realization.
    StrictlyLess,
    /// `a.lo > b.hi`: `a` is strictly longer than `b` across every admissible realization.
    StrictlyGreater,
    /// Intervals overlap: ranking is indeterminate without narrowing evidence.
    Indeterminate,
}

/// Compare two life intervals robustly (`KA-WST-65`).
pub fn compare_life_intervals(a: RationalInterval, b: RationalInterval) -> IntervalOrder {
    if a.hi < b.lo {
        IntervalOrder::StrictlyLess
    } else if a.lo > b.hi {
        IntervalOrder::StrictlyGreater
    } else {
        IntervalOrder::Indeterminate
    }
}

/// Method lineage for a twin quantity member (`ADR-TWIN-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QtyMethod {
    GhgrpCapacityMinusCumulative,
    StateReported,
    DemDifference,
    Filing,
    OperatorSurvey,
    EmpiricalRatioBand,
}

/// Scope of estimation used to produce a claim (`FWASTE-REF-901`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MethodScope {
    SiteDirect,
    AggregateStateFit,
    AggregateCompanyFit,
    AggregateNationalFit,
}

/// Observation lineage identifying reporter and submission (`ADR-TWIN-03`, `INV-TWIN-3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationLineage {
    pub reporter: String,
    pub submission_id: String,
    pub source_snapshot: String,
    pub method: QtyMethod,
    pub scope: MethodScope,
    pub vintage_year: u16,
    /// True only when explicitly authorized inside an isolated T3 lane (e.g. EIP RY2024 FOIA copy).
    pub t3_isolated: bool,
}

impl ObservationLineage {
    pub fn validate(&self, site_id: &str) -> IngestResult<()> {
        if self.reporter.trim().is_empty()
            || self.submission_id.trim().is_empty()
            || self.source_snapshot.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "ObservationLineage reporter, submission_id, and source_snapshot must not be empty"
                    .into(),
            ));
        }
        validate_site_claim_scope(site_id, self.scope)?;
        if self.method == QtyMethod::GhgrpCapacityMinusCumulative {
            validate_ghgrp_vintage(self.vintage_year, self.t3_isolated)?;
        }
        Ok(())
    }
}

/// One method member entering a twin `QuantitySet` (`ADR-TWIN-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MethodMember {
    pub site_id: String,
    pub interval: QuantityInterval,
    pub lineage: ObservationLineage,
}

/// Refuse site-level claims produced from state, company, or national aggregate fits (`FWASTE-REF-901`, exit 3).
pub fn validate_site_claim_scope(site_id: &str, scope: MethodScope) -> IngestResult<()> {
    if scope != MethodScope::SiteDirect {
        return Err(IngestRefusal::new(
            codes::REF_AGGREGATE_FIT_CLAIM,
            format!(
                "site {site_id} claim constructed from {scope:?} aggregate fit; site claims require direct site members"
            ),
        )
        .with_arg("<id>", site_id)
        .into());
    }
    Ok(())
}

/// Refuse rescinded or withheld GHGRP Subpart HH RY2024+ vintages in standard T1/T2 lanes (`FWASTE-REF-902`, exit 4).
pub fn validate_ghgrp_vintage(vintage_year: u16, t3_isolated: bool) -> IngestResult<()> {
    if vintage_year >= 2024 && !t3_isolated {
        return Err(IngestRefusal::new(
            codes::REF_RESCINDED_VINTAGE,
            format!(
                "GHGRP Subpart HH reporting year {vintage_year} (>= 2024) is rescinded/withheld in standard T1 lane"
            ),
        )
        .with_evidence(format!("vintage_year={vintage_year}, t3_isolated={t3_isolated}"))
        .into());
    }
    Ok(())
}

/// Refuse closure-year extrapolation outliers > 2200 cited as calendar closure dates (`FWASTE-REF-905`, exit 4).
pub fn validate_closure_year_claim(claim_id: &str, closure_year: u16) -> IngestResult<u16> {
    if closure_year > 2200 {
        return Err(IngestRefusal::new(
            codes::REF_CLOSURE_YEAR_OUTLIER,
            format!(
                "closure year {closure_year} exceeds 2200 (extrapolation sentinel, never a calendar closure date)"
            ),
        )
        .with_arg("<id>", claim_id)
        .with_evidence(format!("raw_closure_year={closure_year}"))
        .into());
    }
    if closure_year < 1900 {
        return Err(IngestError::Usage(format!(
            "closure year {closure_year} precedes 1900"
        )));
    }
    Ok(closure_year)
}

/// Refuse citing a `METHOD=OTHER` back-cast historical year as a measured observation (`FWASTE-REF-232`, exit 4).
pub fn validate_not_backcast_as_measured(claim_id: &str, method: &str) -> IngestResult<()> {
    if method.trim().eq_ignore_ascii_case("OTHER") {
        return Err(IngestRefusal::new(
            codes::REF_BACKCAST_AS_MEASURED,
            format!("claim {claim_id} cites back-cast history (method=OTHER) as measured"),
        )
        .with_arg("<id>", claim_id)
        .into());
    }
    Ok(())
}

/// Enforce `INV-TWIN-3`: members with the same `(reporter, submission_id)` NEVER validate each other
/// (`FWASTE-REF-251`, exit 3).
pub fn validate_non_circular(a: &ObservationLineage, b: &ObservationLineage) -> IngestResult<()> {
    if a.reporter.trim().eq_ignore_ascii_case(b.reporter.trim())
        && a.submission_id
            .trim()
            .eq_ignore_ascii_case(b.submission_id.trim())
    {
        return Err(IngestRefusal::new(
            codes::REF_CIRCULAR_VALIDATION,
            format!(
                "circular validation refused: both members share reporter {:?} and submission {:?} (INV-TWIN-3)",
                a.reporter, a.submission_id
            ),
        )
        .with_evidence(format!(
            "reporter={}, submission_id={}",
            a.reporter, a.submission_id
        ))
        .into());
    }
    Ok(())
}

/// Enforce `INV-TWIN-7` (`C021`): error scales estimated on joined sites may ONLY widen, NEVER narrow,
/// priors on unjoined or sub-threshold sites (`FWASTE-REF-907`, exit 3).
pub fn apply_joined_error_scale(
    site_id: &str,
    is_joined: bool,
    sub_threshold: bool,
    prior_half_width: Ratio,
    joined_error_scale: Ratio,
) -> IngestResult<Ratio> {
    if prior_half_width < Ratio::ZERO || joined_error_scale < Ratio::ZERO {
        return Err(IngestError::Usage(
            "error half-widths must be non-negative".into(),
        ));
    }
    if (!is_joined || sub_threshold) && joined_error_scale < prior_half_width {
        return Err(IngestRefusal::new(
            codes::REF_JOINED_ERROR_TO_UNJOINED,
            format!(
                "site {site_id} (joined={is_joined}, sub_threshold={sub_threshold}): cannot apply joined-site \
                 error scale to narrow prior width (INV-TWIN-7, C021)"
            ),
        )
        .with_evidence(format!(
            "site_id={site_id}, joined={is_joined}, sub_threshold={sub_threshold}"
        ))
        .into());
    }
    Ok(prior_half_width.max(joined_error_scale))
}

/// Convert airspace volume (`cy`) to mass (`t` or `st`) strictly through a declared AUF interval (`INV-TWIN-2`).
///
/// Refuses:
/// - `FWASTE-REF-110` (exit 3) if a fixed single-point density scalar is presented as a site fact (`C019`);
/// - `FWASTE-REF-906` (exit 3) if no declared AUF interval is supplied.
pub fn convert_volume_to_mass_with_auf(
    volume_cy: RationalInterval,
    auf_mass_per_cy: Option<RationalInterval>,
    fixed_scalar_as_fact: bool,
) -> IngestResult<RationalInterval> {
    if fixed_scalar_as_fact {
        return Err(IngestRefusal::new(
            codes::REF_FIXED_DENSITY,
            "fixed-density scalar conversion cannot be presented as a site fact (C019, ADJ-20)",
        )
        .into());
    }
    let auf = auf_mass_per_cy.ok_or_else(|| {
        IngestRefusal::new(
            codes::REF_NO_AUF_CONVERSION,
            "cannot convert between mass (t/st) and volume (cy) without a declared AUF interval (INV-TWIN-2)",
        )
    })?;
    if auf.lo <= Ratio::ZERO {
        return Err(IngestError::Usage(
            "AUF interval must be strictly positive (lo > 0)".into(),
        ));
    }
    volume_cy.checked_mul_nonneg(auf)
}

/// Intersect two method members (`ADR-TWIN-01`, `KA-WST-64..64c`, `INV-TWIN-1`, `INV-TWIN-3`).
///
/// Refuses:
/// - `FWASTE-REF-901` if either member comes from an aggregate fit;
/// - `FWASTE-REF-902` if either member cites a rescinded GHGRP HH RY2024+ vintage;
/// - `FWASTE-REF-251` if both members share `(reporter, submission_id)` (circular validation);
/// - `FWASTE-REF-904` (exit 4) if the intersection is empty, explicitly showing BOTH member intervals in evidence!
pub fn intersect_method_members(
    a: &MethodMember,
    b: &MethodMember,
    scale: u8,
) -> IngestResult<QuantityInterval> {
    if a.site_id != b.site_id {
        return Err(IngestError::Usage(format!(
            "cannot intersect members from different sites ({:?} vs {:?})",
            a.site_id, b.site_id
        )));
    }
    if a.interval.unit != b.interval.unit || a.interval.basis != b.interval.basis {
        return Err(IngestRefusal::new(
            codes::REF_NO_AUF_CONVERSION,
            format!(
                "unit/basis mismatch between members ({} / {} vs {} / {})",
                a.interval.unit, a.interval.basis, b.interval.unit, b.interval.basis
            ),
        )
        .into());
    }
    a.lineage.validate(&a.site_id)?;
    b.lineage.validate(&b.site_id)?;
    validate_non_circular(&a.lineage, &b.lineage)?;

    let ra = a.interval.as_rational()?;
    let rb = b.interval.as_rational()?;
    match ra.intersect(rb) {
        Some(inter) => inter.to_quantity_interval(scale, &a.interval.unit, &a.interval.basis),
        None => Err(IngestRefusal::new(
            codes::REF_EMPTY_INTERSECTION,
            format!(
                "site {}: empty intersection between {:?} [{}..{}] and {:?} [{}..{}] {} ({})",
                a.site_id,
                a.lineage.method,
                a.interval.lo,
                a.interval.hi,
                b.lineage.method,
                b.interval.lo,
                b.interval.hi,
                a.interval.unit,
                a.interval.basis
            ),
        )
        .with_arg("<id>", &a.site_id)
        .with_evidence(format!(
            "member_a({:?})=[{}..{}] {}",
            a.lineage.method, a.interval.lo, a.interval.hi, a.interval.unit
        ))
        .with_evidence(format!(
            "member_b({:?})=[{}..{}] {}",
            b.lineage.method, b.interval.lo, b.interval.hi, b.interval.unit
        ))
        .into()),
    }
}

// ============================================================================
// Cumulative Disposal W(t) = hist ∪ annual with Duplicate Quarantine (BD-041)
// ============================================================================

/// Which EPA GHGRP Subpart HH disposal table supplied a facility-year row (`E609`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisposalTable {
    /// `hh_hist_yr_waste_qty` (pre-first-reporting-year history).
    Historic,
    /// `hh_ann_waste_disposal_qty` (annual reporting years, 2010–2023).
    Annual,
}

/// One facility-year disposal row from either `hh_hist_yr_waste_qty` or `hh_ann_waste_disposal_qty`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacilityYearTotal {
    pub facility_id: String,
    pub year: u16,
    /// Metric tons disposed (exact decimal string, non-negative).
    pub tons: Decimal,
    /// GHGRP calculation method (e.g. `"HH-1"`, `"HH-2"`, `"HH-4"`, `"OTHER"`).
    pub method: String,
    pub table: DisposalTable,
    /// Reporting year vintage that published this row (`>= 2024` refused in T1 via `FWASTE-REF-902`).
    pub reporting_vintage: u16,
    pub t3_isolated: bool,
}

impl FacilityYearTotal {
    pub fn validate(&self) -> IngestResult<Ratio> {
        if self.facility_id.trim().is_empty() {
            return Err(IngestError::Usage("facility_id must not be empty".into()));
        }
        if self.method.trim().is_empty() {
            return Err(IngestError::Usage("method must not be empty".into()));
        }
        if !(1900..=2200).contains(&self.year) {
            return Err(IngestError::Usage(format!(
                "disposal year {} out of plausible range 1900..=2200",
                self.year
            )));
        }
        validate_ghgrp_vintage(self.reporting_vintage, self.t3_isolated)?;
        let r = Ratio::from_decimal(self.tons).map_err(|e| IngestError::Usage(e.to_string()))?;
        if r < Ratio::ZERO {
            return Err(IngestError::Usage(format!(
                "negative disposal tonnage {} for ({}, {})",
                self.tons, self.facility_id, self.year
            )));
        }
        Ok(r)
    }
}

/// Explicit annual-table input parameter enforcing `GATE-TWIN-07` / `FWASTE-REF-260`.
pub enum AnnualTableInput<'a> {
    /// Caller attempted to build cumulative disposal from `hh_hist_yr_waste_qty` ONLY -> REFUSED (`FWASTE-REF-260`).
    OmittedHistOnly,
    /// Proper `hist ∪ annual` union input (`hh_ann_waste_disposal_qty` supplied; empty slice with non-empty
    /// `hist` is ALSO refused with `FWASTE-REF-260` so callers cannot bypass the guard with `&[]`).
    AnnualRows(&'a [FacilityYearTotal]),
    /// Explicit attestation that the site closed before GHGRP annual reporting began (`closure_year < 2010`).
    ClosedBeforeAnnualEra { closure_year: u16 },
}

/// Typed contradiction categories emitted during twin compilation (`ADR-TWIN-13`, `ADR-TWIN-16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContradictionKind {
    DuplicateYearDisagreement,
    NegativeRemaining,
    CapacityBelowCumulative,
    EmptyIntersection,
    UnitAsRateField,
    CoordinateDefect,
    OwnerMismatch,
}

/// Typed twin contradiction (`ADR-TWIN-16`: every contradiction becomes inspectable evidence / work).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwinContradiction {
    pub site_id: String,
    pub kind: ContradictionKind,
    pub detail: String,
}

/// One quarantined `(facility_id, year)` key whose repeated totals disagreed (`ADR-TWIN-13`, E609).
///
/// Never collapsed with `max`: contributes `[min_tons, max_tons]` to cumulative `W(t)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuarantinedDuplicate {
    pub facility_id: String,
    pub year: u16,
    pub observed: Vec<(DisposalTable, String, Decimal)>,
    pub min_tons: Decimal,
    pub max_tons: Decimal,
}

/// The rows actually supplied for one reporter. A continuous run only establishes
/// coverage since the first supplied year, never the opening date of a landfill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisposalCoverage {
    pub facility_id: String,
    pub reporting_vintage: u16,
    pub t3_isolated: bool,
    pub first_reported_year: u16,
    pub last_annual_year: Option<u16>,
    pub missing_years: Vec<u16>,
}

fn hh_refusal(code: u16, detail: impl Into<String>) -> IngestRefusal {
    IngestRefusal::new(code, detail).with_arg("<src>", "epa.ghgrp_hh_tt")
}

impl DisposalCoverage {
    /// Require the declared public release before using these rows in a T1 lineage.
    pub fn require_t1_vintage(&self, vintage: u16) -> IngestResult<()> {
        if self.t3_isolated {
            return Err(hh_refusal(
                codes::REF_T3_ISOLATED,
                "isolated disposal rows cannot establish a public GHGRP balance",
            )
            .into());
        }
        validate_ghgrp_vintage(vintage, false)?;
        if self.reporting_vintage != vintage {
            return Err(hh_refusal(
                codes::REF_SEMANTIC_DRIFT,
                format!(
                    "expected GHGRP RY{vintage}, received RY{} for {}. Re-extract both tables from the same release",
                    self.reporting_vintage, self.facility_id
                ),
            )
            .into());
        }
        Ok(())
    }

    /// The public filing path requires an annual observation in the release year
    /// and no holes. A historic row in the final year cannot replace the annual.
    pub fn require_through(&self, vintage: u16) -> IngestResult<()> {
        self.require_t1_vintage(vintage)?;
        if self.last_annual_year != Some(vintage) || !self.missing_years.is_empty() {
            return Err(hh_refusal(
                codes::REF_SEMANTIC_DRIFT,
                format!(
                    "incomplete disposal history for {} through RY{vintage}. Check the missing years and final annual filing",
                    self.facility_id
                ),
            )
            .with_evidence(format!(
                "last_annual_year={:?}, missing_years={:?}",
                self.last_annual_year, self.missing_years
            ))
            .into());
        }
        Ok(())
    }
}

/// Compiled cumulative disposal `W(t) = hist ∪ annual` (`ADR-TWIN-13`, `BD-041`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulativeCompilation {
    pub site_id: String,
    pub coverage: DisposalCoverage,
    /// Cumulative disposal interval `[w_lo, w_hi]` in metric tons (`t`, `as_disposed`).
    pub w_tons: QuantityInterval,
    pub unique_facility_years: u64,
    pub hist_rows_in: u64,
    pub annual_rows_in: u64,
    pub exact_duplicates_collapsed: u64,
    pub quarantined_duplicates: Vec<QuarantinedDuplicate>,
    /// Share of `w_lo` attributed to `METHOD=OTHER` back-cast rows (`0.00` to `100.00`%).
    pub backcast_share_pct: Decimal,
    pub contradictions: Vec<TwinContradiction>,
}

/// Compile cumulative disposal `W(t) = hist ∪ annual`, deduplicating exact `(facility_id, year)` matches
/// and quarantining disagreeing duplicates (`BD-041`, `GATE-TWIN-07`, `ADR-TWIN-13`, E609).
///
/// Refuses:
/// - `FWASTE-REF-260` (exit 3): if `annual_input` is [`AnnualTableInput::OmittedHistOnly`];
/// - `FWASTE-REF-902` (exit 4): if any row cites a rescinded GHGRP HH RY2024+ vintage outside T3.
/// - `FWASTE-REF-257` or `FWASTE-REF-252` for inconsistent reporter, release or tier.
pub fn compile_cumulative_disposal(
    site_id: &str,
    hist: &[FacilityYearTotal],
    annual_input: AnnualTableInput<'_>,
) -> IngestResult<(CumulativeCompilation, RationalInterval)> {
    if site_id.trim().is_empty() {
        return Err(IngestError::Usage("site_id must not be empty".into()));
    }
    let annual: &[FacilityYearTotal] = match annual_input {
        AnnualTableInput::OmittedHistOnly => {
            return Err(IngestRefusal::new(
                codes::REF_HIST_ONLY_CUMULATIVE,
                format!(
                    "site {site_id}: hist-only cumulative disposal refused (C013, ADJ-20); \
                     must union hh_hist_yr_waste_qty with hh_ann_waste_disposal_qty, deduplicated"
                ),
            )
            .with_evidence(format!(
                "site_id={site_id}, hist_rows={}, annual_rows=omitted",
                hist.len()
            ))
            .into());
        }
        AnnualTableInput::AnnualRows(rows) if rows.is_empty() && !hist.is_empty() => {
            return Err(IngestRefusal::new(
                codes::REF_HIST_ONLY_CUMULATIVE,
                format!(
                    "site {site_id}: empty annual table passed alongside {} historic rows (C013, ADJ-20); \
                     supply hh_ann_waste_disposal_qty or ClosedBeforeAnnualEra (< 2010)",
                    hist.len()
                ),
            )
            .with_evidence(format!(
                "site_id={site_id}, hist_rows={}, annual_rows=0",
                hist.len()
            ))
            .into());
        }
        AnnualTableInput::ClosedBeforeAnnualEra { closure_year } => {
            if closure_year >= 2010 {
                return Err(IngestRefusal::new(
                    codes::REF_HIST_ONLY_CUMULATIVE,
                    format!(
                        "site {site_id}: closure_year {closure_year} >= 2010 overlaps GHGRP annual reporting era; \
                         annual table required"
                    ),
                )
                .into());
            }
            &[]
        }
        AnnualTableInput::AnnualRows(rows) => rows,
    };

    let Some(first) = hist.first().or_else(|| annual.first()) else {
        return Err(IngestError::Usage(format!(
            "site {site_id}: cannot compile cumulative disposal from zero historic and zero annual rows"
        )));
    };

    // A local site label supplies no crosswalk or authority to pool reporters.
    // Explicit GHGRP selectors additionally bind the requested reporter.
    let facility = site_id
        .strip_prefix("site:ghgrp-")
        .or_else(|| site_id.strip_prefix("hh:"))
        .or_else(|| {
            site_id
                .bytes()
                .all(|b| b.is_ascii_digit())
                .then_some(site_id)
        })
        .unwrap_or(&first.facility_id);
    let through = match annual_input {
        AnnualTableInput::ClosedBeforeAnnualEra { closure_year } => closure_year,
        _ => first.reporting_vintage,
    };
    let mut grouped: BTreeMap<u16, Vec<(&FacilityYearTotal, Ratio)>> = BTreeMap::new();
    for (table, input) in [
        (DisposalTable::Historic, hist),
        (DisposalTable::Annual, annual),
    ] {
        for row in input {
            if row.table != table {
                return Err(IngestError::Usage(format!(
                    "expected {table:?} table, got {:?} for ({}, {})",
                    row.table, row.facility_id, row.year
                )));
            }
            let value = row.validate()?;
            if row.t3_isolated != first.t3_isolated {
                return Err(hh_refusal(
                    codes::REF_T3_ISOLATED,
                    "keep isolated GHGRP rows separate from public disposal totals",
                )
                .into());
            }
            if row.facility_id != facility
                || row.reporting_vintage != first.reporting_vintage
                || row.reporting_vintage > 2200
                || (table == DisposalTable::Annual && row.year < 2010)
                || row.year > row.reporting_vintage
                || row.year > through
            {
                return Err(hh_refusal(
                    codes::REF_SEMANTIC_DRIFT,
                    format!(
                        "site {site_id} requires one reporter and release through {through}. Re-extract both tables for {facility} from RY{}",
                        first.reporting_vintage
                    ),
                )
                .with_evidence(format!(
                    "table={table:?}, facility_id={}, year={}, reporting_vintage={}",
                    row.facility_id, row.year, row.reporting_vintage
                ))
                .into());
            }
            grouped.entry(row.year).or_default().push((row, value));
        }
    }
    let first_reported_year = *grouped
        .keys()
        .next()
        .ok_or_else(|| IngestError::Usage("no disposal years".into()))?;
    let coverage = DisposalCoverage {
        facility_id: facility.to_owned(),
        reporting_vintage: first.reporting_vintage,
        t3_isolated: first.t3_isolated,
        first_reported_year,
        last_annual_year: annual.iter().map(|row| row.year).max(),
        missing_years: (first_reported_year..=through)
            .filter(|year| !grouped.contains_key(year))
            .collect(),
    };

    let mut w_lo = Ratio::ZERO;
    let mut w_hi = Ratio::ZERO;
    let mut backcast_lo = Ratio::ZERO;
    let mut exact_dups = 0u64;
    let mut quarantined = Vec::new();
    let mut contradictions = Vec::new();

    for (year, rows) in &mut grouped {
        // Preserve all witnesses in a stable order, even for equal amounts at different scales.
        rows.sort_unstable_by(|(a, x), (b, y)| {
            (x, a.table, &a.method, a.tons.scale()).cmp(&(y, b.table, &b.method, b.tons.scale()))
        });
        let (min_row, min_r) = rows[0];
        let (max_row, max_r) = rows[rows.len() - 1];
        let all_backcast = rows
            .iter()
            .all(|(row, _)| row.method.trim().eq_ignore_ascii_case("OTHER"));

        if rows.len() > 1 {
            if min_r == max_r {
                exact_dups += (rows.len() - 1) as u64;
            } else {
                let (min_dec, max_dec) = (min_row.tons, max_row.tons);
                // ADR-TWIN-13: disagreeing repeated totals are QUARANTINED, never resolved with max!
                let observed: Vec<(DisposalTable, String, Decimal)> = rows
                    .iter()
                    .map(|(row, _)| (row.table, row.method.clone(), row.tons))
                    .collect();
                contradictions.push(TwinContradiction {
                    site_id: site_id.to_string(),
                    kind: ContradictionKind::DuplicateYearDisagreement,
                    detail: format!(
                        "facility {facility} year {year}: {} disagreeing rows spanning [{min_dec}..{max_dec}] t \
                         (quarantined, never resolved by max; E609)",
                        rows.len()
                    ),
                });
                quarantined.push(QuarantinedDuplicate {
                    facility_id: facility.to_owned(),
                    year: *year,
                    observed,
                    min_tons: min_dec,
                    max_tons: max_dec,
                });
            }
        }

        w_lo = w_lo
            .checked_add(min_r)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        w_hi = w_hi
            .checked_add(max_r)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if all_backcast {
            backcast_lo = backcast_lo
                .checked_add(min_r)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
        }
    }

    let w_interval = RationalInterval::new(w_lo, w_hi)?;
    let w_tons = w_interval.to_quantity_interval(6, "t", "as_disposed")?;
    let backcast_share_pct = if w_lo == Ratio::ZERO {
        Decimal::new(0, 2).map_err(|e| IngestError::Usage(e.to_string()))?
    } else {
        let pct_r = backcast_lo
            .checked_mul(Ratio::int(100).map_err(|e| IngestError::Usage(e.to_string()))?)
            .map_err(|e| IngestError::Usage(e.to_string()))?
            .checked_div(w_lo)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        ratio_to_decimal(pct_r, 2, Rounding::HalfEven)?
    };

    let compilation = CumulativeCompilation {
        site_id: site_id.to_string(),
        coverage,
        w_tons,
        unique_facility_years: grouped.len() as u64,
        hist_rows_in: hist.len() as u64,
        annual_rows_in: annual.len() as u64,
        exact_duplicates_collapsed: exact_dups,
        quarantined_duplicates: quarantined,
        backcast_share_pct,
        contradictions,
    };

    Ok((compilation, w_interval))
}

/// Remaining capacity `R = C − W` and interval life `Life = R / A` (`KA-WST-63`, `INV-TWIN-1`, `INV-TWIN-2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemainingLifeEvaluation {
    pub site_id: String,
    pub envelope_c: QuantityInterval,
    pub cumulative_w: QuantityInterval,
    /// Raw signed interval `C − W` (may extend below zero when `W > C`!).
    pub raw_remaining: QuantityInterval,
    /// Non-negative physical remaining interval `[max(0, R_lo), R_hi]`, or `None` if `R_hi < 0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_remaining: Option<QuantityInterval>,
    /// Remaining life interval `R / A` in years (`None` when strictly negative remaining).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_years: Option<QuantityInterval>,
    pub negative_remaining_flagged: bool,
    pub contradictions: Vec<TwinContradiction>,
}

/// Compute `R = C − W` and `Life = R / A` using exact interval arithmetic (`KA-WST-63`, `INV-TWIN-1`, `INV-TWIN-2`).
pub fn compute_remaining_and_life(
    site_id: &str,
    envelope_c: RationalInterval,
    cumulative_w: RationalInterval,
    annual_rate_a: RationalInterval,
    unit: &str,
    basis: &str,
    scale: u8,
) -> IngestResult<(
    RemainingLifeEvaluation,
    RationalInterval,
    Option<RationalInterval>,
)> {
    if site_id.trim().is_empty() {
        return Err(IngestError::Usage("site_id must not be empty".into()));
    }
    if envelope_c.lo < Ratio::ZERO || cumulative_w.lo < Ratio::ZERO {
        return Err(IngestError::Usage(
            "envelope_c and cumulative_w must be non-negative intervals".into(),
        ));
    }
    if annual_rate_a.lo <= Ratio::ZERO {
        return Err(IngestError::Usage(
            "annual_rate_a must be strictly positive (lo > 0)".into(),
        ));
    }

    let raw_r = envelope_c.checked_sub(cumulative_w)?;
    let mut contradictions = Vec::new();
    let mut neg_flagged = false;

    if raw_r.lo < Ratio::ZERO {
        neg_flagged = true;
        let lo_dec = ratio_to_decimal(raw_r.lo, scale, Rounding::Floor)?;
        let hi_dec = ratio_to_decimal(raw_r.hi, scale, Rounding::Ceiling)?;
        contradictions.push(TwinContradiction {
            site_id: site_id.to_string(),
            kind: if raw_r.hi < Ratio::ZERO {
                ContradictionKind::NegativeRemaining
            } else {
                ContradictionKind::CapacityBelowCumulative
            },
            detail: format!(
                "site {site_id}: C - W spans [{lo_dec}..{hi_dec}] {unit} ({basis}); cumulative disposal \
                 exceeds reported envelope (possible uncaptured permit expansion; ADR-TWIN-14/16)"
            ),
        });
    }

    let (phys_r_opt, life_r_opt) = if raw_r.hi < Ratio::ZERO {
        (None, None)
    } else {
        let phys = RationalInterval::new(raw_r.lo.max(Ratio::ZERO), raw_r.hi)?;
        let life = phys.checked_div_positive(annual_rate_a)?;
        (Some(phys), Some(life))
    };

    let eval = RemainingLifeEvaluation {
        site_id: site_id.to_string(),
        envelope_c: envelope_c.to_quantity_interval(scale, unit, basis)?,
        cumulative_w: cumulative_w.to_quantity_interval(scale, unit, basis)?,
        raw_remaining: raw_r.to_quantity_interval(scale, unit, basis)?,
        physical_remaining: match phys_r_opt {
            Some(p) => Some(p.to_quantity_interval(scale, unit, basis)?),
            None => None,
        },
        life_years: match life_r_opt {
            Some(l) => Some(l.to_quantity_interval(scale, "yr", "interval_life")?),
            None => None,
        },
        negative_remaining_flagged: neg_flagged,
        contradictions,
    };

    Ok((eval, raw_r, life_r_opt))
}

// ============================================================================
// GATE-TWIN-07 / KA-WST-92: TX Joined Bench Ratio Evaluation (C013 / C014)
// ============================================================================

/// One site in the TX joined benchmark fixture (`GATE-TWIN-07`, `KA-WST-92`, `C013`/`C014`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TxBenchSite {
    pub site_id: String,
    pub envelope_c_tons: Decimal,
    pub hist_rows: Vec<FacilityYearTotal>,
    pub annual_rows: Vec<FacilityYearTotal>,
    pub annual_rate_tons: Decimal,
    /// Independently reported state remaining capacity converted to metric tons (`R_state > 0`).
    pub state_remaining_tons: Decimal,
}

/// Positive-balance diagnostic. The signed KA-WST-92 denominator includes
/// contradictions and is evaluated separately in [`super::known_answers`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TxBenchSummary {
    pub site_count: u64,
    pub positive_ratio_count: u64,
    pub negative_contradiction_count: u64,
    /// Hist ∪ annual median GHGRP/state ratio among positive balances.
    pub union_median_ratio: Decimal,
    /// Display p25 of positive GHGRP/state ratios.
    pub union_iqr_p25: Decimal,
    /// Display p75 of positive GHGRP/state ratios.
    pub union_iqr_p75: Decimal,
    /// Diagnostic-only median ratio if `annual` were omitted (demonstrates `C013` ~1.26 bias; refused by `REF-260`).
    pub diagnostic_hist_only_median_ratio: Decimal,
    /// Count of sites for which the hist-only path was confirmed refused with `FWASTE-REF-260`.
    pub hist_only_refusals_verified: u64,
    pub contradictions: Vec<TwinContradiction>,
}

/// Exact linear-interpolated quantile over a non-empty sorted slice of [`Ratio`]s (`p = num / den`).
pub(super) fn exact_sorted_quantile(
    sorted: &[Ratio],
    p_num: i128,
    p_den: i128,
) -> IngestResult<Ratio> {
    if sorted.is_empty() {
        return Err(IngestError::Usage(
            "cannot compute quantile of empty slice".into(),
        ));
    }
    if p_den <= 0 || p_num < 0 || p_num > p_den {
        return Err(IngestError::Usage(format!(
            "invalid quantile {p_num}/{p_den}; must satisfy 0 <= p <= 1"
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

/// Evaluate the TX positive-balance control (`GATE-TWIN-07`, `C013`/`C014`):
/// - Verifies that every site's hist-only cumulative call is refused with `FWASTE-REF-260`;
/// - Compiles `W(t) = hist ∪ annual` with exact deduplication and duplicate quarantine;
/// - Flags negative `C − W` sites as typed `NegativeRemaining` contradictions (never dropped or plugged);
/// - Computes exact rational median and IQR of `R_ghgrp / R_state` across positive-remaining sites.
pub fn evaluate_tx_joined_bench(sites: &[TxBenchSite]) -> IngestResult<TxBenchSummary> {
    if sites.is_empty() {
        return Err(IngestError::Usage(
            "TX joined bench requires at least one site".into(),
        ));
    }

    let mut union_ratios: Vec<Ratio> = Vec::new();
    let mut diag_hist_ratios: Vec<Ratio> = Vec::new();
    let mut contradictions: Vec<TwinContradiction> = Vec::new();
    let mut neg_count = 0u64;
    let mut hist_refusals = 0u64;

    for s in sites {
        // 1. Verify production guard: hist-only path MUST refuse with FWASTE-REF-260.
        match compile_cumulative_disposal(
            &s.site_id,
            &s.hist_rows,
            AnnualTableInput::OmittedHistOnly,
        ) {
            Err(IngestError::Refused(r)) if r.code == codes::REF_HIST_ONLY_CUMULATIVE => {
                hist_refusals += 1;
            }
            other => {
                return Err(IngestError::Io(format!(
                    "expected FWASTE-REF-260 on hist-only path for {}, got {other:?}",
                    s.site_id
                )));
            }
        }

        let c_int = RationalInterval::exact_decimal(s.envelope_c_tons)?;
        let a_int = RationalInterval::exact_decimal(s.annual_rate_tons)?;
        let r_state = Ratio::from_decimal(s.state_remaining_tons)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if r_state <= Ratio::ZERO {
            return Err(IngestError::Usage(format!(
                "site {} state_remaining_tons must be > 0",
                s.site_id
            )));
        }

        // 2. Real production path FIRST (validates all rows & table tags): hist ∪ annual deduplicated + quarantine.
        let (cum_comp, w_int) = compile_cumulative_disposal(
            &s.site_id,
            &s.hist_rows,
            AnnualTableInput::AnnualRows(&s.annual_rows),
        )?;
        // A point benchmark cannot use the first observed duplicate or the
        // midpoint of an unresolved interval. Keep all rows in the diagnostic.
        cum_comp.coverage.require_t1_vintage(2023)?;
        if !cum_comp.quarantined_duplicates.is_empty() {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!("site {} has conflicting disposal totals. Review the year intervals before computing point ratios", s.site_id),
            )
            .with_evidence(format!("disputed_years={:?}", cum_comp.quarantined_duplicates.iter().map(|d| d.year).collect::<Vec<_>>()))
            .into());
        }
        contradictions.extend(cum_comp.contradictions);

        // Diagnostic hist-only comparison (explicitly NEVER emitted as a valid card!).
        let mut hist_by_key: BTreeMap<(&str, u16), Ratio> = BTreeMap::new();
        for h in &s.hist_rows {
            let v = h.validate()?;
            hist_by_key
                .entry((h.facility_id.as_str(), h.year))
                .or_insert(v);
        }
        let mut w_hist = Ratio::ZERO;
        for v in hist_by_key.values() {
            w_hist = w_hist
                .checked_add(*v)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
        }
        let r_hist_only = c_int
            .lo
            .checked_sub(w_hist)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if r_hist_only > Ratio::ZERO {
            let ratio_h = r_hist_only
                .checked_div(r_state)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            diag_hist_ratios.push(ratio_h);
        }

        let (eval, raw_r, _life) =
            compute_remaining_and_life(&s.site_id, c_int, w_int, a_int, "t", "as_disposed", 6)?;
        contradictions.extend(eval.contradictions);
        if eval.physical_remaining.is_none() {
            neg_count += 1;
        } else {
            let r_mid = raw_r.midpoint()?;
            if r_mid > Ratio::ZERO {
                let ratio = r_mid
                    .checked_div(r_state)
                    .map_err(|e| IngestError::Usage(e.to_string()))?;
                union_ratios.push(ratio);
            }
        }
    }

    union_ratios.sort();
    diag_hist_ratios.sort();

    let median_r = exact_sorted_quantile(&union_ratios, 1, 2)?;
    let p25_r = exact_sorted_quantile(&union_ratios, 1, 4)?;
    let p75_r = exact_sorted_quantile(&union_ratios, 3, 4)?;
    let hist_med_r = exact_sorted_quantile(&diag_hist_ratios, 1, 2)?;

    Ok(TxBenchSummary {
        site_count: sites.len() as u64,
        positive_ratio_count: union_ratios.len() as u64,
        negative_contradiction_count: neg_count,
        union_median_ratio: ratio_to_decimal(median_r, 4, Rounding::HalfEven)?,
        union_iqr_p25: ratio_to_decimal(p25_r, 4, Rounding::HalfEven)?,
        union_iqr_p75: ratio_to_decimal(p75_r, 4, Rounding::HalfEven)?,
        diagnostic_hist_only_median_ratio: ratio_to_decimal(hist_med_r, 4, Rounding::HalfEven)?,
        hist_only_refusals_verified: hist_refusals,
        contradictions,
    })
}
