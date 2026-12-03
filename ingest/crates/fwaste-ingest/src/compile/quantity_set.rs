//! `QuantitySet` compiler: members, `SetSemantics`-checked intersections, contradictions,
//! `CoverageTier`, `Envelope` staleness, and `ProcurementTask` (`BD-042`, `ADR-CLAIM-05`,
//! `ADR-TWIN-01..05`, `ADR-TWIN-14`, `ADR-TWIN-16`, `KA-WST-64..65`, `KA-WST-89`, `INV-TWIN-1..3`, `INV-P4`).
//!
//! Key guarantees:
//! - **`ADR-CLAIM-05` (`FWASTE-REF-213`, exit 3):** Intersection is legal ONLY for jointly valid
//!   restrictions (`CertifiedEnclosure` or `PartialIdentification`) sharing the same `assumption_set`
//!   and unit/basis. Intersecting statistical intervals (where three 95% CIs intersect to 85.74%, not 95%)
//!   or structural alternatives is refused with `FWASTE-REF-213`; they combine via a named [`FusionRule`].
//! - **`INV-TWIN-1` (`FWASTE-REF-230`, `FWASTE-REF-904`):** No twin quantity is emitted as a point; an
//!   empty intersection emits a typed contradiction showing ALL conflicting members (`FWASTE-REF-904`).
//! - **`ADR-TWIN-02` (`CoverageTier`):** `DecisionGrade` for remaining capacity requires a **third**
//!   distinct observation lineage (state cumulative, permit document, or DEM differencing); a second
//!   correlated report from the same `(reporter, submission_id)` NEVER upgrades coverage tier.
//! - **`ADR-TWIN-14` (`Envelope` & `KA-WST-89`):** Envelope intervals widen proportionally with years
//!   since the last envelope event, and dated permit/SWIS events update the envelope bitemporally (`INV-P13`).
//! - **Wording guard (`FWASTE-REF-492`, §37.7):** Refuses point disclosure phrasing (`"remaining capacity is"`).

use crate::compile::cumulative::{
    ContradictionKind, MethodMember, QtyMethod, QuantityInterval, RationalInterval,
    TwinContradiction, validate_non_circular,
};
use crate::compile::{TaskValue, ratio_to_decimal, tx_time_rfc3339};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Statistical or structural interpretation of a `QuantitySet` member (`ADR-CLAIM-05`, review A04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SetInterpretation {
    /// Deterministic constraint or exact rational enclosure (eligible for set intersection).
    CertifiedEnclosure,
    /// Partial-identification bounds under declared assumptions (eligible for set intersection).
    PartialIdentification,
    /// Statistical confidence/credible interval with nominal coverage in basis points (e.g. `9500` = 95%).
    /// NEVER intersected directly (`FWASTE-REF-213`).
    StatisticalInterval { nominal_coverage_bps: u16 },
    /// Scenario support interval (NEVER intersected directly; `FWASTE-REF-213`).
    ScenarioSupport,
    /// Competing structural model alternative (combine via union/model-indexed/mixture, NEVER intersection).
    StructuralAlternative,
    /// Unidentified / screen-only prior (NEVER intersected directly).
    Unidentified,
}

impl SetInterpretation {
    /// Whether this interpretation represents a jointly valid restriction eligible for set intersection.
    pub const fn allows_intersection(&self) -> bool {
        matches!(
            self,
            SetInterpretation::CertifiedEnclosure | SetInterpretation::PartialIdentification
        )
    }
}

/// Explicit semantics carried by every `QuantitySet` member (`ADR-CLAIM-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSemantics {
    pub target: String,
    pub interpretation: SetInterpretation,
    pub assumption_set: String,
    pub dependence_model: String,
}

impl SetSemantics {
    pub fn validate(&self) -> IngestResult<()> {
        if self.target.trim().is_empty()
            || self.assumption_set.trim().is_empty()
            || self.dependence_model.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "SetSemantics target, assumption_set, and dependence_model must not be empty"
                    .into(),
            ));
        }
        if let SetInterpretation::StatisticalInterval {
            nominal_coverage_bps,
        } = self.interpretation
            && (nominal_coverage_bps == 0 || nominal_coverage_bps >= 10_000)
        {
            return Err(IngestError::Usage(format!(
                "nominal_coverage_bps {nominal_coverage_bps} must be in 1..=9999"
            )));
        }
        Ok(())
    }
}

/// Named combination rule when members cannot be legally intersected (`ADR-CLAIM-05`, `FWASTE-REF-213`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FusionRule {
    /// Exact conservative hull `[min lo, max hi]` across all members.
    UnionHull,
    /// Keep every structural alternative explicitly indexed alongside the outer hull.
    ModelIndexed,
    /// Declared mixture carrying outer support bounds plus individual model members.
    DeclaredMixture,
}

/// Observation lineage class for `ADR-TWIN-02` tiered depth (`DecisionGrade` requires a third distinct lineage
/// for remaining capacity: state cumulative, permit document, or DEM differencing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineageClass {
    GhgrpCapacityMinusCumulative,
    StateRemaining,
    StateCumulative,
    PermitDocument,
    DemDifference,
    SecFiling,
    OperatorSurvey,
}

impl LineageClass {
    /// Whether this lineage counts as a third independent lineage separating `C` error from `W` error (`ADJ-20`).
    pub const fn is_third_capacity_lineage(self) -> bool {
        matches!(
            self,
            LineageClass::StateCumulative
                | LineageClass::PermitDocument
                | LineageClass::DemDifference
        )
    }
}

/// One member entering a [`QuantitySet`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetMember {
    pub member: MethodMember,
    pub semantics: SetSemantics,
    pub lineage_class: LineageClass,
    /// Tenant-only overlay (`§41.4`): never leaks into public twin cards.
    pub is_tenant_overlay: bool,
}

impl SetMember {
    pub fn validate(&self) -> IngestResult<()> {
        self.member.lineage.validate(&self.member.site_id)?;
        let _ = self.member.interval.as_rational()?;
        self.semantics.validate()?;
        Ok(())
    }
}

/// Twin depth tier (`ADR-TWIN-02`, amended after review A04/A05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageTier {
    Catalogue,
    Node,
    QuantifiedOneMethod,
    DecisionGrade,
}

/// Which twin measurand a [`QuantitySet`] represents (`ADR-TWIN-02`, `ADR-TWIN-15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwinMeasurand {
    RemainingCapacity,
    AnnualTons,
    RemainingLife,
    Density,
    EnvelopeCapacity,
}

/// Compiled outcome of combining a [`QuantitySet`]'s members (`ADR-TWIN-01`, `ADR-CLAIM-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SetResult {
    /// Single method member (`QuantifiedOneMethod`).
    SingleMember { interval: QuantityInterval },
    /// Non-empty exact intersection across jointly valid members.
    Intersection { interval: QuantityInterval },
    /// Empty intersection: typed contradiction naming ALL conflicting members (`FWASTE-REF-904`, `INV-TWIN-1`).
    EmptyContradiction {
        contradiction: TwinContradiction,
        conflicting_members: Vec<(QtyMethod, QuantityInterval)>,
    },
    /// Non-intersection fusion (`UnionHull` / `ModelIndexed` / `DeclaredMixture`) for statistical/structural members.
    Fused {
        rule: FusionRule,
        hull: QuantityInterval,
        alternatives: Vec<(QtyMethod, QuantityInterval)>,
    },
}

/// Compiled multi-member `QuantitySet` (`BD-042`, `ADR-TWIN-01`, `ADR-TWIN-02`, `ADR-CLAIM-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuantitySet {
    pub site_id: String,
    pub measurand: TwinMeasurand,
    pub members: Vec<SetMember>,
    pub result: SetResult,
    pub coverage_tier: CoverageTier,
    pub distinct_lineages: u64,
    pub has_third_capacity_lineage: bool,
    pub contradictions: Vec<TwinContradiction>,
}

impl QuantitySet {
    /// Extract the active interval if non-empty, or refuse with `FWASTE-REF-904` (exit 4) when empty,
    /// attaching every conflicting member interval in `evidence` (`INV-TWIN-1`).
    pub fn require_non_empty_interval(&self) -> IngestResult<&QuantityInterval> {
        match &self.result {
            SetResult::SingleMember { interval } | SetResult::Intersection { interval } => {
                Ok(interval)
            }
            SetResult::Fused { hull, .. } => Ok(hull),
            SetResult::EmptyContradiction {
                contradiction,
                conflicting_members,
            } => {
                let mut ref904 =
                    IngestRefusal::new(codes::REF_EMPTY_INTERSECTION, contradiction.detail.clone())
                        .with_arg("<id>", &self.site_id);
                for (method, iv) in conflicting_members {
                    ref904 = ref904.with_evidence(format!(
                        "{method:?}=[{}..{}] {} ({})",
                        iv.lo, iv.hi, iv.unit, iv.basis
                    ));
                }
                Err(ref904.into())
            }
        }
    }

    /// Demanding a point scalar from a `QuantitySet` ALWAYS refuses with `FWASTE-REF-230` (exit 3, `INV-TWIN-1`).
    pub fn require_point(&self) -> IngestResult<Decimal> {
        Err(IngestRefusal::new(
            codes::REF_POINT_OF_SET,
            format!(
                "site {}: QuantitySet {:?} is set-only and cannot be emitted as a point (INV-TWIN-1)",
                self.site_id, self.measurand
            ),
        )
        .with_arg("<id>", &self.site_id)
        .into())
    }
}

/// Compute `CoverageTier` strictly from distinct observation lineages (`ADR-TWIN-02`, review A04/A05).
///
/// - Zero members → `Catalogue`
/// - Distinct `(reporter, submission_id)` count == 1 → `QuantifiedOneMethod` (even if multiple correlated rows exist!)
/// - For `TwinMeasurand::RemainingCapacity`: `DecisionGrade` requires ≥ 3 distinct `(reporter, submission_id)`
///   lineages AND at least one third-lineage source (`StateCumulative`, `PermitDocument`, or `DemDifference`),
///   AND a non-empty, non-contradictory result!
/// - For `AnnualTons` / `EnvelopeCapacity` / `RemainingLife` / `Density`: `DecisionGrade` requires ≥ 2
///   distinct `(reporter, submission_id)` lineages with distinct `LineageClass`es and no empty contradiction.
fn classify_coverage_tier(
    measurand: TwinMeasurand,
    members: &[SetMember],
    has_empty_contradiction: bool,
) -> (CoverageTier, u64, bool) {
    if members.is_empty() {
        return (CoverageTier::Catalogue, 0, false);
    }
    let mut distinct_submissions: BTreeSet<(String, String)> = BTreeSet::new();
    let mut distinct_classes: BTreeSet<LineageClass> = BTreeSet::new();
    let mut has_third = false;

    for m in members {
        distinct_submissions.insert((
            m.member.lineage.reporter.trim().to_ascii_lowercase(),
            m.member.lineage.submission_id.trim().to_ascii_lowercase(),
        ));
        distinct_classes.insert(m.lineage_class);
        if m.lineage_class.is_third_capacity_lineage() {
            has_third = true;
        }
    }

    let n_distinct = distinct_submissions.len() as u64;
    if has_empty_contradiction || n_distinct <= 1 {
        return (CoverageTier::QuantifiedOneMethod, n_distinct, has_third);
    }

    let tier = match measurand {
        TwinMeasurand::RemainingCapacity => {
            if n_distinct >= 3 && distinct_classes.len() >= 3 && has_third {
                CoverageTier::DecisionGrade
            } else {
                CoverageTier::QuantifiedOneMethod
            }
        }
        _ => {
            if n_distinct >= 2 && distinct_classes.len() >= 2 {
                CoverageTier::DecisionGrade
            } else {
                CoverageTier::QuantifiedOneMethod
            }
        }
    };
    (tier, n_distinct, has_third)
}

/// Compile a [`QuantitySet`] by intersecting jointly valid members (`ADR-CLAIM-05`, `ADR-TWIN-01/02`, `BD-042`).
///
/// Refuses:
/// - `FWASTE-REF-213` (exit 3): if ≥ 2 members are passed for intersection and ANY member is statistical,
///   scenario, structural, or unidentified, OR if members have differing `assumption_set`s;
/// - `FWASTE-REF-251` (exit 3): if any two members share `(reporter, submission_id)` (`INV-TWIN-3`);
/// - `FWASTE-REF-901` (exit 3): if any member comes from an aggregate fit;
/// - `FWASTE-REF-902` (exit 4): if any GHGRP member cites a rescinded RY2024+ vintage outside T3;
/// - `FWASTE-REF-906` (exit 3): if members differ in unit or basis.
///
/// If all members are legally intersectable and their intersection is empty, returns a [`QuantitySet`]
/// whose `result` is [`SetResult::EmptyContradiction`] (and calling `require_non_empty_interval()` raises
/// `FWASTE-REF-904` with all conflicting members in evidence).
pub fn compile_quantity_set_intersect(
    site_id: &str,
    measurand: TwinMeasurand,
    members: Vec<SetMember>,
    scale: u8,
) -> IngestResult<QuantitySet> {
    if site_id.trim().is_empty() {
        return Err(IngestError::Usage("site_id must not be empty".into()));
    }
    if members.is_empty() {
        return Err(IngestError::Usage(format!(
            "site {site_id}: QuantitySet requires at least one member"
        )));
    }

    validate_members_common(site_id, &members)?;

    if members.len() == 1 {
        let iv = members[0].member.interval.clone();
        let (tier, n_dist, has_third) = classify_coverage_tier(measurand, &members, false);
        return Ok(QuantitySet {
            site_id: site_id.to_string(),
            measurand,
            members,
            result: SetResult::SingleMember { interval: iv },
            coverage_tier: tier,
            distinct_lineages: n_dist,
            has_third_capacity_lineage: has_third,
            contradictions: Vec::new(),
        });
    }

    // ADR-CLAIM-05: intersection is legal ONLY for jointly valid restrictions under a single assumption set!
    let base_assumption = members[0].semantics.assumption_set.trim();
    for m in &members {
        if !m.semantics.interpretation.allows_intersection() {
            return Err(IngestRefusal::new(
                codes::REF_INVALID_INTERSECTION_SEMANTICS,
                format!(
                    "site {site_id}: cannot intersect member {:?} with interpretation {:?} \
                     (review A04 / ADR-CLAIM-05: statistical or structural members require a named fusion rule)",
                    m.member.lineage.method, m.semantics.interpretation
                ),
            )
            .with_arg("<r>", "union")
            .with_evidence(format!(
                "method={:?}, interpretation={:?}",
                m.member.lineage.method, m.semantics.interpretation
            ))
            .into());
        }
        if m.semantics.assumption_set.trim() != base_assumption {
            return Err(IngestRefusal::new(
                codes::REF_INVALID_INTERSECTION_SEMANTICS,
                format!(
                    "site {site_id}: cannot intersect members under differing assumption sets ({:?} vs {:?}; ADR-CLAIM-05)",
                    base_assumption, m.semantics.assumption_set
                ),
            )
            .with_arg("<r>", "union")
            .into());
        }
    }

    // Exact rational intersection across all members.
    let mut acc = members[0].member.interval.as_rational()?;
    let mut empty = false;
    for m in members.iter().skip(1) {
        let r = m.member.interval.as_rational()?;
        match acc.intersect(r) {
            Some(next) => acc = next,
            None => {
                empty = true;
                break;
            }
        }
    }

    let unit = members[0].member.interval.unit.clone();
    let basis = members[0].member.interval.basis.clone();

    if empty {
        let conflicting: Vec<(QtyMethod, QuantityInterval)> = members
            .iter()
            .map(|m| (m.member.lineage.method, m.member.interval.clone()))
            .collect();
        let detail = format!(
            "site {site_id}: empty intersection across {} members for {:?} ({unit} / {basis}); \
             all conflicting member sets preserved (INV-TWIN-1)",
            conflicting.len(),
            measurand
        );
        let contradiction = TwinContradiction {
            site_id: site_id.to_string(),
            kind: ContradictionKind::EmptyIntersection,
            detail,
        };
        let (tier, n_dist, has_third) = classify_coverage_tier(measurand, &members, true);
        return Ok(QuantitySet {
            site_id: site_id.to_string(),
            measurand,
            members,
            result: SetResult::EmptyContradiction {
                contradiction: contradiction.clone(),
                conflicting_members: conflicting,
            },
            coverage_tier: tier,
            distinct_lineages: n_dist,
            has_third_capacity_lineage: has_third,
            contradictions: vec![contradiction],
        });
    }

    let inter_q = acc.to_quantity_interval(scale, unit, basis)?;
    let (tier, n_dist, has_third) = classify_coverage_tier(measurand, &members, false);
    Ok(QuantitySet {
        site_id: site_id.to_string(),
        measurand,
        members,
        result: SetResult::Intersection { interval: inter_q },
        coverage_tier: tier,
        distinct_lineages: n_dist,
        has_third_capacity_lineage: has_third,
        contradictions: Vec::new(),
    })
}

/// Combine statistical or structural members safely using a named [`FusionRule`] (`ADR-CLAIM-05`).
pub fn compile_quantity_set_fused(
    site_id: &str,
    measurand: TwinMeasurand,
    members: Vec<SetMember>,
    rule: FusionRule,
    scale: u8,
) -> IngestResult<QuantitySet> {
    if site_id.trim().is_empty() {
        return Err(IngestError::Usage("site_id must not be empty".into()));
    }
    if members.is_empty() {
        return Err(IngestError::Usage(format!(
            "site {site_id}: QuantitySet requires at least one member"
        )));
    }
    validate_members_common(site_id, &members)?;

    let first = members[0].member.interval.as_rational()?;
    let mut lo = first.lo;
    let mut hi = first.hi;
    for m in members.iter().skip(1) {
        let r = m.member.interval.as_rational()?;
        lo = lo.min(r.lo);
        hi = hi.max(r.hi);
    }
    let hull = RationalInterval::new(lo, hi)?.to_quantity_interval(
        scale,
        &members[0].member.interval.unit,
        &members[0].member.interval.basis,
    )?;
    let alternatives: Vec<(QtyMethod, QuantityInterval)> = members
        .iter()
        .map(|m| (m.member.lineage.method, m.member.interval.clone()))
        .collect();
    let (tier, n_dist, has_third) = classify_coverage_tier(measurand, &members, false);
    Ok(QuantitySet {
        site_id: site_id.to_string(),
        measurand,
        members,
        result: SetResult::Fused {
            rule,
            hull,
            alternatives,
        },
        coverage_tier: tier,
        distinct_lineages: n_dist,
        has_third_capacity_lineage: has_third,
        contradictions: Vec::new(),
    })
}

fn validate_members_common(site_id: &str, members: &[SetMember]) -> IngestResult<()> {
    let unit0 = &members[0].member.interval.unit;
    let basis0 = &members[0].member.interval.basis;
    for (i, m) in members.iter().enumerate() {
        if m.member.site_id != site_id {
            return Err(IngestError::Usage(format!(
                "member {i} site_id {:?} does not match QuantitySet site_id {:?}",
                m.member.site_id, site_id
            )));
        }
        m.validate()?;
        if &m.member.interval.unit != unit0 || &m.member.interval.basis != basis0 {
            return Err(IngestRefusal::new(
                codes::REF_NO_AUF_CONVERSION,
                format!(
                    "site {site_id}: member {i} unit/basis ({}/{}) differs from member 0 ({unit0}/{basis0})",
                    m.member.interval.unit, m.member.interval.basis
                ),
            )
            .into());
        }
        for other in members.iter().skip(i + 1) {
            validate_non_circular(&m.member.lineage, &other.member.lineage)?;
        }
    }
    Ok(())
}

/// Wording guard (`FWASTE-REF-492`, §37.7): refuse disclosure-tone point claims (`"remaining capacity is"`).
pub fn check_capacity_wording(text: &str) -> IngestResult<()> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("remaining capacity is") {
        return Err(IngestRefusal::new(
            codes::REF_CAPACITY_DISCLOSURE_TONE,
            "prohibited point disclosure tone (\"remaining capacity is\"): state \"admissible set ...; not a capacity disclosure\" (§37.7)",
        )
        .with_evidence(format!("offending_text={text:?}"))
        .into());
    }
    Ok(())
}

// ============================================================================
// Envelope & Envelope Staleness (ADR-TWIN-14, KA-WST-89, IW-02)
// ============================================================================

/// Authoritative source categories for capacity envelope events (`ADR-TWIN-14`: news is T4 lead, never a fact!).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvelopeEventKind {
    StatePermitAction,
    SwisSnapshotDiff,
    TitleVDesignCapacity,
    SecAggregateExpansion,
}

/// One dated capacity-envelope change event (`ADR-TWIN-14`, `KA-WST-89`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvelopeEvent {
    pub event_id: String,
    pub site_id: String,
    pub kind: EnvelopeEventKind,
    /// Net capacity change (positive for expansion, negative for downward revision) in the envelope's unit.
    pub delta_capacity: Decimal,
    pub effective: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
}

impl EnvelopeEvent {
    pub fn validate(&self) -> IngestResult<Ratio> {
        if self.event_id.trim().is_empty()
            || self.site_id.trim().is_empty()
            || self.source_snapshot.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "EnvelopeEvent ids and source_snapshot must not be empty".into(),
            ));
        }
        Ratio::from_decimal(self.delta_capacity).map_err(|e| IngestError::Usage(e.to_string()))
    }
}

/// Capacity envelope with dated change events and staleness widening (`ADR-TWIN-14`, `KA-WST-89`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapacityEnvelope {
    pub site_id: String,
    pub base_capacity: QuantityInterval,
    pub base_as_of: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub base_known_from: TxTime,
    /// Staleness widening half-width added per elapsed year since the last envelope event, in basis points
    /// (e.g. `500` = ±5.00% per year since last envelope event; capped conservatively).
    pub staleness_bps_per_year: u16,
    pub events: Vec<EnvelopeEvent>,
}

/// Evaluated envelope at a bitemporal cut `(valid_date, known_at)` (`ADR-TWIN-14`, `INV-P13`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvelopeSnapshot {
    pub site_id: String,
    pub as_of_valid: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub as_known_at: TxTime,
    /// Pre-widening capacity after applying all events known at `as_known_at` and effective ≤ `as_of_valid`.
    pub event_adjusted_capacity: QuantityInterval,
    /// Staleness-widened capacity envelope (wider as time passes without a fresh envelope event).
    pub staleness_widened_capacity: QuantityInterval,
    pub applied_event_ids: Vec<String>,
    pub last_event_date: Date,
    /// Staleness widening half-width fraction applied (exact decimal, e.g. `"0.1000"` = ±10%).
    pub staleness_half_width: Decimal,
}

impl CapacityEnvelope {
    /// Evaluate this envelope at `(valid_date, known_at)` (`ADR-TWIN-14`, `KA-WST-89`, `INV-P13`).
    ///
    /// - Events with `known_from > known_at` or `effective > valid_date` are NEVER visible (`INV-P13`).
    /// - Years elapsed since the latest visible event (or `base_as_of`) widen `[lo, hi]` by
    ///   `± (elapsed_days / 365) * (staleness_bps_per_year / 10_000)` (floored at 0 on `lo`).
    pub fn evaluate_as_of(
        &self,
        valid_date: Date,
        known_at: TxTime,
        scale: u8,
    ) -> IngestResult<EnvelopeSnapshot> {
        if self.site_id.trim().is_empty() {
            return Err(IngestError::Usage("site_id must not be empty".into()));
        }
        if self.base_known_from > known_at {
            return Err(IngestRefusal::new(
                codes::REF_BACKDATED_KNOWLEDGE,
                format!(
                    "site {}: base envelope known_from {} exceeds requested cut {}",
                    self.site_id,
                    self.base_known_from.unix_seconds(),
                    known_at.unix_seconds()
                ),
            )
            .into());
        }

        let mut cap = self.base_capacity.as_rational()?;
        if cap.lo < Ratio::ZERO {
            return Err(IngestError::Usage(format!(
                "site {}: base_capacity lower bound must be non-negative",
                self.site_id
            )));
        }
        let mut last_event = self.base_as_of;
        let mut applied_ids = Vec::new();
        let mut seen_event_ids: BTreeSet<&str> = BTreeSet::new();

        for ev in &self.events {
            if !seen_event_ids.insert(ev.event_id.as_str()) {
                return Err(IngestError::Usage(format!(
                    "site {}: duplicate envelope event_id {:?} (would double-apply capacity delta)",
                    self.site_id, ev.event_id
                )));
            }
            if ev.site_id != self.site_id {
                return Err(IngestError::Usage(format!(
                    "envelope event {} site_id {:?} != {:?}",
                    ev.event_id, ev.site_id, self.site_id
                )));
            }
            let delta = ev.validate()?;
            if ev.known_from <= known_at && ev.effective <= valid_date {
                let d_iv = RationalInterval::exact_ratio(delta);
                cap = cap.checked_add(d_iv)?;
                if ev.effective > last_event {
                    last_event = ev.effective;
                }
                applied_ids.push(ev.event_id.clone());
            }
        }
        if cap.hi < Ratio::ZERO {
            return Err(IngestError::Usage(format!(
                "site {}: applied envelope events drive design capacity strictly negative",
                self.site_id
            )));
        }
        let cap_nonneg = RationalInterval::new(cap.lo.max(Ratio::ZERO), cap.hi)?;

        let elapsed_days = (valid_date.days_since_epoch() - last_event.days_since_epoch()).max(0);
        // half_width = (elapsed_days / 365) * (staleness_bps_per_year / 10_000)
        let half_width = if elapsed_days == 0 || self.staleness_bps_per_year == 0 {
            Ratio::ZERO
        } else {
            Ratio::new(
                i128::from(elapsed_days) * i128::from(self.staleness_bps_per_year),
                365 * 10_000,
            )
            .map_err(|e| IngestError::Usage(e.to_string()))?
        };

        let one = Ratio::int(1).map_err(|e| IngestError::Usage(e.to_string()))?;
        let lo_factor = (one
            .checked_sub(half_width)
            .map_err(|e| IngestError::Usage(e.to_string()))?)
        .max(Ratio::ZERO);
        let hi_factor = one
            .checked_add(half_width)
            .map_err(|e| IngestError::Usage(e.to_string()))?;

        let widened_lo = cap_nonneg
            .lo
            .checked_mul(lo_factor)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let widened_hi = cap_nonneg
            .hi
            .checked_mul(hi_factor)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let widened = RationalInterval::new(widened_lo, widened_hi)?;

        Ok(EnvelopeSnapshot {
            site_id: self.site_id.clone(),
            as_of_valid: valid_date,
            as_known_at: known_at,
            event_adjusted_capacity: cap_nonneg.to_quantity_interval(
                scale,
                &self.base_capacity.unit,
                &self.base_capacity.basis,
            )?,
            staleness_widened_capacity: widened.to_quantity_interval(
                scale,
                &self.base_capacity.unit,
                &self.base_capacity.basis,
            )?,
            applied_event_ids: applied_ids,
            last_event_date: last_event,
            staleness_half_width: ratio_to_decimal(half_width, 4, Rounding::HalfEven)?,
        })
    }
}

/// One procurement work-queue task generated from a twin contradiction (`ADR-TWIN-16`, `IW-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcurementTask {
    pub id: String,
    pub kind: ContradictionKind,
    pub sites: Vec<String>,
    pub resolver: String,
    pub value: TaskValue,
    pub cost_lo_usd: Decimal,
    pub cost_hi_usd: Decimal,
    pub delay_days: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<Date>,
}

impl ProcurementTask {
    pub fn validate(&self) -> IngestResult<()> {
        if self.id.trim().is_empty() || self.resolver.trim().is_empty() || self.sites.is_empty() {
            return Err(IngestError::Usage(
                "ProcurementTask requires non-empty id, resolver, and >= 1 site".into(),
            ));
        }
        self.value.validate()?;
        let lo =
            Ratio::from_decimal(self.cost_lo_usd).map_err(|e| IngestError::Usage(e.to_string()))?;
        let hi =
            Ratio::from_decimal(self.cost_hi_usd).map_err(|e| IngestError::Usage(e.to_string()))?;
        if lo < Ratio::ZERO || lo > hi {
            return Err(IngestError::Usage(format!(
                "ProcurementTask cost [{}, {}] is invalid",
                self.cost_lo_usd, self.cost_hi_usd
            )));
        }
        Ok(())
    }
}

/// Enforce `INV-P4` (`ADR-TWIN-05`): a prospective twin life forecast or contradiction resolution must be
/// registered strictly BEFORE the next state release date (`registered_date < next_release_date`),
/// refusing post-release backdated claims with `FWASTE-REF-206` (exit 3).
pub fn check_prospective_twin_registration(
    site_id: &str,
    registered_date: Date,
    next_state_release: Date,
) -> IngestResult<()> {
    if registered_date >= next_state_release {
        return Err(IngestRefusal::new(
            206,
            format!(
                "site {site_id}: forecast registration date {registered_date} is on/after state release \
                 {next_state_release} (INV-P4 / ADR-TWIN-05)"
            ),
        )
        .with_evidence(format!(
            "site_id={site_id}, registered_date={registered_date}, next_state_release={next_state_release}"
        ))
        .into());
    }
    Ok(())
}
