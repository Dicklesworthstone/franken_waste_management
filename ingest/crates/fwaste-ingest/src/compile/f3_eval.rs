//! F3 regional scarcity evaluation (`BD-047`, `GATE-TWIN-01`, `KILL-TWIN-CAP`, `KA-WST-87`,
//! `ADR-VER-08`, `ADR-KILL-04`, v1.2 E24).
//!
//! Key guarantees:
//! - **Refusals (`BD-047`):**
//!   - `FWASTE-REF-402` (exit 3): Catchment HHI stated as a legal market -> `"use LegalMarketDefinition"`.
//!   - `FWASTE-REF-440` (exit 3): Catchment or regional life requested as a point -> `fwaste market catchment show`.
//!   - `FWASTE-REF-910` (exit 3): Regional capacity summed as independent across correlated expansions
//!     -> `"correlated scenario sum"` (`KA-WST-87` exact verification!).
//! - **`GATE-TWIN-01` F3 Evaluation on Frozen 20-Market / 190-Pair Denominator (v1.2 E24):**
//!   - Determinate coverage ≥ 50% of the frozen 190-pair denominator (abstention cannot pass);
//!   - Agreement with holdout state on ordered pairs has market-block bootstrap LB95 ≥ 0.60;
//!   - Wrong-robust-order rate (confident scarce/abundant reversal) has market-block bootstrap UB95 ≤ 0.05;
//!   - Beats GHGRP-only `C − W` ranking agreement;
//!   - ≤ 20% empty sets, each typed.
//! - **Cap Failure Paths (`ADR-VER-08`, `ADR-KILL-04`):**
//!   - Path (a): Failure meeting `KILL-TWIN-CAP`'s trigger invokes [`KillTwinCapFallback`], preserving
//!     `Catalogue` + publishing-state one-method sets (verified offline) and withdrawing GHGRP `C − W`
//!     scarcity rankings (refusing withdrawn queries with a typed refusal).
//!   - Path (b): Failure between the pass line and a narrower kill trigger records `FailedCapNoKill`
//!     without invoking `KILL-TWIN-CAP`!

use crate::compile::cumulative::{
    IntervalOrder, QuantityInterval, RationalInterval, compare_life_intervals,
};
use crate::compile::ratio_to_decimal;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::is_nfc;

/// Frozen F3 market count (`N = 20` predeclared top disposal markets -> `C(20, 2) = 190` pairs).
pub const F3_PREDECLARED_MARKETS: usize = 20;
/// Frozen F3 pair denominator (`C(20, 2) = 190`, v1.2 E24).
pub const F3_FROZEN_PAIR_DENOMINATOR: u64 = 190;
/// Deterministic market-block bootstrap replicate count.
pub const F3_BOOTSTRAP_REPLICATES: usize = 200;

// ============================================================================
// BD-047 Refusal Guards (REF-402, REF-440, REF-910) + KA-WST-87
// ============================================================================

/// Refuse presenting a catchment Herfindahl-Hirschman Index (HHI) as an antitrust legal market
/// (`FWASTE-REF-402`, exit 3, §39.5).
pub fn check_market_hhi_claim(
    catchment_id: &str,
    hhi: u32,
    backed_by_legal_market_definition: bool,
) -> IngestResult<()> {
    if catchment_id.trim().is_empty() {
        return Err(IngestError::Usage("catchment_id must not be empty".into()));
    }
    if hhi > 10_000 {
        return Err(IngestError::Usage(format!(
            "HHI {hhi} exceeds 10,000 maximum"
        )));
    }
    if !backed_by_legal_market_definition {
        return Err(IngestRefusal::new(
            codes::REF_CATCHMENT_AS_LEGAL_MARKET,
            format!(
                "catchment {catchment_id} HHI ({hhi}) cannot be stated as a legal market without a \
                 LegalMarketDefinition from decrees/SSNIP (§39.5)"
            ),
        )
        .with_evidence(format!("catchment_id={catchment_id}, hhi={hhi}"))
        .into());
    }
    Ok(())
}

/// Correlated regional disposal life interval (NEVER emitted as a point: `FWASTE-REF-440`, exit 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionalLifeInterval {
    pub market_id: String,
    pub life_years: QuantityInterval,
    pub unmatched_site_count: u64,
}

impl RegionalLifeInterval {
    /// Demanding a point regional/catchment life ALWAYS refuses with `FWASTE-REF-440` (exit 3).
    pub fn require_point(&self) -> IngestResult<Decimal> {
        Err(IngestRefusal::new(
            codes::REF_REGIONAL_LIFE_POINT,
            format!(
                "market {}: regional life [{}..{}] {} is a correlated interval and cannot be emitted as a point",
                self.market_id, self.life_years.lo, self.life_years.hi, self.life_years.unit
            ),
        )
        .with_evidence(format!(
            "market_id={}, interval=[{}..{}] {}",
            self.market_id, self.life_years.lo, self.life_years.hi, self.life_years.unit
        ))
        .into())
    }
}

/// One pending regional landfill expansion option sharing a regulator/correlating factor (`KA-WST-87`, `REF-910`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionalExpansionOption {
    pub site_id: String,
    pub regulator_group: String,
    pub expansion_mcy: Decimal,
    /// Approval probability in basis points (`0..=10_000`; e.g. `6000` = 0.60).
    pub approval_prob_bps: u16,
}

/// Exact discrete scenario outcome of correlated regional expansions (`KA-WST-87`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorrelatedExpansionResult {
    /// Probability of zero added capacity `P(0)`, rounded to 4 dp for display.
    pub prob_zero: Decimal,
    /// Probability of full added capacity `P(total)`, rounded to 4 dp for display.
    pub prob_full: Decimal,
    /// Expected added capacity `E[added]` in Mcy, rounded to 4 dp for display.
    pub expected_mcy: Decimal,
    /// Maximum possible added capacity in Mcy.
    pub full_mcy: Decimal,
    /// Whether `P(0) >= shortfall_threshold` flips a capacity-shortfall decision (`KA-WST-87`).
    pub shortfall_decision_triggered: bool,
}

/// Combine regional capacity expansions (`KA-WST-87`, `FWASTE-REF-910`).
///
/// - If `assume_independent == true` AND two or more expansions share the same `regulator_group`,
///   **REFUSES with `FWASTE-REF-910`** (exit 3, next `"correlated scenario sum"`).
/// - Under correlated scenario summing (perfectly correlated regulator binary decision within each shared
///   `regulator_group`, independent across distinct groups), computes exact rational `P(0)`, `P(full)`,
///   and `E[added]` — reproducing **`KA-WST-87`** (`two 5 Mcy expansions at p=0.6 sharing 1 regulator`:
///   `P(0) = 0.40`, `P(10) = 0.60`, `E = 6.0 Mcy`, flipping a `P(0) >= 0.30` decision!).
pub fn combine_regional_expansions(
    options: &[RegionalExpansionOption],
    assume_independent: bool,
    shortfall_p0_threshold_bps: u16,
) -> IngestResult<CorrelatedExpansionResult> {
    if options.is_empty() {
        return Err(IngestError::Usage(
            "combine_regional_expansions requires at least one expansion option".into(),
        ));
    }
    if shortfall_p0_threshold_bps > 10_000 {
        return Err(IngestError::Usage(
            "shortfall_p0_threshold_bps must be <= 10_000".into(),
        ));
    }

    let mut groups: BTreeMap<&str, Vec<&RegionalExpansionOption>> = BTreeMap::new();
    for opt in options {
        if opt.site_id.trim().is_empty() || opt.regulator_group.trim().is_empty() {
            return Err(IngestError::Usage(
                "expansion site_id and regulator_group must not be empty".into(),
            ));
        }
        if opt.approval_prob_bps > 10_000 {
            return Err(IngestError::Usage(format!(
                "approval_prob_bps {} exceeds 10_000",
                opt.approval_prob_bps
            )));
        }
        let mcy = Ratio::from_decimal(opt.expansion_mcy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if mcy < Ratio::ZERO {
            return Err(IngestError::Usage(
                "expansion_mcy must be non-negative".into(),
            ));
        }
        groups
            .entry(opt.regulator_group.as_str())
            .or_default()
            .push(opt);
    }

    let has_shared_regulator = groups.values().any(|g| g.len() > 1);
    if assume_independent && has_shared_regulator {
        return Err(IngestRefusal::new(
            codes::REF_CORRELATED_REGIONAL_SUM,
            "cannot sum regional capacity expansions as independent when multiple sites share a regulator decision (KA-WST-87)",
        )
        .with_evidence("shared_regulator_group_detected=true")
        .into());
    }

    let one = Ratio::int(1).map_err(|e| IngestError::Usage(e.to_string()))?;
    let mut prob_zero = one;
    let mut prob_full = one;
    let mut expected = Ratio::ZERO;
    let mut full = Ratio::ZERO;

    for (grp_name, grp) in &groups {
        let p_bps = grp[0].approval_prob_bps;
        for other in grp.iter().skip(1) {
            if other.approval_prob_bps != p_bps {
                return Err(IngestError::Usage(format!(
                    "shared regulator group {grp_name:?} has inconsistent approval probabilities ({p_bps} vs {})",
                    other.approval_prob_bps
                )));
            }
        }
        let p =
            Ratio::new(i128::from(p_bps), 10_000).map_err(|e| IngestError::Usage(e.to_string()))?;
        let q = one
            .checked_sub(p)
            .map_err(|e| IngestError::Usage(e.to_string()))?;

        let mut grp_mcy = Ratio::ZERO;
        for opt in grp {
            let m = Ratio::from_decimal(opt.expansion_mcy)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            grp_mcy = grp_mcy
                .checked_add(m)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
        }
        // A group with no capacity contributes zero on either outcome. If all
        // groups are empty, P(0) and P(total) describe the same certain event.
        if grp_mcy == Ratio::ZERO {
            continue;
        }
        // Within one correlated regulator group, all sites succeed together (prob p) or fail together (prob 1-p).
        prob_zero = prob_zero
            .checked_mul(q)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        prob_full = prob_full
            .checked_mul(p)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let grp_exp = grp_mcy
            .checked_mul(p)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        expected = expected
            .checked_add(grp_exp)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        full = full
            .checked_add(grp_mcy)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
    }

    let thresh = Ratio::new(i128::from(shortfall_p0_threshold_bps), 10_000)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    Ok(CorrelatedExpansionResult {
        prob_zero: ratio_to_decimal(prob_zero, 4, Rounding::HalfEven)?,
        prob_full: ratio_to_decimal(prob_full, 4, Rounding::HalfEven)?,
        expected_mcy: ratio_to_decimal(expected, 4, Rounding::HalfEven)?,
        full_mcy: ratio_to_decimal(full, 4, Rounding::HalfEven)?,
        shortfall_decision_triggered: prob_zero >= thresh,
    })
}

// ============================================================================
// GATE-TWIN-01: F3 Regional Scarcity Ranking + Market-Block Bootstrap + KILL-TWIN-CAP
// ============================================================================

/// One predeclared regional disposal market in the F3 evaluation (`GATE-TWIN-01`, v1.2 E24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F3Market {
    pub market_id: String,
    pub state: String,
    /// True if this market belongs to a publishing state (retained under `KILL-TWIN-CAP` fallback!).
    pub is_publishing_state: bool,
    /// True if this market is from the dated M1 holdout state (MI or NC, `BD-140a`).
    pub is_holdout_state: bool,
    /// Twin regional disposal life interval (`None` = typed empty intersection / contradiction).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin_life: Option<QuantityInterval>,
    /// GHGRP-only `C − W` baseline life interval (F3 must beat this baseline!).
    pub ghgrp_only_life: QuantityInterval,
    /// Holdout capacity-based ground-truth scarcity rank (smaller = scarcer disposal market).
    pub holdout_scarcity_rank: u32,
    /// Count of unmatched sites retained explicitly as unknown (never silently dropped).
    pub unmatched_sites_retained: u64,
}

/// One point on F3's selective risk/coverage curve (`GATE-TWIN-01`, v1.2 E24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiskCoveragePoint {
    pub coverage_pct: Decimal,
    pub selective_risk_pct: Decimal,
    pub pairs_included: u64,
}

/// Policy separating the cap pass line from a narrower kill trigger (`ADR-VER-08`, `BD-047` cap failure path (b)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KillTriggerPolicy {
    /// Plan §52.1 default: any `GATE-TWIN-01` cap failure meets `KILL-TWIN-CAP`'s trigger.
    AnyGateFailureTriggersKill,
    /// Narrower kill trigger: cap misses above these severe floor thresholds record `FailedCapNoKill`
    /// without invoking `KILL-TWIN-CAP` (tests ADR-VER-08 path (b)!).
    SevereTriggerOnly {
        min_agreement_lb95_bps: u16,
        max_wrong_ub95_bps: u16,
    },
}

/// Preserved and withdrawn outputs when `KILL-TWIN-CAP` fires (`§37.6`, `ADR-KILL-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KillTwinCapFallback {
    pub trigger_reason: String,
    pub preserved_outputs: Vec<String>,
    pub withdrawn_outputs: Vec<String>,
    pub publishing_state_markets: Vec<String>,
    pub sandboxed_ghgrp_markets: Vec<String>,
    /// Offline-verifiable SHA-256 commitment over the preserved fallback outputs.
    pub fallback_digest: String,
}

const PRESERVED: [&str; 3] = [
    "catalogue",
    "state_one_method_sets",
    "publishing_state_scarcity_rankings",
];
const WITHDRAWN: [&str; 2] = [
    "ghgrp_c_minus_w_scarcity_ranking",
    "non_publishing_state_scarcity_rankings",
];

impl KillTwinCapFallback {
    /// Verify the fallback record offline without re-running F3 (`ADR-KILL-04`).
    pub fn verify_offline(&self) -> IngestResult<()> {
        let recomputed = compute_fallback_digest(
            &self.trigger_reason,
            &self.preserved_outputs,
            &self.withdrawn_outputs,
            &self.publishing_state_markets,
            &self.sandboxed_ghgrp_markets,
        )?;
        if self.fallback_digest != recomputed {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "KILL-TWIN-CAP fallback digest mismatch (stored {}, recomputed {recomputed})",
                    self.fallback_digest
                ),
            )
            .into());
        }
        // A matching digest only binds the supplied bytes. Check the v1 policy
        // and partition without requiring historical IDs to be in sorted order.
        if self.trigger_reason.trim().is_empty()
            || self.preserved_outputs != PRESERVED
            || self.withdrawn_outputs != WITHDRAWN
        {
            return Err(IngestError::Usage(
                "KILL-TWIN-CAP requires a trigger and the registered fallback outputs".into(),
            ));
        }
        let mut ids = BTreeSet::new();
        for id in self
            .publishing_state_markets
            .iter()
            .chain(&self.sandboxed_ghgrp_markets)
        {
            if id.trim().is_empty() || !ids.insert(id) {
                return Err(IngestError::Usage(
                    "KILL-TWIN-CAP requires distinct nonblank market IDs across both lists".into(),
                ));
            }
        }
        if ids.len() != F3_PREDECLARED_MARKETS {
            return Err(IngestError::Usage(format!(
                "KILL-TWIN-CAP requires {F3_PREDECLARED_MARKETS} markets across both lists"
            )));
        }
        Ok(())
    }

    /// Guard downstream queries after `KILL-TWIN-CAP` fires:
    /// - Withdrawn outputs (`ghgrp_c_minus_w`, non-publishing state scarcity rankings) are REFUSED!
    /// - Preserved outputs (`catalogue`, publishing-state one-method sets) are ADMITTED!
    pub fn check_output_allowed(
        &self,
        output_kind: &str,
        market_is_publishing_state: bool,
    ) -> IngestResult<()> {
        self.verify_offline()?;
        if self.withdrawn_outputs.iter().any(|w| w == output_kind) {
            return Err(IngestRefusal::new(
                codes::REF_AGGREGATE_FIT_CLAIM,
                format!(
                    "output {output_kind:?} was withdrawn by KILL-TWIN-CAP fallback (GHGRP C-W sandboxed)"
                ),
            )
            .with_arg("<id>", output_kind)
            .into());
        }
        let ranking = matches!(
            output_kind,
            "scarcity_ranking" | "publishing_state_scarcity_rankings"
        );
        if ranking && !market_is_publishing_state {
            return Err(IngestRefusal::new(
                codes::REF_JOINED_ERROR_TO_UNJOINED,
                "KILL-TWIN-CAP restricts scarcity rankings to publishing states only",
            )
            .into());
        }
        let preserved = if ranking {
            "publishing_state_scarcity_rankings"
        } else {
            output_kind
        };
        if !PRESERVED.contains(&preserved) {
            return Err(IngestError::Usage(format!(
                "unrecognized F3 fallback output {output_kind:?}, use a preserved output"
            )));
        }
        Ok(())
    }
}

fn compute_fallback_digest(
    trigger_reason: &str,
    preserved: &[String],
    withdrawn: &[String],
    pub_markets: &[String],
    sandbox_markets: &[String],
) -> IngestResult<String> {
    #[derive(Serialize)]
    struct Payload<'a> {
        trigger_reason: &'a str,
        preserved: &'a [String],
        withdrawn: &'a [String],
        pub_markets: &'a [String],
        sandbox_markets: &'a [String],
    }
    let bytes = to_canonical_bytes(&Payload {
        trigger_reason,
        preserved,
        withdrawn,
        pub_markets,
        sandbox_markets,
    })
    .map_err(|e| IngestError::Io(format!("fallback digest encode: {e}")))?;
    let mut h = Sha256::new();
    h.update(b"fwaste\0kill-twin-cap\0v1\0");
    h.update(&bytes);
    Ok(format!("sha256:{:x}", h.finalize()))
}

/// Cap gate outcome (`ADR-VER-08`: a cap gate never blocks its milestone; records pass, failed-cap, or kill).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum F3GateOutcome {
    Passed,
    FailedCapNoKill {
        reasons: Vec<String>,
    },
    KillTwinCapTriggered {
        reasons: Vec<String>,
        fallback: KillTwinCapFallback,
    },
}

/// Full `GATE-TWIN-01` F3 evaluation report (`BD-047`, v1.2 E24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F3EvaluationReport {
    pub market_count: u64,
    pub frozen_pair_denominator: u64,
    pub empty_set_count: u64,
    pub empty_set_rate: Decimal,
    pub determinate_pairs: u64,
    pub determinate_coverage: Decimal,
    pub correct_ordered_pairs: u64,
    pub wrong_robust_pairs: u64,
    pub conditional_correctness: Decimal,
    pub agreement_lb95: Decimal,
    pub wrong_robust_ub95: Decimal,
    pub ghgrp_only_conditional_correctness: Decimal,
    pub beats_ghgrp_only: bool,
    pub bootstrap_replicates: u64,
    pub risk_coverage_curve: Vec<RiskCoveragePoint>,
    pub gate_outcome: F3GateOutcome,
}

/// Deterministic SplitMix64 PRNG for bitwise-reproducible market-block bootstrap (`GATE-TWIN-01`).
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_index(&mut self, upper: usize) -> usize {
        // Reduce before narrowing, so a 32-bit reader replays the same draws.
        (self.next_u64() % upper as u64) as usize
    }
}

/// Evaluate `GATE-TWIN-01` (F3 regional scarcity ranking on the frozen 20-market / 190-pair denominator,
/// v1.2 E24) with deterministic market-block bootstrap and `ADR-VER-08` / `KILL-TWIN-CAP` handling.
pub fn evaluate_f3_gate_twin_01(
    markets: &[F3Market],
    policy: KillTriggerPolicy,
) -> IngestResult<F3EvaluationReport> {
    if markets.len() != F3_PREDECLARED_MARKETS {
        return Err(IngestError::Usage(format!(
            "GATE-TWIN-01 requires exactly {F3_PREDECLARED_MARKETS} predeclared markets (190-pair frozen denominator), got {}",
            markets.len()
        )));
    }

    let holdout = markets
        .iter()
        .find(|m| m.is_holdout_state)
        .map_or("", |m| m.state.as_str());
    if !matches!(holdout, "MI" | "NC")
        || markets.iter().any(|m| {
            if m.is_holdout_state {
                m.state != holdout
            } else {
                m.state.eq_ignore_ascii_case(holdout)
            }
        })
    {
        return Err(IngestError::Usage(
            "GATE-TWIN-01 requires all and only the markets of one holdout state (MI or NC) to be flagged".into(),
        ));
    }
    if let KillTriggerPolicy::SevereTriggerOnly {
        min_agreement_lb95_bps,
        max_wrong_ub95_bps,
    } = policy
        && (min_agreement_lb95_bps > 6_000 || !(500..=10_000).contains(&max_wrong_ub95_bps))
    {
        return Err(IngestError::Usage(
            "F3 severe thresholds require agreement in 0..=6000 and wrong order in 500..=10000 bps"
                .into(),
        ));
    }

    // Draw positions and both fallback lists must refer to the same registered IDs
    // regardless of file order. Sort references so the caller's input stays intact.
    let mut markets: Vec<_> = markets.iter().collect();
    markets.sort_unstable_by(|a, b| a.market_id.cmp(&b.market_id));
    if let Some(pair) = markets
        .windows(2)
        .find(|p| p[0].market_id == p[1].market_id)
    {
        return Err(IngestError::Usage(format!(
            "duplicate market_id {:?} in F3 predeclared markets",
            pair[0].market_id
        )));
    }
    let mut parsed_twin: Vec<Option<RationalInterval>> = Vec::with_capacity(markets.len());
    let mut parsed_ghgrp: Vec<RationalInterval> = Vec::with_capacity(markets.len());
    let mut empty_count = 0u64;
    let mut publishing = BTreeMap::new();

    for m in &markets {
        if m.market_id.trim().is_empty() || m.state.trim().is_empty() {
            return Err(IngestError::Usage(
                "F3Market market_id and state must not be empty".into(),
            ));
        }
        // The CLI can supply ordinary JSON. Check the roster before the
        // verdict, including when no fallback will be serialized.
        if !is_nfc(&m.market_id) || !is_nfc(&m.state) || m.state != m.state.trim() {
            return Err(IngestError::Usage(
                "F3 market IDs and states require NFC text and states cannot have surrounding whitespace".into(),
            ));
        }
        if publishing
            .insert(m.state.to_ascii_uppercase(), m.is_publishing_state)
            .is_some_and(|prior| prior != m.is_publishing_state)
        {
            return Err(IngestError::Usage(format!(
                "inconsistent F3 publishing flags for state {:?}",
                m.state
            )));
        }
        // Deserializing a QuantityInterval bypasses its constructor. Converting
        // just the endpoints would silently compare, for example, tons to years.
        let life = |iv: &QuantityInterval, basis: &str| {
            if iv.unit != "yr" || iv.basis != basis {
                return Err(IngestError::Usage(format!(
                    "F3 market {:?} requires life in yr on basis {basis}",
                    m.market_id
                )));
            }
            let interval = iv.as_rational()?;
            // compute_remaining_and_life preserves signed raw C-W separately.
            // A negative balance cannot enter a ranking as negative years.
            if interval.lo < Ratio::ZERO {
                return Err(IngestError::Usage(format!(
                    "F3 market {:?} requires non-negative life in yr on basis {basis}",
                    m.market_id
                )));
            }
            Ok(interval)
        };
        match &m.twin_life {
            Some(iv) => parsed_twin.push(Some(life(iv, "regional_life")?)),
            None => {
                empty_count += 1;
                parsed_twin.push(None);
            }
        }
        parsed_ghgrp.push(life(&m.ghgrp_only_life, "ghgrp_c_minus_w")?);
    }

    // Evaluate every pair (i < j) on the frozen 190-pair denominator.
    let mut det_pairs = 0u64;
    let mut correct_pairs = 0u64;
    let mut wrong_pairs = 0u64;
    let mut ghgrp_det = 0u64;
    let mut ghgrp_correct = 0u64;
    // (separation_margin, is_wrong) for selective risk/coverage curve
    let mut ordered_margins: Vec<(Ratio, bool)> = Vec::new();

    // Only the point-estimate risk curve needs a margin. The baseline and
    // bootstrap need the ordering alone, even for very wide intervals.
    struct OrderedPair {
        correct: bool,
        earlier_hi: Ratio,
        later_lo: Ratio,
    }
    let pair_verdict = |iv_a: Option<RationalInterval>,
                        iv_b: Option<RationalInterval>,
                        rank_a: u32,
                        rank_b: u32|
     -> Option<OrderedPair> {
        let (a, b) = (iv_a?, iv_b?);
        if rank_a == rank_b {
            return None;
        }
        match compare_life_intervals(a, b) {
            IntervalOrder::StrictlyLess => Some(OrderedPair {
                correct: rank_a < rank_b,
                earlier_hi: a.hi,
                later_lo: b.lo,
            }),
            IntervalOrder::StrictlyGreater => Some(OrderedPair {
                correct: rank_a > rank_b,
                earlier_hi: b.hi,
                later_lo: a.lo,
            }),
            IntervalOrder::Indeterminate => None,
        }
    };

    for i in 0..markets.len() {
        for j in (i + 1)..markets.len() {
            let rank_i = markets[i].holdout_scarcity_rank;
            let rank_j = markets[j].holdout_scarcity_rank;
            if let Some(pair) = pair_verdict(parsed_twin[i], parsed_twin[j], rank_i, rank_j) {
                let margin = pair.later_lo.checked_sub(pair.earlier_hi).map_err(|e| {
                    IngestError::Usage(format!(
                        "unrepresentable F3 separation margin for {:?} and {:?}: {e}",
                        markets[i].market_id, markets[j].market_id
                    ))
                })?;
                det_pairs += 1;
                correct_pairs += u64::from(pair.correct);
                wrong_pairs += u64::from(!pair.correct);
                ordered_margins.push((margin, !pair.correct));
            }
            if let Some(pair) =
                pair_verdict(Some(parsed_ghgrp[i]), Some(parsed_ghgrp[j]), rank_i, rank_j)
            {
                ghgrp_det += 1;
                ghgrp_correct += u64::from(pair.correct);
            }
        }
    }

    let empty_rate = Ratio::new(i128::from(empty_count), i128::from(markets.len() as u64))
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    let det_cov = Ratio::new(
        i128::from(det_pairs),
        i128::from(F3_FROZEN_PAIR_DENOMINATOR),
    )
    .map_err(|e| IngestError::Usage(e.to_string()))?;
    let cond_corr = if det_pairs == 0 {
        Ratio::ZERO
    } else {
        Ratio::new(i128::from(correct_pairs), i128::from(det_pairs))
            .map_err(|e| IngestError::Usage(e.to_string()))?
    };
    let ghgrp_corr = if ghgrp_det == 0 {
        Ratio::ZERO
    } else {
        Ratio::new(i128::from(ghgrp_correct), i128::from(ghgrp_det))
            .map_err(|e| IngestError::Usage(e.to_string()))?
    };

    // Market-block bootstrap (pairs share markets and are NOT independent -> cluster by market!).
    let mut rng = SplitMix64(0x00F3_0001_2026_1203);
    let mut boot_agreements: Vec<Ratio> = Vec::with_capacity(F3_BOOTSTRAP_REPLICATES);
    let mut boot_wrongs: Vec<Ratio> = Vec::with_capacity(F3_BOOTSTRAP_REPLICATES);
    for _ in 0..F3_BOOTSTRAP_REPLICATES {
        let mut sample = [0usize; F3_PREDECLARED_MARKETS];
        for slot in &mut sample {
            *slot = rng.next_index(F3_PREDECLARED_MARKETS);
        }
        let mut b_den = 0u64;
        let mut b_det = 0u64;
        let mut b_ok = 0u64;
        let mut b_wrong = 0u64;
        for a in 0..F3_PREDECLARED_MARKETS {
            for b in (a + 1)..F3_PREDECLARED_MARKETS {
                let ia = sample[a];
                let ib = sample[b];
                if ia == ib {
                    continue;
                }
                b_den += 1;
                if let Some(pair) = pair_verdict(
                    parsed_twin[ia],
                    parsed_twin[ib],
                    markets[ia].holdout_scarcity_rank,
                    markets[ib].holdout_scarcity_rank,
                ) {
                    b_det += 1;
                    b_ok += u64::from(pair.correct);
                    b_wrong += u64::from(!pair.correct);
                }
            }
        }
        let agr = if b_det == 0 {
            Ratio::ZERO
        } else {
            Ratio::new(i128::from(b_ok), i128::from(b_det))
                .map_err(|e| IngestError::Usage(e.to_string()))?
        };
        let wr = if b_den == 0 {
            Ratio::ZERO
        } else {
            Ratio::new(i128::from(b_wrong), i128::from(b_den))
                .map_err(|e| IngestError::Usage(e.to_string()))?
        };
        boot_agreements.push(agr);
        boot_wrongs.push(wr);
    }
    boot_agreements.sort();
    boot_wrongs.sort();
    // Conservative 5th percentile for LB95 (index 9 of 200) and 95th percentile for UB95 (index 190 of 200).
    let agreement_lb95 = boot_agreements[(F3_BOOTSTRAP_REPLICATES / 20).saturating_sub(1)];
    let wrong_ub95 = boot_wrongs[(F3_BOOTSTRAP_REPLICATES * 19) / 20];

    // A threshold can only select a whole separation class. Using correctness to
    // split ties would let the held-out answers determine which pairs we report.
    ordered_margins.sort_unstable_by_key(|pair| std::cmp::Reverse(pair.0));
    let mut risk_curve = Vec::new();
    if !ordered_margins.is_empty() {
        let hundred = Ratio::int(100).map_err(|e| IngestError::Usage(e.to_string()))?;
        let mut previous = 0;
        for step in 1..=4usize {
            let target = (ordered_margins.len() * step).div_ceil(4);
            if target <= previous {
                continue;
            }
            let threshold = ordered_margins[target - 1].0;
            let take = ordered_margins.partition_point(|&(margin, _)| margin >= threshold);
            previous = take;
            let wrongs = ordered_margins[..take].iter().filter(|x| x.1).count() as u64;
            let cov_r = Ratio::new(
                i128::from(take as u64),
                i128::from(F3_FROZEN_PAIR_DENOMINATOR),
            )
            .map_err(|e| IngestError::Usage(e.to_string()))?
            .checked_mul(hundred)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
            let risk_r = Ratio::new(i128::from(wrongs), i128::from(take as u64))
                .map_err(|e| IngestError::Usage(e.to_string()))?
                .checked_mul(hundred)
                .map_err(|e| IngestError::Usage(e.to_string()))?;
            risk_curve.push(RiskCoveragePoint {
                coverage_pct: ratio_to_decimal(cov_r, 2, Rounding::HalfEven)?,
                selective_risk_pct: ratio_to_decimal(risk_r, 2, Rounding::HalfEven)?,
                pairs_included: take as u64,
            });
        }
    }

    // Check every GATE-TWIN-01 pass criterion (v1.2 E24):
    let mut fail_reasons = Vec::new();
    let min_cov = Ratio::new(50, 100).expect("0.50");
    let min_agr_lb95 = Ratio::new(60, 100).expect("0.60");
    let max_wrong_ub95 = Ratio::new(5, 100).expect("0.05");
    let max_empty = Ratio::new(20, 100).expect("0.20");
    // Zero determined baseline pairs give no comparison, not evidence of zero skill.
    let beats_ghgrp = ghgrp_det > 0 && cond_corr > ghgrp_corr;

    if det_cov < min_cov {
        fail_reasons.push(format!("determinate coverage {det_pairs}/190 < 50%"));
    }
    if agreement_lb95 < min_agr_lb95 {
        fail_reasons.push("market-block bootstrap agreement LB95 < 0.60".into());
    }
    if wrong_ub95 > max_wrong_ub95 {
        fail_reasons.push("wrong-robust-order UB95 > 5% of frozen 190-pair denominator".into());
    }
    if ghgrp_det == 0 {
        fail_reasons.push("GHGRP-only C-W baseline has no determinate pairs".into());
    } else if !beats_ghgrp {
        fail_reasons.push("F3 did not beat GHGRP-only C-W agreement".into());
    }
    if empty_rate > max_empty {
        fail_reasons.push(format!("empty-set rate {empty_count}/20 > 20%"));
    }

    let gate_outcome = if fail_reasons.is_empty() {
        F3GateOutcome::Passed
    } else {
        let triggers_kill = match policy {
            KillTriggerPolicy::AnyGateFailureTriggersKill => true,
            KillTriggerPolicy::SevereTriggerOnly {
                min_agreement_lb95_bps,
                max_wrong_ub95_bps,
            } => {
                let kill_agr = Ratio::new(i128::from(min_agreement_lb95_bps), 10_000)
                    .map_err(|e| IngestError::Usage(e.to_string()))?;
                let kill_wr = Ratio::new(i128::from(max_wrong_ub95_bps), 10_000)
                    .map_err(|e| IngestError::Usage(e.to_string()))?;
                agreement_lb95 < kill_agr || wrong_ub95 > kill_wr
            }
        };
        if triggers_kill {
            let trigger_reason = fail_reasons.join("; ");
            let preserved = PRESERVED.map(String::from).to_vec();
            let withdrawn = WITHDRAWN.map(String::from).to_vec();
            let pub_markets: Vec<String> = markets
                .iter()
                .filter(|m| m.is_publishing_state)
                .map(|m| m.market_id.clone())
                .collect();
            let sandbox_markets: Vec<String> = markets
                .iter()
                .filter(|m| !m.is_publishing_state)
                .map(|m| m.market_id.clone())
                .collect();
            let digest = compute_fallback_digest(
                &trigger_reason,
                &preserved,
                &withdrawn,
                &pub_markets,
                &sandbox_markets,
            )?;
            F3GateOutcome::KillTwinCapTriggered {
                reasons: fail_reasons,
                fallback: KillTwinCapFallback {
                    trigger_reason,
                    preserved_outputs: preserved,
                    withdrawn_outputs: withdrawn,
                    publishing_state_markets: pub_markets,
                    sandboxed_ghgrp_markets: sandbox_markets,
                    fallback_digest: digest,
                },
            }
        } else {
            F3GateOutcome::FailedCapNoKill {
                reasons: fail_reasons,
            }
        }
    };

    Ok(F3EvaluationReport {
        market_count: markets.len() as u64,
        frozen_pair_denominator: F3_FROZEN_PAIR_DENOMINATOR,
        empty_set_count: empty_count,
        empty_set_rate: ratio_to_decimal(empty_rate, 4, Rounding::HalfEven)?,
        determinate_pairs: det_pairs,
        determinate_coverage: ratio_to_decimal(det_cov, 4, Rounding::HalfEven)?,
        correct_ordered_pairs: correct_pairs,
        wrong_robust_pairs: wrong_pairs,
        conditional_correctness: ratio_to_decimal(cond_corr, 4, Rounding::HalfEven)?,
        agreement_lb95: ratio_to_decimal(agreement_lb95, 4, Rounding::HalfEven)?,
        wrong_robust_ub95: ratio_to_decimal(wrong_ub95, 4, Rounding::HalfEven)?,
        ghgrp_only_conditional_correctness: ratio_to_decimal(ghgrp_corr, 4, Rounding::HalfEven)?,
        beats_ghgrp_only: beats_ghgrp,
        bootstrap_replicates: F3_BOOTSTRAP_REPLICATES as u64,
        risk_coverage_curve: risk_curve,
        gate_outcome,
    })
}
