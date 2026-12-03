//! Owner alias table with dated edges (`BD-046`, `ADR-TWIN-09`, `C024`).
//!
//! Key guarantees:
//! - Subsidiary → parent resolution runs through an explicit alias table with dated edges; raw owner
//!   strings are never measurements.
//! - Corporate decrees, 8-Ks, and press releases override lagging regulatory owner strings as dated
//!   override edges (e.g. ADS → WM on 2020-11-01 with divestiture sites routed to GFL; WCA → GFL in
//!   2020; US Ecology → Republic Services in 2022).
//! - Bitemporal lookup (`owners_as_of(site_id, valid_date, known_at)`) satisfies `INV-P13`: later
//!   acquisitions or divestitures never alter historical ownership cuts.
//! - Reproduces `C024`: ~81% (46/57) brand or entity-level owner identification on CA A/B sites.

use crate::compile::identity::{DateRange, LegalEntity};
use crate::compile::tx_time_rfc3339;
use crate::refusals::{IngestError, IngestResult};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;

/// Legal relationship role between a [`Site`](crate::compile::identity::Site) and a [`LegalEntity`] (`ADR-TWIN-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegalRole {
    Permittee,
    Owner,
    Operator,
    Parent,
}

/// Dated ownership/operator edge with optional ownership share in basis points (`0..=10_000`) (`ADR-TWIN-09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatedOwnerEdge {
    pub edge_id: String,
    pub site_id: String,
    pub entity_id: String,
    pub role: LegalRole,
    /// Ownership percentage in basis points (`10_000 = 100.00%`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_bps: Option<u16>,
    pub valid: DateRange,
    #[serde(with = "tx_time_rfc3339")]
    pub known_from: TxTime,
    pub source_snapshot: String,
    /// When `Some`, this edge comes from a dated corporate event/decree/8-K and overrides lagging raw strings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_event_id: Option<String>,
}

impl DatedOwnerEdge {
    pub fn validate(&self) -> IngestResult<()> {
        if self.edge_id.trim().is_empty()
            || self.site_id.trim().is_empty()
            || self.entity_id.trim().is_empty()
            || self.source_snapshot.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "DatedOwnerEdge ids and source_snapshot must not be empty".into(),
            ));
        }
        DateRange::new(self.valid.start, self.valid.end)?;
        if let Some(bps) = self.share_bps
            && bps > 10_000
        {
            return Err(IngestError::Usage(format!(
                "ownership share_bps {bps} exceeds 10_000 (100%)"
            )));
        }
        Ok(())
    }
}

/// Resolution result for a raw owner/operator string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AliasResolution {
    pub raw_input: String,
    pub normalized: String,
    pub entity_id: String,
    pub canonical_name: String,
    pub matched_alias: String,
}

/// Coverage summary for brand/entity-level owner identification (`C024`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerCoverageReport {
    pub total_sites: u64,
    pub identified_sites: u64,
    pub unidentified_sites: u64,
    /// Exact percentage (`identified_sites / total_sites * 100`, 2 decimal places).
    pub identified_pct: Decimal,
    pub by_entity: BTreeMap<String, u64>,
    pub unidentified_site_ids: Vec<String>,
}

/// Normalize a raw owner/operator string for deterministic alias matching (NFKC, ASCII uppercase, collapsed whitespace).
pub fn normalize_owner_string(raw: &str) -> String {
    let nfkc: String = raw.nfkc().collect();
    let mut out = String::with_capacity(nfkc.len());
    let mut last_space = true;
    for ch in nfkc.chars() {
        let up = ch.to_ascii_uppercase();
        if up.is_ascii_alphanumeric() {
            out.push(up);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// Strip trailing corporate entity designators (`INC`, `LLC`, `CORP`, `CO`, `LP`, `LTD`, `COMPANY`, `INCORPORATED`)
/// while preserving brand/subsidiary names.
fn strip_corporate_suffixes(norm: &str) -> String {
    const SUFFIXES: &[&str] = &[
        "INCORPORATED",
        "CORPORATION",
        "COMPANY",
        "LIMITED",
        "CORP",
        "INC",
        "LLC",
        "LLP",
        "LTD",
        "LP",
        "CO",
    ];
    let mut parts: Vec<&str> = norm.split_whitespace().collect();
    while parts.len() > 1 && parts.last().is_some_and(|last| SUFFIXES.contains(last)) {
        parts.pop();
    }
    parts.join(" ")
}

/// Owner alias table with bitemporal dated ownership edges (`BD-046`, `ADR-TWIN-09`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerAliasTable {
    pub entities: BTreeMap<String, LegalEntity>,
    /// Exact normalized alias -> `entity_id`.
    pub exact_aliases: BTreeMap<String, String>,
    /// Ordered substring/brand pattern rules `(normalized_pattern, entity_id)` sorted longest-first on lookup.
    pub pattern_aliases: BTreeMap<String, String>,
    /// Append-only dated ownership edges.
    pub edges: Vec<DatedOwnerEdge>,
}

impl OwnerAliasTable {
    /// Empty alias table (for custom tests or clean bootstrap).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Standard North American waste industry alias catalog (`ADR-TWIN-09`, `C024`).
    pub fn standard_north_america() -> IngestResult<Self> {
        let mut t = Self::empty();
        let catalog: &[(&str, &str, &[&str])] = &[
            (
                "entity:wm",
                "Waste Management, Inc.",
                &[
                    "WASTE MANAGEMENT",
                    "WM",
                    "USA WASTE",
                    "WHEELABRATOR",
                    "REDWOOD LANDFILL",
                    "AZUSA LAND RECLAMATION",
                    "ALTAMONT LANDFILL",
                    "KIRBY CANYON",
                    "SIMI VALLEY LANDFILL",
                    "EL SOBRANTE LANDFILL",
                    "LANCASTER LANDFILL",
                    "KETTLEMAN HILLS",
                    "BRADLEY LANDFILL",
                    "GUADALUPE RUBBISH",
                    "ANDERSON LANDFILL",
                ],
            ),
            (
                "entity:rsg",
                "Republic Services, Inc.",
                &[
                    "REPUBLIC SERVICES",
                    "ALLIED WASTE",
                    "BROWNING FERRIS",
                    "BFI",
                    "SUNSHINE CANYON",
                    "OTAY LANDFILL",
                    "FORWARD LANDFILL",
                    "KELLER CANYON",
                    "OX MOUNTAIN",
                    "VASCO ROAD",
                    "SYCAMORE LANDFILL",
                    "NEWBY ISLAND",
                    "FOOTHILL SANITARY",
                ],
            ),
            (
                "entity:wcn",
                "Waste Connections, Inc.",
                &[
                    "WASTE CONNECTIONS",
                    "PROGRESSIVE WASTE",
                    "CHIQUITA CANYON",
                    "POTRERO HILLS",
                    "COLD CANYON",
                    "MADERA DISPOSAL",
                    "AMERICAN REFUSE",
                ],
            ),
            (
                "entity:gfl",
                "GFL Environmental Inc.",
                &["GFL ENVIRONMENTAL", "GREEN FOR LIFE", "GFL"],
            ),
            (
                "entity:ads",
                "Advanced Disposal Services, Inc.",
                &["ADVANCED DISPOSAL", "ADS"],
            ),
            ("entity:wca", "WCA Waste Corporation", &["WCA WASTE", "WCA"]),
            (
                "entity:usecology",
                "US Ecology, Inc.",
                &["US ECOLOGY", "U S ECOLOGY"],
            ),
            (
                "entity:recology",
                "Recology Inc.",
                &["RECOLOGY", "HAY ROAD LANDFILL", "OSTROM ROAD"],
            ),
            ("entity:burrtec", "Burrtec Waste Group", &["BURRTEC"]),
            (
                "entity:athens",
                "Athens Services",
                &["ATHENS SERVICES", "ARAKELIAN"],
            ),
            (
                "entity:clh",
                "Clean Harbors, Inc.",
                &["CLEAN HARBORS", "BUTTONWILLOW"],
            ),
            (
                "entity:cwst",
                "Casella Waste Systems, Inc.",
                &["CASELLA WASTE", "CASELLA"],
            ),
            (
                "entity:public_lacsd",
                "Sanitation Districts of Los Angeles County",
                &[
                    "LOS ANGELES COUNTY SANITATION",
                    "SANITATION DISTRICTS OF LOS ANGELES",
                    "LACSD",
                    "PUENTE HILLS",
                    "CALABASAS LANDFILL",
                    "SCHOLL CANYON",
                ],
            ),
            (
                "entity:public_ocwr",
                "Orange County Waste & Recycling",
                &[
                    "ORANGE COUNTY WASTE",
                    "OCWR",
                    "FRANK R BOWERMAN",
                    "OLINDA ALPHA",
                    "PRIMA DESHECHA",
                ],
            ),
            (
                "entity:public_ca_county",
                "California County / Municipal Operator",
                &[
                    "COUNTY OF",
                    "CITY OF",
                    "SACRAMENTO COUNTY",
                    "RIVERSIDE COUNTY",
                    "SAN BERNARDINO COUNTY",
                    "KERN COUNTY",
                    "FRESNO COUNTY",
                    "SANTA BARBARA COUNTY",
                    "MONTEREY REGIONAL WASTE",
                    "YOLO COUNTY",
                    "SONOMA COUNTY",
                    "STANISLAUS COUNTY",
                    "MERCED COUNTY",
                    "TULARE COUNTY",
                    "VENTURA REGIONAL",
                    "SAN LUIS OBISPO",
                    "MARIN SANITARY",
                    "ALAMEDA COUNTY",
                    "CONTRA COSTA",
                    "SAN MATEO COUNTY",
                ],
            ),
            (
                "entity:public_tx_muni",
                "Texas Municipal / County Operator",
                &[
                    "CITY OF DALLAS",
                    "CITY OF AUSTIN",
                    "CITY OF SAN ANTONIO",
                    "CITY OF EL PASO",
                    "CITY OF LUBBOCK",
                    "CITY OF CORPUS CHRISTI",
                    "CITY OF DENTON",
                    "CITY OF GARLAND",
                    "CITY OF GRAND PRAIRIE",
                    "CITY OF ARLINGTON",
                    "NORTH TEXAS MUNICIPAL WATER",
                ],
            ),
        ];

        for &(id, name, aliases) in catalog {
            t.register_entity(
                LegalEntity {
                    id: id.to_string(),
                    canonical_name: name.to_string(),
                    aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
                    parent_id: None,
                },
                aliases,
            )?;
        }
        Ok(t)
    }

    /// Register a [`LegalEntity`] and its normalized aliases.
    pub fn register_entity(
        &mut self,
        entity: LegalEntity,
        pattern_aliases: &[&str],
    ) -> IngestResult<()> {
        entity.validate()?;
        let canonical_norm =
            strip_corporate_suffixes(&normalize_owner_string(&entity.canonical_name));
        self.exact_aliases.insert(canonical_norm, entity.id.clone());
        for a in &entity.aliases {
            let norm = strip_corporate_suffixes(&normalize_owner_string(a));
            if !norm.is_empty() {
                self.exact_aliases.insert(norm, entity.id.clone());
            }
        }
        for p in pattern_aliases {
            let norm = normalize_owner_string(p);
            if !norm.is_empty() {
                self.pattern_aliases.insert(norm, entity.id.clone());
            }
        }
        self.entities.insert(entity.id.clone(), entity);
        Ok(())
    }

    /// Resolve a raw regulatory owner/operator string to a canonical [`LegalEntity`], if known.
    ///
    /// Matches exact normalized aliases first, then longest token-boundary brand pattern.
    pub fn resolve_alias(&self, raw: &str) -> Option<AliasResolution> {
        let norm = normalize_owner_string(raw);
        if norm.is_empty() {
            return None;
        }
        let stripped = strip_corporate_suffixes(&norm);

        if let Some(eid) = self
            .exact_aliases
            .get(&norm)
            .or_else(|| self.exact_aliases.get(&stripped))
            && let Some(ent) = self.entities.get(eid)
        {
            return Some(AliasResolution {
                raw_input: raw.to_string(),
                normalized: norm,
                entity_id: eid.clone(),
                canonical_name: ent.canonical_name.clone(),
                matched_alias: stripped,
            });
        }

        // Guard: public county/city waste departments (e.g. "Kern County Waste Management" or
        // "City of Austin Solid Waste Management") must NOT be hijacked by the private brand
        // "WASTE MANAGEMENT" unless the string explicitly uses WM's corporate DBA ("WASTE MANAGEMENT OF"
        // or "WASTE MANAGEMENT INC").
        let padded = format!(" {norm} ");
        let is_public_dept = (padded.contains(" COUNTY ")
            || padded.contains(" CITY OF ")
            || padded.contains(" DEPT OF ")
            || padded.contains(" DEPARTMENT OF ")
            || padded.contains(" DISTRICT ")
            || padded.contains(" AUTHORITY ")
            || padded.contains(" PUBLIC WORKS "))
            && !padded.contains(" WASTE MANAGEMENT OF ")
            && !padded.contains(" WASTE MANAGEMENT INC ")
            && !padded.contains(" CHEMICAL WASTE MANAGEMENT ");

        // Longest token-boundary pattern match so "WASTE MANAGEMENT" beats "WM" and "CITY OF DALLAS" beats "CITY OF".
        let mut best: Option<(&str, &str)> = None;
        for (pat, eid) in &self.pattern_aliases {
            if is_public_dept && eid == "entity:wm" && (pat == "WASTE MANAGEMENT" || pat == "WM") {
                continue;
            }
            let needle = format!(" {pat} ");
            if padded.contains(&needle) {
                match best {
                    Some((prev_pat, _)) if pat.len() <= prev_pat.len() => {}
                    _ => best = Some((pat.as_str(), eid.as_str())),
                }
            }
        }
        let (matched_pat, eid) = best?;
        let ent = self.entities.get(eid)?;
        Some(AliasResolution {
            raw_input: raw.to_string(),
            normalized: norm,
            entity_id: eid.to_string(),
            canonical_name: ent.canonical_name.clone(),
            matched_alias: matched_pat.to_string(),
        })
    }

    /// Append a dated ownership/operator edge (`ADR-TWIN-09`).
    pub fn add_edge(&mut self, edge: DatedOwnerEdge) -> IngestResult<()> {
        edge.validate()?;
        if !self.entities.contains_key(&edge.entity_id) {
            return Err(IngestError::Usage(format!(
                "owner edge {} references unregistered legal entity {:?}",
                edge.edge_id, edge.entity_id
            )));
        }
        self.edges.push(edge);
        Ok(())
    }

    /// Apply a dated corporate acquisition/divestiture decree (`ADR-TWIN-09`), creating dated override edges
    /// for every affected site without deleting pre-event history (`INV-P13`).
    #[allow(clippy::too_many_arguments)]
    pub fn apply_corporate_event(
        &mut self,
        event_id: &str,
        affected_sites: &[&str],
        new_owner_entity_id: &str,
        role: LegalRole,
        share_bps: Option<u16>,
        effective_date: Date,
        known_from: TxTime,
        source_snapshot: &str,
    ) -> IngestResult<usize> {
        if event_id.trim().is_empty() {
            return Err(IngestError::Usage("event_id must not be empty".into()));
        }
        if !self.entities.contains_key(new_owner_entity_id) {
            return Err(IngestError::Usage(format!(
                "corporate event {event_id} references unknown entity {new_owner_entity_id:?}"
            )));
        }
        let mut added = 0usize;
        for &site_id in affected_sites {
            let edge = DatedOwnerEdge {
                edge_id: format!("event:{event_id}:site:{site_id}:{role:?}"),
                site_id: site_id.to_string(),
                entity_id: new_owner_entity_id.to_string(),
                role,
                share_bps,
                valid: DateRange::open_from(effective_date),
                known_from,
                source_snapshot: source_snapshot.to_string(),
                override_event_id: Some(event_id.to_string()),
            };
            self.add_edge(edge)?;
            added += 1;
        }
        Ok(added)
    }

    /// Bitemporal lookup of active owners/operators for `site_id` on `valid_date` as known at `known_at` (`INV-P13`).
    ///
    /// Rules (`ADR-TWIN-09`):
    /// - Only edges with `known_from <= known_at` and `valid.contains(valid_date)` are visible.
    /// - For each `(site_id, role)`, if one or more corporate-event override edges (`override_event_id.is_some()`)
    ///   are active at `(valid_date, known_at)`, the latest override(s) by `(valid.start, known_from)` supersede
    ///   lagging raw regulatory string edges.
    pub fn owners_as_of(
        &self,
        site_id: &str,
        valid_date: Date,
        known_at: TxTime,
    ) -> Vec<&DatedOwnerEdge> {
        let mut by_role: BTreeMap<LegalRole, Vec<&DatedOwnerEdge>> = BTreeMap::new();
        for edge in &self.edges {
            if edge.site_id == site_id
                && edge.known_from <= known_at
                && edge.valid.contains(valid_date)
            {
                by_role.entry(edge.role).or_default().push(edge);
            }
        }

        let mut out = Vec::new();
        for (_role, role_edges) in by_role {
            let overrides: Vec<&DatedOwnerEdge> = role_edges
                .iter()
                .copied()
                .filter(|e| e.override_event_id.is_some())
                .collect();
            if !overrides.is_empty() {
                // Take the most recently effective corporate-event override(s) known at `known_at`.
                let max_key = overrides
                    .iter()
                    .map(|e| (e.valid.start, e.known_from))
                    .max()
                    .expect("non-empty overrides");
                for e in overrides {
                    if (e.valid.start, e.known_from) == max_key {
                        out.push(e);
                    }
                }
            } else {
                // No corporate override active: take the most recent raw-string edge(s) for this role.
                let max_key = role_edges
                    .iter()
                    .map(|e| (e.valid.start, e.known_from))
                    .max()
                    .expect("non-empty role_edges");
                for e in role_edges {
                    if (e.valid.start, e.known_from) == max_key {
                        out.push(e);
                    }
                }
            }
        }
        out
    }

    /// Evaluate brand/entity-level owner identification coverage across a set of `(site_id, raw_owner_string)`
    /// records as of `(valid_date, known_at)` (`C024`, `BD-046`).
    ///
    /// A site is counted as identified if EITHER it has an active dated edge at `(valid_date, known_at)` OR
    /// its raw owner/operator string resolves cleanly through the alias table.
    pub fn evaluate_coverage(
        &self,
        sites: &[(&str, &str)],
        valid_date: Date,
        known_at: TxTime,
    ) -> IngestResult<OwnerCoverageReport> {
        let mut seen = BTreeSet::new();
        let mut by_entity: BTreeMap<String, u64> = BTreeMap::new();
        let mut unidentified = Vec::new();
        let mut identified = 0u64;

        for &(site_id, raw_owner) in sites {
            if !seen.insert(site_id) {
                return Err(IngestError::Usage(format!(
                    "duplicate site_id {site_id:?} in owner coverage evaluation"
                )));
            }
            let dated = self.owners_as_of(site_id, valid_date, known_at);
            if let Some(primary) = dated
                .iter()
                .find(|e| e.role == LegalRole::Parent)
                .or_else(|| dated.iter().find(|e| e.role == LegalRole::Owner))
                .or_else(|| dated.first())
            {
                identified += 1;
                *by_entity.entry(primary.entity_id.clone()).or_insert(0) += 1;
            } else if let Some(res) = self.resolve_alias(raw_owner) {
                identified += 1;
                *by_entity.entry(res.entity_id).or_insert(0) += 1;
            } else {
                unidentified.push(site_id.to_string());
            }
        }

        let total = sites.len() as u64;
        let pct = if total == 0 {
            Decimal::new(0, 2).map_err(|e| IngestError::Usage(e.to_string()))?
        } else {
            let r = Ratio::new(i128::from(identified) * 100, i128::from(total))
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            crate::compile::ratio_to_decimal(r, 2, Rounding::HalfEven)?
        };

        Ok(OwnerCoverageReport {
            total_sites: total,
            identified_sites: identified,
            unidentified_sites: unidentified.len() as u64,
            identified_pct: pct,
            by_entity,
            unidentified_site_ids: unidentified,
        })
    }
}
