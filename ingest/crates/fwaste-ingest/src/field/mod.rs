//! Read-only operator field connectors, quarantine/tenant compartments, static read-only lint,
//! and operator-data feasibility `JoinReport` / `DecisionDataContract` (`BD-135`, `BD-136`,
//! `GATE-FIELD-01`, `GATE-FIELD-02`, `ADR-FIELD-01..05`, `INV-FIELD-1`, `INV-FIELD-2`, `INV-FIELD-4`).
//!
//! **Construction invariant (`INV-FIELD-1`, `INV-P3`):** Every module inside `fwaste-ingest::field`
//! is strictly read-only — zero filesystem write handles, zero subprocess spawns, zero outbound
//! network sockets, and zero write HTTP verbs exist anywhere in this module tree.

pub mod connector;
pub mod join_report;
