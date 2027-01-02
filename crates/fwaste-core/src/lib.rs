//! FrankenWaste core types (BD-012; plan §8–§13, §9 units, ADR-CORE-01..07, -11, -12).
//!
//! - [`airspace`]: the volume identity between two surveys, its three utilization factors and the zones that can
//!   take waste (BD-039).
//! - [`geo`]: recorded haul paths over one travel snapshot, what they cost and what stops them (BD-039).
//! - [`route`]: commercial payload and the two-account schedule behind the BD-239 replay.
//! - [`transfer`]: haul-cost screens and the queue controls behind KA-WST-26..29 and 49.
//! - [`labor`]: which driver can take which shift. [`recovery`]: what a billing review collected, net, and one owner
//!   for each saving.
//! - [`claim`]: claims with evidence classes, orthogonal knowledge status, quantity sets with fusion rules,
//!   observation lineage and verification levels (BD-013).
//! - [`ids`]: typed identifiers.
//! - [`units`]: `CustodyMass` in µg over a declared input-resolution domain, state-indexed volumes, density
//!   claims, explicit moisture, mass and energy bases.
//! - [`money`]: `Money(i128)` micro-units with price and accounting bases, `PvMoney`, `ObjectiveConvention`.
//! - [`time`]: `WasteTime` (bitemporal), year bases, the as-known-at read.
//! - [`ratio`]: the exact rationals conversions use. [`refusal`]: the typed refusals the layers raise.
//! - [`registry`]: every refusal code in the plan's catalog, generated (BD-014). [`wording`]: wording guards 490–497.
//! - [`gates`]: every gate row of the plan's §51 register with its class, rung and milestone, generated (BD-008).
//!
//! Every quantity a decision could mix up carries its basis in its type. An operation that would cross a basis
//! returns a [`Refusal`] (exit 3) with its next action, never a number. Exact values cross the wire as canonical
//! decimal strings through `fwaste-wire`.

pub mod airspace;
pub mod authz;
pub mod claim;
pub mod collect;
pub mod disposal;
pub mod gas;
pub mod gates;
pub mod geo;
pub mod gym_math;
pub mod ids;
pub mod labor;
pub mod market;
pub mod money;
pub mod ratio;
pub mod recovery;
pub mod refusal;
pub mod registry;
pub mod rights;
pub mod route;
pub mod stream;
pub mod time;
pub mod transfer;
pub mod units;
pub mod wastedb;
pub mod wording;

pub use ratio::{ArithError, Ratio, Rounding};
pub use refusal::{RefCode, Refusal};

use fwaste_wire::WireError;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// A rule refused the operation (exit 3).
    Refused(Refusal),
    /// Exact arithmetic overflowed or divided by zero.
    Arith(ArithError),
    /// The input is malformed.
    Invalid(String),
}

impl CoreError {
    pub fn refusal(&self) -> Option<&Refusal> {
        match self {
            CoreError::Refused(r) => Some(r),
            _ => None,
        }
    }
}

impl From<Refusal> for CoreError {
    fn from(r: Refusal) -> CoreError {
        CoreError::Refused(r)
    }
}

impl From<ArithError> for CoreError {
    fn from(e: ArithError) -> CoreError {
        CoreError::Arith(e)
    }
}

impl From<WireError> for CoreError {
    fn from(e: WireError) -> CoreError {
        CoreError::Invalid(e.to_string())
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Refused(r) => write!(f, "refused: {r}"),
            CoreError::Arith(e) => write!(f, "{e}"),
            CoreError::Invalid(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for CoreError {}

pub type CoreResult<T> = Result<T, CoreError>;
