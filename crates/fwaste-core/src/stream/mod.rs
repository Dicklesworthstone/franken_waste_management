//! WP-06 Waste Stream, Custody, Transformation Budgets, Composition Vectors, Special-Waste
//! Profiles, and Ticket-Month Quickstart (`BD-060`..`BD-064`; plan §14, `GATE-STREAM-01`..`04`,
//! `ADR-STREAM-01`..`07`, `KA-WST-80`, `KA-WST-81`, `KA-WST-91`, `INV-STREAM-1`..`7`).
//!
//! Housed inside `fwaste-core::stream` during M0 to preserve `registries/scope.toml`'s 7-crate M0
//! cap (`GATE-SCOPE-01`), with clean module boundaries ready to lift directly into `fwaste-stream`
//! when `milestone = "M1"` opens.
//!
//! - [`parcels`]: `BD-060` / `GATE-STREAM-01` — `CustodyParcel`, `ParcelSupport`,
//!   `ParcelMeasurement` (`ADR-STREAM-07`), `CustodyMovement` (`INV-STREAM-1`), `ScaleTicket`
//!   (`G-TICKET-1`), 4-axis `Placement` + role-change events (`ADR-STREAM-04`), `ServiceMeasure`
//!   (`INV-STREAM-5`), and the exact 10⁶-ticket `Load -> LiftDay -> CohortYear` rollup engine.
//! - [`transform`]: `BD-061` / `GATE-STREAM-03` — `TransformationAccount` with independent
//!   `OpenBalance` (wet mass) and `ElementBalance` (elemental carbon), `KA-WST-80` & `KA-WST-81`,
//!   `INV-STREAM-4` (`FWASTE-REF-158`), `INV-STREAM-7`, and volume-contract billing (`FWASTE-REF-157`).
//! - [`composition`]: `BD-062` / `GATE-STREAM-02` — closed-basis `CompositionVector` (`FWASTE-REF-105`),
//!   exact `CohortTruthVector` (`INV-STREAM-2`, `FWASTE-REF-119`), 10,000 t paper diversion DOC check,
//!   and `KILL-STREAM-TRUTH` CohortYear fallback.
//! - [`profile`]: `BD-063` — `SpecialWasteProfile`, `ProfileApprovalState::{OnFile, Expired, Missing}`,
//!   acceptance screen (`FWASTE-REF-808`, `FWASTE-REF-443`, `FWASTE-REF-494`), and guaranteed
//!   `waste_acceptance_determination = false`.
//! - [`quickstart`]: `BD-064` / `GATE-STREAM-04` / `IW-04` / `KA-WST-91` — ticket-month CSV parser,
//!   signed-residual monitor (`INV-STREAM-3`: negative-residual day + ≥3 consecutive same-sign
//!   windows), 3-class contrast-only leakage detector, and canonical 200-ticket fixture.

pub mod composition;
pub mod parcels;
pub mod profile;
pub mod quickstart;
pub mod transform;

use crate::ratio::{Ratio, Rounding, pow10};
use crate::{CoreError, CoreResult};
use fwaste_wire::exact::Decimal;
use sha2::{Digest as _, Sha256};

pub(crate) fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

pub(crate) fn ratio_to_decimal(r: Ratio, scale: u8, rounding: Rounding) -> CoreResult<Decimal> {
    if scale > Decimal::MAX_SCALE {
        return Err(CoreError::Invalid(format!(
            "decimal scale {scale} exceeds MAX_SCALE {}",
            Decimal::MAX_SCALE
        )));
    }
    let p10 = pow10(scale);
    let scaled = r.checked_mul(Ratio::int(p10)?)?;
    let mantissa = scaled.round(rounding);
    Ok(Decimal::new(mantissa, scale)?)
}

/// Serde module encoding `i128` as a canonical decimal integer string (exact on JSON wire).
pub(crate) mod i128_str {
    use fwaste_wire::exact::Decimal;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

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

/// Serde module encoding `CustodyMass` as a canonical integer-µg decimal string.
pub(crate) mod custody_mass_str {
    use crate::units::CustodyMass;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &CustodyMass, s: S) -> Result<S::Ok, S::Error> {
        super::i128_str::serialize(&v.ug(), s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<CustodyMass, D::Error> {
        super::i128_str::deserialize(d).map(CustodyMass::from_ug)
    }
}

/// Serde module encoding `Option<CustodyMass>` as an optional canonical integer-µg decimal string.
pub(crate) mod opt_custody_mass_str {
    use crate::units::CustodyMass;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<CustodyMass>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(m) => s.serialize_some(&m.ug().to_string()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<CustodyMass>, D::Error> {
        let opt = Option::<String>::deserialize(d)?;
        match opt {
            None => Ok(None),
            Some(raw) => {
                let dec = fwaste_wire::exact::Decimal::parse(&raw)
                    .map_err(|e| serde::de::Error::custom(format!("{raw:?}: {e:?}")))?;
                if dec.scale() != 0 {
                    return Err(serde::de::Error::custom(format!(
                        "{raw:?} must be an integer microgram string"
                    )));
                }
                Ok(Some(CustodyMass::from_ug(dec.mantissa())))
            }
        }
    }
}

/// Serde module encoding `TxTime` as canonical RFC 3339 UTC string.
pub(crate) mod tx_time_str {
    use crate::time::TxTime;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(t: &TxTime, s: S) -> Result<S::Ok, S::Error> {
        let formatted = t
            .to_rfc3339()
            .ok_or_else(|| serde::ser::Error::custom("TxTime outside RFC3339 year range"))?;
        s.serialize_str(&formatted)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<TxTime, D::Error> {
        let raw = String::deserialize(d)?;
        TxTime::parse(&raw).map_err(serde::de::Error::custom)
    }
}
