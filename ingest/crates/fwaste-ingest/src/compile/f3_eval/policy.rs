//! Evaluate the two trigger policies on the very same observations. Only
//! the registered outcome supplies the list of supported diagnostic queries.
use super::{
    F3EvaluationReport, F3GateOutcome, F3Market, KillTriggerPolicy, KillTwinCapFallback,
    evaluate_f3_gate_twin_01, replay_f3_pairs,
};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use serde::Serialize;
use std::collections::BTreeMap;

/// The narrower trigger from the BD-047 sensitivity experiment. The
/// 60% and 5% cap pass lines remain the same in both runs.
const NARROW: KillTriggerPolicy = KillTriggerPolicy::SevereTriggerOnly {
    min_agreement_lb95_bps: 4_000,
    max_wrong_ub95_bps: 2_000,
};

const OUTPUTS: [&str; 4] = [
    "catalogue",
    "state_one_method_sets",
    "scarcity_ranking",
    "ghgrp_c_minus_w_scarcity_ranking",
];

impl KillTwinCapFallback {
    /// Resolve the publishing flag from the checked partition, never from a
    /// caller's claim about this market. Unknown IDs are invalid for all outputs.
    pub fn check_market_output(&self, market_id: &str, output_kind: &str) -> IngestResult<()> {
        self.verify_offline()?;
        self.check_member(market_id, output_kind)
    }

    fn check_member(&self, market_id: &str, output_kind: &str) -> IngestResult<()> {
        let publishes = self
            .publishing_state_markets
            .iter()
            .any(|id| id == market_id);
        if !publishes
            && !self
                .sandboxed_ghgrp_markets
                .iter()
                .any(|id| id == market_id)
        {
            return Err(IngestError::Usage(
                "market is absent from the F3 fallback".into(),
            ));
        }
        self.check_kind(output_kind, publishes)
    }
}

/// Replaying these outputs does not authenticate the holdout or grant
/// permission to publish. The caller must still verify the sealed inputs.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct F3PolicyReplay {
    pub report: F3EvaluationReport,
    pub draws: Vec<[u8; 3]>,
    pub sensitivity_policy: KillTriggerPolicy,
    pub sensitivity_outcome: F3GateOutcome,
    pub supported_outputs: BTreeMap<String, Vec<&'static str>>,
}

fn mismatch(cause: &'static str) -> IngestError {
    IngestRefusal::new(codes::REF_REPLAY_MISMATCH, cause).into()
}

fn supported(
    markets: &[F3Market],
    outcome: &F3GateOutcome,
) -> IngestResult<BTreeMap<String, Vec<&'static str>>> {
    let restriction = match outcome {
        F3GateOutcome::Passed => None,
        F3GateOutcome::KillTwinCapTriggered { fallback, .. } => {
            fallback.verify_offline()?;
            Some(fallback)
        }
        F3GateOutcome::FailedCapNoKill { .. } => {
            return Err(mismatch(
                "the registered F3 trigger did not run on a failed cap",
            ));
        }
    };
    let mut access = BTreeMap::new();
    for market in markets {
        let mut allowed = Vec::new();
        for output in OUTPUTS {
            if let Some(fallback) = restriction {
                match fallback.check_member(&market.market_id, output) {
                    Ok(()) => {}
                    Err(IngestError::Refused(r))
                        if matches!(
                            (output, r.code),
                            ("scarcity_ranking", codes::REF_JOINED_ERROR_TO_UNJOINED)
                                | (
                                    "ghgrp_c_minus_w_scarcity_ranking",
                                    codes::REF_AGGREGATE_FIT_CLAIM
                                )
                        ) =>
                    {
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            allowed.push(output);
        }
        access.insert(market.market_id.clone(), allowed);
    }
    Ok(access)
}

/// Return the direct decision with its checked draws and a second run of
/// the same evaluator under a fixed, diagnostic-only trigger.
pub fn replay_f3_policies(markets: &[F3Market]) -> IngestResult<F3PolicyReplay> {
    let (report, draws) = replay_f3_pairs(markets, KillTriggerPolicy::AnyGateFailureTriggersKill)?;
    let mut second = evaluate_f3_gate_twin_01(markets, NARROW)?;
    let sensitivity_outcome =
        std::mem::replace(&mut second.gate_outcome, report.gate_outcome.clone());
    if second != report {
        return Err(mismatch(
            "changing the F3 trigger changed the measured evidence",
        ));
    }
    let supported_outputs = supported(markets, &report.gate_outcome)?;
    Ok(F3PolicyReplay {
        report,
        draws,
        sensitivity_policy: NARROW,
        sensitivity_outcome,
        supported_outputs,
    })
}
