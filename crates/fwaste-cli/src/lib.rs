//! `fwaste`, the agent surface (BD-030; plan §44, ADR-SURF-01 to 03).
//!
//! One registry, `registries/verbs.toml`, defines every verb; `xtask::verbs` generates [`verbs`] from it, and the
//! `verb_registry` test keeps the two equal (ADR-SURF-01: nothing is maintained twice).
//! - [`grammar`] resolves an argv against that table, with "did you mean" for an unknown word, and checks commands
//!   written in prose against it (GATE-SURF-01's parse arm).
//! - [`run`] dispatches a call. A verb registered for a later milestone is FWASTE-REF-535; a registered verb this
//!   build does not implement says so; the verbs it does implement ([`run::BUILT`]) run. Every outcome is one
//!   `FMT-ENV-1` envelope, and its exit is the process exit.
//!
//! Built so far: `robot-docs` (the index), `robot-docs verb list`, `robot-docs refusals`, `robot-docs units`,
//! `robot-docs schema` (every verb's input schema and example, and the envelope's schema; [`schema`]), `replay`,
//! `receipt export` ([`export`]), `units convert` ([`units`]), `forecast show` and `forecast monitor`
//! ([`forecast`]), and `quote special`, the E124 card in closed form ([`special`]). Output is JSON whether or not
//! stdout is a terminal; there is no human rendering yet.
#![forbid(unsafe_code)]

pub mod export;
pub mod forecast;
pub mod grammar;
pub mod run;
pub mod schema;
pub mod special;
pub mod units;
pub mod verbs;

pub use run::{BUILT, run};
