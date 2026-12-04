//! FrankenWaste workspace tasks.
//!
//! - [`allowlist`]: `check-allowlist`, the milestone-locked crate, closure, dependency and verb allowlists
//!   (ADR-SCOPE-02, ADR-SCOPE-04, ADR-SUB-01..05; GATE-SCOPE-01; BD-010).
//! - [`agents_md`]: `check-agents-md`, every command `AGENTS.md` and `README.md` tell an agent to run runs green on
//!   a clean checkout (BD-010a).
//! - [`gaterun`]: the gate runner `fwaste-gaterun`: registered commands only, clean checkouts at a pinned commit,
//!   signed `GateRecord`s that `fwaste-verify record` checks (ADR-VER-02; BD-028).
//! - [`gates`]: the gate register `registries/gates.toml` and `fwaste-core`'s gate table, generated from the plan's
//!   §51, with GATE-REG-01's check that every gate the plan names is registered (BD-008).
//! - [`ka`]: the known-answer register `registries/ka.toml`: every Appendix K row and revision, executable
//!   fixtures, and the append-only lock that refuses an edit in place (ADR-VER-06; BD-024).
//! - [`plan_refs`]: the rest of GATE-REG-01's undefined-reference arm: every refusal code, KA row and bead the
//!   plan names is in its registry (BD-008).
//! - [`envelopes`]: `check-envelopes`, GATE-CLAIM-01's schema check over envelope files (BD-013).
//! - [`refusals`]: the refusal registry generated from the plan's Appendix I, and GATE-CORE-02's static conditions
//!   (BD-014).
//! - [`safety`]: `check-safety-policy`, ADR-SUB-07's executable memory-safety and release boundary: inherited
//!   `forbid(unsafe_code)`, no GitHub Actions workflow, and a reviewed inventory of native and unsafe boundaries
//!   per closure (GATE-SUB-SAFE-01; BD-009).
//! - [`stack_lock`]: `check-stack-lock`, `franken-stack.lock`'s qualification rows bound to the version,
//!   checksum, published commit and features the build consumes (GATE-SUB-QUAL-01's structural arm; BD-009).
//! - [`stack_use`]: `check-stack-use`, ADR-SUB-03's six conditions for admitting asupersync (GATE-SUB-ADMIT-01) and
//!   the one-package-id arm of GATE-SUB-STABLE-01 (BD-017).
//! - [`verbs`]: the verb registry `registries/verbs.toml`, checked, and the table `fwaste-cli` is generated from
//!   (BD-030).
#![forbid(unsafe_code)]

pub mod agents_md;
pub mod allowlist;
pub mod envelopes;
pub mod gaterun;
pub mod gates;
pub mod ka;
pub mod plan_refs;
pub mod refusals;
pub mod safety;
pub mod stack_lock;
pub mod stack_use;
pub mod verbs;
