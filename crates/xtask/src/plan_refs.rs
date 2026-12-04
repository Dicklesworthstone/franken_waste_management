//! GATE-REG-01's "0 undefined references" (BD-008; plan §60.3) for the ids the plan's registries define besides
//! gates ([`crate::gates::undefined_references`]): refusal codes (`registries/refusals.toml`, compiled into
//! `fwaste_core::registry`), known-answer rows (`registries/ka.toml`, [`crate::ka`]) and beads (the §57 bead table).
//! [`undefined`] lists each id the plan names that its registry lacks, once, with the first line that names it.
//!
//! An id is read where it starts a word (the character before it is not a letter, a digit or `-`):
//! - `REF-536` or `FWASTE-REF-536`: three digits;
//! - `KA-WST-61b`, or its short form `KA-61b`: two digits and an optional lowercase letter;
//! - `BD-084a`: three digits and an optional lowercase letter.
//!
//! A bare prefix (`KA-WST-…`) is not an id. A range's far end (`KA-60..62`, `REF-490–497`) is not read; its near end
//! is.

pub use fwaste_verify::plan::{Defined, beads, undefined};
