//! Sealed-truth observation operators (BD-020; ADR-STREAM-02, ADR-GYM-04, INV-STREAM-2, review E34).
//!
//! The agent side never sees a [`TruthParcel`] or a [`BlockSeed`]. Instead, the sealer projects each sealed parcel
//! through deterministic, keyed observation operators (`BlockSeed::draw(&StreamKey { .. })`) into typed public
//! observations carrying:
//! - explicit `EvidenceClass::Synthetic { world }`,
//! - explicit 5-dimension [`KnowledgeStatus`],
//! - explicit units and [`BasisVector`],
//! - canonical decimal-string [`Exact`] quantities and bounded uncertainty intervals (`[lo, hi]`),
//! - `NoClaimFlags::NONE` (all eight flags serialized as `false`).
//!
//! Every arithmetic step uses exact `i128` integers or [`Ratio`], never floating point, so replay is bitwise
//! identical across platforms. Because every draw is keyed by `(source, entity, t, episode)`, observing a batch of
//! parcels in any order yields identical per-parcel observations (review E34).

use crate::SealerError;
use crate::seeds::{BlockSeed, StreamKey};
use crate::store::sha256;
use crate::truth::TruthParcel;
use fwaste_core::claim::{Estimation, EvidenceClass, KnowledgeStatus};
use fwaste_core::ids::RefId;
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::units::{BasisVector, CustodyMass, MassBasis, MoistureBasis};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::{Decimal, Exact};
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Basis-point denominator (`10_000` bps = `1.0000`).
pub const BPS_DENOM: i128 = 10_000;

/// Scale reading operator configuration: exact wet mass + deterministic bounded error + tare bias, quantized to
/// `scale_quantum_ug`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleSpec {
    /// Scale tick size in micrograms (e.g., `9_071_847_400` for a 20 lb scale tick, or `1_000_000_000` for 1 kg).
    #[serde(with = "i128_str")]
    pub scale_quantum_ug: i128,
    /// Maximum symmetric zero-mean measurement error in micrograms (`>= 0`).
    #[serde(with = "i128_str")]
    pub error_bound_ug: i128,
    /// Deterministic systematic tare bias in micrograms (may be negative, zero, or positive).
    #[serde(with = "i128_str")]
    pub tare_bias_ug: i128,
}

impl ScaleSpec {
    pub fn check(&self) -> Result<(), SealerError> {
        if self.scale_quantum_ug <= 0 {
            return Err(SealerError::Usage(
                "scale_quantum_ug must be strictly positive".into(),
            ));
        }
        if self.error_bound_ug < 0 {
            return Err(SealerError::Usage(
                "error_bound_ug must be non-negative".into(),
            ));
        }
        Ok(())
    }
}

/// Wet-basis moisture assay operator configuration (in basis points of fraction, `0..=10_000`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoistureSpec {
    /// Maximum symmetric assay error in basis points (`0..=5_000`).
    pub error_bound_bps: u16,
    /// Systematic assay bias in basis points (`-5_000..=5_000`).
    pub bias_bps: i16,
}

impl MoistureSpec {
    pub fn check(&self) -> Result<(), SealerError> {
        if self.error_bound_bps > 5_000 {
            return Err(SealerError::Usage(
                "moisture error_bound_bps must be in 0..=5000".into(),
            ));
        }
        if !(-5_000..=5_000).contains(&self.bias_bps) {
            return Err(SealerError::Usage(
                "moisture bias_bps must be in -5000..=5000".into(),
            ));
        }
        Ok(())
    }
}

/// Dry-mass composition sort operator configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionSpec {
    /// Maximum per-component sampling error in basis points (`0..=5_000`).
    pub error_bound_bps: u16,
}

impl CompositionSpec {
    pub fn check(&self) -> Result<(), SealerError> {
        if self.error_bound_bps > 5_000 {
            return Err(SealerError::Usage(
                "composition error_bound_bps must be in 0..=5000".into(),
            ));
        }
        Ok(())
    }
}

/// Degradable organic carbon (DOC) assay operator configuration (dry-mass basis).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocSpec {
    /// Maximum symmetric DOC assay error in basis points (`0..=5_000`).
    pub error_bound_bps: u16,
}

impl DocSpec {
    pub fn check(&self) -> Result<(), SealerError> {
        if self.error_bound_bps > 5_000 {
            return Err(SealerError::Usage(
                "doc error_bound_bps must be in 0..=5000".into(),
            ));
        }
        Ok(())
    }
}

/// Which observation operators are applied to sealed parcels at a world step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationPlan {
    pub scale: Option<ScaleSpec>,
    pub moisture: Option<MoistureSpec>,
    pub composition: Option<CompositionSpec>,
    pub doc: Option<DocSpec>,
}

impl ObservationPlan {
    pub fn check(&self) -> Result<(), SealerError> {
        if self.scale.is_none()
            && self.moisture.is_none()
            && self.composition.is_none()
            && self.doc.is_none()
        {
            return Err(SealerError::Usage(
                "observation plan must enable at least one operator".into(),
            ));
        }
        if let Some(s) = &self.scale {
            s.check()?;
        }
        if let Some(m) = &self.moisture {
            m.check()?;
        }
        if let Some(c) = &self.composition {
            c.check()?;
        }
        if let Some(d) = &self.doc {
            d.check()?;
        }
        Ok(())
    }
}

/// A typed, exact quantity reading with its uncertainty interval and claim metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservedQuantity {
    pub point: Exact,
    pub lo: Exact,
    pub hi: Exact,
    pub basis: BasisVector,
    pub evidence: EvidenceClass,
    pub knowledge: KnowledgeStatus,
}

/// Scale observation emitted to the agent side (as-received wet mass in micrograms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleObservation {
    #[serde(with = "i128_str")]
    pub custody_mass_ug: i128,
    pub reading: ObservedQuantity,
}

impl ScaleObservation {
    pub fn custody_mass(&self) -> CustodyMass {
        CustodyMass::from_ug(self.custody_mass_ug)
    }
}

/// Moisture observation emitted to the agent side (`MoistureBasis::Wet`, fraction in `[0, 1]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoistureObservation {
    pub moisture_basis: MoistureBasis,
    pub reading: ObservedQuantity,
}

/// Dry-mass composition sort observation emitted to the agent side (component shares summing to `1.0000`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionObservation {
    /// Dry-mass share per component (`0.0000`..=`1.0000`), summing exactly to `1.0000`.
    pub shares: BTreeMap<String, ObservedQuantity>,
    /// Exact total share sum (`"1.0000"`).
    pub share_sum: Decimal,
}

/// DOC observation emitted to the agent side (`MassBasis::Doc`, dry-mass basis fraction in `[0, 1]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocObservation {
    pub reading: ObservedQuantity,
}

/// All agent-visible observations produced for one sealed parcel at `(t, episode)`.
/// Contains no raw [`TruthParcel`] masses and no [`BlockSeed`] bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservedParcel {
    pub parcel_id: String,
    pub world: String,
    pub t: i64,
    pub episode: u64,
    pub scale: Option<ScaleObservation>,
    pub moisture: Option<MoistureObservation>,
    pub composition: Option<CompositionObservation>,
    pub doc: Option<DocObservation>,
    pub no_claim: NoClaimFlags,
    pub observation_digest: String,
}

/// Grid of every published fraction, in basis points. A point lies within one step of the unrounded fraction.
const GRID_BPS: i128 = 1;

/// How far a published composition share can lie from the true one, in basis points.
///
/// Each of the `n` weights is the true share plus its own error `e`, and the published share `s` is a weight over the
/// sum of all of them. So the true share minus `s` is `s` times the other components' errors, less `(1 - s)` times
/// this component's own. With every error at most `b` that is at most `b (1 + (n - 2) s)`: with many components the
/// normalization alone can move a share further than `b`. Everything here is already public.
fn composition_half_width(share_bps: i128, components: usize, bound_bps: i128) -> i128 {
    if components < 2 {
        return 0; // The only component is the whole of the dry mass.
    }
    // Keeping a weight at 1 or more can add up to 1, and so does rounding the true share to the grid.
    let b = bound_bps.max(1) + GRID_BPS;
    let others = (components - 2) as i128;
    let reach = b * (BPS_DENOM + others * (share_bps + GRID_BPS));
    (reach + BPS_DENOM - 1) / BPS_DENOM + GRID_BPS
}

/// Deterministic symmetric integer offset in `[-bound, +bound]` drawn from a `u64` hash output.
fn symmetric_draw(raw: u64, bound: i128) -> Result<i128, SealerError> {
    if bound < 0 {
        return Err(SealerError::Usage("negative noise bound".into()));
    }
    if bound == 0 {
        return Ok(0);
    }
    let span = bound
        .checked_mul(2)
        .and_then(|x| x.checked_add(1))
        .filter(|&span| span <= i128::from(u64::MAX))
        .ok_or_else(|| SealerError::Usage("noise bound exceeds one 64-bit draw".into()))?;
    let u = i128::from(raw) % span;
    Ok(u - bound)
}

/// Round `value` to the nearest multiple of `quantum > 0` (half-to-even).
fn quantize_ug(value: i128, quantum: i128) -> Result<i128, SealerError> {
    let ratio = Ratio::new(value, quantum)
        .map_err(|e| SealerError::Usage(format!("quantize ratio failed: {e}")))?;
    let ticks = ratio.round(Rounding::HalfEven);
    ticks
        .checked_mul(quantum)
        .ok_or_else(|| SealerError::Usage("quantized mass overflow".into()))
}

fn exact_ug(amount_ug: i128, quantum_ug: i128, basis: &str) -> Result<Exact, SealerError> {
    let q = Decimal::new(quantum_ug, 0)
        .map_err(|e| SealerError::Usage(format!("invalid quantum: {e:?}")))?;
    let a = Decimal::new(amount_ug, 0)
        .map_err(|e| SealerError::Usage(format!("invalid amount: {e:?}")))?;
    Exact::new(a, q, "ug", basis)
        .map_err(|e| SealerError::Usage(format!("invalid exact ug: {e:?}")))
}

fn exact_bps(bps: i128, unit: &str, basis: &str) -> Result<Exact, SealerError> {
    let q = Decimal::new(1, 4).map_err(|e| SealerError::Usage(format!("bps quantum: {e:?}")))?;
    let a = Decimal::new(bps, 4).map_err(|e| SealerError::Usage(format!("bps amount: {e:?}")))?;
    Exact::new(a, q, unit, basis)
        .map_err(|e| SealerError::Usage(format!("invalid exact bps: {e:?}")))
}

fn synthetic_evidence(world: &str) -> Result<EvidenceClass, SealerError> {
    let id = RefId::new(world)
        .map_err(|e| SealerError::Usage(format!("invalid world ref {world:?}: {e}")))?;
    Ok(EvidenceClass::Synthetic { world: id })
}

fn scale_observe(
    seed: &BlockSeed,
    world: &str,
    t: i64,
    episode: u64,
    parcel: &TruthParcel,
    truth_quantum_ug: i128,
    spec: &ScaleSpec,
) -> Result<ScaleObservation, SealerError> {
    let wet_quanta = parcel.mass()?;
    let true_ug = wet_quanta
        .checked_mul(truth_quantum_ug)
        .ok_or_else(|| SealerError::Usage(format!("parcel {} mass overflows ug", parcel.id)))?;
    let noise = symmetric_draw(
        seed.draw(&StreamKey {
            source: "obs.scale",
            entity: &parcel.id,
            t,
            episode,
        }),
        spec.error_bound_ug,
    )?;
    let raw_ug = true_ug
        .checked_add(noise)
        .and_then(|v| v.checked_add(spec.tare_bias_ug))
        .ok_or_else(|| SealerError::Usage("scale observation overflow".into()))?;
    let quantized = quantize_ug(raw_ug.max(0), spec.scale_quantum_ug)?;
    let half_width_raw = spec
        .error_bound_ug
        .checked_add(spec.tare_bias_ug.abs())
        .and_then(|v| v.checked_add(spec.scale_quantum_ug / 2))
        .ok_or_else(|| SealerError::Usage("scale interval overflow".into()))?;
    // Round half-width outward to a whole multiple of `scale_quantum_ug` so lo/hi stay on the exact tick grid.
    let half_ticks = (half_width_raw + spec.scale_quantum_ug - 1) / spec.scale_quantum_ug;
    let half_width = half_ticks
        .checked_mul(spec.scale_quantum_ug)
        .ok_or_else(|| SealerError::Usage("scale half-width overflow".into()))?;
    let lo_ug = quantized.saturating_sub(half_width).max(0);
    let hi_ug = quantized
        .checked_add(half_width)
        .ok_or_else(|| SealerError::Usage("scale upper bound overflow".into()))?;
    let basis_str = MassBasis::AsReceived.as_str();
    let basis = BasisVector {
        mass: Some(MassBasis::AsReceived),
        ..BasisVector::default()
    };
    let reading = ObservedQuantity {
        point: exact_ug(quantized, spec.scale_quantum_ug, basis_str)?,
        lo: exact_ug(lo_ug, spec.scale_quantum_ug, basis_str)?,
        hi: exact_ug(hi_ug, spec.scale_quantum_ug, basis_str)?,
        basis,
        evidence: synthetic_evidence(world)?,
        knowledge: KnowledgeStatus::observed(Estimation::Estimated),
    };
    Ok(ScaleObservation {
        custody_mass_ug: quantized,
        reading,
    })
}

fn moisture_observe(
    seed: &BlockSeed,
    world: &str,
    t: i64,
    episode: u64,
    parcel: &TruthParcel,
    spec: &MoistureSpec,
) -> Result<MoistureObservation, SealerError> {
    let wet = parcel.mass()?;
    if wet <= 0 {
        return Err(SealerError::Usage(format!(
            "parcel {} has zero wet mass; moisture fraction is undefined",
            parcel.id
        )));
    }
    let true_bps = Ratio::new(parcel.water, wet)
        .and_then(|r| r.checked_mul(Ratio::int(BPS_DENOM)?))
        .map_err(|e| SealerError::Usage(format!("moisture ratio failed: {e}")))?
        .round(Rounding::HalfEven);
    let noise = symmetric_draw(
        seed.draw(&StreamKey {
            source: "obs.moisture",
            entity: &parcel.id,
            t,
            episode,
        }),
        i128::from(spec.error_bound_bps),
    )?;
    let obs_bps = (true_bps + noise + i128::from(spec.bias_bps)).clamp(0, BPS_DENOM);
    let half = i128::from(spec.error_bound_bps) + i128::from(spec.bias_bps).abs() + GRID_BPS;
    let lo_bps = (obs_bps - half).max(0);
    let hi_bps = (obs_bps + half).min(BPS_DENOM);
    let basis = BasisVector {
        mass: Some(MassBasis::AsReceived),
        ..BasisVector::default()
    };
    let reading = ObservedQuantity {
        point: exact_bps(obs_bps, "kg/kg", "wet_basis")?,
        lo: exact_bps(lo_bps, "kg/kg", "wet_basis")?,
        hi: exact_bps(hi_bps, "kg/kg", "wet_basis")?,
        basis,
        evidence: synthetic_evidence(world)?,
        knowledge: KnowledgeStatus::observed(Estimation::Estimated),
    };
    Ok(MoistureObservation {
        moisture_basis: MoistureBasis::Wet,
        reading,
    })
}

fn composition_observe(
    seed: &BlockSeed,
    world: &str,
    t: i64,
    episode: u64,
    parcel: &TruthParcel,
    spec: &CompositionSpec,
) -> Result<CompositionObservation, SealerError> {
    let total_dry: i128 = parcel
        .dry_by_component
        .values()
        .try_fold(0i128, |acc, m| acc.checked_add(*m))
        .ok_or_else(|| SealerError::Usage(format!("parcel {} dry mass overflow", parcel.id)))?;
    if total_dry <= 0 {
        return Err(SealerError::Usage(format!(
            "parcel {} has zero dry mass; dry composition shares are undefined",
            parcel.id
        )));
    }
    // Perturb each component independently via its own StreamKey, keeping weights non-negative.
    let mut perturbed: Vec<(String, i128)> = Vec::new();
    for (comp, &dry_m) in &parcel.dry_by_component {
        if dry_m == 0 {
            continue;
        }
        let true_bps = Ratio::new(dry_m, total_dry)
            .and_then(|r| r.checked_mul(Ratio::int(BPS_DENOM)?))
            .map_err(|e| SealerError::Usage(format!("composition ratio failed: {e}")))?
            .round(Rounding::HalfEven);
        let source = format!("obs.comp:{comp}");
        let noise = symmetric_draw(
            seed.draw(&StreamKey {
                source: &source,
                entity: &parcel.id,
                t,
                episode,
            }),
            i128::from(spec.error_bound_bps),
        )?;
        perturbed.push((comp.clone(), (true_bps + noise).max(1)));
    }
    if perturbed.is_empty() {
        return Err(SealerError::Usage(format!(
            "parcel {} has no positive dry components",
            parcel.id
        )));
    }
    // Exact largest-remainder normalization to BPS_DENOM (10_000 = 1.0000).
    let weight_sum: i128 = perturbed.iter().map(|(_, w)| *w).sum();
    let mut floors: Vec<i128> = Vec::with_capacity(perturbed.len());
    let mut rems: Vec<i128> = Vec::with_capacity(perturbed.len());
    for (_, w) in &perturbed {
        let num = w
            .checked_mul(BPS_DENOM)
            .ok_or_else(|| SealerError::Usage("composition normalization overflow".into()))?;
        floors.push(num / weight_sum);
        rems.push(num % weight_sum);
    }
    let leftover = BPS_DENOM - floors.iter().sum::<i128>();
    let mut order: Vec<usize> = (0..perturbed.len()).collect();
    order.sort_by(|a, b| rems[*b].cmp(&rems[*a]).then(a.cmp(b)));
    for &idx in order
        .iter()
        .take(usize::try_from(leftover).unwrap_or(usize::MAX))
    {
        floors[idx] += 1;
    }

    let basis = BasisVector {
        mass: Some(MassBasis::Dry),
        ..BasisVector::default()
    };
    let evidence = synthetic_evidence(world)?;
    let components = perturbed.len();
    let mut shares = BTreeMap::new();
    let mut sum_check = 0i128;
    for ((comp, _), share_bps) in perturbed.into_iter().zip(floors) {
        sum_check += share_bps;
        let half = composition_half_width(share_bps, components, spec.error_bound_bps.into());
        let lo_bps = (share_bps - half).max(0);
        let hi_bps = (share_bps + half).min(BPS_DENOM);
        shares.insert(
            comp,
            ObservedQuantity {
                point: exact_bps(share_bps, "kg/kg", MassBasis::Dry.as_str())?,
                lo: exact_bps(lo_bps, "kg/kg", MassBasis::Dry.as_str())?,
                hi: exact_bps(hi_bps, "kg/kg", MassBasis::Dry.as_str())?,
                basis,
                evidence: evidence.clone(),
                knowledge: KnowledgeStatus::observed(Estimation::Estimated),
            },
        );
    }
    debug_assert_eq!(sum_check, BPS_DENOM);
    let share_sum = Decimal::new(sum_check, 4)
        .map_err(|e| SealerError::Usage(format!("share_sum decimal: {e:?}")))?;
    Ok(CompositionObservation { shares, share_sum })
}

fn doc_observe(
    seed: &BlockSeed,
    world: &str,
    t: i64,
    episode: u64,
    parcel: &TruthParcel,
    spec: &DocSpec,
) -> Result<DocObservation, SealerError> {
    let total_dry: i128 = parcel
        .dry_by_component
        .values()
        .try_fold(0i128, |acc, m| acc.checked_add(*m))
        .ok_or_else(|| SealerError::Usage(format!("parcel {} dry mass overflow", parcel.id)))?;
    if total_dry <= 0 {
        return Err(SealerError::Usage(format!(
            "parcel {} has zero dry mass; DOC fraction is undefined",
            parcel.id
        )));
    }
    let total_c = parcel.total_degradable_c()?;
    let true_bps = Ratio::new(total_c, total_dry)
        .and_then(|r| r.checked_mul(Ratio::int(BPS_DENOM)?))
        .map_err(|e| SealerError::Usage(format!("doc ratio failed: {e}")))?
        .round(Rounding::HalfEven);
    let noise = symmetric_draw(
        seed.draw(&StreamKey {
            source: "obs.doc",
            entity: &parcel.id,
            t,
            episode,
        }),
        i128::from(spec.error_bound_bps),
    )?;
    let obs_bps = (true_bps + noise).clamp(0, BPS_DENOM);
    let half = i128::from(spec.error_bound_bps) + GRID_BPS;
    let lo_bps = (obs_bps - half).max(0);
    let hi_bps = (obs_bps + half).min(BPS_DENOM);
    let basis = BasisVector {
        mass: Some(MassBasis::Doc),
        ..BasisVector::default()
    };
    let reading = ObservedQuantity {
        point: exact_bps(obs_bps, "kg_c/kg_dry", MassBasis::Doc.as_str())?,
        lo: exact_bps(lo_bps, "kg_c/kg_dry", MassBasis::Doc.as_str())?,
        hi: exact_bps(hi_bps, "kg_c/kg_dry", MassBasis::Doc.as_str())?,
        basis,
        evidence: synthetic_evidence(world)?,
        knowledge: KnowledgeStatus::observed(Estimation::Estimated),
    };
    Ok(DocObservation { reading })
}

#[derive(Serialize)]
struct DigestBody<'a> {
    parcel_id: &'a str,
    world: &'a str,
    t: i64,
    episode: u64,
    scale: &'a Option<ScaleObservation>,
    moisture: &'a Option<MoistureObservation>,
    composition: &'a Option<CompositionObservation>,
    doc: &'a Option<DocObservation>,
    no_claim: NoClaimFlags,
}

/// Apply `plan` to one sealed [`TruthParcel`]. Always checks `INV-STREAM-2` (`FWASTE-REF-119`) first.
pub fn observe_parcel(
    seed: &BlockSeed,
    world: &str,
    t: i64,
    episode: u64,
    truth_quantum_ug: i128,
    parcel: &TruthParcel,
    plan: &ObservationPlan,
) -> Result<ObservedParcel, SealerError> {
    if truth_quantum_ug <= 0 {
        return Err(SealerError::Usage(
            "truth_quantum_ug must be strictly positive".into(),
        ));
    }
    plan.check()?;
    parcel.check()?;
    let scale = plan
        .scale
        .as_ref()
        .map(|s| scale_observe(seed, world, t, episode, parcel, truth_quantum_ug, s))
        .transpose()?;
    let moisture = plan
        .moisture
        .as_ref()
        .map(|m| moisture_observe(seed, world, t, episode, parcel, m))
        .transpose()?;
    let composition = plan
        .composition
        .as_ref()
        .map(|c| composition_observe(seed, world, t, episode, parcel, c))
        .transpose()?;
    let doc = plan
        .doc
        .as_ref()
        .map(|d| doc_observe(seed, world, t, episode, parcel, d))
        .transpose()?;
    let body = DigestBody {
        parcel_id: &parcel.id,
        world,
        t,
        episode,
        scale: &scale,
        moisture: &moisture,
        composition: &composition,
        doc: &doc,
        no_claim: NoClaimFlags::NONE,
    };
    let bytes = to_canonical_bytes(&body)
        .map_err(|e| SealerError::Io(format!("canonical observation bytes: {e}")))?;
    Ok(ObservedParcel {
        parcel_id: parcel.id.clone(),
        world: world.to_string(),
        t,
        episode,
        scale,
        moisture,
        composition,
        doc,
        no_claim: NoClaimFlags::NONE,
        observation_digest: sha256(&bytes),
    })
}

/// Apply `plan` to a batch of sealed parcels, returning observations in canonical `parcel_id` order.
/// Refuses duplicate parcel ids and is strictly invariant to the input ordering (review E34).
pub fn observe_parcels(
    seed: &BlockSeed,
    world: &str,
    t: i64,
    episode: u64,
    truth_quantum_ug: i128,
    parcels: &[TruthParcel],
    plan: &ObservationPlan,
) -> Result<Vec<ObservedParcel>, SealerError> {
    if truth_quantum_ug <= 0 {
        return Err(SealerError::Usage(
            "truth_quantum_ug must be strictly positive".into(),
        ));
    }
    plan.check()?;
    let mut seen = BTreeSet::new();
    for p in parcels {
        p.check()?;
        if !seen.insert(p.id.as_str()) {
            return Err(SealerError::Usage(format!(
                "duplicate parcel id {:?} in observation batch",
                p.id
            )));
        }
    }
    let mut ordered: Vec<&TruthParcel> = parcels.iter().collect();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    ordered
        .into_iter()
        .map(|p| observe_parcel(seed, world, t, episode, truth_quantum_ug, p, plan))
        .collect()
}

mod i128_str {
    use fwaste_wire::exact::Decimal;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &i128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        let raw = String::deserialize(d)?;
        let dec = Decimal::parse(&raw).map_err(|e| D::Error::custom(format!("{raw:?}: {e:?}")))?;
        if dec.scale() != 0 {
            return Err(D::Error::custom(format!(
                "{raw:?} must be an integer decimal string"
            )));
        }
        Ok(dec.mantissa())
    }
}
