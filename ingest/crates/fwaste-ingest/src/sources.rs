//! Core snapshot, fetch-status, licence-tier and staleness types (ADR-DATA-01, ADR-TWIN-10, ADR-TWIN-12; BD-001).
//!
//! Every snapshot carries its URL, retrieval time, HTTP status, HTTP headers, raw payload SHA-256, CAS digest,
//! licence tier summary, release-level rights reference, parser version, `valid_from`, `known_from` and typed
//! [`FetchStatus`]. Every read names its `as_known_at` cut (`INV-TWIN-6`), and a non-`Admitted` fetch status never
//! reads as absence or zero (`INV-TWIN-8`: `FWASTE-REF-256` or `FWASTE-REF-254` / `FWASTE-REF-257`).

use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::time::{Date, TxTime};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Typed outcome of a fetch or mirror import (ADR-DATA-04, ADR-TWIN-10; review A18).
///
/// Only `ParserIncompatible` and `SemanticChange` quarantine the snapshot; a transport or truncation failure
/// (`FetchFailed`, `IncompleteExport`) never reads as absence (`FWASTE-REF-256`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FetchStatus {
    /// Transport, DNS, TLS, timeout, or HTTP 5xx/4xx failure. Never reads as absence.
    FetchFailed,
    /// Truncated stream, row-cap truncation (e.g. IN 60,000 rows), or repeated/missing pagination page.
    IncompleteExport,
    /// Schema shift, shifted headers without an applicable dialect, or unparseable syntax. Quarantined.
    ParserIncompatible,
    /// Versioned semantic sentinel failed (unit relabel, key duplication, control total breach). Quarantined.
    SemanticChange,
    /// Valid raw export whose values genuinely contradict another source or earlier release (e.g. expansion or
    /// authentic negative remaining capacity). Not quarantined; surfaced as a twin contradiction.
    ValidButContradictory,
    /// Passed transport, schema and semantic sentinels.
    Admitted,
}

impl FetchStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            FetchStatus::FetchFailed => "fetch_failed",
            FetchStatus::IncompleteExport => "incomplete_export",
            FetchStatus::ParserIncompatible => "parser_incompatible",
            FetchStatus::SemanticChange => "semantic_change",
            FetchStatus::ValidButContradictory => "valid_but_contradictory",
            FetchStatus::Admitted => "admitted",
        }
    }

    pub fn parse(s: &str) -> IngestResult<Self> {
        match s {
            "fetch_failed" | "FetchFailed" => Ok(FetchStatus::FetchFailed),
            "incomplete_export" | "IncompleteExport" => Ok(FetchStatus::IncompleteExport),
            "parser_incompatible" | "ParserIncompatible" => Ok(FetchStatus::ParserIncompatible),
            "semantic_change" | "SemanticChange" => Ok(FetchStatus::SemanticChange),
            "valid_but_contradictory" | "ValidButContradictory" => {
                Ok(FetchStatus::ValidButContradictory)
            }
            "admitted" | "Admitted" => Ok(FetchStatus::Admitted),
            other => Err(IngestError::Usage(format!(
                "unknown fetch status {other:?}; expected one of admitted, valid_but_contradictory, \
                 fetch_failed, incomplete_export, parser_incompatible, semantic_change"
            ))),
        }
    }

    /// Transport failures take precedence over any caller-supplied parser result.
    /// A non-HTTP input has no response code, so keep its explicit classification.
    pub(crate) fn for_response(self, http_status: Option<u16>) -> Self {
        match http_status {
            None | Some(200..=299) => self,
            Some(_) => Self::FetchFailed,
        }
    }

    /// Whether downstream twin consumers may read payload data from this snapshot without refusal.
    ///
    /// Both `Admitted` and `ValidButContradictory` hold valid source evidence (contradictions are preserved for
    /// `QuantitySet`s, never quarantined as parser drift; ADR-TWIN-10).
    pub fn is_readable(self) -> bool {
        matches!(
            self,
            FetchStatus::Admitted | FetchStatus::ValidButContradictory
        )
    }

    /// Whether this status quarantines the snapshot (ADR-DATA-04).
    pub fn is_quarantined(self) -> bool {
        matches!(
            self,
            FetchStatus::ParserIncompatible | FetchStatus::SemanticChange
        )
    }

    /// Whether reading this snapshot as absence/zero violates INV-TWIN-8.
    pub fn refusal_on_read(self, source_id: &str) -> Option<IngestRefusal> {
        match self {
            FetchStatus::Admitted | FetchStatus::ValidButContradictory => None,
            FetchStatus::FetchFailed | FetchStatus::IncompleteExport => Some(
                IngestRefusal::new(
                    codes::REF_FETCH_NOT_ABSENCE,
                    format!(
                        "source {source_id:?} latest snapshot has status {:?}; a transport or truncation \
                         failure never reads as absence or zero (INV-TWIN-8)",
                        self.as_str()
                    ),
                )
                .with_arg("<src>", source_id),
            ),
            FetchStatus::ParserIncompatible => Some(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "source {source_id:?} latest snapshot is quarantined (parser_incompatible); inspect \
                     quarantine before reading"
                ),
            )),
            FetchStatus::SemanticChange => Some(
                IngestRefusal::new(
                    codes::REF_SEMANTIC_DRIFT,
                    format!(
                        "source {source_id:?} latest snapshot is quarantined (semantic_change); inspect \
                         semantic sentinel findings before reading"
                    ),
                )
                .with_arg("<src>", source_id),
            ),
        }
    }
}

impl fmt::Display for FetchStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Display summary of a dataset's licensing class (ADR-TWIN-11).
///
/// Admission is decided by `DatasetRights` fields, never by tier alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LicenceTier {
    /// US federal works.
    T1,
    /// Open government and CC-BY.
    T2,
    /// Facts-only or isolated (most state sources, SEC filings, FOIA copies such as EIP RY2024).
    T3,
    /// Restricted or paid commercial data (never freely exported).
    T4,
}

impl LicenceTier {
    pub fn as_str(self) -> &'static str {
        match self {
            LicenceTier::T1 => "T1",
            LicenceTier::T2 => "T2",
            LicenceTier::T3 => "T3",
            LicenceTier::T4 => "T4",
        }
    }

    pub fn parse(s: &str) -> IngestResult<Self> {
        match s.trim() {
            "T1" | "t1" => Ok(LicenceTier::T1),
            "T2" | "t2" => Ok(LicenceTier::T2),
            "T3" | "t3" => Ok(LicenceTier::T3),
            "T4" | "t4" => Ok(LicenceTier::T4),
            other => Err(IngestError::Usage(format!(
                "unknown licence tier {other:?}; expected T1, T2, T3 or T4"
            ))),
        }
    }
}

impl fmt::Display for LicenceTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One immutable mirrored snapshot record (ADR-DATA-01, ADR-TWIN-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceSnapshot {
    /// Stable content-derived snapshot identifier (`snap:<first 24 hex of canonical metadata>`).
    pub id: String,
    /// Registered source family identifier (e.g. `epa.ghgrp_hh_tt`, `ca.swis`, `eip.ghgrp_ry2024`).
    pub source: String,
    /// Target URL fetched or captured in the WARC.
    pub url: String,
    /// RFC 3339 UTC timestamp when the bytes were retrieved from the origin.
    pub retrieval_time: String,
    /// HTTP status code, if retrieved over HTTP(S).
    pub http_status: Option<u16>,
    /// Normalized lowercase HTTP response headers (sorted map for canonical JSON).
    pub headers: BTreeMap<String, String>,
    /// Raw SHA-256 hex digest of the exact entity body bytes (`64` lowercase hex chars).
    pub payload_sha256: String,
    /// Domain-separated CAS digest (`sha256:<64 hex>`, `kind = "mirror_snapshot"`) inside the store's CAS.
    pub cas_digest: String,
    /// Exact byte length of the entity body.
    pub byte_len: u64,
    /// Display licence tier summary (`T1`..`T4`).
    pub tier: LicenceTier,
    /// Reference to the release-level `DatasetRights` record (ADR-TWIN-11).
    pub rights_ref: String,
    /// Parser/adapter version string that produced or validated this snapshot.
    pub parser_version: String,
    /// Business validity date (`YYYY-MM-DD`).
    pub valid_from: String,
    /// Transaction-time instant (`YYYY-MM-DDTHH:MM:SSZ`) when this snapshot became known in the mirror (`INV-P13`).
    pub known_from: String,
    /// Integer Unix seconds of `known_from`, stored for exact integer comparison in SQL and bitemporal cuts.
    pub known_from_secs: i64,
    /// Typed fetch / sentinel outcome (`INV-TWIN-8`).
    pub status: FetchStatus,
    /// Optional provenance note (e.g. WARC filename + record id for BD-000 imports).
    pub provenance: Option<String>,
    /// Whether this snapshot is a day-1 anchored baseline record that later runs must never overwrite (`BD-002`).
    pub baseline_immutable: bool,
}

impl SourceSnapshot {
    /// Apply the transport rule even to records written before direct puts
    /// checked the response code. Do not rewrite a historical id or its log.
    pub fn effective_status(&self) -> FetchStatus {
        self.status.for_response(self.http_status)
    }

    /// Validate all structural fields (URL, dates, digests, identifiers).
    pub fn validate(&self) -> IngestResult<()> {
        if self.source.trim().is_empty() {
            return Err(IngestError::Usage("source id must not be empty".into()));
        }
        if self.url.trim().is_empty() {
            return Err(IngestError::Usage("snapshot url must not be empty".into()));
        }
        if self.rights_ref.trim().is_empty() {
            return Err(IngestError::Usage("rights_ref must not be empty".into()));
        }
        if self.parser_version.trim().is_empty() {
            return Err(IngestError::Usage(
                "parser_version must not be empty".into(),
            ));
        }
        Date::parse(&self.valid_from).map_err(|e| {
            IngestError::Usage(format!("invalid valid_from {:?}: {e}", self.valid_from))
        })?;
        TxTime::parse(&self.retrieval_time).map_err(|e| {
            IngestError::Usage(format!(
                "invalid retrieval_time {:?}: {e}",
                self.retrieval_time
            ))
        })?;
        let tx = TxTime::parse(&self.known_from).map_err(|e| {
            IngestError::Usage(format!("invalid known_from {:?}: {e}", self.known_from))
        })?;
        if tx.unix_seconds() != self.known_from_secs {
            return Err(IngestError::Usage(format!(
                "known_from_secs {} disagrees with known_from {}",
                self.known_from_secs, self.known_from
            )));
        }
        if self.payload_sha256.len() != 64
            || !self
                .payload_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(IngestError::Usage(format!(
                "invalid payload_sha256 {:?}",
                self.payload_sha256
            )));
        }
        let cas_hex = self.cas_digest.strip_prefix("sha256:");
        if !cas_hex.is_some_and(|h| {
            h.len() == 64
                && h.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }) {
            return Err(IngestError::Usage(format!(
                "invalid cas_digest {:?}",
                self.cas_digest
            )));
        }
        Ok(())
    }

    /// Check whether this snapshot is past its staleness clock relative to `as_of` (ADR-TWIN-12; FWASTE-REF-231).
    pub fn check_staleness(&self, max_age_days: u32, as_of: Date) -> IngestResult<()> {
        let valid = Date::parse(&self.valid_from)
            .map_err(|e| IngestError::Usage(format!("invalid valid_from: {e}")))?;
        let age_days = as_of.days_since_epoch() - valid.days_since_epoch();
        if age_days > i64::from(max_age_days) {
            return Err(IngestRefusal::new(
                codes::REF_STALE_SOURCE,
                format!(
                    "source {:?} snapshot {} is {} days old (valid_from {}, as_of {}), past staleness clock {} days",
                    self.source, self.id, age_days, self.valid_from, as_of, max_age_days
                ),
            )
            .with_arg("<src>", &self.source)
            .into());
        }
        Ok(())
    }
}

/// Explicit bitemporal read cut (`INV-TWIN-6`: every twin read names its as-known-at cut).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KnownAtCut {
    pub tx: TxTime,
}

impl KnownAtCut {
    pub fn parse(rfc3339: &str) -> IngestResult<Self> {
        let tx = TxTime::parse(rfc3339).map_err(|e| {
            IngestError::Usage(format!(
                "--as-known-at must be YYYY-MM-DDTHH:MM:SSZ (INV-TWIN-6), got {rfc3339:?}: {e}"
            ))
        })?;
        Ok(Self { tx })
    }

    pub fn from_unix_seconds(secs: i64) -> Self {
        Self {
            tx: TxTime::from_unix_seconds(secs),
        }
    }

    pub fn unix_seconds(self) -> i64 {
        self.tx.unix_seconds()
    }

    pub fn to_rfc3339(self) -> String {
        self.tx
            .to_rfc3339()
            .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
    }
}

/// Retention/expiry record for a CAS payload in the mirror (GATE-DATA-05; review A15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayloadExpiry {
    pub cas_digest: String,
    pub authority: String,
    pub reason: String,
    pub expired_at: String,
    pub expired_at_secs: i64,
}

/// Quarantine task opened automatically whenever a fetch ends in a non-`Admitted` status (ADR-DATA-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuarantineTask {
    pub task_id: String,
    pub snapshot_id: String,
    pub source: String,
    pub status: FetchStatus,
    pub detail: String,
    pub opened_at: String,
    pub opened_at_secs: i64,
}
