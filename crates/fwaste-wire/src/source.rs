//! BD-037. Metadata exchanged between the isolated mirror and the agent CLI.
//! The operator retains the digest of catalog.json separately. It pins rights.json in turn.
//! Raw URLs, HTTP headers, provenance, contracts and response bodies never cross here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: &str = "fwaste-source-v1";
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

pub fn is_source_id(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// A grant names exactly one source and release. Other references on stored
/// snapshots (for example a capture manifest) establish provenance only.
pub fn rights_source(reference: &str) -> Option<&str> {
    let (source, release) = reference.strip_prefix("rights:")?.split_once('@')?;
    (is_source_id(source)
        && !release.is_empty()
        && !release
            .chars()
            .any(|c| c == '@' || c.is_whitespace() || c.is_control()))
    .then_some(source)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub format: String,
    pub as_known_at: String,
    pub rights_digest: String,
    /// Mirror insertion order breaks ties at the same publication second.
    pub snapshots: Vec<Snapshot>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub id: String,
    pub source: String,
    pub rights_ref: String,
    pub parser_version: String,
    pub valid_from: String,
    pub known_from: String,
    pub retrieval_time: String,
    pub status: Status,
    pub expired: bool,
    /// Only present for an unexpired, rehashed, readable payload.
    pub payload_sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Admitted,
    ValidButContradictory,
    FetchFailed,
    IncompleteExport,
    ParserIncompatible,
    SemanticChange,
}

impl Status {
    pub fn readable(self) -> bool {
        matches!(self, Self::Admitted | Self::ValidButContradictory)
    }
}

/// Keyed by the exact rights reference, never by tier alone.
pub type Rights = BTreeMap<String, Release>;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub source: String,
    pub release: String,
    pub theme: Option<String>,
    pub licence: String,
    pub tier: String,
    pub permitted_uses: Vec<String>,
    pub route: String,
    pub attributions: Vec<String>,
    pub share_alike_odbl: bool,
    pub open_geo_1_review_required: bool,
    pub t3_isolated_lane: bool,
}

pub const USES: [&str; 7] = [
    "internal_t1_lane",
    "internal_t3_isolated_lane",
    "commercial_internal",
    "redistribute_derived_database",
    "redistribute_produced_work",
    "external_export",
    "aggregate_external_export",
];
