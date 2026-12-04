//! `fwaste-ingest`: mirror store, WARC/gzip reader, release-level dataset rights, endpoint/semantic sentinels,
//! and explicit ADR-DATA-03 dialect rules for the FrankenWaste ingest closure (WP-04: BD-001..BD-006b).
//!
//! This crate lives inside the isolated `ingest/` Cargo workspace (`ADR-SUB-01/02`) so it owns `fsqlite =0.5.1`
//! without leaking a second `asupersync` version into the root workspace (`xtask check-stack-use`).

#![forbid(unsafe_code)]

pub mod compile;
pub mod dialects;
pub mod field;
pub mod gzip;
pub mod licence;
pub mod mirror;
pub mod refusals;
pub mod sentinel;
pub mod sources;
pub mod warc;
