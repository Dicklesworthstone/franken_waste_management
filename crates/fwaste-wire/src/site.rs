//! Federal site handoff from tools/decision_checks/site_index.py (BD-040, BD-043), and the state evidence beside
//! it from state_cards.py. Source namespaces stay separate. The reader resolves links before filtering.
use crate::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub format: String,
    pub scope: String,
    pub tier: String,
    #[serde(rename = "use")]
    pub permitted_use: String,
    pub hh_at: String,
    pub lmop_at: String,
    pub hh_sha256: String,
    pub lmop_sha256: String,
    pub workbook_sha256: String,
    pub hh: BTreeMap<String, Reporter>,
    pub lmop: BTreeMap<String, Listing>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub lat_e6: i32,
    pub lon_e6: i32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub name: String,
    pub state: String,
    pub county: String,
    pub location: Option<Point>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Citation {
    pub url: String,
    pub sha256: String,
    pub captured_at: String,
    pub row: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reporter {
    pub place: Place,
    pub frs_id: Option<String>,
    pub open_2023: bool,
    pub reported_parent: Option<String>,
    pub dimension: Citation,
    pub capacity_source: Citation,
    pub capacity_t: Decimal,
    pub annual_t: Option<Decimal>,
    pub cumulative_t: Option<Decimal>,
    pub balance: String,
    pub missing_years: Vec<u16>,
    pub repeated_rows: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub place: Place,
    pub alias: Option<String>,
    pub ghgrp_id: Option<String>,
    pub reported_owner: Option<String>,
    pub reported_operator: Option<String>,
    pub status: String,
    pub workbook_row: u32,
}

/// State evidence for the federal reporters of the states it covers. Its rights differ from the index's, so it is
/// a separate file with its own pin.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cards {
    pub format: String,
    pub scope: String,
    pub tier: String,
    #[serde(rename = "use")]
    pub permitted_use: String,
    /// The federal release these sites were joined to and whose disposal totals the cards carry.
    pub hh_sha256: String,
    pub states: Vec<String>,
    /// Short tons per cubic yard of reported airspace (OPEN-TWIN-1's default range).
    pub auf_st_per_cy: [Decimal; 2],
    pub sources: BTreeMap<String, StateSource>,
    /// Every covered reporter, matched or not, with its cards in the order they became known.
    pub sites: BTreeMap<String, Vec<Card>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateSource {
    pub source: String,
    pub url: String,
    pub sha256: String,
    pub digest_of: String,
    pub captured_at: String,
    pub attribution: String,
}

/// What was on record for one site from `known_from` until the next card.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub known_from: String,
    pub grade: Option<String>,
    /// Why the state figure cannot stand beside the federal one. Empty when it can.
    pub excluded_for: Vec<String>,
    pub disposed: Option<Disposed>,
    pub records: Vec<StateRecord>,
    pub roles: Vec<StateRole>,
}

/// Federal cumulative disposal carried to the state's measurement date, in metric tons. The bounds enclose the
/// exact rational. `extrapolated_t` is the part after the last reported year, at that year's rate.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disposed {
    pub on: String,
    pub lo_t: Decimal,
    pub hi_t: Decimal,
    pub extrapolated_t: Decimal,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateRecord {
    pub source: String,
    pub record: String,
    pub row: u32,
    pub amount: Option<Decimal>,
    pub unit: Option<String>,
    pub measured_on: Option<String>,
    pub limit: Option<Decimal>,
    pub excluded_for: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateRole {
    pub source: String,
    pub role: String,
    pub name: String,
    pub started_on: Option<String>,
    pub row: u32,
}
