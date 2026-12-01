//! Typed identifiers. Each kind is its own type, so a site id can never be passed where a claim id is expected,
//! and each is checked on construction and on decode: 1–128 bytes of `[a-z0-9._:-]`, starting with `[a-z0-9]`.

use crate::CoreError;
use serde::Serialize;
use serde::de::{self, Deserialize, Deserializer};
use std::fmt;

fn check_id(kind: &str, s: &str) -> Result<(), CoreError> {
    let ok = !s.is_empty()
        && s.len() <= 128
        && s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b':' | b'-')
        });
    if ok {
        Ok(())
    } else {
        Err(CoreError::Invalid(format!(
            "{kind} {s:?} is not 1-128 bytes of [a-z0-9._:-] starting with [a-z0-9]"
        )))
    }
}

macro_rules! id_type {
    ($($(#[$m:meta])* $name:ident),* $(,)?) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(s: &str) -> Result<$name, CoreError> {
                check_id(stringify!($name), s)?;
                Ok($name(s.to_string()))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<$name, D::Error> {
                let s = String::deserialize(d)?;
                $name::new(&s).map_err(de::Error::custom)
            }
        }
    )*};
}

id_type!(
    /// A site (a physical complex; §36).
    SiteId,
    /// A unit within a site.
    UnitId,
    /// A claim (§10).
    ClaimId,
    /// A discount curve.
    CurveId,
    /// A scale or meter.
    InstrumentId,
    /// A data source (`epa.ghgrp_hh`).
    SourceId,
    /// A rule in a registry.
    RuleId,
    /// A typed measurand (ADR-CLAIM-01): GHGRP design capacity, TCEQ remaining tons and SWIS remaining capacity are
    /// three measurands, not three readings of one.
    MeasurandId,
    /// An observation event (ADR-CLAIM-04): one survey cited in a state report, a permit and a 10-K is one event.
    ObservationId,
    /// A method that produced one member of a quantity set (ADR-CLAIM-05).
    MethodId,
    /// A principal: the person or agent who asserted or assumed a value.
    PrincipalId,
    /// A model (LandGEM, a calibrated settlement model).
    ModelId,
    /// Any other registered record a claim names: a derivation, a calibration, an authority parameter set, an
    /// assumption set, a panel, a Sim world, an evidence cut, a support level, a subject, a quantity set or a
    /// staleness clock.
    RefId,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_checked_on_construction_and_decode() {
        assert!(SiteId::new("lmop:1234").is_ok());
        assert!(SourceId::new("epa.ghgrp_hh").is_ok());
        for bad in ["", "Site", "-x", "a b", "é", &"a".repeat(129)] {
            assert!(SiteId::new(bad).is_err(), "{bad:?}");
        }
        assert!(serde_json::from_str::<ClaimId>("\"c-1\"").is_ok());
        assert!(serde_json::from_str::<ClaimId>("\"C-1\"").is_err());
    }
}
