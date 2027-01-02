//! Claims (BD-013; plan §8, ADR-CLAIM-01..06, INV-CLAIM-1..3).
//!
//! A [`ClaimRecord`] is an immutable value about one subject and one typed measurand. It carries its evidence class,
//! its knowledge status in five orthogonal dimensions, its bases, its observation lineage and its ancestry. It is
//! built only by [`ClaimRecord::new`] (or decoded by [`ClaimRecord::decode`], which goes through `new`). Both refuse
//! a claim with no evidence class or an empty basis (FWASTE-REF-210). The value is read only through
//! [`ClaimRecord::reading`], which hands it out together with its basis, evidence class and knowledge status
//! (INV-CLAIM-1).
//!
//! The rules raised here, each with its registered exit and next action:
//! - REF-201: an `Estimated` value used where the consumer requires a `Known` one ([`ClaimRecord::require_known`]).
//! - REF-210: no evidence class or no basis ([`ClaimRecord::new`]).
//! - REF-213: statistical or structural members intersected ([`QuantitySet::combine`]).
//! - REF-214: independence assumed between claims with shared ancestry ([`assume_independent`]).
//! - REF-217: an absent row read as censored or zero without applicability evidence ([`read_absent`]).
//! - REF-230: a point asked of a set-only quantity; the set comes back with the refusal ([`QuantitySet::point`]).
//! - REF-232: back-cast history cited as measured ([`ClaimRecord::cite_as_measured`]).
//! - REF-705: a Shadow claim offered to the twin store ([`admit`]).
//! - REF-904: a point asked of a contradiction, an empty intersection with both sides shown ([`QuantitySet::point`]).
//! - REF-907: a joined-site error scale moved to an unjoined or sub-threshold site ([`check_transfer`]; INV-CLAIM-3).
//!
//! INV-CLAIM-2 is [`admit`]: a claim with `Synthetic` evidence, itself or anywhere in its ancestry, never enters the
//! twin or Shadow store, and a twin claim enters a Sim world only relabelled by [`relabel_for_sim`]. The registry has
//! no code for the Synthetic case, so it is a typed [`CoreError::Invalid`], not a refusal (an open owner decision).
//!
//! OPEN-CLAIM-1's fail-closed default is in force: an `Elicited` claim is not allowed in v1.
//!
//! On the wire no value is a JSON number: quantities are `fwaste-wire` exact objects `{amount, quantum, unit,
//! basis}`, and dates and times are strings (GATE-CLAIM-01).

use crate::ids::{
    ClaimId, MeasurandId, MethodId, ModelId, ObservationId, PrincipalId, RefId, RuleId, SourceId,
};
use crate::time::{Date, TimeInterval};
use crate::units::BasisVector;
use crate::{CoreError, CoreResult, Ratio, RefCode, Refusal};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::{World, check_as_of};
use fwaste_wire::exact::Exact;
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeSet;

// ------------------------------------------------------------------------------------------------ evidence class

/// What read a `Measured` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstrumentClass {
    CertifiedScale,
    InMotionScale,
    Survey,
    Meter,
}

/// The method a reporter declares for a reported quantity. GHGRP's `OTHER` marks back-cast history (E609).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MethodFlag {
    Scales,
    Calculated,
    Other,
}

/// How a value was produced (ADR-CLAIM-02). It says how, not that the value is true: `Measured` means an instrument
/// read it, not that the instrument was right.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "class", rename_all = "snake_case")]
pub enum EvidenceClass {
    Measured {
        instrument: InstrumentClass,
    },
    Reported {
        reporter: SourceId,
        method: MethodFlag,
    },
    /// Exact arithmetic on stated operands. Its operands' classes stay in the ancestry, so a `Derived` wrapper
    /// hides neither `Synthetic` nor back-cast inputs.
    Derived {
        derivation: RefId,
    },
    ModelledCalibrated {
        model: ModelId,
        calibration: RefId,
    },
    /// Regulatory default parameters (ADJ-03): a reference set for a purpose, never calibrated.
    ModelledAuthority {
        set: RefId,
    },
    ModelledUncalibrated {
        model: ModelId,
    },
    Transferred {
        from: RefId,
        rule: RuleId,
    },
    /// Not allowed in v1 (OPEN-CLAIM-1).
    Elicited {
        panel: RefId,
    },
    Assumed {
        by: PrincipalId,
        reason: RefId,
    },
    /// Sim only (L4).
    Synthetic {
        world: RefId,
    },
    Assertion {
        by: PrincipalId,
    },
}

impl EvidenceClass {
    /// The class's name on the wire.
    pub fn name(&self) -> &'static str {
        match self {
            EvidenceClass::Measured { .. } => "measured",
            EvidenceClass::Reported { .. } => "reported",
            EvidenceClass::Derived { .. } => "derived",
            EvidenceClass::ModelledCalibrated { .. } => "modelled_calibrated",
            EvidenceClass::ModelledAuthority { .. } => "modelled_authority",
            EvidenceClass::ModelledUncalibrated { .. } => "modelled_uncalibrated",
            EvidenceClass::Transferred { .. } => "transferred",
            EvidenceClass::Elicited { .. } => "elicited",
            EvidenceClass::Assumed { .. } => "assumed",
            EvidenceClass::Synthetic { .. } => "synthetic",
            EvidenceClass::Assertion { .. } => "assertion",
        }
    }

    fn is_back_cast(&self) -> bool {
        matches!(
            self,
            EvidenceClass::Reported {
                method: MethodFlag::Other,
                ..
            }
        )
    }

    fn calibration(&self) -> Option<&RefId> {
        match self {
            EvidenceClass::ModelledCalibrated { calibration, .. } => Some(calibration),
            _ => None,
        }
    }
}

// --------------------------------------------------------------------------------------------- knowledge status

/// A lane in which a quantity can or cannot be observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lane {
    Public,
    Tenant,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Availability {
    Observed,
    /// Actual tip fees are not observable in the public lane (E222); a tenant's invoice observes them.
    NotObservableInLane {
        lane: Lane,
    },
    MissingUnknown,
    Unmatched,
    /// Censored on generation, with the claim that carries the applicability evidence (ADR-CLAIM-03).
    ConfirmedCensored {
        applicability: ClaimId,
    },
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Freshness {
    Current,
    Stale { clock: RefId },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Consistency {
    Consistent,
    Conflicted { contradiction: RefId },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Visibility {
    Visible,
    Redacted { scope: RefId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Estimation {
    Known,
    Estimated,
    Unknown,
}

/// Five orthogonal dimensions (review A06): a value can be stale, conflicted and redacted at once.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeStatus {
    pub availability: Availability,
    pub freshness: Freshness,
    pub consistency: Consistency,
    pub visibility: Visibility,
    pub estimation: Estimation,
}

impl KnowledgeStatus {
    /// Observed, current, consistent, visible, with the given estimation state.
    pub fn observed(estimation: Estimation) -> KnowledgeStatus {
        KnowledgeStatus {
            availability: Availability::Observed,
            freshness: Freshness::Current,
            consistency: Consistency::Consistent,
            visibility: Visibility::Visible,
            estimation,
        }
    }
}

// ----------------------------------------------------------------------------------------------- representation

/// What kind of interval a claim's two bounds are.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IntervalKind {
    CertifiedEnclosure,
    PartialIdentification,
    UncertaintyUnderAssumptions { set: RefId },
}

/// The absence classes (§8.4; aggregates §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbsenceClass {
    /// Outside the mirrored scope: no contribution.
    A0,
    /// Unsearched: no contribution, never "none".
    A1,
    /// Searched, nothing published: a conditional negative with effort and expiry.
    A2,
    /// Confirmed below an applicability threshold, with the evidence: censored on generation, nothing about capacity.
    A3,
    /// A "we looked" with no record: unknown.
    A4,
    /// An absent row with no applicability evidence (join failure, unmirrored vintage, late publication).
    A5,
}

/// A statement about a search, never a zero (ADR-CLAIM-03).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbsenceRecord {
    pub class: AbsenceClass,
    pub source: SourceId,
    /// What was searched, for A2.
    pub effort: Option<String>,
    /// When an A2 negative lapses.
    pub expires: Option<Date>,
    /// The claim carrying applicability and threshold evidence, for A3.
    pub applicability: Option<ClaimId>,
}

impl AbsenceRecord {
    fn check(&self, id: &ClaimId, availability: &Availability) -> CoreResult<()> {
        match self.class {
            AbsenceClass::A2
                if self.effort.as_deref().is_none_or(|s| s.trim().is_empty())
                    || self.expires.is_none() =>
            {
                Err(invalid(
                    "an A2 absence is a conditional negative: it needs its search effort and an expiry",
                ))
            }
            AbsenceClass::A3 => match availability {
                Availability::ConfirmedCensored { applicability }
                    if Some(applicability) == self.applicability.as_ref()
                        && applicability != id =>
                {
                    Ok(())
                }
                _ => Err(invalid(
                    "an A3 absence and its ConfirmedCensored status must name the same distinct applicability claim",
                )),
            },
            AbsenceClass::A5
                if !matches!(
                    availability,
                    Availability::MissingUnknown | Availability::Unmatched
                ) || self.applicability.is_some() =>
            {
                Err(invalid(
                    "an A5 absence is MissingUnknown or Unmatched and has no applicability evidence",
                ))
            }
            _ if matches!(availability, Availability::ConfirmedCensored { .. }) => {
                Err(invalid("only an A3 absence can be ConfirmedCensored"))
            }
            _ => Ok(()),
        }
    }
}

/// A claim's value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Representation {
    Point {
        value: Exact,
    },
    Interval {
        interval: IntervalKind,
        lo: Exact,
        hi: Exact,
    },
    /// The quantity is a [`QuantitySet`]; its point value is refused (REF-230).
    Set {
        set: RefId,
    },
    Category {
        category: String,
    },
    Absent {
        absence: AbsenceRecord,
    },
}

// ------------------------------------------------------------------------------------------- measurand, lineage

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum MeasurandFamily {
    /// Ticket mass, survey surface, gas flow.
    World { operator: RefId },
    /// Billed loose cy, a franchise rate, a pay quantity.
    Contract { rule: RuleId },
    /// Avoided disposal, a removed route-day.
    Counterfactual { comparator: RefId },
    /// Regulatory default inputs: a reference set, never a measurement.
    Authority { set: RefId },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measurand {
    pub id: MeasurandId,
    pub family: MeasurandFamily,
}

/// One observation event and where it is cited (ADR-CLAIM-04). A survey repeated in a state report, a permit filing
/// and a 10-K is one lineage with three citations, never three measurements.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationLineage {
    pub event: ObservationId,
    pub citations: Vec<SourceId>,
    /// Common-mode errors (a shared calibration, a shared source document) this event carries.
    pub shared_errors: Vec<RefId>,
}

/// A claim this one was derived from, with the class and world it had, so a wrapper cannot hide them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ancestor {
    pub claim: ClaimId,
    pub evidence: EvidenceClass,
    pub world: World,
}

/// Which check an audited claim has been through (ADR-CLAIM-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationLevel {
    SourceInspected,
    ArithmeticReproduced,
    BenchmarkRerun,
    IndependentlyAdjudicated,
    ProspectivelyValidated,
}

// ------------------------------------------------------------------------------------------------- claim record

/// The fields of a claim before its checks. `evidence` is optional and `basis` may be empty here so that a producer
/// that omits them is refused (REF-210) rather than unrepresentable.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimDraft {
    pub id: ClaimId,
    pub world: World,
    pub subject: RefId,
    pub measurand: Measurand,
    pub support: RefId,
    /// Valid time, half-open: `[valid_from, valid_to)`.
    pub valid_from: Date,
    pub valid_to: Date,
    /// Transaction time, UTC to the second.
    pub as_of: String,
    pub cut: RefId,
    pub value: Representation,
    #[serde(default)]
    pub evidence: Option<EvidenceClass>,
    pub knowledge: KnowledgeStatus,
    pub lineage: Vec<ObservationLineage>,
    pub ancestry: Vec<Ancestor>,
    pub verification: Option<VerificationLevel>,
    #[serde(default)]
    pub basis: BasisVector,
    pub forecast: Option<RefId>,
    pub supersedes: Option<ClaimId>,
}

/// An immutable, checked claim. Its fields are private: build one with [`ClaimRecord::new`] and read its value with
/// [`ClaimRecord::reading`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClaimRecord {
    id: ClaimId,
    world: World,
    subject: RefId,
    measurand: Measurand,
    support: RefId,
    valid_from: Date,
    valid_to: Date,
    as_of: String,
    cut: RefId,
    value: Representation,
    evidence: EvidenceClass,
    knowledge: KnowledgeStatus,
    lineage: Vec<ObservationLineage>,
    ancestry: Vec<Ancestor>,
    verification: Option<VerificationLevel>,
    basis: BasisVector,
    forecast: Option<RefId>,
    supersedes: Option<ClaimId>,
}

/// A claim's value, handed out only together with its basis, evidence class and knowledge status (INV-CLAIM-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading<'a> {
    pub value: &'a Representation,
    pub basis: &'a BasisVector,
    pub evidence: &'a EvidenceClass,
    pub knowledge: &'a KnowledgeStatus,
}

impl ClaimRecord {
    /// Check a draft.
    ///
    /// Refused with REF-210 when it has no evidence class or its basis states nothing. Invalid when the class is
    /// `Elicited` (OPEN-CLAIM-1), when a `Synthetic` claim is outside a Sim world, when the valid time is empty or
    /// backwards, when `as_of` is not UTC to the second, when an interval's bounds cross or differ in unit or
    /// basis, or when an absence record is incomplete for its class.
    pub fn new(d: ClaimDraft) -> CoreResult<ClaimRecord> {
        let Some(evidence) = d.evidence else {
            return Err(claim_refusal(
                RefCode::Ref210,
                &d.id,
                format!("claim {} has no evidence class", d.id),
            ));
        };
        if d.basis.is_empty() {
            return Err(claim_refusal(
                RefCode::Ref210,
                &d.id,
                format!("claim {} states no basis", d.id),
            ));
        }
        if let EvidenceClass::Elicited { panel } = &evidence {
            return Err(invalid(format!(
                "claim {} is elicited (panel {panel}); elicited claims are not allowed in v1 (OPEN-CLAIM-1, \
                 fail-closed until the lead decides, due M1)",
                d.id
            )));
        }
        if matches!(evidence, EvidenceClass::Synthetic { .. }) && d.world != World::Sim {
            return Err(invalid(format!(
                "claim {} is synthetic but its world is {:?}; synthetic claims exist only in a Sim world (L4)",
                d.id, d.world
            )));
        }
        TimeInterval::new(d.valid_from, d.valid_to)?;
        check_as_of(&d.as_of)?;
        match &d.value {
            Representation::Interval { lo, hi, .. } => check_bounds(lo, hi)?,
            Representation::Absent { absence } => {
                absence.check(&d.id, &d.knowledge.availability)?
            }
            Representation::Category { category } if category.trim().is_empty() => {
                return Err(invalid("a category is a non-empty label"));
            }
            _ => {}
        }
        Ok(ClaimRecord {
            id: d.id,
            world: d.world,
            subject: d.subject,
            measurand: d.measurand,
            support: d.support,
            valid_from: d.valid_from,
            valid_to: d.valid_to,
            as_of: d.as_of,
            cut: d.cut,
            value: d.value,
            evidence,
            knowledge: d.knowledge,
            lineage: d.lineage,
            ancestry: d.ancestry,
            verification: d.verification,
            basis: d.basis,
            forecast: d.forecast,
            supersedes: d.supersedes,
        })
    }

    /// Decode a claim from strict JSON and check it as [`ClaimRecord::new`] does: a claim missing its evidence class
    /// or basis is refused (REF-210), a claim missing any other field is invalid.
    pub fn decode(bytes: &[u8]) -> CoreResult<ClaimRecord> {
        ClaimRecord::new(from_strict_json::<ClaimDraft>(bytes)?)
    }

    /// The canonical encoding (every key present, no JSON number).
    pub fn to_canonical_bytes(&self) -> CoreResult<Vec<u8>> {
        Ok(to_canonical_bytes(self)?)
    }

    pub fn reading(&self) -> Reading<'_> {
        Reading {
            value: &self.value,
            basis: &self.basis,
            evidence: &self.evidence,
            knowledge: &self.knowledge,
        }
    }

    pub fn id(&self) -> &ClaimId {
        &self.id
    }

    pub fn world(&self) -> World {
        self.world
    }

    pub fn subject(&self) -> &RefId {
        &self.subject
    }

    pub fn measurand(&self) -> &Measurand {
        &self.measurand
    }

    pub fn evidence(&self) -> &EvidenceClass {
        &self.evidence
    }

    pub fn knowledge(&self) -> &KnowledgeStatus {
        &self.knowledge
    }

    pub fn basis(&self) -> &BasisVector {
        &self.basis
    }

    pub fn lineage(&self) -> &[ObservationLineage] {
        &self.lineage
    }

    pub fn ancestry(&self) -> &[Ancestor] {
        &self.ancestry
    }

    pub fn verification(&self) -> Option<VerificationLevel> {
        self.verification
    }

    pub fn supersedes(&self) -> Option<&ClaimId> {
        self.supersedes.as_ref()
    }

    pub fn forecast(&self) -> Option<&RefId> {
        self.forecast.as_ref()
    }

    pub fn evidence_cut(&self) -> &RefId {
        &self.cut
    }

    pub fn validity(&self) -> (Date, Date) {
        (self.valid_from, self.valid_to)
    }

    pub fn as_of(&self) -> &str {
        &self.as_of
    }

    /// An ADR-FCST-03 response is another checked claim, never a percentage
    /// added to the original. Keep its subject, units, support and lineage.
    /// The interval must contain the entire earlier value and add width.
    pub fn check_wider_estimate(&self, next: &Self, demoted: &KnowledgeStatus) -> CoreResult<()> {
        let refuse = |why: &str| {
            claim_refusal(
                RefCode::Ref202,
                &self.id,
                format!("claim {} cannot widen {}: {why}", next.id, self.id),
            )
        };
        if next.id == self.id
            || next.supersedes() != Some(&self.id)
            || next.world != self.world
            || next.subject != self.subject
            || next.measurand != self.measurand
            || next.support != self.support
            || next.validity() != self.validity()
            || self.forecast.is_none()
            || next.forecast != self.forecast
            || next.cut != self.cut
            || next.basis != self.basis
            || next.evidence != self.evidence
            || next.as_of < self.as_of
        {
            return Err(refuse(
                "supply a superseding estimate for the same forecast, quantity and evidence cut",
            ));
        }
        let mut required = self.knowledge.clone();
        required.estimation = Estimation::Estimated;
        if self.knowledge.estimation == Estimation::Unknown
            || demoted != &required
            || next.knowledge() != demoted
        {
            return Err(refuse(
                "only estimation may change, and the replacement must be Estimated",
            ));
        }
        if !self.lineage.iter().all(|item| next.lineage.contains(item))
            || !self
                .ancestry
                .iter()
                .all(|item| next.ancestry.contains(item))
            || (next.verification.is_some() && next.verification != self.verification)
        {
            return Err(refuse(
                "preserve the cited observations and ancestry without raising verification",
            ));
        }
        let (a, b) = match &self.value {
            Representation::Point { value } => (value, value),
            Representation::Interval { lo, hi, .. } => (lo, hi),
            _ => return Err(refuse("only a point or interval can be widened this way")),
        };
        let Representation::Interval {
            interval: IntervalKind::UncertaintyUnderAssumptions { .. },
            lo,
            hi,
        } = &next.value
        else {
            return Err(refuse(
                "supply an uncertainty interval under named assumptions",
            ));
        };
        if a.unit() != lo.unit() || a.basis() != lo.basis() {
            return Err(refuse("use the original unit and quantity basis"));
        }
        let lower = cmp_exact(lo, a)?;
        let upper = cmp_exact(hi, b)?;
        if lower.is_gt() || upper.is_lt() || (lower.is_eq() && upper.is_eq()) {
            return Err(refuse(
                "the new bounds must strictly contain the prior range",
            ));
        }
        Ok(())
    }

    /// Resolve a declared absence in a particular evidence cut. The supporting observation
    /// must already have existed and cover the period of the absent row. This checks the
    /// reference and its scope, not the underlying reporting threshold.
    pub fn check_absence_reading(
        &self,
        reading: AbsentReading,
        evidence: Option<&ClaimRecord>,
    ) -> CoreResult<()> {
        let Representation::Absent { absence } = &self.value else {
            return Err(invalid("an absence reading needs an absent row"));
        };
        read_absent(absence, reading)?;
        if let Some(e) = evidence
            && Some(&e.id) == absence.applicability.as_ref()
            && e.subject == self.subject
            && e.world == self.world
            && e.as_of <= self.as_of
            && e.valid_from <= self.valid_from
            && e.valid_to >= self.valid_to
            && !matches!(e.value, Representation::Absent { .. })
            && matches!(e.knowledge.availability, Availability::Observed)
            && matches!(e.knowledge.freshness, Freshness::Current)
            && matches!(e.knowledge.consistency, Consistency::Consistent)
            && matches!(e.knowledge.visibility, Visibility::Visible)
            && e.knowledge.estimation == Estimation::Known
        {
            return Ok(());
        }
        Err(Refusal::new(
            RefCode::Ref217,
            "the applicability claim must resolve to current, visible, consistent evidence for the same site, world and period at the original cut",
        ).with_evidence(format!("absence claim {}", self.id)).into())
    }

    /// For a consumer whose ceiling admits only `Known` values: an `Estimated` value is refused (REF-201, procure an
    /// observation), and an `Unknown` one is invalid input.
    pub fn require_known(&self) -> CoreResult<()> {
        match self.knowledge.estimation {
            Estimation::Known => Ok(()),
            Estimation::Estimated => Err(Refusal::new(
                RefCode::Ref201,
                format!(
                    "claim {} is Estimated; this consumer's ceiling admits only Known values",
                    self.id
                ),
            )
            .with_evidence(format!("evidence class: {}", self.evidence.name()))
            .into()),
            Estimation::Unknown => Err(invalid(format!(
                "claim {} is Unknown: there is no value to use",
                self.id
            ))),
        }
    }

    /// Cite this claim as a measurement. Back-cast history, here or anywhere in the ancestry, is refused (REF-232,
    /// exit 4); any other class that is not `Measured` is invalid, since evidence class is computed at the
    /// consuming boundary and never upgraded by the citer (ADR-CLAIM-02).
    pub fn cite_as_measured(&self) -> CoreResult<()> {
        let back_cast = std::iter::once((&self.id, &self.evidence))
            .chain(self.ancestry.iter().map(|a| (&a.claim, &a.evidence)))
            .find(|(_, e)| e.is_back_cast());
        if let Some((claim, _)) = back_cast {
            return Err(claim_refusal(
                RefCode::Ref232,
                &self.id,
                format!(
                    "claim {} rests on back-cast history (reported method OTHER, claim {claim}); it is not a \
                     measurement",
                    self.id
                ),
            ));
        }
        match &self.evidence {
            EvidenceClass::Measured { .. } => Ok(()),
            e => Err(invalid(format!(
                "claim {} is {}, not measured; cite it as {}",
                self.id,
                e.name(),
                e.name()
            ))),
        }
    }
}

impl<'de> Deserialize<'de> for ClaimRecord {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ClaimRecord, D::Error> {
        ClaimRecord::new(ClaimDraft::deserialize(d)?).map_err(de::Error::custom)
    }
}

// ---------------------------------------------------------------------------------------- independence (A05)

/// Assume `a` and `b` independent. Refused (REF-214) when they share an observation event, a common-mode error or a
/// calibration: unknown dependence widens or withholds a decision claim, it never defaults to independence.
pub fn assume_independent(a: &ClaimRecord, b: &ClaimRecord) -> CoreResult<()> {
    let events = |c: &ClaimRecord| -> BTreeSet<String> {
        c.lineage.iter().map(|l| l.event.to_string()).collect()
    };
    let errors = |c: &ClaimRecord| -> BTreeSet<String> {
        c.lineage
            .iter()
            .flat_map(|l| l.shared_errors.iter().map(|e| e.to_string()))
            .collect()
    };
    let calibrations = |c: &ClaimRecord| -> BTreeSet<String> {
        std::iter::once(&c.evidence)
            .chain(c.ancestry.iter().map(|x| &x.evidence))
            .filter_map(|e| e.calibration().map(|k| k.to_string()))
            .collect()
    };
    let mut shared = Vec::new();
    for (what, x, y) in [
        ("observation event", events(a), events(b)),
        ("common-mode error", errors(a), errors(b)),
        ("calibration", calibrations(a), calibrations(b)),
    ] {
        shared.extend(x.intersection(&y).map(|s| format!("shared {what}: {s}")));
    }
    if shared.is_empty() {
        return Ok(());
    }
    let mut r = Refusal::new(
        RefCode::Ref214,
        format!(
            "claims {} and {} share ancestry; they are not independent",
            a.id, b.id
        ),
    )
    .with_arg("<id>", a.id.as_str());
    for s in shared {
        r = r.with_evidence(s);
    }
    Err(r.into())
}

// ------------------------------------------------------------------------------------------------ absence (A06)

/// How a consumer wants to read an absent row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsentReading {
    /// Below an applicability threshold: censored on generation.
    Censored,
    /// Zero.
    Zero,
}

/// Read an absent source row. Only an A3 absence, which carries its applicability evidence, reads as censored; no
/// absence reads as zero (REF-217). Every other absence is `MissingUnknown` or `Unmatched` and creates no bound.
pub fn read_absent(rec: &AbsenceRecord, reading: AbsentReading) -> CoreResult<()> {
    if reading == AbsentReading::Censored
        && rec.class == AbsenceClass::A3
        && rec.applicability.is_some()
    {
        return Ok(());
    }
    let what = match reading {
        AbsentReading::Censored => "censored",
        AbsentReading::Zero => "zero",
    };
    Err(Refusal::new(
        RefCode::Ref217,
        format!(
            "an absent {} row ({:?}) does not support a reading of {what}",
            rec.source, rec.class
        ),
    )
    .with_evidence(match rec.class {
        AbsenceClass::A3 => "A3 censors generation; it says nothing about a zero".to_string(),
        c => format!("{c:?} is a statement about a search, not a value"),
    })
    .into())
}

// ----------------------------------------------------------------------------------------- transfer (C021)

/// Where a site's evidence comes from, for transfers (C021).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverageIndicator {
    /// Joined to the reference data (for example a GHGRP facility matched to a state record).
    pub joined: bool,
    /// Below the reporting threshold.
    pub sub_threshold: bool,
}

/// A rule that moves an error scale from one support to another.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferRule {
    pub id: RuleId,
    pub declares_coverage_indicator: bool,
    pub widened_prior: bool,
}

/// Transfer an error scale from a joined, above-threshold reference class to `to` (INV-CLAIM-3). Refused (REF-907)
/// when `to` is unjoined or sub-threshold and the rule does not declare both the coverage indicator and a widened
/// prior. A transfer between like classes is allowed.
pub fn check_transfer(
    from: CoverageIndicator,
    to: CoverageIndicator,
    rule: &TransferRule,
) -> CoreResult<()> {
    let from_reference = from.joined && !from.sub_threshold;
    let to_weaker = !to.joined || to.sub_threshold;
    if !(from_reference && to_weaker) || (rule.declares_coverage_indicator && rule.widened_prior) {
        return Ok(());
    }
    let mut missing = Vec::new();
    if !rule.declares_coverage_indicator {
        missing.push("the coverage indicator");
    }
    if !rule.widened_prior {
        missing.push("a widened prior");
    }
    Err(Refusal::new(
        RefCode::Ref907,
        format!(
            "transfer rule {} moves a joined-site error scale to an {} site without {}",
            rule.id,
            if to.joined {
                "sub-threshold"
            } else {
                "unjoined"
            },
            missing.join(" or ")
        ),
    )
    .into())
}

// ------------------------------------------------------------------------------------- stores (INV-CLAIM-2)

/// The stores a claim can be admitted to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Store {
    /// The national twin: Reality-world claims from public data.
    Twin,
    /// A tenant's Shadow store.
    Shadow,
    /// A Sim world.
    Sim,
}

/// Admit a claim to a store (INV-CLAIM-2; W10).
/// - Twin: Reality claims only. A Shadow claim, or one with Shadow ancestry, is refused (REF-705, exit 7); a claim
///   with `Synthetic` evidence or ancestry is invalid.
/// - Shadow: Shadow or Reality claims with no `Synthetic` evidence or ancestry.
/// - Sim: Sim claims only; a twin claim enters through [`relabel_for_sim`].
pub fn admit(store: Store, c: &ClaimRecord) -> CoreResult<()> {
    let lineage = || {
        std::iter::once((c.world, &c.evidence))
            .chain(c.ancestry.iter().map(|a| (a.world, &a.evidence)))
    };
    let synthetic = lineage().any(|(_, e)| matches!(e, EvidenceClass::Synthetic { .. }));
    match store {
        Store::Twin | Store::Shadow if synthetic => Err(invalid(format!(
            "claim {} carries synthetic evidence; synthetic claims never enter the {} store (INV-CLAIM-2)",
            c.id,
            if store == Store::Twin {
                "twin"
            } else {
                "Shadow"
            }
        ))),
        Store::Twin if lineage().any(|(w, _)| w == World::Shadow) => Err(Refusal::new(
            RefCode::Ref705,
            format!(
                "claim {} carries Shadow data; Shadow data never reach the twin",
                c.id
            ),
        )
        .into()),
        Store::Twin if c.world != World::Reality => Err(invalid(format!(
            "claim {} is from the {:?} world; the twin holds Reality claims",
            c.id, c.world
        ))),
        Store::Shadow if !matches!(c.world, World::Shadow | World::Reality) => {
            Err(invalid(format!(
                "claim {} is from the {:?} world; a Shadow store holds Shadow and Reality claims",
                c.id, c.world
            )))
        }
        Store::Sim if c.world != World::Sim => Err(invalid(format!(
            "claim {} is from the {:?} world; it enters a Sim world only relabelled by the world generator",
            c.id, c.world
        ))),
        _ => Ok(()),
    }
}

/// §41's world generator: a twin claim enters a Sim world as a new, `Synthetic` claim whose ancestry names the
/// original.
pub fn relabel_for_sim(c: &ClaimRecord, id: ClaimId, world: RefId) -> CoreResult<ClaimRecord> {
    let mut ancestry = c.ancestry.clone();
    ancestry.push(Ancestor {
        claim: c.id.clone(),
        evidence: c.evidence.clone(),
        world: c.world,
    });
    ClaimRecord::new(ClaimDraft {
        id,
        world: World::Sim,
        subject: c.subject.clone(),
        measurand: c.measurand.clone(),
        support: c.support.clone(),
        valid_from: c.valid_from,
        valid_to: c.valid_to,
        as_of: c.as_of.clone(),
        cut: c.cut.clone(),
        value: c.value.clone(),
        evidence: Some(EvidenceClass::Synthetic { world }),
        knowledge: c.knowledge.clone(),
        lineage: c.lineage.clone(),
        ancestry,
        verification: None,
        basis: c.basis,
        forecast: None,
        supersedes: None,
    })
}

// -------------------------------------------------------------------------------------- quantity sets (A04)

/// What a set member's bounds mean (ADR-CLAIM-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetInterpretation {
    CertifiedEnclosure,
    PartialIdentification,
    StatisticalInterval,
    ScenarioSupport,
    StructuralAlternative,
    Unidentified,
}

impl SetInterpretation {
    /// Deterministic restrictions that may be intersected under shared assumptions.
    pub fn jointly_valid(self) -> bool {
        matches!(
            self,
            SetInterpretation::CertifiedEnclosure | SetInterpretation::PartialIdentification
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSemantics {
    pub target: MeasurandId,
    pub interp: SetInterpretation,
    /// A statistical interval's nominal coverage, as an exact fraction string ("0.95").
    pub nominal_coverage: Option<fwaste_wire::exact::Decimal>,
    pub population: RefId,
    pub conditioning: RefId,
    pub assumptions: RefId,
    pub dependence: RefId,
}

/// One method's bounds on the set's quantity, with its own claim, evidence class and semantics.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetMember {
    pub method: MethodId,
    pub claim: ClaimId,
    pub evidence: EvidenceClass,
    pub basis: BasisVector,
    pub knowledge: KnowledgeStatus,
    pub semantics: SetSemantics,
    pub lo: Exact,
    pub hi: Exact,
}

/// How a set's members combine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum FusionRule {
    /// Jointly valid constraints only.
    Intersect,
    Union,
    ModelIndexed,
    NamedFusion {
        procedure: RefId,
        calibration: RefId,
    },
}

/// How much of a decision the set can support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageTier {
    Catalogue,
    QuantifiedOneMethod,
    DecisionGrade,
}

/// A contradiction: jointly valid members whose intersection is empty, every member shown. It is an incompatibility
/// witness, not proof of which source is wrong (ADJ-21).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contradiction {
    pub set: RefId,
    pub members: Vec<SetMember>,
}

/// The result of combining a set's members. Built once per [`QuantitySet::combine`] and never stored in bulk, so its
/// interval variant is not boxed.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Combined {
    /// A derived claim: its evidence class is `Derived` from the set, its basis the set's common basis, and its
    /// knowledge the weakest of its members' (see [`QuantitySet::combine`]).
    Interval {
        lo: Exact,
        hi: Exact,
        evidence: EvidenceClass,
        basis: BasisVector,
        knowledge: KnowledgeStatus,
    },
    Empty {
        contradiction: Contradiction,
    },
    NotComputable {
        reason: String,
    },
}

/// A quantity with two or more method members (ADR-CLAIM-05).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct QuantitySet {
    id: RefId,
    subject: RefId,
    /// `target` on the wire: a set is a collection of claims, not a claim, so it carries no `measurand` key for
    /// GATE-CLAIM-01's check to read as one.
    #[serde(rename = "target")]
    measurand: MeasurandId,
    common_basis: BasisVector,
    members: Vec<SetMember>,
    fusion: FusionRule,
    coverage: CoverageTier,
}

/// A refused point read: the refusal, and the set the caller gets instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointRefused {
    pub refusal: Refusal,
    pub set: QuantitySet,
    pub combined: Combined,
}

impl QuantitySet {
    /// A set of two or more members, each targeting `measurand`, with distinct methods and checked bounds.
    pub fn new(
        id: RefId,
        subject: RefId,
        measurand: MeasurandId,
        common_basis: BasisVector,
        members: Vec<SetMember>,
        fusion: FusionRule,
        coverage: CoverageTier,
    ) -> CoreResult<QuantitySet> {
        if members.len() < 2 {
            return Err(invalid(
                "a quantity set has two or more method members; one method is a claim",
            ));
        }
        let mut methods = BTreeSet::new();
        for m in &members {
            if m.semantics.target != measurand {
                return Err(invalid(format!(
                    "member {} targets {}, not the set's measurand {measurand}",
                    m.method, m.semantics.target
                )));
            }
            if !methods.insert(m.method.clone()) {
                return Err(invalid(format!(
                    "method {} appears twice; a set has one member per method",
                    m.method
                )));
            }
            if matches!(m.evidence, EvidenceClass::Elicited { .. }) {
                return Err(invalid(
                    "elicited members are not allowed in v1 (OPEN-CLAIM-1)",
                ));
            }
            check_bounds(&m.lo, &m.hi)?;
        }
        Ok(QuantitySet {
            id,
            subject,
            measurand,
            common_basis,
            members,
            fusion,
            coverage,
        })
    }

    pub fn id(&self) -> &RefId {
        &self.id
    }

    pub fn members(&self) -> &[SetMember] {
        &self.members
    }

    /// One member by method. Exempt from REF-230: the caller asked for a method's bounds, not the quantity's point.
    pub fn member(&self, method: &MethodId) -> Option<&SetMember> {
        self.members.iter().find(|m| &m.method == method)
    }

    /// Combine the members under the set's fusion rule.
    ///
    /// `Intersect` is legal only when every member is a jointly valid restriction (a certified enclosure or partial
    /// identification) under one assumption set; otherwise it is refused (REF-213). Three independent 95%
    /// intervals intersect to a set covering the truth with probability 0.95³ = 0.857375, not 0.95. The
    /// intersection is computed only on a common basis and unit; an empty one is a [`Contradiction`]. `Union` is
    /// the hull. `ModelIndexed` and `NamedFusion` sets are read member by member: no procedure is registered yet.
    pub fn combine(&self) -> CoreResult<Combined> {
        let comparable = self.members.iter().all(|m| {
            m.basis == self.common_basis
                && m.lo.unit() == self.members[0].lo.unit()
                && m.lo.basis() == self.members[0].lo.basis()
        });
        match &self.fusion {
            FusionRule::Intersect => {
                let assumptions: BTreeSet<&RefId> = self
                    .members
                    .iter()
                    .map(|m| &m.semantics.assumptions)
                    .collect();
                let invalid_members: Vec<String> = self
                    .members
                    .iter()
                    .filter(|m| !m.semantics.interp.jointly_valid())
                    .map(|m| format!("{} is {:?}", m.method, m.semantics.interp))
                    .collect();
                if !invalid_members.is_empty() || assumptions.len() > 1 {
                    let mut r = Refusal::new(
                        RefCode::Ref213,
                        format!(
                            "set {} intersects members that are not jointly valid restrictions under one \
                             assumption set",
                            self.id
                        ),
                    )
                    // Union is always legal; a named fusion needs a registered procedure and calibration.
                    .with_arg("<r>", "union");
                    for m in invalid_members {
                        r = r.with_evidence(m);
                    }
                    if assumptions.len() > 1 {
                        r = r.with_evidence(format!("{} assumption sets", assumptions.len()));
                    }
                    return Err(r.into());
                }
                if !comparable {
                    return Ok(Combined::NotComputable {
                        reason: "the members do not share one basis and unit".to_string(),
                    });
                }
                let lo = self.extreme(|m| &m.lo, Ordering::Greater)?;
                let hi = self.extreme(|m| &m.hi, Ordering::Less)?;
                if cmp_exact(&lo, &hi)? == Ordering::Greater {
                    return Ok(Combined::Empty {
                        contradiction: Contradiction {
                            set: self.id.clone(),
                            members: self.members.clone(),
                        },
                    });
                }
                Ok(self.derived(lo, hi))
            }
            FusionRule::Union => {
                if !comparable {
                    return Ok(Combined::NotComputable {
                        reason: "the members do not share one basis and unit".to_string(),
                    });
                }
                Ok(self.derived(
                    self.extreme(|m| &m.lo, Ordering::Less)?,
                    self.extreme(|m| &m.hi, Ordering::Greater)?,
                ))
            }
            FusionRule::ModelIndexed => Ok(Combined::NotComputable {
                reason: "a model-indexed set is read member by member".to_string(),
            }),
            FusionRule::NamedFusion { procedure, .. } => Ok(Combined::NotComputable {
                reason: format!("fusion procedure {procedure} is not registered"),
            }),
        }
    }

    /// A point value. Never given: a set-only quantity returns its set with REF-230 (exit 3), and a contradiction
    /// returns both sides with REF-904 (exit 4). Ask [`QuantitySet::member`] for one method's bounds.
    pub fn point(&self) -> Result<Exact, Box<PointRefused>> {
        let combined = match self.combine() {
            Ok(c) => c,
            Err(CoreError::Refused(refusal)) => {
                return Err(Box::new(PointRefused {
                    refusal,
                    set: self.clone(),
                    combined: Combined::NotComputable {
                        reason: "the members cannot be intersected".to_string(),
                    },
                }));
            }
            Err(e) => {
                return Err(Box::new(PointRefused {
                    refusal: Refusal::new(RefCode::Ref230, e.to_string())
                        .with_arg("<id>", self.subject.as_str()),
                    set: self.clone(),
                    combined: Combined::NotComputable {
                        reason: e.to_string(),
                    },
                }));
            }
        };
        let refusal = match &combined {
            Combined::Empty { contradiction } => {
                let mut r = Refusal::new(
                    RefCode::Ref904,
                    format!(
                        "set {}: the jointly valid members do not intersect",
                        self.id
                    ),
                )
                .with_arg("<id>", self.id.as_str());
                for m in &contradiction.members {
                    r = r.with_evidence(format!(
                        "{}: [{}, {}] {}",
                        m.method,
                        m.lo.amount(),
                        m.hi.amount(),
                        m.lo.unit()
                    ));
                }
                r
            }
            _ => Refusal::new(
                RefCode::Ref230,
                format!(
                    "{} of {} is a set-only quantity with {} members; the set is returned",
                    self.measurand,
                    self.subject,
                    self.members.len()
                ),
            )
            .with_arg("<id>", self.subject.as_str()),
        };
        Err(Box::new(PointRefused {
            refusal,
            set: self.clone(),
            combined,
        }))
    }

    /// A combined interval as a derived claim. Its knowledge is the weakest of its members': stale if any member is,
    /// redacted if any is, and `Unknown` before `Estimated` before `Known`.
    fn derived(&self, lo: Exact, hi: Exact) -> Combined {
        let ks = || self.members.iter().map(|m| &m.knowledge);
        let estimation = if ks().any(|k| k.estimation == Estimation::Unknown) {
            Estimation::Unknown
        } else if ks().any(|k| k.estimation == Estimation::Estimated) {
            Estimation::Estimated
        } else {
            Estimation::Known
        };
        Combined::Interval {
            lo,
            hi,
            evidence: EvidenceClass::Derived {
                derivation: self.id.clone(),
            },
            basis: self.common_basis,
            knowledge: KnowledgeStatus {
                availability: Availability::Observed,
                freshness: ks()
                    .map(|k| &k.freshness)
                    .find(|f| matches!(f, Freshness::Stale { .. }))
                    .cloned()
                    .unwrap_or(Freshness::Current),
                consistency: Consistency::Consistent,
                visibility: ks()
                    .map(|k| &k.visibility)
                    .find(|v| matches!(v, Visibility::Redacted { .. }))
                    .cloned()
                    .unwrap_or(Visibility::Visible),
                estimation,
            },
        }
    }

    /// The member bound furthest in direction `want` (Greater for the largest).
    fn extreme(&self, bound: impl Fn(&SetMember) -> &Exact, want: Ordering) -> CoreResult<Exact> {
        let mut best = bound(&self.members[0]);
        for m in &self.members[1..] {
            if cmp_exact(bound(m), best)? == want {
                best = bound(m);
            }
        }
        Ok(best.clone())
    }
}

// ------------------------------------------------------------------------------------------------------ helpers

fn invalid(msg: impl Into<String>) -> CoreError {
    CoreError::Invalid(msg.into())
}

fn claim_refusal(code: RefCode, id: &ClaimId, cause: String) -> CoreError {
    Refusal::new(code, cause)
        .with_arg("<id>", id.as_str())
        .into()
}

/// Compare two exact values exactly.
pub fn cmp_exact(a: &Exact, b: &Exact) -> CoreResult<Ordering> {
    Ok(Ratio::from_decimal(a.amount())?.cmp(&Ratio::from_decimal(b.amount())?))
}

fn check_bounds(lo: &Exact, hi: &Exact) -> CoreResult<()> {
    if lo.unit() != hi.unit() || lo.basis() != hi.basis() {
        return Err(invalid(format!(
            "bounds in {} ({}) and {} ({}) are not one quantity",
            lo.unit(),
            lo.basis(),
            hi.unit(),
            hi.basis()
        )));
    }
    if cmp_exact(lo, hi)? == Ordering::Greater {
        return Err(invalid(format!(
            "lower bound {} exceeds upper bound {}",
            lo.amount(),
            hi.amount()
        )));
    }
    Ok(())
}
