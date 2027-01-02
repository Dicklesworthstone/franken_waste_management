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
//! Built so far: bare `fwaste` (`triage`) and `doctor` ([`triage`], [`gate_cmd`]), `robot-docs` (the index),
//! `robot-docs tour` / `nouns` / `study` ([`docs`]), `robot-docs verb list`, `robot-docs refusals`, `robot-docs
//! units`, `robot-docs schema` (every verb's input schema and example, and the envelope's schema; [`schema`]),
//! `replay`, `replay diff`, `effect status` ([`effect_cmd`]), `receipt export` ([`export`]), `units convert`
//! ([`units`]), `claim show|why|lineage|diff|fuse` ([`claim_cmd`]), `forecast show|monitor|register|score|leaderboard`
//! ([`forecast`]), the five offline `source` reads ([`source_cmd`]), federal `site search|show` ([`site_cmd`]),
//! `quote special` ([`special`]), and all seven M0 `wastedb …` verbs
//! ([`wastedb_cmd`]). Authorization (`ADR-AUTH-01..04`) is enforced via `fwaste_core::authz` on every dispatch
//! (`--world`, `--principal`, `--mandate`, `--commit`). Output is JSON whether or not stdout is a terminal; there is
//! no human rendering yet.
#![forbid(unsafe_code)]

mod airspace_cmd;
mod card_cmd;
pub mod claim_cmd;
pub mod docs;
pub mod effect_cmd;
mod examples;
pub mod export;
pub mod forecast;
pub mod gate_cmd;
mod geo_cmd;
pub mod grammar;
mod link_cmd;
mod local_file;
pub mod run;
pub mod schema;
mod site_cmd;
mod source_cmd;
pub mod special;
pub mod triage;
mod twin_cmd;
pub mod units;
pub mod verbs;
pub mod wastedb_cmd;

pub use run::{BUILT, run};
