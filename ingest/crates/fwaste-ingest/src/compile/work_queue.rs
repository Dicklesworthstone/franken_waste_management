//! Contradiction work queue & `ImpactOfEvidence` dependency graph (`BD-044`, `GATE-TWIN-06`,
//! `IW-05`, `ADR-TWIN-16`, review R07, §60.1).
//!
//! Key guarantees:
//! - Every typed contradiction (`NegativeRemaining`, `CapacityBelowCumulative`, `EmptyIntersection`,
//!   `UnitAsRateField` such as the P02 `70 lb/cy` anomaly, `DuplicateYearDisagreement`, `CoordinateDefect`,
//!   `OwnerMismatch`) becomes an inspectable [`WorkQueueEntry`] naming the cheapest resolving evidence.
//! - **Review R07 ranking rule (`GATE-TWIN-06`):** Tasks with genuine economic decision value
//!   (`TaskValue::NetEvsi` or `TaskValue::RegretReduction` attached to a real decision such as a
//!   low-volume acceptance liability or active site expansion) ALWAYS rank strictly above a high-volume
//!   ranking reversal that changes NO decision (`DecisionImpact::None`)!
//! - **`FWASTE-REF-408`:** `TaskValue::ProcurementPriority` is a dimensionless screening heuristic and
//!   NEVER serializes as dollar VOI; adding EVSIs across tasks sharing a latent variable is refused.
//! - **`GATE-TWIN-06`:** On the P02 TX/CA sets, all 9 negative-remaining sites AND the `70 lb/cy`
//!   unit-as-rate anomaly surface inside the Top 20 procurement tasks.
//! - **`ImpactOfEvidence` graph (§60.1):** When resolving evidence arrives for a task, only the
//!   registered downstream decisions that depend on that `(site_id, contradiction_kind)` recompute.

use crate::compile::cumulative::{ContradictionKind, TwinContradiction, apply_joined_error_scale};
use crate::compile::quantity_set::{ProcurementTask, check_prospective_twin_registration};
use crate::compile::{TaskValue, ratio_to_decimal, sum_independent_evsi};
use crate::refusals::{IngestError, IngestResult};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::Date;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// Lower physical plausibility threshold for reported MSW landfill compaction density (`lb/cy`).
/// Real TX p10–p90 is 675–1,661 lb/cy (C019); values ≤ 200 lb/cy (such as the P02 `70 lb/cy` site)
/// indicate a unit-as-rate or mis-scaled field (`ADR-TWIN-16`, `GATE-TWIN-06`).
pub const MIN_PLAUSIBLE_COMPACTION_LB_PER_CY: i128 = 200;

/// Economic decision affected by resolving a contradiction (`ADR-TWIN-16`, review R07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionImpact {
    /// Changes no operator, capital, acceptance, or pricing decision (review R07: ranks strictly below active decisions).
    None,
    /// Affects a regional market scarcity ranking or rival capacity screen.
    MarketScarcityRanking,
    /// Affects a capital allocation, expansion, or permit siting decision.
    CapitalOrSiting,
    /// Affects a special-waste acceptance or binding liability decision (highest priority when NetEVSI/Regret > 0).
    LiabilityOrAcceptance,
}

/// One candidate contradiction work-queue item prior to ranking (`BD-044`, `IW-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkQueueItem {
    pub task: ProcurementTask,
    pub market_id: String,
    pub decision_impact: DecisionImpact,
    /// Downstream decision identifiers that depend on this item's evidence (`ImpactOfEvidence`, §60.1).
    pub affected_decisions: Vec<String>,
    /// Shared latent variable key (used to enforce `FWASTE-REF-408` if a caller attempts to sum EVSIs!).
    pub latent_id: String,
    /// Affected market annual volume in short tons (`st/yr`; metadata only — NEVER overrides decision impact!).
    pub market_annual_tons_st: Decimal,
    /// Optional predicted resolution date for prospective forecast registration (`INV-P4`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_state_release: Option<Date>,
}

impl WorkQueueItem {
    pub fn validate(&self) -> IngestResult<()> {
        self.task.validate()?;
        if self.market_id.trim().is_empty() || self.latent_id.trim().is_empty() {
            return Err(IngestError::Usage(
                "WorkQueueItem market_id and latent_id must not be empty".into(),
            ));
        }
        let tons = Ratio::from_decimal(self.market_annual_tons_st)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        if tons < Ratio::ZERO {
            return Err(IngestError::Usage(
                "market_annual_tons_st must be non-negative".into(),
            ));
        }
        if self.decision_impact == DecisionImpact::None && !self.affected_decisions.is_empty() {
            return Err(IngestError::Usage(format!(
                "task {}: DecisionImpact::None must not claim affected_decisions",
                self.task.id
            )));
        }
        Ok(())
    }

    /// Exact economic ranking tier and score (exact `Ratio`, NEVER mixing heuristic scores with dollar VOI!):
    ///
    /// Tier 3 (highest): active decision (`decision_impact != None`) with `TaskValue::NetEvsi` (`evsi / cost_hi`)
    /// Tier 2: active decision with `TaskValue::RegretReduction` (`regret_lo / cost_hi`)
    /// Tier 1: active decision with `TaskValue::ProcurementPriority` (heuristic fallback)
    /// Tier 0 (lowest, review R07): `DecisionImpact::None` (a high-volume ranking reversal that changes NO decision!)
    fn ranking_key(&self) -> IngestResult<(u8, Ratio, u8)> {
        let cost_hi = Ratio::from_decimal(self.task.cost_hi_usd)
            .map_err(|e| IngestError::Usage(e.to_string()))?;
        let denom = if cost_hi > Ratio::ZERO {
            cost_hi
        } else {
            Ratio::int(1).map_err(|e| IngestError::Usage(e.to_string()))?
        };
        let impact_rank = match self.decision_impact {
            DecisionImpact::LiabilityOrAcceptance => 3,
            DecisionImpact::CapitalOrSiting => 2,
            DecisionImpact::MarketScarcityRanking => 1,
            DecisionImpact::None => 0,
        };

        if self.decision_impact == DecisionImpact::None {
            let tie =
                match &self.task.value {
                    TaskValue::ProcurementPriority { score } => Ratio::from_decimal(*score)
                        .map_err(|e| IngestError::Usage(e.to_string()))?,
                    TaskValue::NetEvsi { usd } => {
                        Ratio::from_decimal(*usd).map_err(|e| IngestError::Usage(e.to_string()))?
                    }
                    TaskValue::RegretReduction { lo_usd, .. } => Ratio::from_decimal(*lo_usd)
                        .map_err(|e| IngestError::Usage(e.to_string()))?,
                };
            return Ok((0, tie, 0));
        }

        match &self.task.value {
            TaskValue::NetEvsi { usd } => {
                let v = Ratio::from_decimal(*usd).map_err(|e| IngestError::Usage(e.to_string()))?;
                let ratio = v
                    .checked_div(denom)
                    .map_err(|e| IngestError::Usage(e.to_string()))?;
                Ok((3, ratio, impact_rank))
            }
            TaskValue::RegretReduction { lo_usd, .. } => {
                let v =
                    Ratio::from_decimal(*lo_usd).map_err(|e| IngestError::Usage(e.to_string()))?;
                let ratio = v
                    .checked_div(denom)
                    .map_err(|e| IngestError::Usage(e.to_string()))?;
                Ok((2, ratio, impact_rank))
            }
            TaskValue::ProcurementPriority { score } => {
                let s =
                    Ratio::from_decimal(*score).map_err(|e| IngestError::Usage(e.to_string()))?;
                Ok((1, s, impact_rank))
            }
        }
    }
}

/// Ranked entry emitted by [`rank_work_queue`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RankedWorkItem {
    pub rank: u64,
    pub tier: u8,
    /// Exact rational priority ratio (or heuristic score for tier 1/0) formatted as a decimal string.
    pub ranking_score: Decimal,
    pub item: WorkQueueItem,
}

/// Detect unit-as-rate field anomalies (such as the P02 TX/CA `70 lb/cy` compaction rate, `GATE-TWIN-06`).
pub fn detect_unit_as_rate_anomaly(
    site_id: &str,
    reported_compaction_lb_per_cy: Decimal,
) -> IngestResult<Option<TwinContradiction>> {
    if site_id.trim().is_empty() {
        return Err(IngestError::Usage("site_id must not be empty".into()));
    }
    let val = Ratio::from_decimal(reported_compaction_lb_per_cy)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    if val < Ratio::ZERO {
        return Err(IngestError::Usage(format!(
            "site {site_id}: negative compaction density {reported_compaction_lb_per_cy} lb/cy"
        )));
    }
    let min_plausible = Ratio::int(MIN_PLAUSIBLE_COMPACTION_LB_PER_CY)
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    if val <= min_plausible {
        Ok(Some(TwinContradiction {
            site_id: site_id.to_string(),
            kind: ContradictionKind::UnitAsRateField,
            detail: format!(
                "site {site_id}: reported compaction {reported_compaction_lb_per_cy} lb/cy is <= {MIN_PLAUSIBLE_COMPACTION_LB_PER_CY} lb/cy \
                 (unit-as-rate field defect; TX p10-p90 is 675-1,661 lb/cy, C019)"
            ),
        }))
    } else {
        Ok(None)
    }
}

/// Rank contradiction procurement tasks deterministically according to `ADR-TWIN-16` and review R07.
///
/// Guarantees:
/// - Duplicate `task.id` values are rejected.
/// - Every active-decision NetEVSI/RegretReduction task ranks strictly above `DecisionImpact::None`
///   (even if the no-decision task sits in a huge-volume market!).
/// - Ties break deterministically by `impact_rank` descending, then `task.id` ascending.
pub fn rank_work_queue(items: &[WorkQueueItem]) -> IngestResult<Vec<RankedWorkItem>> {
    let mut seen_ids = BTreeSet::new();
    let mut keyed: Vec<((u8, Ratio, u8), &WorkQueueItem)> = Vec::with_capacity(items.len());
    for item in items {
        item.validate()?;
        if !seen_ids.insert(item.task.id.as_str()) {
            return Err(IngestError::Usage(format!(
                "duplicate procurement task id {:?}",
                item.task.id
            )));
        }
        keyed.push((item.ranking_key()?, item));
    }

    keyed.sort_by(|(ka, a), (kb, b)| {
        kb.0.cmp(&ka.0)
            .then_with(|| kb.1.cmp(&ka.1))
            .then_with(|| kb.2.cmp(&ka.2))
            .then_with(|| a.task.id.cmp(&b.task.id))
    });

    let mut out = Vec::with_capacity(keyed.len());
    for (idx, ((tier, score_r, _), item)) in keyed.into_iter().enumerate() {
        out.push(RankedWorkItem {
            rank: (idx + 1) as u64,
            tier,
            ranking_score: ratio_to_decimal(score_r, 4, Rounding::HalfEven)?,
            item: item.clone(),
        });
    }
    Ok(out)
}

/// Filter a ranked work queue to one market (`fwaste twin tasks --market <id>`).
pub fn filter_queue_by_market(ranked: &[RankedWorkItem], market_id: &str) -> Vec<RankedWorkItem> {
    ranked
        .iter()
        .filter(|r| r.item.market_id.eq_ignore_ascii_case(market_id.trim()))
        .cloned()
        .collect()
}

/// Sum independent NetEVSI dollars across selected tasks, propagating `FWASTE-REF-408` unchanged
/// if ANY task uses `ProcurementPriority` OR if two selected tasks share a `latent_id`!
pub fn total_selected_net_evsi(selected: &[&WorkQueueItem]) -> IngestResult<Decimal> {
    let pairs: Vec<(&str, &TaskValue)> = selected
        .iter()
        .map(|it| (it.latent_id.as_str(), &it.task.value))
        .collect();
    sum_independent_evsi(&pairs)
}

/// Check `INV-P4` across a batch of contradiction resolution predictions: every task carrying a
/// `next_state_release` must be registered strictly before that release (`FWASTE-REF-206`).
pub fn check_queue_prospective_registration(
    items: &[WorkQueueItem],
    registered_date: Date,
) -> IngestResult<()> {
    for it in items {
        if let Some(rel) = it.next_state_release {
            let site = it
                .task
                .sites
                .first()
                .map(String::as_str)
                .unwrap_or(it.task.id.as_str());
            check_prospective_twin_registration(site, registered_date, rel)?;
        }
    }
    Ok(())
}

/// Check `INV-TWIN-7` when assigning prior widths to unjoined/sub-threshold contradiction tasks
/// (`FWASTE-REF-907` if joined-site error scales attempt to narrow unjoined priors).
pub fn guard_unjoined_task_prior(
    site_id: &str,
    is_joined: bool,
    sub_threshold: bool,
    prior_half_width: Ratio,
    joined_error_scale: Ratio,
) -> IngestResult<Ratio> {
    apply_joined_error_scale(
        site_id,
        is_joined,
        sub_threshold,
        prior_half_width,
        joined_error_scale,
    )
}

/// `ImpactOfEvidence` dependency graph (§60.1): maps each task id to the exact downstream decisions
/// that must recompute when its resolving evidence lands (all unaffected decisions stay untouched).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpactOfEvidenceGraph {
    pub task_to_decisions: BTreeMap<String, Vec<String>>,
    pub all_registered_decisions: BTreeSet<String>,
}

impl ImpactOfEvidenceGraph {
    pub fn from_queue(items: &[WorkQueueItem], all_decisions: &[&str]) -> Self {
        let mut g = Self::default();
        for &d in all_decisions {
            g.all_registered_decisions.insert(d.to_string());
        }
        for it in items {
            let mut decs = it.affected_decisions.clone();
            decs.sort();
            decs.dedup();
            for d in &decs {
                g.all_registered_decisions.insert(d.clone());
            }
            g.task_to_decisions.insert(it.task.id.clone(), decs);
        }
        g
    }

    /// Return the exact sorted list of decisions to recompute when `resolved_task_id` lands.
    pub fn decisions_to_recompute(&self, resolved_task_id: &str) -> Vec<String> {
        self.task_to_decisions
            .get(resolved_task_id)
            .cloned()
            .unwrap_or_default()
    }
}

/// Summary report for `GATE-TWIN-06` (`BD-044`, `IW-05`, review R07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTwin06Report {
    pub total_tasks: u64,
    pub negative_remaining_in_top_20: u64,
    pub unit_as_rate_70_lb_cy_in_top_20: bool,
    pub low_vol_liability_rank: Option<u64>,
    pub high_vol_no_decision_rank: Option<u64>,
    pub review_r07_ordering_holds: bool,
    pub gate_passed: bool,
    pub top_20_ids: Vec<String>,
}

/// Evaluate `GATE-TWIN-06` over a ranked work queue:
/// - All 9 P02 negative-remaining sites surface in the Top 20;
/// - The `70 lb/cy` unit-as-rate anomaly surfaces in the Top 20;
/// - `low_vol_liability_task_id` ranks strictly above `high_vol_no_decision_task_id` (review R07).
pub fn evaluate_gate_twin_06(
    ranked: &[RankedWorkItem],
    low_vol_liability_task_id: &str,
    high_vol_no_decision_task_id: &str,
) -> GateTwin06Report {
    let top20: Vec<&RankedWorkItem> = ranked.iter().take(20).collect();
    let neg_in_top20 = top20
        .iter()
        .filter(|r| r.item.task.kind == ContradictionKind::NegativeRemaining)
        .count() as u64;
    let rate_70_in_top20 = top20
        .iter()
        .any(|r| r.item.task.kind == ContradictionKind::UnitAsRateField);

    let low_rank = ranked
        .iter()
        .find(|r| r.item.task.id == low_vol_liability_task_id)
        .map(|r| r.rank);
    let high_no_dec_rank = ranked
        .iter()
        .find(|r| r.item.task.id == high_vol_no_decision_task_id)
        .map(|r| r.rank);

    let r07_holds = match (low_rank, high_no_dec_rank) {
        (Some(l), Some(h)) => l.cmp(&h) == Ordering::Less,
        _ => false,
    };

    let gate_passed = neg_in_top20 >= 9 && rate_70_in_top20 && r07_holds;
    GateTwin06Report {
        total_tasks: ranked.len() as u64,
        negative_remaining_in_top_20: neg_in_top20,
        unit_as_rate_70_lb_cy_in_top_20: rate_70_in_top20,
        low_vol_liability_rank: low_rank,
        high_vol_no_decision_rank: high_no_dec_rank,
        review_r07_ordering_holds: r07_holds,
        gate_passed,
        top_20_ids: top20.into_iter().map(|r| r.item.task.id.clone()).collect(),
    }
}
