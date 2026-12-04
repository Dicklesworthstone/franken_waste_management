//! Forecast tape: Top-100 twin life sets registered prospectively in `fwaste-ledger` with an
//! external timestamp anchor (`BD-045`, `GATE-TWIN-03` M1.5 registration arm, `ADR-TWIN-05`,
//! `ADR-FCST-01..03`, `INV-P4`).
//!
//! Key guarantees:
//! - Wires twin site life intervals directly into `fwaste_ledger::forecast_registry::register` and
//!   `fwaste_ledger::journal::Writer` (zero duplicate ledger implementation).
//! - **`GATE-TWIN-03` registration arm (`INV-P4`):** Every registered forecast AND the external
//!   [`AnchorRef`] timestamp MUST strictly precede the first TX or MI state release after M0;
//!   any registration or anchor timestamp on/after the release is refused with **`FWASTE-REF-206`** (exit 3).
//! - Produces a content-addressed [`ForecastTapeManifest`] verified offline against the journal via
//!   [`verify_forecast_tape_offline`] (detecting tampering with **`FWASTE-REF-530`** and late anchors
//!   with **`FWASTE-REF-206`**).

use crate::compile::cumulative::QuantityInterval;
use crate::compile::{ratio_to_decimal, tx_time_rfc3339};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, TxTime};
use fwaste_ledger::OccurrenceId;
use fwaste_ledger::forecast_registry::{
    AnchorRef, Distribution, ForecastRecord, Purpose, QuantilePoint, ScoringRule, VintageRule,
    known_at, register,
};
use fwaste_ledger::journal::Writer;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::path::Path;

/// Minimum number of registered life sets required by `GATE-TWIN-03` ("Top-100 sets").
pub const GATE_TWIN_03_TOP_N: usize = 100;

/// One candidate twin site life set entering the prospective forecast tape (`BD-045`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForecastTapeCandidate {
    pub site_id: String,
    pub state: String,
    /// Annual disposal rate in short tons (`st/yr`) used to rank the Top-100 sites deterministically.
    pub annual_tons_st: Decimal,
    /// Remaining life interval `[lo, hi]` in years (`INV-TWIN-1/2`).
    pub life_years: QuantityInterval,
    /// Target state release source (`"tx.tceq_as187"` or `"mi.egle_solid_waste"`).
    pub resolution_source: String,
}

impl ForecastTapeCandidate {
    pub fn validate(&self) -> IngestResult<()> {
        if self.site_id.trim().is_empty()
            || self.state.trim().is_empty()
            || self.resolution_source.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "ForecastTapeCandidate site_id, state, and resolution_source must not be empty"
                    .into(),
            ));
        }
        if self.life_years.unit.trim() != "yr" {
            return Err(IngestError::Usage(format!(
                "site {}: ForecastTapeCandidate life_years requires unit \"yr\", got {:?}",
                self.site_id, self.life_years.unit
            )));
        }
        let tons = Ratio::from_decimal(self.annual_tons_st)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if tons < Ratio::ZERO {
            return Err(IngestError::Usage(format!(
                "site {}: annual_tons_st must be non-negative",
                self.site_id
            )));
        }
        let _ = self.life_years.as_rational()?;
        Ok(())
    }
}

/// One registered forecast entry recorded in the [`ForecastTapeManifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredTapeEntry {
    pub rank: u64,
    pub site_id: String,
    pub state: String,
    /// Ledger `EffectKey` string (`<occurrence>/<payload_digest>`).
    pub forecast_key: String,
    pub journal_seq: u64,
    pub state_root: String,
    pub life_lo_yr: Decimal,
    pub life_mid_yr: Decimal,
    pub life_hi_yr: Decimal,
}

/// Content-addressed manifest of a prospectively registered twin forecast tape (`GATE-TWIN-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForecastTapeManifest {
    pub tape_id: String,
    pub first_release_date: Date,
    #[serde(with = "tx_time_rfc3339")]
    pub registered_at: TxTime,
    /// External independent timestamp anchor (`scheme`, `reference`, `at` Unix seconds).
    pub anchor: AnchorRef,
    pub model: String,
    pub baseline: String,
    pub registered_count: u64,
    pub ledger_head: String,
    pub entries: Vec<RegisteredTapeEntry>,
    /// Canonical SHA-256 digest over all tape metadata and entries (excluding `tape_digest` itself).
    pub tape_digest: String,
}

#[derive(Serialize)]
struct CanonicalTapeBody<'a> {
    tape_id: &'a str,
    first_release_date: Date,
    #[serde(with = "tx_time_rfc3339")]
    registered_at: TxTime,
    anchor: &'a AnchorRef,
    model: &'a str,
    baseline: &'a str,
    registered_count: u64,
    ledger_head: &'a str,
    entries: &'a [RegisteredTapeEntry],
}

fn compute_tape_digest(m: &ForecastTapeManifest) -> IngestResult<String> {
    let body = CanonicalTapeBody {
        tape_id: &m.tape_id,
        first_release_date: m.first_release_date,
        registered_at: m.registered_at,
        anchor: &m.anchor,
        model: &m.model,
        baseline: &m.baseline,
        registered_count: m.registered_count,
        ledger_head: &m.ledger_head,
        entries: &m.entries,
    };
    let bytes = to_canonical_bytes(&body)
        .map_err(|e| IngestError::Io(format!("canonical tape digest encode failed: {e}")))?;
    let mut h = Sha256::new();
    h.update(b"fwaste\0forecast-tape\0v1\0");
    h.update(&bytes);
    Ok(format!("sha256:{:x}", h.finalize()))
}

fn deterministic_occurrence_id(tape_id: &str, site_id: &str) -> OccurrenceId {
    let mut h = Sha256::new();
    h.update(b"fwaste\0twin-tape-occ\0v1\0");
    h.update(tape_id.as_bytes());
    h.update(b"\0");
    h.update(site_id.as_bytes());
    let digest = h.finalize();
    let mut buf = [0u8; 16];
    buf.copy_from_slice(&digest[..16]);
    OccurrenceId::from_bytes(buf)
}

/// Register the Top-100 twin life sets prospectively in `writer` with an external timestamp [`AnchorRef`]
/// (`GATE-TWIN-03` M1.5 registration arm, `BD-045`).
pub fn register_gate_twin_03_top_100(
    writer: &mut Writer,
    tape_id: &str,
    candidates: &[ForecastTapeCandidate],
    first_release_date: Date,
    registered_at: TxTime,
    anchor: AnchorRef,
) -> IngestResult<ForecastTapeManifest> {
    if candidates.len() < GATE_TWIN_03_TOP_N {
        return Err(IngestError::Usage(format!(
            "GATE-TWIN-03 requires at least {GATE_TWIN_03_TOP_N} twin life sets, got {}",
            candidates.len()
        )));
    }
    register_forecast_tape_n(
        writer,
        tape_id,
        candidates,
        GATE_TWIN_03_TOP_N,
        first_release_date,
        registered_at,
        anchor,
    )
}

/// Register the top `top_n` twin life sets prospectively into `fwaste-ledger` before `first_release_date`,
/// enforcing `INV-P4` and `GATE-TWIN-03`: BOTH `registered_at` AND `anchor.at` MUST strictly precede
/// `first_release_date` (UTC midnight), or registration refuses with **`FWASTE-REF-206`** (exit 3)!
pub fn register_forecast_tape_n(
    writer: &mut Writer,
    tape_id: &str,
    candidates: &[ForecastTapeCandidate],
    top_n: usize,
    first_release_date: Date,
    registered_at: TxTime,
    anchor: AnchorRef,
) -> IngestResult<ForecastTapeManifest> {
    if tape_id.trim().is_empty() {
        return Err(IngestError::Usage("tape_id must not be empty".into()));
    }
    if top_n == 0 || candidates.len() < top_n {
        return Err(IngestError::Usage(format!(
            "need at least {top_n} candidates (and top_n > 0), got {}",
            candidates.len()
        )));
    }
    if anchor.scheme.trim().is_empty() || anchor.reference.trim().is_empty() {
        return Err(IngestError::Usage(
            "external AnchorRef scheme and reference must not be empty".into(),
        ));
    }

    // GATE-TWIN-03 / INV-P4: external anchor timestamp AND registration timestamp MUST strictly precede
    // the first TX or MI release after M0!
    let release_utc_secs = first_release_date.days_since_epoch() * 86_400;
    if registered_at.unix_seconds() >= release_utc_secs {
        return Err(IngestRefusal::new(
            codes::REF_PROSPECTIVE_TOO_LATE,
            format!(
                "tape {tape_id}: registration time {} is on/after first release {first_release_date} (GATE-TWIN-03 / INV-P4)",
                registered_at.unix_seconds()
            ),
        )
        .with_evidence(format!(
            "registered_at={}, first_release_utc={release_utc_secs}",
            registered_at.unix_seconds()
        ))
        .into());
    }
    if anchor.at >= release_utc_secs {
        return Err(IngestRefusal::new(
            codes::REF_PROSPECTIVE_TOO_LATE,
            format!(
                "tape {tape_id}: external anchor timestamp {} ({}:{}) is on/after first release {first_release_date} (GATE-TWIN-03)",
                anchor.at, anchor.scheme, anchor.reference
            ),
        )
        .with_evidence(format!(
            "anchor_at={}, first_release_utc={release_utc_secs}",
            anchor.at
        ))
        .into());
    }
    if anchor.at < registered_at.unix_seconds() {
        return Err(IngestError::Usage(format!(
            "external anchor timestamp {} cannot precede registration time {}",
            anchor.at,
            registered_at.unix_seconds()
        )));
    }

    // Validate & deduplicate site IDs, then deterministically select Top-N by annual_tons_st desc, site_id asc.
    let mut seen_sites = BTreeSet::new();
    let mut ranked: Vec<(Ratio, &ForecastTapeCandidate)> = Vec::with_capacity(candidates.len());
    for c in candidates {
        c.validate()?;
        if !seen_sites.insert(c.site_id.as_str()) {
            return Err(IngestError::Usage(format!(
                "duplicate site_id {:?} in forecast tape candidates",
                c.site_id
            )));
        }
        let tons =
            Ratio::from_decimal(c.annual_tons_st).map_err(|e| IngestError::Usage(e.to_string()))?;
        ranked.push((tons, c));
    }
    ranked.sort_by(|(ta, a), (tb, b)| tb.cmp(ta).then_with(|| a.site_id.cmp(&b.site_id)));
    ranked.truncate(top_n);

    let horizon_end = first_release_date
        .first_of_month_plus(1)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    let publication_by = horizon_end
        .first_of_month_plus(1)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    let model = "fwaste-twin-m1_5-quantity-set".to_string();
    let baseline = "ghgrp-c-minus-w-baseline".to_string();
    let cut_root = writer.head().0.to_string();

    let mut entries = Vec::with_capacity(top_n);
    for (idx, (_, cand)) in ranked.into_iter().enumerate() {
        let iv = cand.life_years.as_rational()?;
        let mid_r = iv.midpoint()?;
        let mid_dec = ratio_to_decimal(mid_r, 4, Rounding::HalfEven)?;

        let rec = ForecastRecord {
            estimand: "remaining_life_years".into(),
            subject: cand.site_id.clone(),
            horizon_start: first_release_date,
            horizon_end,
            cut: cut_root.clone(),
            dist: Distribution::Quantiles {
                points: vec![
                    QuantilePoint {
                        level: Decimal::parse("0.1").expect("0.1"),
                        value: cand.life_years.lo,
                    },
                    QuantilePoint {
                        level: Decimal::parse("0.5").expect("0.5"),
                        value: mid_dec,
                    },
                    QuantilePoint {
                        level: Decimal::parse("0.9").expect("0.9"),
                        value: cand.life_years.hi,
                    },
                ],
            },
            rule: ScoringRule::Crps,
            resolution_source: cand.resolution_source.clone(),
            publication_by,
            target_vintage: VintageRule::FirstRelease,
            model: model.clone(),
            baseline: baseline.clone(),
            purpose: Purpose::Prospective,
        };
        let occ = deterministic_occurrence_id(tape_id, &cand.site_id);
        let reg = register(writer, occ, World::Sim, &rec, registered_at)
            .map_err(IngestError::from_ledger)?;

        entries.push(RegisteredTapeEntry {
            rank: (idx + 1) as u64,
            site_id: cand.site_id.clone(),
            state: cand.state.clone(),
            forecast_key: reg.forecast.to_string(),
            journal_seq: reg.witness.seq,
            state_root: reg.witness.root.0.to_string(),
            life_lo_yr: cand.life_years.lo,
            life_mid_yr: mid_dec,
            life_hi_yr: cand.life_years.hi,
        });
    }

    let mut manifest = ForecastTapeManifest {
        tape_id: tape_id.to_string(),
        first_release_date,
        registered_at,
        anchor,
        model,
        baseline,
        registered_count: entries.len() as u64,
        ledger_head: writer.head().0.to_string(),
        entries,
        tape_digest: String::new(),
    };
    manifest.tape_digest = compute_tape_digest(&manifest)?;
    Ok(manifest)
}

/// Offline verification of a registered [`ForecastTapeManifest`] against the append-only ledger journal
/// (`GATE-TWIN-03`, `ADR-VER-05`):
/// - Recomputes `tape_digest` (`FWASTE-REF-530` on mismatch);
/// - Verifies `anchor.at < first_release_date` and `registered_at < first_release_date` (`FWASTE-REF-206`);
/// - Reads the journal as known at `anchor.at` (`known_at`) and confirms EVERY registered `forecast_key`
///   exists in the journal with matching sequence number and `StateRoot` prior to the release!
pub fn verify_forecast_tape_offline(
    ledger_dir: &Path,
    manifest: &ForecastTapeManifest,
    expected_min_sets: usize,
) -> IngestResult<()> {
    let expected_digest = compute_tape_digest(manifest)?;
    if manifest.tape_digest != expected_digest {
        return Err(IngestRefusal::new(
            codes::REF_CAS_MISMATCH,
            format!(
                "forecast tape {} digest mismatch (stored {}, recomputed {expected_digest})",
                manifest.tape_id, manifest.tape_digest
            ),
        )
        .into());
    }
    if manifest.entries.len() != manifest.registered_count as usize {
        return Err(IngestRefusal::new(
            codes::REF_CAS_MISMATCH,
            format!(
                "forecast tape {} entry count {} != registered_count {}",
                manifest.tape_id,
                manifest.entries.len(),
                manifest.registered_count
            ),
        )
        .into());
    }
    if manifest.entries.len() < expected_min_sets {
        return Err(IngestError::Usage(format!(
            "forecast tape {} has {} entries, fewer than required {expected_min_sets}",
            manifest.tape_id,
            manifest.entries.len()
        )));
    }
    let release_utc_secs = manifest.first_release_date.days_since_epoch() * 86_400;
    if manifest.anchor.at >= release_utc_secs
        || manifest.registered_at.unix_seconds() >= release_utc_secs
    {
        return Err(IngestRefusal::new(
            codes::REF_PROSPECTIVE_TOO_LATE,
            format!(
                "forecast tape {} external anchor {} or registration {} is not before release {}",
                manifest.tape_id,
                manifest.anchor.at,
                manifest.registered_at.unix_seconds(),
                manifest.first_release_date
            ),
        )
        .into());
    }

    let known = known_at(ledger_dir, TxTime::from_unix_seconds(manifest.anchor.at))
        .map_err(IngestError::from_ledger)?;
    let by_key: std::collections::BTreeMap<String, (u64, String)> = known
        .into_iter()
        .map(|f| {
            (
                f.forecast.to_string(),
                (f.witness.seq, f.witness.root.0.to_string()),
            )
        })
        .collect();

    for e in &manifest.entries {
        match by_key.get(&e.forecast_key) {
            Some((seq, root)) if *seq == e.journal_seq && root == &e.state_root => {}
            Some((seq, root)) => {
                return Err(IngestRefusal::new(
                    codes::REF_CAS_MISMATCH,
                    format!(
                        "tape entry {} witness mismatch: manifest ({}, {}) vs ledger ({seq}, {root})",
                        e.forecast_key, e.journal_seq, e.state_root
                    ),
                )
                .into());
            }
            None => {
                return Err(IngestRefusal::new(
                    codes::REF_CAS_MISMATCH,
                    format!(
                        "tape entry {} ({}) missing from ledger as known at anchor {}",
                        e.forecast_key, e.site_id, manifest.anchor.at
                    ),
                )
                .into());
            }
        }
    }
    Ok(())
}
