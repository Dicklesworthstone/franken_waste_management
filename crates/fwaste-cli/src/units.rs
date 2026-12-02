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

use fwaste_core::CoreError;
use fwaste_core::claim::{
    Estimation, EvidenceClass, IntervalKind, KnowledgeStatus, Representation,
};
use fwaste_core::ids::RefId;
use fwaste_core::ratio::{Ratio, Rounding, pow10};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::units::{
    self, CoverInclusion, MassBasis, MassUnit, SourceQuantity, VolumeState, VolumeUnit,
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
            {"code": "FWASTE-REF-906", "rule": "mass and volume convert only through a density claim at a named state"},
        ],
        "results": "exact: a point when the value terminates within 10^-12 of the target unit, else a certified enclosure one quantum wide",
        "examples": [
            ["fwaste", "units", "convert", "--from", "12.5 st", "--to", "t"],
            ["fwaste", "units", "convert", "--from", "1000 kg dry", "--to", "lb"],
            ["fwaste", "units", "convert", "--from", "40 cy loose", "--to", "m3"],
        ],
    })
}
