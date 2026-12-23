//! Offline checks for a saved response or a piece of proposed human-facing copy (BD-014).
//! Neither operation authenticates origin, interprets a permit or authorizes an effect.

use crate::VerifyError;
use fwaste_core::{RefCode, registry, wording};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::Envelope;
use fwaste_wire::noclaim::{FLAG_NAMES, NoClaimFlags};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::Path;

pub(super) const ENVELOPE: &str = "verify.envelope";
pub(super) const WORDING: &str = "verify.wording";

pub(super) fn check(verb: &str, path: &Path) -> Result<Value, VerifyError> {
    if !path.is_file() {
        return Err(VerifyError::Usage("Supply a readable regular file.".into()));
    }
    let bytes =
        std::fs::read(path).map_err(|e| VerifyError::Usage(format!("Cannot read file ({e})")))?;
    let mut report = if verb == WORDING {
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| VerifyError::Usage("Provide the proposed wording in UTF-8.".into()))?;
        if text.trim().is_empty() {
            return Err(VerifyError::Usage(
                "Provide a nonempty text to review.".into(),
            ));
        }
        wording::check(text).map_err(VerifyError::Refused)?;
        json!({"kind":"report","guards_checked":RefCode::WORDING.len(),"matches":0,
            "scope":"Wording only. A clean scan grants no approval."})
    } else {
        inspect(&bytes)?
    };
    report["input_sha256"] = json!(format!("sha256:{:x}", Sha256::digest(&bytes)));
    Ok(report)
}

/// One wire check for the offline CLI and the runner's captured e2e responses.
pub(crate) fn checked_envelope(bytes: &[u8]) -> Result<Envelope, VerifyError> {
    let env = Envelope::<Value>::decode(bytes)
        .map_err(|e| VerifyError::Usage(format!("Supply one valid FMT-ENV-1 response ({e}).")))?;
    for r in &env.refusals {
        let item = r
            .code
            .strip_prefix("FWASTE-REF-")
            .and_then(|s| s.parse().ok())
            .and_then(registry::lookup);
        if item.is_none_or(|item| item.exit != r.exit.code()) {
            return Err(VerifyError::Usage(format!(
                "Check {} and its exit against Appendix I.",
                r.code
            )));
        }
        if !env.next_actions.contains(&r.next) {
            return Err(VerifyError::Usage(format!(
                "Restore the recovery action for {} in next_actions.",
                r.code
            )));
        }
    }
    if let Some(value) = &env.result {
        check_nested_flags(value)?;
        if let Some(issue) = claimcheck::check_result(value).first() {
            return Err(VerifyError::Usage(format!(
                "Correct the claim at {issue} before using the response."
            )));
        }
    }
    Ok(env)
}

fn inspect(bytes: &[u8]) -> Result<Value, VerifyError> {
    let env = checked_envelope(bytes)?;
    Ok(json!({
        "kind":"report", "checked_verb":env.verb, "checked_world":env.world,
        "checked_as_of":env.as_of, "operation_succeeded":env.ok, "operation_exit":env.exit.code(),
        "refusal_codes":env.refusals.iter().map(|r| r.code.as_str()).collect::<Vec<_>>(),
        "no_claim_flags_checked":FLAG_NAMES.len(),
        "scope":"Frame, flags, claim fields and recovery metadata only. Source, arithmetic and receipts are unverified."
    }))
}

// The frame has typed False fields. Values inside an arbitrary result are JSON and must
// not contradict them. Only the exact published envelope schema describes these types.
fn check_nested_flags(value: &Value) -> Result<(), VerifyError> {
    match value {
        Value::Object(fields) => {
            if claimcheck::is_envelope_schema(value) {
                return Ok(());
            }
            for (key, child) in fields {
                if key == "no_claim" {
                    serde_json::from_value::<NoClaimFlags>(child.clone()).map_err(|_| {
                        VerifyError::Usage(
                            "A nested no_claim object must contain all eight false literals."
                                .into(),
                        )
                    })?;
                } else if FLAG_NAMES.contains(&key.as_str()) && child.as_bool() != Some(false) {
                    return Err(VerifyError::Usage(format!(
                        "Reject the result. {key} must be false."
                    )));
                } else {
                    check_nested_flags(child)?;
                }
            }
        }
        Value::Array(values) => {
            for child in values {
                check_nested_flags(child)?;
            }
        }
        _ => {}
    }
    Ok(())
}
