//! The operator can select the exact run before its result exists. Time, log and outcome are
//! authenticated in the complete record. The other fields are fixed at planning time.
use super::{BODY_FIELDS, RecordReport, Trust, verify_registered};
use crate::{VerifyError, digest, is_digest, refusal};
use fwaste_core::RefCode;
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::{Map, Value, json};
use std::path::Path;

/// Compute this on the runner during --plan and independently on the verified signed body.
/// A planned run includes the registration and named input manifest digest in its input set.
pub fn candidate_digest(body: &Map<String, Value>, signer: &str) -> Result<String, String> {
    let mut fixed = Map::new();
    for name in BODY_FIELDS {
        if matches!(name, "at" | "log" | "result") {
            continue;
        }
        let value = body
            .get(name)
            .ok_or_else(|| format!("missing candidate field {name}"))?;
        fixed.insert(name.into(), value.clone());
    }
    // Compare the actual signer. A different trusted key can sign the same body, including
    // the same input digests, after rotation.
    let bytes =
        to_canonical_bytes(&json!({"candidate":fixed, "key":signer})).map_err(|e| e.to_string())?;
    Ok(digest("gate_candidate", &bytes))
}

/// The expected digest comes from the caller's approved plan, never from the record directory.
/// Authentic failed runs are still useful evidence and retain counts=false.
pub fn verify_candidate(
    dir: &Path,
    gate: &str,
    checkout: &str,
    trust: &Trust,
    expected: &str,
) -> Result<RecordReport, VerifyError> {
    if !is_digest(expected) {
        return Err(VerifyError::Usage(
            "Use the sha256 plan_digest from the selected runner's --plan.".into(),
        ));
    }
    let report = verify_registered(dir, gate, checkout, trust)?;
    let actual = candidate_digest(&report.body, &report.signer).map_err(VerifyError::Usage)?;
    if actual != expected {
        return Err(VerifyError::Refused(
            refusal(
                RefCode::Ref536,
                "the signed run differs from the selected gate candidate".into(),
                vec![format!("expected {expected}, verified {actual}")],
            )
            .with_arg("<id>", gate),
        ));
    }
    report.check_selected_log(dir).map_err(|why| {
        VerifyError::Refused(
            refusal(
                RefCode::Ref536,
                "the selected scenario log does not meet the closing requirements".into(),
                vec![why],
            )
            .with_arg("<id>", gate),
        )
    })?;
    Ok(report)
}
