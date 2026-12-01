//! The eight no-claim flags (ADR-CORE-10; §12.3; review A03).
//!
//! Each flag is a [`False`]: a zero-sized type with no value to set. It serializes through a hand-written
//! serializer as the JSON literal `false` (a derived unit-struct serializer would emit `null`), and it decodes only
//! from that literal: `true`, `null`, an absent flag, a string or a number are all rejected.
//!
//! A flag cannot be set true, because the field's type has no true value:
//!
//! ```compile_fail,E0308
//! use fwaste_wire::noclaim::NoClaimFlags;
//! let flags = NoClaimFlags { execution_authorized: true, ..NoClaimFlags::NONE };
//! ```
//!
//! ```compile_fail,E0308
//! let mut flags = fwaste_wire::noclaim::NoClaimFlags::NONE;
//! flags.engineering_signoff = true;
//! ```
//!
//! ```compile_fail,E0277
//! let flag: fwaste_wire::noclaim::False = true.into();
//! ```
//!
//! The same code with `False` compiles, so the failures above are the type's doing and not a typo:
//!
//! ```
//! use fwaste_wire::noclaim::{False, NoClaimFlags};
//! let mut flags = NoClaimFlags { execution_authorized: False, ..NoClaimFlags::NONE };
//! flags.engineering_signoff = False;
//! assert_eq!(flags, NoClaimFlags::NONE);
//! ```

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::fmt;

/// The only value a no-claim flag can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct False;

impl Serialize for False {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bool(false)
    }
}

impl<'de> Deserialize<'de> for False {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<False, D::Error> {
        struct OnlyFalse;
        impl Visitor<'_> for OnlyFalse {
            type Value = False;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "the JSON literal false (a no-claim flag can never be true; ADR-CORE-10)",
                )
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<False, E> {
                if v {
                    Err(E::invalid_value(de::Unexpected::Bool(true), &self))
                } else {
                    Ok(False)
                }
            }
        }
        d.deserialize_bool(OnlyFalse)
    }
}

/// The flag names, in the plan's order (ADR-CORE-10).
pub const FLAG_NAMES: [&str; 8] = [
    "execution_authorized",
    "regulatory_compliance_claim",
    "engineering_signoff",
    "capacity_disclosure_claim",
    "emissions_report_claim",
    "waste_acceptance_determination",
    "competition_law_clearance_claim",
    "billing_entitlement_determination",
];

/// The eight no-claim flags every envelope carries. Every field is required on decode; unknown fields are rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoClaimFlags {
    pub execution_authorized: False,
    pub regulatory_compliance_claim: False,
    pub engineering_signoff: False,
    pub capacity_disclosure_claim: False,
    pub emissions_report_claim: False,
    pub waste_acceptance_determination: False,
    pub competition_law_clearance_claim: False,
    pub billing_entitlement_determination: False,
}

impl NoClaimFlags {
    /// The flags, all false (the only value they have).
    pub const NONE: NoClaimFlags = NoClaimFlags {
        execution_authorized: False,
        regulatory_compliance_claim: False,
        engineering_signoff: False,
        capacity_disclosure_claim: False,
        emissions_report_claim: False,
        waste_acceptance_determination: False,
        competition_law_clearance_claim: False,
        billing_entitlement_determination: False,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_are_zero_sized_and_serialize_as_eight_false_literals() {
        assert_eq!(std::mem::size_of::<NoClaimFlags>(), 0);
        let v = serde_json::to_value(NoClaimFlags::NONE).unwrap();
        let obj = v.as_object().unwrap();
        assert_eq!(obj.len(), 8);
        for name in FLAG_NAMES {
            assert_eq!(
                obj.get(name),
                Some(&serde_json::Value::Bool(false)),
                "{name}"
            );
        }
    }

    #[test]
    fn a_flag_decodes_only_from_false() {
        assert_eq!(serde_json::from_str::<False>("false").unwrap(), False);
        for bad in ["true", "null", "0", "\"false\"", "[]", "{}"] {
            assert!(
                serde_json::from_str::<False>(bad).is_err(),
                "{bad} decoded as a flag"
            );
        }
    }
}
