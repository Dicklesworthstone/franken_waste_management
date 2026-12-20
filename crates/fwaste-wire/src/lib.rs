//! FrankenWaste wire formats (BD-011; plan §9.3, §12.3, §44.4).
//!
//! - [`noclaim`]: the eight no-claim flags, each a zero-sized [`noclaim::False`] that serializes as the JSON literal
//!   `false` and decodes only from it (ADR-CORE-10, review A03).
//! - [`exact`]: exact quantities as canonical decimal strings `{amount, quantum, unit, basis}` (ADR-CORE-11).
//! - [`canonical`]: the canonical JSON encoding that hashes are taken over, and the strict decoder (sorted keys,
//!   duplicate keys rejected, NFC strings, integers within ±(2^53 − 1), no floats).
//! - [`envelope`]: `FMT-ENV-1`, the one envelope every verb returns (ADR-SURF-02).
//! - [`claimcheck`]: GATE-CLAIM-01's schema check on a result: no bare number, and basis, evidence class and knowledge
//!   state on every claim (BD-013).
//! - [`schema`]: the JSON Schema of `FMT-ENV-1`, and a validator for the keywords it uses that fails closed on any
//!   other (BD-030).
#![forbid(unsafe_code)]

pub mod canonical;
pub mod claimcheck;
pub mod envelope;
pub mod exact;
pub mod noclaim;
pub mod schema;
pub mod site;
pub mod source;

use std::fmt;

/// Why a value could not cross the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireError {
    pub kind: WireErrorKind,
    pub detail: String,
}

/// The class of a [`WireError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireErrorKind {
    /// The value has no canonical encoding (a float, an integer beyond ±(2^53 − 1), a non-NFC string, a duplicate or
    /// non-string key, raw bytes).
    Encode,
    /// The input is not strict JSON for this type (syntax, duplicate key, float, range, NFC, unknown or missing field).
    Decode,
    /// The input decodes but is not byte-identical to its canonical encoding.
    NotCanonical,
    /// The value is well-formed but breaks a rule of its type (an envelope invariant, an exact-value rule).
    Invalid,
}

impl WireError {
    pub fn new(kind: WireErrorKind, detail: impl Into<String>) -> WireError {
        WireError {
            kind,
            detail: detail.into(),
        }
    }

    pub(crate) fn invalid(detail: impl Into<String>) -> WireError {
        WireError::new(WireErrorKind::Invalid, detail)
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for WireError {}

impl serde::ser::Error for WireError {
    fn custom<T: fmt::Display>(msg: T) -> WireError {
        WireError::new(WireErrorKind::Encode, msg.to_string())
    }
}
