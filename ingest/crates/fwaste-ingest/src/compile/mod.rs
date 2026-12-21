//! WP-05 Twin compilation modules (`BD-040`, `BD-041`, `BD-046`; plan §36–§37).
//!
//! - [`identity`]: Identity spine (`Site`, `Unit`, `RegRecord`, `LegalEntity`, `Event`, `Node`),
//!   typed relations (`ADR-TWIN-08`, review A16), join grades `A`/`B`/`C`/`U`, `INV-TWIN-4`
//!   (`FWASTE-REF-900`), `FWASTE-REF-255`, staleness propagation (`FWASTE-REF-231`), and the
//!   LMOP ↔ GHGRP Grade-A crosswalk (`GATE-TWIN-02`).
//! - [`owners`]: Owner alias table with dated corporate-event edges (`BD-046`, `ADR-TWIN-09`, `C024`),
//!   bitemporal `as-of` owner lookup (`INV-P13`).
//! - [`cumulative`]: Cumulative disposal `W(t) = hist ∪ annual` with exact duplicate dedup and
//!   disagreeing-duplicate quarantine (`BD-041`, `GATE-TWIN-07`, `KA-WST-63`, `KA-WST-92`, `ADR-TWIN-13`,
//!   `FWASTE-REF-260`, `INV-TWIN-1..3`, `INV-TWIN-7`).

pub mod adapters;
pub mod cumulative;
pub mod f3_eval;
pub mod forecast_tape;
pub mod holdout;
pub mod identity;
pub mod identity_relations;
pub mod known_answers;
pub mod owners;
pub mod quantity_set;
pub mod work_queue;

use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding, pow10};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Canonical RFC 3339 UTC serialization for [`TxTime`].
pub(crate) mod tx_time_rfc3339 {
    use super::*;

    pub fn serialize<S: Serializer>(t: &TxTime, s: S) -> Result<S::Ok, S::Error> {
        let formatted = format_utc(t.unix_seconds());
        s.serialize_str(&formatted)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<TxTime, D::Error> {
        let raw = String::deserialize(d)?;
        TxTime::parse(&raw).map_err(serde::de::Error::custom)
    }

    fn format_utc(secs: i64) -> String {
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);
        let hour = rem / 3_600;
        let min = (rem % 3_600) / 60;
        let sec = rem % 60;
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = y + if month <= 2 { 1 } else { 0 };
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
    }
}

/// Check a source's staleness clock (`ADR-TWIN-12`), propagating `FWASTE-REF-231` (exit 4) when stale.
pub fn check_staleness_clock(
    source_id: &str,
    last_valid: Date,
    as_of: Date,
    max_age_days: i64,
) -> IngestResult<()> {
    if source_id.trim().is_empty() {
        return Err(IngestError::Usage("source_id must not be empty".into()));
    }
    if max_age_days < 0 {
        return Err(IngestError::Usage(format!(
            "max_age_days must be >= 0, got {max_age_days}"
        )));
    }
    let age_days = as_of.days_since_epoch() - last_valid.days_since_epoch();
    if age_days > max_age_days {
        return Err(IngestRefusal::new(
            codes::REF_STALE_SOURCE,
            format!(
                "source {source_id} last valid {last_valid} is {age_days} days old as of {as_of} \
                 (staleness clock {max_age_days} days; ADR-TWIN-12)"
            ),
        )
        .with_arg("<src>", source_id)
        .with_evidence(format!(
            "last_valid={last_valid}, as_of={as_of}, age_days={age_days}, max_age_days={max_age_days}"
        ))
        .into());
    }
    Ok(())
}

/// Procurement task ranking value (`ADR-TWIN-16`, review R07).
///
/// `ProcurementPriority` is a screening heuristic and MUST NEVER serialize as dollar VOI
/// (`FWASTE-REF-408`, exit 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskValue {
    /// Expected value of sample information in present-value USD (canonical decimal string).
    NetEvsi { usd: Decimal },
    /// Robust regret reduction interval `[lo_usd, hi_usd]`.
    RegretReduction { lo_usd: Decimal, hi_usd: Decimal },
    /// Heuristic screening priority score (dimensionless — NEVER dollars!).
    ProcurementPriority { score: Decimal },
}

impl TaskValue {
    /// Validate invariants (`RegretReduction` requires `lo_usd <= hi_usd`).
    pub fn validate(&self) -> IngestResult<()> {
        if let TaskValue::RegretReduction { lo_usd, hi_usd } = self {
            let lo = Ratio::from_decimal(*lo_usd).map_err(|e| IngestError::Usage(e.to_string()))?;
            let hi = Ratio::from_decimal(*hi_usd).map_err(|e| IngestError::Usage(e.to_string()))?;
            if lo > hi {
                return Err(IngestError::Usage(format!(
                    "RegretReduction lo_usd ({lo_usd}) exceeds hi_usd ({hi_usd})"
                )));
            }
        }
        Ok(())
    }

    /// Extract a dollar VOI value. Refuses `ProcurementPriority` with `FWASTE-REF-408` (review R07).
    pub fn as_dollar_voi(&self) -> IngestResult<(Decimal, Decimal)> {
        self.validate()?;
        match self {
            TaskValue::NetEvsi { usd } => Ok((*usd, *usd)),
            TaskValue::RegretReduction { lo_usd, hi_usd } => Ok((*lo_usd, *hi_usd)),
            TaskValue::ProcurementPriority { score } => Err(IngestRefusal::new(
                codes::REF_PROCUREMENT_HEURISTIC_VOI,
                format!(
                    "ProcurementPriority ({score}) is a dimensionless screening heuristic and cannot be \
                     serialized as dollar VOI (review R07)"
                ),
            )
            .with_evidence(format!("heuristic_score={score}"))
            .into()),
        }
    }
}

/// Refuse adding EVSIs of tasks that share a common latent variable (`FWASTE-REF-408`, review R07/E13).
pub fn sum_independent_evsi(entries: &[(&str, &TaskValue)]) -> IngestResult<Decimal> {
    let mut seen_latents = std::collections::BTreeSet::new();
    let mut total = Ratio::ZERO;
    for (latent_id, val) in entries {
        if latent_id.trim().is_empty() {
            return Err(IngestError::Usage("latent_id must not be empty".into()));
        }
        if !seen_latents.insert(*latent_id) {
            return Err(IngestRefusal::new(
                codes::REF_PROCUREMENT_HEURISTIC_VOI,
                format!(
                    "cannot add EVSIs of tasks sharing latent variable {latent_id:?} (review R07/E13)"
                ),
            )
            .with_evidence(format!("shared_latent={latent_id}"))
            .into());
        }
        let (lo, hi) = val.as_dollar_voi()?;
        if lo != hi {
            return Err(IngestError::Usage(
                "sum_independent_evsi requires point NetEvsi values, not RegretReduction intervals"
                    .into(),
            ));
        }
        let r = Ratio::from_decimal(lo).map_err(|e| IngestError::Usage(e.to_string()))?;
        total = total
            .checked_add(r)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
    }
    ratio_to_decimal(total, 2, Rounding::HalfEven)
}

/// Convert an exact [`Ratio`] to a canonical [`Decimal`] at `scale` using `rounding`.
pub(crate) fn ratio_to_decimal(r: Ratio, scale: u8, rounding: Rounding) -> IngestResult<Decimal> {
    if scale > Decimal::MAX_SCALE {
        return Err(IngestError::Usage(format!(
            "decimal scale {scale} exceeds MAX_SCALE {}",
            Decimal::MAX_SCALE
        )));
    }
    let p10 = pow10(scale);
    let scaled = r
        .checked_mul(Ratio::int(p10).map_err(|e| IngestError::Usage(e.to_string()))?)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    let mantissa = scaled.round(rounding);
    Decimal::new(mantissa, scale).map_err(|e| IngestError::Usage(e.to_string()))
}
