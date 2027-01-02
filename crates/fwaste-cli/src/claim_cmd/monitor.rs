//! Internal prospective use of a forecast-backed claim (ADR-FCST-03).
//! The original and any replacement are immutable, checked ClaimRecords.

use super::{
    ClaimCmdError, ClaimRecord, EvidenceClass, RawStore, RefCode, Refusal, TxTime,
    claim_to_value_result, decode_claim, find_raw_claim,
};
use crate::grammar::Call;
use fwaste_core::claim::Estimation;
use fwaste_ledger::forecast_registry::{Audience, ForecastView, check_prospective_claim};
use fwaste_ledger::forecast_score::comparison::Basis;
use fwaste_ledger::forecast_score::{Monitor, MonitorReview, MonitorStatus};
use fwaste_wire::canonical::canonical_digest;
use fwaste_wire::envelope::World;
use serde_json::{Value, json};

fn recorded(claim: &ClaimRecord) -> Result<i64, ClaimCmdError> {
    TxTime::parse(claim.as_of())
        .map(|t| t.unix_seconds())
        .map_err(|_| ClaimCmdError::Usage("invalid claim observation time".into()))
}

fn check_registration(
    claim: &ClaimRecord,
    world: World,
    monitor: &Monitor,
    views: &[ForecastView],
) -> Result<Basis, ClaimCmdError> {
    let forecast = claim.forecast().ok_or_else(|| {
        ClaimCmdError::Usage(
            "Use --monitor only with a claim linked to a registered forecast.".into(),
        )
    })?;
    let view = views
        .iter()
        .find(|v| v.forecast.to_string() == forecast.as_str() && v.world == world)
        .ok_or_else(|| {
            ClaimCmdError::MissingInput(
                "No matching forecast at this cut in the requested world. Check --run and --as-of."
                    .into(),
            )
        })?;
    check_prospective_claim(view, Audience::Internal).map_err(ClaimCmdError::Refused)?;
    let record = &view.record;
    if !matches!(claim.evidence(),
        EvidenceClass::ModelledCalibrated { model, .. } | EvidenceClass::ModelledUncalibrated { model }
        if model.as_str() == record.model)
        || claim.world() != world
        || claim.subject().as_str() != record.subject
        || claim.measurand().id.as_str() != record.estimand
        || claim.validity() != (record.horizon_start, record.horizon_end)
        || claim.evidence_cut().as_str() != record.cut
        || recorded(claim)? < view.witness.tx_time
    {
        return Err(ClaimCmdError::Usage(
            "Use a modelled claim for this registration's world, model, subject, estimand, horizon and cut, recorded after registration.".into()
        ));
    }
    if monitor.model != record.model
        || monitor.baseline != record.baseline
        || monitor.vintage != record.target_vintage.declared()
    {
        return Err(ClaimCmdError::Usage(
            "Use the monitor for the registered model, declared baseline and target vintage."
                .into(),
        ));
    }
    Ok(Basis::of(view))
}

impl RawStore {
    pub(crate) fn registered_claim(
        &self,
        call: &Call,
        world: World,
        monitor: &Monitor,
        views: &[ForecastView],
    ) -> Result<(ClaimRecord, Basis), ClaimCmdError> {
        let claim = decode_claim(find_raw_claim(self, &call.args[0])?)?;
        let basis = check_registration(&claim, world, monitor, views)?;
        Ok((claim, basis))
    }

    pub(crate) fn monitored(
        &self,
        call: &Call,
        claim: &ClaimRecord,
        monitor: &Monitor,
        review: &MonitorReview,
    ) -> Result<Value, ClaimCmdError> {
        if call.has("--cite-as-measured") {
            claim.cite_as_measured()?;
        }
        let mut result = if let Some((breach, status)) = &review.first_breach {
            let demoted = status.demote(claim.knowledge());
            if demoted.estimation == Estimation::Unknown {
                return Err(ClaimCmdError::Usage(
                    "An Unknown claim has no value to widen. Obtain evidence first.".into(),
                ));
            }
            if call.has("--require-known") {
                return Err(ClaimCmdError::Refused(Refusal::new(
                    RefCode::Ref201,
                    format!(
                        "Model {} breached its monitor. Claim {} is at most Estimated until recalibration and a new registration.",
                        monitor.model,
                        claim.id()
                    ),
                )));
            }
            let bounds = |reason| ClaimCmdError::Refused(Refusal::new(RefCode::Ref202, reason));
            let id = call.flag("--widened").ok_or_else(|| bounds(
                "The monitor breached. Supply --widened <id> naming a superseding estimate with wider bounds under stated assumptions."
            ))?;
            let estimate = decode_claim(find_raw_claim(self, id)?)?;
            if recorded(&estimate)? < *breach {
                return Err(bounds(
                    "The replacement must account for the breach. Supply bounds recorded at or after it.",
                ));
            }
            claim.check_wider_estimate(&estimate, &demoted)?;
            claim_to_value_result(&estimate)?
        } else {
            if call.has("--widened") {
                return Err(ClaimCmdError::Usage(
                    "No visible breach at this cut. Omit --widened.".into(),
                ));
            }
            if call.has("--require-known") {
                claim.require_known()?;
            }
            claim_to_value_result(claim)?
        };
        let state = match review.current {
            MonitorStatus::Incomparable => "incomparable",
            MonitorStatus::Insufficient { .. } => "insufficient",
            MonitorStatus::Within { .. } => "within",
            MonitorStatus::Breached { .. } => "breached",
        };
        // Pair counts, losses and quantile levels describe a scoring run.
        // Bind its exact fields without treating them as values of the claim.
        let pin = |v: &Value| canonical_digest(v).map_err(|e| ClaimCmdError::Usage(e.to_string()));
        result["monitor_review"] = json!({
            "reading": "internal", "original_claim": claim.id(), "state": state,
            "basis_forecast": claim.forecast(),
            "comparison_basis_pin": review.comparisons.first().map(|c| pin(&json!(c.basis))).transpose()?,
            "status_pin": pin(&json!(review.current))?,
            "model": monitor.model, "baseline": monitor.baseline, "vintage": monitor.vintage,
            "store_pin": self.pin, "monitor_pin": call.flag("--monitor-pin"),
            "ledger_root": call.flag("--ledger-root"),
            "first_breach_at": review.first_breach.as_ref().and_then(|(t, _)| TxTime::from_unix_seconds(*t).to_rfc3339()),
            "recalibration_required": review.first_breach.is_some(),
        });
        Ok(result)
    }
}
