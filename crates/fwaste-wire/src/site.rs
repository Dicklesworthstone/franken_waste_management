//! Federal site handoff from tools/decision_checks/site_index.py (BD-040, BD-043).
//! Source namespaces stay separate. The reader resolves links before filtering.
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
