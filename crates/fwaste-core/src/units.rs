//! Units (§9; ADR-CORE-01..05; Appendix D.1–D.2). No decision may silently cross a basis: every quantity carries
//! its basis in its type, and every operation that would cross one returns a typed refusal instead of a number.
//!
//! - Mass is [`CustodyMass`], an integer number of micrograms. A source literal is exact only inside the declared
//!   input-resolution domain (multiples of 0.1 lb, 1 kg, 0.001 st and 0.001 t; review A01). A finer literal keeps its
//!   original decimal and unit with an exact rational value, and becomes custody mass only through an explicit
//!   quantization that records a [`RoundingResidual`] (or it is refused, FWASTE-REF-126).
//! - Volume is a [`VolumeState`]-indexed measurement in whole cm³. Volumes in different states never add
//!   (FWASTE-REF-101).
//! - Mass and volume convert only through a [`DensityClaim`] at a named state (FWASTE-REF-141); airspace also needs
//!   an AUF kind (FWASTE-REF-906). There is no `From` between them:
//!
//! ```compile_fail,E0277
//! use fwaste_core::units::{CustodyMass, Volume, VolumeState};
//! let v = Volume::from_cm3(1_000_000, VolumeState::Loose);
//! let m: CustodyMass = v.into(); // INV-CORE-2: no mass ↔ volume conversion without a DensityClaim
//! ```
//!
//! - Moisture, mass and energy bases are explicit (FWASTE-REF-103, FWASTE-REF-100).

use crate::ids::{ClaimId, InstrumentId};
use crate::ratio::{ArithError, Ratio, Rounding, pow10};
use crate::refusal::{RefCode, Refusal};
use crate::{CoreError, CoreResult};
use fwaste_wire::exact::{Decimal, Exact};
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------------------------------- exact identities

/// 1 lb = 453,592,370 µg exactly (KA-WST-01; E501).
pub const UG_PER_LB: i128 = 453_592_370;
/// 1 kg = 10⁹ µg.
pub const UG_PER_KG: i128 = 1_000_000_000;
/// 1 short ton = 2,000 lb = 907,184,740,000 µg exactly.
pub const UG_PER_ST: i128 = 907_184_740_000;
/// 1 t = 10¹² µg.
pub const UG_PER_T: i128 = 1_000_000_000_000;

/// 1 yd³ = 0.764554857984 m³ exactly = 764,554.857984 cm³.
pub fn cm3_per_cy() -> Ratio {
    Ratio::new(764_554_857_984, 1_000_000).expect("constant")
}

/// 1 ft³ = 0.028316846592 m³ exactly = 28,316.846592 cm³.
pub fn cm3_per_ft3() -> Ratio {
    Ratio::new(28_316_846_592, 1_000_000).expect("constant")
}

/// Parse a source decimal literal as written: `-?digits[.digits]`. Leading and trailing zeros are allowed and the
/// written scale is kept (a source literal is evidence, not canonical wire form). No exponent, no grouping.
pub fn parse_literal(s: &str) -> CoreResult<Decimal> {
    let bad = || CoreError::Invalid(format!("{s:?} is not a decimal literal"));
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if int.is_empty()
        || !int.bytes().all(|b| b.is_ascii_digit())
        || (body.contains('.') && frac.is_empty())
        || !frac.bytes().all(|b| b.is_ascii_digit())
        || frac.len() > usize::from(Decimal::MAX_SCALE)
    {
        return Err(bad());
    }
    let digits = format!("{int}{frac}");
    let m: i128 = digits.parse().map_err(|_| bad())?;
    let m = if neg { -m } else { m };
    Ok(Decimal::new(m, frac.len() as u8)?)
}

// ------------------------------------------------------------------------------------------------------ mass

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MassUnit {
    Lb,
    Kg,
    St,
    T,
}

impl MassUnit {
    pub const ALL: [MassUnit; 4] = [MassUnit::Lb, MassUnit::Kg, MassUnit::St, MassUnit::T];

    pub fn ug_per_unit(self) -> i128 {
        match self {
            MassUnit::Lb => UG_PER_LB,
            MassUnit::Kg => UG_PER_KG,
            MassUnit::St => UG_PER_ST,
            MassUnit::T => UG_PER_T,
        }
    }

    /// The admitted input quantum (ADR-CORE-01 as amended by review A01): 0.1 lb, 1 kg, 0.001 st, 0.001 t.
    pub fn quantum(self) -> Decimal {
        let scale = match self {
            MassUnit::Lb => 1,
            MassUnit::Kg => 0,
            MassUnit::St | MassUnit::T => 3,
        };
        Decimal::new(1, scale).expect("scale ≤ 18")
    }

    /// The admitted quantum in µg: 45,359,237 / 10⁹ / 907,184,740 / 10⁹.
    pub fn quantum_ug(self) -> i128 {
        self.ug_per_unit() / pow10(self.quantum().scale())
    }

    pub fn symbol(self) -> &'static str {
        match self {
            MassUnit::Lb => "lb",
            MassUnit::Kg => "kg",
            MassUnit::St => "st",
            MassUnit::T => "t",
        }
    }

    /// Parse a source unit. Neither "ton" nor "kt" identifies st versus t
    /// (INV-CORE-3, KA-WST-04). Never infer the basis from the magnitude.
    pub fn parse(s: &str) -> CoreResult<MassUnit> {
        match s.trim().to_ascii_lowercase().as_str() {
            "lb" | "lbs" | "pound" | "pounds" => Ok(MassUnit::Lb),
            "kg" | "kilogram" | "kilograms" => Ok(MassUnit::Kg),
            "st" | "short ton" | "short tons" | "short_ton" | "short_tons" => Ok(MassUnit::St),
            "t" | "tonne" | "tonnes" | "metric ton" | "metric tons" | "metric_ton"
            | "metric_tons" => Ok(MassUnit::T),
            "kt" => Err(Refusal::new(
                RefCode::Ref100,
                format!(
                    "mass unit {s:?} leaves the ton basis ambiguous. Confirm it and expand thousands, e.g. 500 kt means either 500000 st or 500000 t"
                ),
            )
            .into()),
            "ton" | "tons" | "tn" => Err(Refusal::new(
                RefCode::Ref100,
                format!("mass unit {s:?} is a bare ton: short ton (st) or metric tonne (t)?"),
            )
            .into()),
            other => Err(CoreError::Invalid(format!("unknown mass unit {other:?}"))),
        }
    }
}

/// Custody mass: an integer number of micrograms (ADR-CORE-01). The range, ±1.7 × 10²⁶ t, exceeds any national total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CustodyMass(i128);

impl CustodyMass {
    pub const ZERO: CustodyMass = CustodyMass(0);

    pub const fn from_ug(ug: i128) -> CustodyMass {
        CustodyMass(ug)
    }

    pub const fn ug(self) -> i128 {
        self.0
    }

    pub fn checked_add(self, o: CustodyMass) -> CoreResult<CustodyMass> {
        self.0
            .checked_add(o.0)
            .map(CustodyMass)
            .ok_or(CoreError::Arith(ArithError::Overflow))
    }

    pub fn checked_sub(self, o: CustodyMass) -> CoreResult<CustodyMass> {
        self.0
            .checked_sub(o.0)
            .map(CustodyMass)
            .ok_or(CoreError::Arith(ArithError::Overflow))
    }

    /// The exact value in `unit`.
    pub fn in_unit(self, unit: MassUnit) -> CoreResult<Ratio> {
        Ok(Ratio::new(self.0, unit.ug_per_unit())?)
    }

    /// The literal in `unit` at its admitted quantum. Refused (FWASTE-REF-126) when the mass is not a whole number of
    /// that unit's quanta: use [`Ratio::to_decimal`] on [`CustodyMass::in_unit`] for a rounded display value.
    pub fn to_admitted_literal(self, unit: MassUnit) -> CoreResult<Decimal> {
        let q = unit.quantum_ug();
        if self.0 % q != 0 {
            return Err(Refusal::new(
                RefCode::Ref126,
                format!(
                    "{} ug is not a whole number of {} {} quanta",
                    self.0,
                    unit.quantum(),
                    unit.symbol()
                ),
            )
            .into());
        }
        Ok(Decimal::new(self.0 / q, unit.quantum().scale())?)
    }

    /// Prorate by integer weights under [`AllocationPolicy::LargestRemainder`]: shares are floored and the leftover
    /// micrograms go one each to the largest remainders (ties to the earlier part), so the parts sum exactly to the
    /// whole. This is a numerical allocation residual, kept apart from physical measurement residuals (ADR-CORE-01).
    pub fn allocate(self, weights: &[u64]) -> CoreResult<Allocation> {
        if self.0 < 0 {
            return Err(CoreError::Invalid("cannot allocate a negative mass".into()));
        }
        let total: u128 = weights.iter().map(|w| u128::from(*w)).sum();
        if total == 0 {
            return Err(CoreError::Invalid("allocation weights sum to zero".into()));
        }
        let total = i128::try_from(total).map_err(|_| ArithError::Overflow)?;
        let whole = Ratio::int(self.0)?;
        let mut parts = Vec::with_capacity(weights.len());
        let mut rems = Vec::with_capacity(weights.len());
        for w in weights {
            let share = whole.checked_mul(Ratio::new(i128::from(*w), total)?)?;
            let floor = share.round(Rounding::Floor);
            rems.push(share.checked_sub(Ratio::int(floor)?)?);
            parts.push(floor);
        }
        let leftover = self.0 - parts.iter().sum::<i128>();
        let mut order: Vec<usize> = (0..weights.len()).collect();
        order.sort_by(|a, b| rems[*b].cmp(&rems[*a]).then(a.cmp(b)));
        for i in order
            .into_iter()
            .take(usize::try_from(leftover).unwrap_or(0))
        {
            parts[i] += 1;
        }
        Ok(Allocation {
            parts: parts.into_iter().map(CustodyMass).collect(),
            policy: AllocationPolicy::LargestRemainder,
        })
    }

    /// On the wire: `{amount: "<µg>", quantum: "1", unit: "ug", basis}` (ADR-CORE-11).
    pub fn to_exact(self, basis: MassBasis) -> CoreResult<Exact> {
        Ok(Exact::new(
            Decimal::new(self.0, 0)?,
            Decimal::new(1, 0)?,
            "ug",
            basis.as_str(),
        )?)
    }

    pub fn from_exact(e: &Exact) -> CoreResult<(CustodyMass, MassBasis)> {
        if e.unit() != "ug" || e.quantum() != Decimal::new(1, 0)? {
            return Err(CoreError::Invalid(format!(
                "custody mass is carried in whole ug, not {} {}",
                e.quantum(),
                e.unit()
            )));
        }
        Ok((
            CustodyMass(e.amount().mantissa()),
            MassBasis::parse(e.basis())?,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AllocationPolicy {
    LargestRemainder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allocation {
    pub parts: Vec<CustodyMass>,
    pub policy: AllocationPolicy,
}

/// A source literal with its unit, kept as written (ADR-CORE-01 input-resolution contract).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceQuantity {
    literal: Decimal,
    unit: MassUnit,
}

impl SourceQuantity {
    pub fn new(literal: Decimal, unit: MassUnit) -> SourceQuantity {
        SourceQuantity { literal, unit }
    }

    /// Parse a literal and a unit as a source wrote them (a bare "ton" is refused, FWASTE-REF-100).
    pub fn parse(literal: &str, unit: &str) -> CoreResult<SourceQuantity> {
        let unit = MassUnit::parse(unit)?;
        Ok(SourceQuantity::new(parse_literal(literal)?, unit))
    }

    pub fn literal(&self) -> Decimal {
        self.literal
    }

    pub fn unit(&self) -> MassUnit {
        self.unit
    }

    /// The exact mass in µg as a rational. Never rounded.
    pub fn exact_ug(&self) -> CoreResult<Ratio> {
        let n = self
            .literal
            .mantissa()
            .checked_mul(self.unit.ug_per_unit())
            .ok_or(ArithError::Overflow)?;
        Ok(Ratio::new(n, pow10(self.literal.scale()))?)
    }

    /// True when the literal is a whole number of the unit's admitted quanta.
    pub fn is_admitted(&self) -> CoreResult<bool> {
        let quanta = self
            .exact_ug()?
            .checked_div(Ratio::int(self.unit.quantum_ug())?)?;
        Ok(quanta.is_integer())
    }

    /// Custody mass, exactly. Refused (FWASTE-REF-126) outside the admitted resolution domain: a finer literal
    /// goes through [`SourceQuantity::quantize`], which records its residual.
    pub fn custody(&self) -> CoreResult<CustodyMass> {
        let exact = self.exact_ug()?;
        if self.is_admitted()? {
            // A whole number of integer-µg quanta is a whole number of µg.
            return Ok(CustodyMass(exact.num()));
        }
        Err(Refusal::new(
            RefCode::Ref126,
            format!(
                "{} {} is finer than the admitted quantum {} {} (exactly {} ug)",
                self.literal,
                self.unit.symbol(),
                self.unit.quantum(),
                self.unit.symbol(),
                exact
            ),
        )
        .into())
    }

    /// Quantize to whole µg at an explicit boundary, under a named rounding policy, keeping the residual.
    pub fn quantize(&self, rounding: Rounding) -> CoreResult<Quantized> {
        let exact = self.exact_ug()?;
        let ug = exact.round(rounding);
        let residual = exact.checked_sub(Ratio::int(ug)?)?;
        Ok(Quantized {
            mass: CustodyMass(ug),
            residual: RoundingResidual {
                source: self.clone(),
                exact_ug: exact,
                residual_ug: residual,
                rounding,
            },
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quantized {
    pub mass: CustodyMass,
    pub residual: RoundingResidual,
}

/// The measurement residual of an explicit quantization (review A01): `exact_ug − mass`, with the source literal it
/// came from and the rounding policy used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundingResidual {
    pub source: SourceQuantity,
    pub exact_ug: Ratio,
    pub residual_ug: Ratio,
    pub rounding: Rounding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MassBasis {
    AsReceived,
    Dry,
    VolatileSolids,
    Doc,
    Carbon,
}

impl MassBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            MassBasis::AsReceived => "as_received",
            MassBasis::Dry => "dry",
            MassBasis::VolatileSolids => "volatile_solids",
            MassBasis::Doc => "doc",
            MassBasis::Carbon => "carbon",
        }
    }

    pub fn parse(s: &str) -> CoreResult<MassBasis> {
        [
            MassBasis::AsReceived,
            MassBasis::Dry,
            MassBasis::VolatileSolids,
            MassBasis::Doc,
            MassBasis::Carbon,
        ]
        .into_iter()
        .find(|b| b.as_str() == s)
        .ok_or_else(|| CoreError::Invalid(format!("unknown mass basis {s:?}")))
    }
}

/// How a ticket was weighed (ADR-CORE-02). Conservation is asserted only across certified-static or in-motion
/// scales with a declared tolerance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScaleClass {
    CertifiedStatic,
    InMotion { tol_ppm: u32 },
    Estimated,
    VolumeDerived,
    Unscaled,
}

impl ScaleClass {
    pub fn conserves(self) -> bool {
        matches!(
            self,
            ScaleClass::CertifiedStatic | ScaleClass::InMotion { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TareSource {
    Weighed,
    StoredTare,
    Estimated,
}

/// A ticket's mass is a measurement with a basis and a scale class (ADR-CORE-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MassMeasurement {
    pub mass: CustodyMass,
    pub basis: MassBasis,
    pub scale: ScaleClass,
    pub tare: TareSource,
    pub instrument: Option<InstrumentId>,
}

/// A custody move between two measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    /// Both sides on conserving scales: the difference is a physical or measurement signal.
    Conserved { residual: CustodyMass },
    /// Anything else is an estimated movement (ADJ-01); no conservation is asserted.
    Estimated,
}

impl MassMeasurement {
    /// Classify the move from `self` to `to`. Different mass bases are refused (FWASTE-REF-103).
    pub fn movement_to(&self, to: &MassMeasurement) -> CoreResult<Movement> {
        same_mass_basis(self.basis, to.basis)?;
        if self.scale.conserves() && to.scale.conserves() {
            Ok(Movement::Conserved {
                residual: to.mass.checked_sub(self.mass)?,
            })
        } else {
            Ok(Movement::Estimated)
        }
    }
}

fn same_mass_basis(a: MassBasis, b: MassBasis) -> CoreResult<()> {
    if a == b {
        return Ok(());
    }
    Err(Refusal::new(
        RefCode::Ref103,
        format!("{} mass met {} mass", a.as_str(), b.as_str()),
    )
    .into())
}

/// Sum measurements on one mass basis (FWASTE-REF-103 across bases).
pub fn sum_masses(items: &[MassMeasurement]) -> CoreResult<Option<(CustodyMass, MassBasis)>> {
    let Some(first) = items.first() else {
        return Ok(None);
    };
    let mut total = CustodyMass::ZERO;
    for m in items {
        same_mass_basis(first.basis, m.basis)?;
        total = total.checked_add(m.mass)?;
    }
    Ok(Some((total, first.basis)))
}

// -------------------------------------------------------------------------------------------------- moisture

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoistureBasis {
    /// Water per as-received mass.
    Wet,
    /// Water per dry mass.
    Dry,
}

/// A moisture fraction on an explicit basis (ADR-CORE-04; Appendix D.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moisture {
    fraction: Ratio,
    basis: MoistureBasis,
}

impl Moisture {
    pub fn new(fraction: Ratio, basis: MoistureBasis) -> CoreResult<Moisture> {
        let ok = !fraction.is_negative() && (basis == MoistureBasis::Dry || fraction < Ratio::ONE);
        if !ok {
            return Err(CoreError::Invalid(format!(
                "moisture {fraction} is outside its {basis:?} range"
            )));
        }
        Ok(Moisture { fraction, basis })
    }

    pub fn fraction(&self) -> Ratio {
        self.fraction
    }

    pub fn basis(&self) -> MoistureBasis {
        self.basis
    }

    /// w_dry = w_wet / (1 − w_wet); w_wet = w_dry / (1 + w_dry) (KA-WST-03).
    pub fn to_basis(&self, target: MoistureBasis) -> CoreResult<Moisture> {
        let w = self.fraction;
        let fraction = match (self.basis, target) {
            (a, b) if a == b => w,
            (MoistureBasis::Wet, MoistureBasis::Dry) => {
                w.checked_div(Ratio::ONE.checked_sub(w)?)?
            }
            _ => w.checked_div(Ratio::ONE.checked_add(w)?)?,
        };
        Moisture::new(fraction, target)
    }

    /// The fraction, provided it is on `basis`. A swap is refused (FWASTE-REF-103): convert first.
    pub fn require(&self, basis: MoistureBasis) -> CoreResult<Ratio> {
        if self.basis == basis {
            return Ok(self.fraction);
        }
        Err(Refusal::new(
            RefCode::Ref103,
            format!(
                "a {:?}-basis moisture {} was given where {:?} basis is required",
                self.basis, self.fraction, basis
            ),
        )
        .into())
    }
}

// ---------------------------------------------------------------------------------------------------- volume

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverInclusion {
    WasteOnly,
    WithDailyCover,
    Gross,
}

/// The state a volume was measured in (ADR-CORE-03). Volumes in different states never add.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeState {
    Loose,
    Cart,
    CompactedInTruck,
    Baled,
    InPlace { cover: CoverInclusion },
    Gate,
    Permitted,
}

impl VolumeState {
    /// Landfill airspace (in place or permitted), where t ↔ cy needs an AUF kind.
    pub fn is_airspace(self) -> bool {
        matches!(self, VolumeState::InPlace { .. } | VolumeState::Permitted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VolumeUnit {
    M3,
    Cy,
    Ft3,
}

impl VolumeUnit {
    pub fn cm3_per_unit(self) -> Ratio {
        match self {
            VolumeUnit::M3 => Ratio::int(1_000_000).expect("constant"),
            VolumeUnit::Cy => cm3_per_cy(),
            VolumeUnit::Ft3 => cm3_per_ft3(),
        }
    }

    pub fn parse(s: &str) -> CoreResult<VolumeUnit> {
        match s.trim().to_ascii_lowercase().as_str() {
            "m3" | "m³" | "cubic meter" | "cubic meters" => Ok(VolumeUnit::M3),
            "cy" | "yd3" | "yd³" | "cubic yard" | "cubic yards" => Ok(VolumeUnit::Cy),
            "ft3" | "ft³" | "cf" | "cubic foot" | "cubic feet" => Ok(VolumeUnit::Ft3),
            other => Err(CoreError::Invalid(format!("unknown volume unit {other:?}"))),
        }
    }
}

/// A volume in whole cm³ (quantum 10⁻⁶ m³) at a named state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Volume {
    cm3: i128,
    state: VolumeState,
}

impl Volume {
    pub fn from_cm3(cm3: i128, state: VolumeState) -> Volume {
        Volume { cm3, state }
    }

    pub fn cm3(&self) -> i128 {
        self.cm3
    }

    pub fn state(&self) -> VolumeState {
        self.state
    }

    /// A source volume literal. Refused without a state (FWASTE-REF-101). The literal is quantized to whole cm³
    /// under `rounding`; the residual in cm³ is returned beside it.
    pub fn from_source(
        literal: &str,
        unit: &str,
        state: Option<VolumeState>,
        rounding: Rounding,
    ) -> CoreResult<(Volume, Ratio)> {
        let unit = VolumeUnit::parse(unit)?;
        let Some(state) = state else {
            return Err(Refusal::new(
                RefCode::Ref101,
                format!("volume {literal} {unit:?} has no VolumeState"),
            )
            .into());
        };
        let exact =
            Ratio::from_decimal(parse_literal(literal)?)?.checked_mul(unit.cm3_per_unit())?;
        let cm3 = exact.round(rounding);
        Ok((Volume { cm3, state }, exact.checked_sub(Ratio::int(cm3)?)?))
    }

    /// INV-CORE-1: only volumes in the same state add (FWASTE-REF-101).
    pub fn checked_add(self, o: Volume) -> CoreResult<Volume> {
        if self.state != o.state {
            return Err(Refusal::new(
                RefCode::Ref101,
                format!("{:?} volume summed with {:?} volume", self.state, o.state),
            )
            .into());
        }
        let cm3 = self.cm3.checked_add(o.cm3).ok_or(ArithError::Overflow)?;
        Ok(Volume {
            cm3,
            state: self.state,
        })
    }

    pub fn in_unit(self, unit: VolumeUnit) -> CoreResult<Ratio> {
        Ok(Ratio::int(self.cm3)?.checked_div(unit.cm3_per_unit())?)
    }

    /// The mass interval in µg this volume holds under `density` (INV-CORE-2): cm³ × kg/m³ × 1,000.
    pub fn mass_interval(&self, density: &DensityClaim) -> CoreResult<(Ratio, Ratio)> {
        density.check_use(self.state)?;
        let k = Ratio::int(self.cm3)?.checked_mul(Ratio::int(1_000)?)?;
        Ok((k.checked_mul(density.lo)?, k.checked_mul(density.hi)?))
    }
}

/// Airspace utilization factor kind (ADJ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AufKind {
    Gross,
    NetApparent,
    WasteOnly,
}

/// A density in kg/m³ at a named state and support (ADR-CORE-03). Never a constant and never zero-uncertainty, so
/// it is an interval with `lo < hi`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DensityClaim {
    claim: ClaimId,
    state: VolumeState,
    support: String,
    lo: Ratio,
    hi: Ratio,
    auf_kind: Option<AufKind>,
}

impl DensityClaim {
    /// Refused without a named state (FWASTE-REF-141).
    pub fn new(
        claim: ClaimId,
        state: Option<VolumeState>,
        support: &str,
        lo_kg_m3: Ratio,
        hi_kg_m3: Ratio,
        auf_kind: Option<AufKind>,
    ) -> CoreResult<DensityClaim> {
        let Some(state) = state else {
            return Err(Refusal::new(
                RefCode::Ref141,
                format!("density claim {claim} names no volume state"),
            )
            .into());
        };
        if support.trim().is_empty() {
            return Err(CoreError::Invalid(format!(
                "density claim {claim} names no support"
            )));
        }
        if lo_kg_m3 <= Ratio::ZERO || hi_kg_m3 <= lo_kg_m3 {
            return Err(CoreError::Invalid(format!(
                "density claim {claim} needs 0 < lo < hi, got [{lo_kg_m3}, {hi_kg_m3}] kg/m3"
            )));
        }
        Ok(DensityClaim {
            claim,
            state,
            support: support.to_string(),
            lo: lo_kg_m3,
            hi: hi_kg_m3,
            auf_kind,
        })
    }

    pub fn claim(&self) -> &ClaimId {
        &self.claim
    }

    pub fn state(&self) -> VolumeState {
        self.state
    }

    pub fn support(&self) -> &str {
        &self.support
    }

    pub fn interval(&self) -> (Ratio, Ratio) {
        (self.lo, self.hi)
    }

    fn check_use(&self, state: VolumeState) -> CoreResult<()> {
        if self.state != state {
            return Err(Refusal::new(
                RefCode::Ref141,
                format!(
                    "density claim {} is stated for {:?}, not {:?}",
                    self.claim, self.state, state
                ),
            )
            .into());
        }
        if state.is_airspace() && self.auf_kind.is_none() {
            return Err(Refusal::new(
                RefCode::Ref906,
                format!(
                    "airspace conversion through {} has no declared AUF kind",
                    self.claim
                ),
            )
            .into());
        }
        Ok(())
    }
}

impl CustodyMass {
    /// The volume interval in cm³ this mass occupies under `density`, in the density's state (INV-CORE-2).
    pub fn volume_interval(self, density: &DensityClaim) -> CoreResult<(Ratio, Ratio)> {
        density.check_use(density.state)?;
        let ug = Ratio::int(self.0)?;
        let per = |d: Ratio| -> CoreResult<Ratio> {
            Ok(ug.checked_div(d.checked_mul(Ratio::int(1_000)?)?)?)
        };
        Ok((per(density.hi)?, per(density.lo)?))
    }
}

// ---------------------------------------------------------------------------------------------------- energy

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnergyBasis {
    Hhv,
    Lhv,
}

/// Standard conditions for a gas volume (scf).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StdConditions {
    pub temp_millikelvin: u32,
    pub pressure_pa: u32,
}

/// Energy in micro-MMBtu on a heating-value basis (ADR-CORE-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Energy {
    mmbtu_micro: i128,
    basis: EnergyBasis,
    std: Option<StdConditions>,
}

impl Energy {
    pub fn new(mmbtu_micro: i128, basis: EnergyBasis, std: Option<StdConditions>) -> Energy {
        Energy {
            mmbtu_micro,
            basis,
            std,
        }
    }

    /// An MMBtu source literal with its stated basis. Refused without one (FWASTE-REF-100).
    pub fn from_source(literal: &str, basis: Option<&str>) -> CoreResult<Energy> {
        let basis = match basis.map(|b| b.trim().to_ascii_lowercase()) {
            Some(b) if b == "hhv" => EnergyBasis::Hhv,
            Some(b) if b == "lhv" => EnergyBasis::Lhv,
            Some(b) => return Err(CoreError::Invalid(format!("unknown energy basis {b:?}"))),
            None => {
                return Err(Refusal::new(
                    RefCode::Ref100,
                    format!("energy {literal} MMBtu states neither HHV nor LHV"),
                )
                .into());
            }
        };
        let micro =
            Ratio::from_decimal(parse_literal(literal)?)?.checked_mul(Ratio::int(1_000_000)?)?;
        if !micro.is_integer() {
            return Err(CoreError::Invalid(format!(
                "energy {literal} MMBtu is finer than 1e-6 MMBtu"
            )));
        }
        Ok(Energy::new(micro.num(), basis, None))
    }

    pub fn mmbtu_micro(&self) -> i128 {
        self.mmbtu_micro
    }

    pub fn basis(&self) -> EnergyBasis {
        self.basis
    }

    pub fn std(&self) -> Option<StdConditions> {
        self.std
    }

    /// Mixed heating-value bases are refused (FWASTE-REF-100).
    pub fn checked_add(self, o: Energy) -> CoreResult<Energy> {
        if self.basis != o.basis {
            return Err(Refusal::new(
                RefCode::Ref100,
                format!("{:?} energy added to {:?} energy", self.basis, o.basis),
            )
            .into());
        }
        let mmbtu_micro = self
            .mmbtu_micro
            .checked_add(o.mmbtu_micro)
            .ok_or(ArithError::Overflow)?;
        Ok(Energy {
            mmbtu_micro,
            ..self
        })
    }
}

/// The bases a value carries, for checks that compare two values. On the wire every key is present and an unstated
/// basis is `null`; a vector that states none is no basis at all (FWASTE-REF-210 for a claim).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasisVector {
    pub mass: Option<MassBasis>,
    pub volume: Option<VolumeState>,
    pub energy: Option<EnergyBasis>,
    pub price: Option<crate::money::PriceBasis>,
    pub acct: Option<crate::money::AcctBasis>,
    pub year: Option<crate::time::YearBasis>,
}

impl BasisVector {
    /// True when the vector states no basis at all.
    pub fn is_empty(&self) -> bool {
        *self == BasisVector::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_parser_keeps_the_written_scale_and_rejects_the_rest() {
        let d = parse_literal("012.30").unwrap();
        assert_eq!((d.mantissa(), d.scale()), (1230, 2));
        assert_eq!(parse_literal("-0.5").unwrap().mantissa(), -5);
        for bad in ["", "-", "1.", ".5", "1e3", "1,200", "+1", " 1", "0x10"] {
            assert!(parse_literal(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn quanta_are_whole_micrograms() {
        let q: Vec<i128> = MassUnit::ALL.iter().map(|u| u.quantum_ug()).collect();
        assert_eq!(q, [45_359_237, 1_000_000_000, 907_184_740, 1_000_000_000]);
    }

    #[test]
    fn allocation_preserves_the_whole() {
        let a = CustodyMass::from_ug(1).allocate(&[1, 1, 1]).unwrap();
        assert_eq!(
            a.parts.iter().map(|m| m.ug()).collect::<Vec<_>>(),
            [1, 0, 0]
        );
        let a = CustodyMass::from_ug(100).allocate(&[1, 2, 3]).unwrap();
        assert_eq!(a.parts.iter().map(|m| m.ug()).sum::<i128>(), 100);
        assert_eq!(
            a.parts.iter().map(|m| m.ug()).collect::<Vec<_>>(),
            [17, 33, 50]
        );
    }

    #[test]
    fn conservation_only_across_conserving_scales() {
        let m = |ug, scale| MassMeasurement {
            mass: CustodyMass::from_ug(ug),
            basis: MassBasis::AsReceived,
            scale,
            tare: TareSource::Weighed,
            instrument: None,
        };
        let a = m(1_000, ScaleClass::CertifiedStatic);
        let b = m(990, ScaleClass::InMotion { tol_ppm: 500 });
        assert_eq!(
            a.movement_to(&b).unwrap(),
            Movement::Conserved {
                residual: CustodyMass::from_ug(-10)
            }
        );
        assert_eq!(
            a.movement_to(&m(990, ScaleClass::Estimated)).unwrap(),
            Movement::Estimated
        );
    }
}
