//! `fwaste units convert --from <q> --to <basis> [--density <claim>]` and `fwaste robot-docs units` (§9.6;
//! ADR-CORE-01..05).
//!
//! A quantity is written `<literal> <unit> [<qualifier>]`, and a target basis `<unit> [<qualifier>]`:
//! - a mass unit with an optional mass basis (`as_received`, `dry`, `volatile_solids`, `doc`, `carbon`). A bare
//!   "ton" is FWASTE-REF-100;
//! - a volume unit with the state it was measured in ([`STATES`]). A volume without one is FWASTE-REF-101, and so
//!   is a conversion into another state.
//!
//! The conversion is exact rational arithmetic on the exact identities of `fwaste_core::units` (KA-WST-01, the
//! international yard). A result that terminates is a point; one that does not (kg → lb) is a certified enclosure,
//! its floor and ceiling at 10⁻¹² of the target unit, so no value is rounded into place. A change of mass basis is
//! FWASTE-REF-103, and a mass ↔ volume conversion without a density is FWASTE-REF-906.

use crate::wastedb_cmd;
use fwaste_core::CoreError;
use fwaste_core::claim::{
    Estimation, EvidenceClass, IntervalKind, KnowledgeStatus, Representation,
};
use fwaste_core::ids::{RefId, RuleId};
use fwaste_core::ratio::{Ratio, Rounding, pow10};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::units::{
    self, CoverInclusion, MassBasis, MassUnit, SourceQuantity, VolumeState, VolumeUnit,
};
use fwaste_core::wastedb::{
    PackClaim, WastedbRefusal, codes as wastedb_codes, parse_exact_decimal_ratio,
};
use fwaste_wire::exact::{Decimal, Exact};
use serde_json::{Value, json};

/// The finest quantum a terminating result is written at, and the width of an enclosure: 10⁻¹².
const SCALE: u8 = 12;

/// Every volume state by the name it is written with.
pub const STATES: [(&str, VolumeState); 9] = [
    ("loose", VolumeState::Loose),
    ("cart", VolumeState::Cart),
    ("compacted_in_truck", VolumeState::CompactedInTruck),
    ("baled", VolumeState::Baled),
    ("gate", VolumeState::Gate),
    ("permitted", VolumeState::Permitted),
    (
        "in_place",
        VolumeState::InPlace {
            cover: CoverInclusion::WasteOnly,
        },
    ),
    (
        "in_place_with_daily_cover",
        VolumeState::InPlace {
            cover: CoverInclusion::WithDailyCover,
        },
    ),
    (
        "in_place_gross",
        VolumeState::InPlace {
            cover: CoverInclusion::Gross,
        },
    ),
];

/// Every mass basis by name.
pub const MASS_BASES: [MassBasis; 5] = [
    MassBasis::AsReceived,
    MassBasis::Dry,
    MassBasis::VolatileSolids,
    MassBasis::Doc,
    MassBasis::Carbon,
];

/// The spellings each unit is read from (the parsers in `fwaste_core::units` accept exactly these).
pub const MASS_SPELLINGS: [(MassUnit, &[&str]); 4] = [
    (MassUnit::Lb, &["lb", "lbs", "pound", "pounds"]),
    (MassUnit::Kg, &["kg", "kilogram", "kilograms"]),
    (
        MassUnit::St,
        &["st", "short ton", "short tons", "short_ton", "short_tons"],
    ),
    (
        MassUnit::T,
        &[
            "t",
            "tonne",
            "tonnes",
            "metric ton",
            "metric tons",
            "metric_ton",
            "metric_tons",
        ],
    ),
];

pub const VOLUME_SPELLINGS: [(VolumeUnit, &str, &[&str]); 3] = [
    (
        VolumeUnit::M3,
        "m3",
        &["m3", "m³", "cubic meter", "cubic meters"],
    ),
    (
        VolumeUnit::Cy,
        "cy",
        &["cy", "yd3", "yd³", "cubic yard", "cubic yards"],
    ),
    (
        VolumeUnit::Ft3,
        "ft3",
        &["ft3", "ft³", "cf", "cubic foot", "cubic feet"],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Mass(MassUnit),
    Volume(VolumeUnit),
}

impl Unit {
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Mass(m) => m.symbol(),
            Unit::Volume(v) => VOLUME_SPELLINGS
                .iter()
                .find(|(u, _, _)| *u == v)
                .map(|(_, s, _)| *s)
                .expect("every volume unit has a symbol"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Qualifier {
    Mass(MassBasis),
    State(VolumeState),
}

pub fn state_name(s: VolumeState) -> &'static str {
    STATES
        .iter()
        .find(|(_, x)| *x == s)
        .map(|(n, _)| *n)
        .expect("every state is named")
}

/// A source quantity as written: its literal, unit and qualifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity {
    pub literal: Decimal,
    pub unit: Unit,
    pub qualifier: Option<Qualifier>,
}

fn invalid(s: String) -> CoreError {
    CoreError::Invalid(s)
}

fn unit(s: &str) -> Result<Unit, CoreError> {
    match MassUnit::parse(s) {
        Ok(m) => Ok(Unit::Mass(m)),
        Err(e @ CoreError::Refused(_)) => Err(e),
        Err(_) => VolumeUnit::parse(s).map(Unit::Volume).map_err(|_| {
            invalid(format!(
                "unknown unit {s:?}; `fwaste robot-docs units` lists the units"
            ))
        }),
    }
}

/// Parse a basis written `<unit> [<qualifier>]`.
pub fn parse_basis(s: &str) -> Result<(Unit, Option<Qualifier>), CoreError> {
    let s = s.trim();
    match unit(s) {
        Ok(u) => Ok((u, None)),
        Err(e @ CoreError::Refused(_)) => Err(e),
        Err(e) => {
            let Some((u, q)) = s.rsplit_once(char::is_whitespace) else {
                return Err(e);
            };
            let u = unit(u.trim())?;
            let q = q.trim();
            let qualifier = match u {
                Unit::Mass(_) => Qualifier::Mass(MassBasis::parse(q)?),
                Unit::Volume(_) => Qualifier::State(
                    STATES
                        .iter()
                        .find(|(n, _)| *n == q)
                        .map(|(_, st)| *st)
                        .ok_or_else(|| {
                            invalid(format!(
                                "unknown volume state {q:?}; `fwaste robot-docs units` lists the states"
                            ))
                        })?,
                ),
            };
            Ok((u, Some(qualifier)))
        }
    }
}

/// Parse a quantity written `<literal> <unit> [<qualifier>]` (`12.5 st`, `12.5st`, `40 cy loose`).
pub fn parse_quantity(s: &str) -> Result<Quantity, CoreError> {
    let s = s.trim();
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(s.len());
    let (literal, rest) = s.split_at(end);
    if rest.trim().is_empty() {
        return Err(invalid(format!(
            "{s:?} has no unit: write <literal> <unit> [<qualifier>], as in \"12.5 st\""
        )));
    }
    let literal = units::parse_literal(literal)?;
    let (unit, qualifier) = parse_basis(rest)?;
    Ok(Quantity {
        literal,
        unit,
        qualifier,
    })
}

fn qualifier_name(q: Option<Qualifier>) -> &'static str {
    match q {
        Some(Qualifier::Mass(b)) => b.as_str(),
        Some(Qualifier::State(s)) => state_name(s),
        None => "as_stated",
    }
}

fn exact(
    r: Ratio,
    scale: u8,
    rounding: Rounding,
    unit: &str,
    basis: &str,
) -> Result<Exact, CoreError> {
    let scaled = r.checked_mul(Ratio::int(pow10(scale))?)?;
    Ok(Exact::from_quanta(
        scaled.round(rounding),
        Decimal::new(1, scale)?,
        unit,
        basis,
    )?)
}

/// The value `r` in `unit`: a point when it terminates within 10⁻¹², else the certified enclosure one quantum wide.
pub fn represent(r: Ratio, unit: &str, basis: &str) -> Result<Representation, CoreError> {
    for scale in 0..=SCALE {
        if r.checked_mul(Ratio::int(pow10(scale))?)?.is_integer() {
            return Ok(Representation::Point {
                value: exact(r, scale, Rounding::HalfEven, unit, basis)?,
            });
        }
    }
    Ok(Representation::Interval {
        interval: IntervalKind::CertifiedEnclosure,
        lo: exact(r, SCALE, Rounding::Floor, unit, basis)?,
        hi: exact(r, SCALE, Rounding::Ceiling, unit, basis)?,
    })
}

/// Error returned by [`convert_with_wastedb`]: either a core/unit refusal or usage error, or a typed `wastedb`
/// refusal (such as `FWASTE-REF-212` `G-FALSE-FRIEND-W` for solid intrinsic density).
#[derive(Debug)]
pub enum ConvertError {
    Core(CoreError),
    Wastedb(WastedbRefusal),
}

impl From<CoreError> for ConvertError {
    fn from(e: CoreError) -> Self {
        ConvertError::Core(e)
    }
}

impl From<Refusal> for ConvertError {
    fn from(e: Refusal) -> Self {
        ConvertError::Core(e.into())
    }
}

impl From<fwaste_core::ArithError> for ConvertError {
    fn from(e: fwaste_core::ArithError) -> Self {
        ConvertError::Core(e.into())
    }
}

impl From<fwaste_wire::WireError> for ConvertError {
    fn from(e: fwaste_wire::WireError) -> Self {
        ConvertError::Core(e.into())
    }
}

impl From<WastedbRefusal> for ConvertError {
    fn from(e: WastedbRefusal) -> Self {
        ConvertError::Wastedb(e)
    }
}

fn wastedb_volume_state(claim: &PackClaim) -> Option<VolumeState> {
    let axes = claim.axis_map();
    let raw = axes.get("volume_state")?.as_str();
    match raw {
        "in_truck_compacted" => Some(VolumeState::CompactedInTruck),
        other => STATES.iter().find(|(n, _)| *n == other).map(|(_, st)| *st),
    }
}

fn wastedb_mass_basis(claim: &PackClaim) -> Option<MassBasis> {
    match claim.basis.as_str() {
        "as_received_wet" | "as_received" => Some(MassBasis::AsReceived),
        "dry" | "dry_basis" => Some(MassBasis::Dry),
        "volatile_solids" => Some(MassBasis::VolatileSolids),
        "doc" => Some(MassBasis::Doc),
        "carbon" => Some(MassBasis::Carbon),
        _ => None,
    }
}

fn sanitize_ref_id(prefix: &str, raw: &str) -> Result<RefId, CoreError> {
    let mut s = String::with_capacity(prefix.len() + raw.len());
    s.push_str(prefix);
    for ch in raw.chars() {
        let low = ch.to_ascii_lowercase();
        if low.is_ascii_lowercase() || low.is_ascii_digit() || matches!(low, '.' | '_' | ':' | '-')
        {
            s.push(low);
        } else {
            s.push('_');
        }
    }
    s.truncate(128);
    RefId::new(&s)
}

fn convert_via_wastedb_density(
    from: &Quantity,
    to: (Unit, Option<Qualifier>),
    claim_id: &str,
) -> Result<Value, ConvertError> {
    let (to_unit, to_q) = to;
    let explicit_wastedb = std::env::var_os("FWASTE_WASTEDB_ROOT").is_some_and(|v| !v.is_empty());
    let bundle = match wastedb_cmd::load_bundle() {
        Ok(b) => b,
        Err(refusal) => {
            if explicit_wastedb {
                return Err(refusal.into());
            }
            return Err(invalid(format!(
                "density claim {claim_id:?} could not be resolved (no W0 wastedb bundle loaded and this build has \
                 no claim store to read it from, BD-013); a mass ↔ volume conversion needs a wastedb density claim \
                 or a claim store"
            ))
            .into());
        }
    };
    let Some(claim) = bundle.claims.get(claim_id) else {
        return Err(invalid(format!(
            "density claim {claim_id:?} is not in the W0 wastedb bundle, and this build has no claim store to read \
             it from (BD-013); pass a wastedb density claim (e.g. bd.msw.loose) or wait for a claim store"
        ))
        .into());
    };

    // Guard G-FALSE-FRIEND-W (`FWASTE-REF-212`): solid intrinsic density must NEVER be used as bulk/in-place density.
    if claim.is_solid_false_friend() {
        return Err(WastedbRefusal::new(
            wastedb_codes::REF_FALSE_FRIEND,
            format!(
                "false friend: density claim {:?} ({}) carries solid intrinsic density ({} {}), refused for bulk or \
                 in-place mass ↔ volume conversion (G-FALSE-FRIEND-W)",
                claim.claim_id, claim.material_id, claim.value, claim.unit
            ),
        )
        .into());
    }

    if claim.unit != "kg/m3" {
        return Err(invalid(format!(
            "wastedb claim {:?} has unit {:?} (property {:?}), not density kg/m3",
            claim.claim_id, claim.unit, claim.property
        ))
        .into());
    }

    let Some(claim_state) = wastedb_volume_state(claim) else {
        return Err(Refusal::new(
            RefCode::Ref141,
            format!(
                "density claim {:?} names no VolumeState in its axis ({:?})",
                claim.claim_id, claim.axis
            ),
        )
        .into());
    };
    let claim_mass_basis = wastedb_mass_basis(claim);
    let rho_kg_per_m3 = parse_exact_decimal_ratio(&claim.value)?;
    if rho_kg_per_m3.is_negative() || rho_kg_per_m3 == Ratio::ZERO {
        return Err(invalid(format!(
            "density claim {:?} has non-positive value {:?}",
            claim.claim_id, claim.value
        ))
        .into());
    }

    let kg_in_ug = Ratio::int(MassUnit::Kg.ug_per_unit())?;
    let m3_in_cm3 = VolumeUnit::M3.cm3_per_unit();

    let (value, measurand, qualifier) = match (from.unit, to_unit) {
        (Unit::Mass(f_m), Unit::Volume(t_v)) => {
            if let Some(Qualifier::Mass(from_mb)) = from.qualifier {
                match claim_mass_basis {
                    Some(claim_mb) if from_mb != claim_mb => {
                        return Err(Refusal::new(
                            RefCode::Ref103,
                            format!(
                                "{} mass cannot convert through density claim {:?} on {} basis",
                                from_mb.as_str(),
                                claim.claim_id,
                                claim_mb.as_str()
                            ),
                        )
                        .into());
                    }
                    None => {
                        return Err(Refusal::new(
                            RefCode::Ref103,
                            format!(
                                "{} mass cannot convert through density claim {:?} with unrecognized mass basis {:?}",
                                from_mb.as_str(),
                                claim.claim_id,
                                claim.basis
                            ),
                        )
                        .into());
                    }
                    Some(_) => {}
                }
            }
            let Some(Qualifier::State(target_state)) = to_q else {
                let sym = Unit::Volume(t_v).symbol();
                return Err(Refusal::new(
                    RefCode::Ref101,
                    format!(
                        "target volume {sym} has no VolumeState; write it as `{sym} {}` to match density claim {:?}",
                        state_name(claim_state),
                        claim.claim_id
                    ),
                )
                .into());
            };
            if target_state != claim_state {
                return Err(Refusal::new(
                    RefCode::Ref101,
                    format!(
                        "density claim {:?} is at {} state, cannot convert to {} volume",
                        claim.claim_id,
                        state_name(claim_state),
                        state_name(target_state)
                    ),
                )
                .into());
            }
            let mass_kg = SourceQuantity::new(from.literal, f_m)
                .exact_ug()?
                .checked_div(kg_in_ug)?;
            let vol_m3 = mass_kg.checked_div(rho_kg_per_m3)?;
            let vol_target = vol_m3
                .checked_mul(m3_in_cm3)?
                .checked_div(t_v.cm3_per_unit())?;
            (vol_target, "volume", Some(Qualifier::State(target_state)))
        }
        (Unit::Volume(f_v), Unit::Mass(t_m)) => {
            let Some(Qualifier::State(source_state)) = from.qualifier else {
                let sym = Unit::Volume(f_v).symbol();
                return Err(Refusal::new(
                    RefCode::Ref101,
                    format!(
                        "volume {} {sym} has no VolumeState; write it as `{} {sym} {}`",
                        from.literal,
                        from.literal,
                        state_name(claim_state)
                    ),
                )
                .into());
            };
            if source_state != claim_state {
                return Err(Refusal::new(
                    RefCode::Ref101,
                    format!(
                        "{} volume cannot convert through density claim {:?} at {} state",
                        state_name(source_state),
                        claim.claim_id,
                        state_name(claim_state)
                    ),
                )
                .into());
            }
            if let Some(Qualifier::Mass(target_mb)) = to_q {
                match claim_mass_basis {
                    Some(claim_mb) if target_mb != claim_mb => {
                        return Err(Refusal::new(
                            RefCode::Ref103,
                            format!(
                                "density claim {:?} on {} basis cannot produce {} mass",
                                claim.claim_id,
                                claim_mb.as_str(),
                                target_mb.as_str()
                            ),
                        )
                        .into());
                    }
                    None => {
                        return Err(Refusal::new(
                            RefCode::Ref103,
                            format!(
                                "density claim {:?} has unrecognized mass basis {:?}, cannot produce {} mass",
                                claim.claim_id,
                                claim.basis,
                                target_mb.as_str()
                            ),
                        )
                        .into());
                    }
                    Some(_) => {}
                }
            }
            let vol_m3 = Ratio::from_decimal(from.literal)?
                .checked_mul(f_v.cm3_per_unit())?
                .checked_div(m3_in_cm3)?;
            let mass_kg = vol_m3.checked_mul(rho_kg_per_m3)?;
            let mass_target = mass_kg
                .checked_mul(kg_in_ug)?
                .checked_div(Ratio::int(t_m.ug_per_unit())?)?;
            (
                mass_target,
                "mass",
                to_q.or_else(|| claim_mass_basis.map(Qualifier::Mass)),
            )
        }
        _ => unreachable!("convert_via_wastedb_density only handles cross-dimension conversions"),
    };

    let basis = qualifier_name(qualifier);
    let representation = represent(value, to_unit.symbol(), basis)?;
    let source = Exact::new(
        from.literal,
        Decimal::new(1, from.literal.scale())?,
        from.unit.symbol(),
        qualifier_name(from.qualifier),
    )?;
    let basis_key = if measurand == "mass" {
        "mass_basis"
    } else {
        "state"
    };
    let mut basis_vector = serde_json::Map::new();
    basis_vector.insert("unit".into(), json!(to_unit.symbol()));
    basis_vector.insert(basis_key.into(), json!(basis));
    // Encode the density prior and its uncertainty band as typed `Exact` objects so zero bare numbers cross the
    // wire inside this `"kind": "value"` result (`GATE-CLAIM-01`).
    let density_ref = sanitize_ref_id("wastedb:", &claim.claim_id)?;
    let density_basis = format!("{}:{}", state_name(claim_state), claim.basis);
    let make_density_exact = |raw: &str| -> Result<Exact, ConvertError> {
        let dec = units::parse_literal(raw)?;
        Ok(Exact::new(
            dec,
            Decimal::new(1, dec.scale())?,
            &claim.unit,
            &density_basis,
        )?)
    };
    let density_exact = make_density_exact(&claim.value)?;
    let density_uncertainty = Representation::Interval {
        interval: IntervalKind::UncertaintyUnderAssumptions {
            set: density_ref.clone(),
        },
        lo: make_density_exact(&claim.uncertainty_low)?,
        hi: make_density_exact(&claim.uncertainty_high)?,
    };

    // INV-MAT-2: wastedb densities are Estimated priors, never Measured or Validated.
    let evidence = EvidenceClass::Transferred {
        from: density_ref,
        rule: RuleId::new("wastedb.density.prior")?,
    };
    let knowledge = KnowledgeStatus::observed(Estimation::Estimated);
    Ok(json!({
        "kind": "value",
        "measurand": measurand,
        "representation": representation,
        "from": source,
        "basis": basis_vector,
        "evidence": evidence,
        "knowledge": knowledge,
        "identity": format!(
            "exact rational conversion through wastedb prior {} ({} {} at {} state, basis {}; INV-MAT-2 Estimated ceiling)",
            claim.claim_id,
            claim.value,
            claim.unit,
            state_name(claim_state),
            claim.basis
        ),
        "density_claim": {
            "claim_id": claim.claim_id,
            "material_id": claim.material_id,
            "property": claim.property,
            "density": density_exact,
            "uncertainty": density_uncertainty,
            "state": state_name(claim_state),
            "evidence_class": claim.evidence_class,
            "licence_tier": claim.licence_tier,
            "source_ref": claim.source_ref,
            "bundle_digest": bundle.bundle_digest,
        },
    }))
}

/// Convert `from` into the basis `to`, resolving `--density <claim>` against the W0 `wastedb` bundle when present
/// and enforcing `G-FALSE-FRIEND-W` (`FWASTE-REF-212`), `VolumeState` (`FWASTE-REF-101`), `MassBasis`
/// (`FWASTE-REF-103`), and `INV-MAT-2` (`Estimated` ceiling).
pub fn convert_with_wastedb(
    from: &Quantity,
    to: (Unit, Option<Qualifier>),
    density: Option<&str>,
) -> Result<Value, ConvertError> {
    match (from.unit, to.0, density) {
        (Unit::Mass(_), Unit::Volume(_), Some(claim_id))
        | (Unit::Volume(_), Unit::Mass(_), Some(claim_id)) => {
            convert_via_wastedb_density(from, to, claim_id)
        }
        _ => convert(from, to, density).map_err(ConvertError::Core),
    }
}

/// Convert `from` into the basis `to`. The result is a `value` claim: the exact conversion of a stated operand.
pub fn convert(
    from: &Quantity,
    to: (Unit, Option<Qualifier>),
    density: Option<&str>,
) -> Result<Value, CoreError> {
    let (to_unit, to_q) = to;
    let (value, measurand, qualifier, identity) = match (from.unit, to_unit) {
        (Unit::Mass(f), Unit::Mass(t)) => {
            let qualifier = match (from.qualifier, to_q) {
                (Some(a), Some(b)) if a != b => {
                    return Err(Refusal::new(
                        RefCode::Ref103,
                        format!(
                            "{} to {}: a change of mass basis is not a unit conversion",
                            qualifier_name(Some(a)),
                            qualifier_name(Some(b))
                        ),
                    )
                    .into());
                }
                (a, b) => a.or(b),
            };
            let ug = SourceQuantity::new(from.literal, f).exact_ug()?;
            let v = ug.checked_div(Ratio::int(t.ug_per_unit())?)?;
            (
                v,
                "mass",
                qualifier,
                "KA-WST-01: 1 lb is 0.45359237 kg exactly",
            )
        }
        (Unit::Volume(f), Unit::Volume(t)) => {
            let Some(Qualifier::State(state)) = from.qualifier else {
                return Err(Refusal::new(
                    RefCode::Ref101,
                    format!(
                        "volume {} {} has no VolumeState; write it as `{} {} loose` (or another state)",
                        from.literal,
                        from.unit.symbol(),
                        from.literal,
                        from.unit.symbol()
                    ),
                )
                .into());
            };
            if let Some(Qualifier::State(other)) = to_q
                && other != state
            {
                return Err(Refusal::new(
                    RefCode::Ref101,
                    format!(
                        "{} volume converted into {} volume: a change of state is not a unit conversion",
                        state_name(state),
                        state_name(other)
                    ),
                )
                .into());
            }
            let v = Ratio::from_decimal(from.literal)?
                .checked_mul(f.cm3_per_unit())?
                .checked_div(t.cm3_per_unit())?;
            (
                v,
                "volume",
                Some(Qualifier::State(state)),
                "the international yard of 1959: 1 yd is 0.9144 m exactly",
            )
        }
        _ => {
            if let Some(claim) = density {
                return Err(invalid(format!(
                    "this build has no claim store to read the density claim {claim:?} from (BD-013); a mass ↔ \
                     volume conversion needs one"
                )));
            }
            return Err(Refusal::new(
                RefCode::Ref906,
                format!(
                    "{} {} to {}: mass and volume convert only through a density claim at a named state (and an \
                     AUF set for airspace); give --density <claim>",
                    from.literal,
                    from.unit.symbol(),
                    to_unit.symbol()
                ),
            )
            .into());
        }
    };
    let basis = qualifier_name(qualifier);
    let representation = represent(value, to_unit.symbol(), basis)?;
    let source = Exact::new(
        from.literal,
        Decimal::new(1, from.literal.scale())?,
        from.unit.symbol(),
        qualifier_name(from.qualifier),
    )?;
    let basis_key = if measurand == "mass" {
        "mass_basis"
    } else {
        "state"
    };
    let mut basis_vector = serde_json::Map::new();
    basis_vector.insert("unit".into(), json!(to_unit.symbol()));
    basis_vector.insert(basis_key.into(), json!(basis));
    let evidence = EvidenceClass::Derived {
        derivation: RefId::new("units.convert")?,
    };
    let knowledge = KnowledgeStatus::observed(Estimation::Known);
    Ok(json!({
        "kind": "value",
        "measurand": measurand,
        "representation": representation,
        "from": source,
        "basis": basis_vector,
        "evidence": evidence,
        "knowledge": knowledge,
        "identity": identity,
    }))
}

/// `fwaste robot-docs units`: the basis grammar, every unit and qualifier, the rules and examples.
pub fn docs() -> Value {
    let mass: Vec<Value> = MASS_SPELLINGS
        .iter()
        .map(|(u, names)| {
            json!({
                "symbol": u.symbol(),
                "spellings": names,
                "ug_per_unit": u.ug_per_unit().to_string(),
                "admitted_quantum": u.quantum().to_string(),
            })
        })
        .collect();
    let volume: Vec<Value> = VOLUME_SPELLINGS
        .iter()
        .map(|(u, symbol, names)| {
            let cm3 = u.cm3_per_unit();
            json!({
                "symbol": symbol,
                "spellings": names,
                "cm3_per_unit": cm3.to_decimal(6, Rounding::HalfEven).map(|d| d.to_string()).unwrap_or_default(),
            })
        })
        .collect();
    json!({
        "kind": "report",
        "quantity": "<literal> <unit> [<qualifier>]",
        "basis": "<unit> [<qualifier>]",
        "mass_units": mass,
        "refused_mass_spellings": ["ton", "tons", "tn"],
        "mass_bases": MASS_BASES.iter().map(|b| b.as_str()).collect::<Vec<_>>(),
        "volume_units": volume,
        "volume_states": STATES.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        "rules": [
            {"code": "FWASTE-REF-100", "rule": "a bare ton is refused: write st (short ton) or t (tonne)"},
            {"code": "FWASTE-REF-101", "rule": "a volume names its state, and converts only within it"},
            {"code": "FWASTE-REF-103", "rule": "a change of mass basis (as_received to dry) is not a unit conversion"},
            {"code": "FWASTE-REF-212", "rule": "solid intrinsic crystal density (e.g. bd.al.solid_ref) is refused for bulk/in-place conversion (G-FALSE-FRIEND-W)"},
            {"code": "FWASTE-REF-906", "rule": "mass and volume convert only through a density claim at a named state (e.g. --density bd.msw.loose)"},
        ],
        "results": "exact: a point when the value terminates within 10^-12 of the target unit, else a certified enclosure one quantum wide",
        "examples": [
            ["fwaste", "units", "convert", "--from", "12.5 st", "--to", "t"],
            ["fwaste", "units", "convert", "--from", "1000 kg dry", "--to", "lb"],
            ["fwaste", "units", "convert", "--from", "40 cy loose", "--to", "m3"],
            ["fwaste", "units", "convert", "--from", "133.5 kg", "--to", "m3 loose", "--density", "bd.msw.loose"],
        ],
    })
}
