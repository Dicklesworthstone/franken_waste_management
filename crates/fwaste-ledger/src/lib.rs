//! FrankenWaste ledger (BD-015; plan §13, ADR-LEDGER-01..08, INV-LEDGER-1..3).
//!
//! Every effect is written once, content-addressed and replayable, so an auditor, a lender or a fresh agent can
//! re-derive any number from its inputs (IW-10).
//!
//! - [`journal`]: the append-only hash-chained journal, the single fenced [`journal::Writer`], the ADR-LEDGER-06
//!   admission protocol with exactly-once retry, recovery, replay, the status lookup and verified backups.
//! - [`cas`]: the content-addressed store payloads live in; every read re-hashes.
//! - [`identity`]: occurrence id, payload digest and expected state, kept apart (review A09).
//! - [`census`]: Merkle-folded monthly summaries and the census check that inclusion is not (review A13).
//! - [`retention`]: expiry under a retention authority, legal holds and reachability (review A15).
//! - [`semantic`]: semantic manifests that version meaning, not only bytes (review A11).
//! - [`error`]: errors and the crash-protocol boundaries faults are injected at.
//! - `lab` (feature `lab`): the seeded Analog journal for the 10⁶-entry replay.
//!
//! Not here yet: the FA worker outbox (a worker commit followed by a parent crash) waits for `fwaste-runtime`
//! (BD-017); the CLI and MCP projections of the ledger's refusals wait for the verbs (BD-030).
#![forbid(unsafe_code)]

pub mod bitemporal;
pub mod cas;
pub mod census;
pub mod digest;
pub mod error;
pub mod forecast_registry;
pub mod forecast_score;
pub mod identity;
pub mod journal;
#[cfg(feature = "lab")]
pub mod lab;
pub mod retention;
pub mod semantic;

pub use digest::Digest;
pub use error::{Fault, LedgerError, Stage, SyncEvent};
pub use identity::{EffectKey, EffectKind, ExpectedState, OccurrenceId, PayloadDigest, StateRoot};
pub use journal::{Intent, Receipt, Requester, Writer};
