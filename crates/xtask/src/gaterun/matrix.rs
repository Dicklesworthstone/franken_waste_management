//! Reconcile the records a runner produced with the KA rows at the recorded revision.
//! Registration alone cannot establish that the M1 list was complete.

use super::{Outcome, read_input};
use crate::{ka, verbs};
use fwaste_core::{RefCode, Refusal};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct Coverage {
    pub report: Value,
    pub mismatch: Option<Refusal>,
    pub separate_requirements: bool,
}

pub(super) fn m1(work: &Path, records: &[Outcome]) -> Result<Coverage, Refusal> {
    // These are inputs to the comparison too. Read the checked bytes directly.
    // In particular, neither the assignment nor its lock may point outside the checkout.
    let inconsistent = |why: String| Refusal::new(RefCode::Ref541, why);
    let text = |path: &str| {
        let bytes = read_input(work, path).map_err(|why| inconsistent(format!("{path}: {why}")))?;
        String::from_utf8(bytes).map_err(|_| inconsistent(format!("{path}: expected UTF-8")))
    };
    let register = ka::Register::parse(&text(ka::REGISTER)?, &text(ka::LOCK)?)?;
    let verbs = verbs::parse(&text(verbs::TOML_PATH)?, &text(verbs::SCOPE_PATH)?)
        .map_err(|issues| inconsistent(issues.join(", ")))?;
    let inventory = register.assignments(
        &text("COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md")?,
        &verbs,
    )?;
    let required: BTreeSet<_> = register
        .rows()
        .iter()
        .filter(|row| row.milestone.as_deref() == Some("M1"))
        .map(|row| row.id.as_str())
        .collect();
    let mut registered = BTreeSet::new();
    let mut failed = Vec::new();
    for record in records {
        let id = record.body["command"]
            .as_str()
            .and_then(|command| command.strip_prefix("ka:"))
            .ok_or_else(|| inconsistent("missing KA command id in a matrix record".into()))?;
        if !registered.insert(id) {
            return Err(inconsistent(format!("{id} appears twice in the matrix")));
        }
        if !record.passed {
            failed.push(id);
        }
    }
    let missing: Vec<_> = required.difference(&registered).copied().collect();
    let unexpected: Vec<_> = registered.difference(&required).copied().collect();
    let undeclared = register
        .rows()
        .iter()
        .filter(|row| required.contains(row.id.as_str()) && row.active().runner.is_none())
        .count();
    let mismatch = (!missing.is_empty() || !unexpected.is_empty() || undeclared > 0).then(|| {
        inconsistent(format!(
            "K.5 requires {} M1 KA rows. {} lack a registration, {} registrations have no M1 assignment, and {undeclared} rows lack a runner declaration. Reconcile the missing, unexpected and without_runner lists at the recorded commit and rerun the matrix.",
            required.len(), missing.len(), unexpected.len(),
        ))
    });
    // The existing ka:KA-* commands do not bind KAT-W*, OR-WST-* or the per-verb proofs.
    // A numerical row, even a passing one in the same module, cannot fill those slots.
    let other = &inventory["other_m1_requirements"];
    let separate_requirements = ["accounting", "exact_oracles", "verb_refusals"]
        .iter()
        .any(|key| other[*key].as_array().is_none_or(|v| !v.is_empty()));
    let report = json!({
        "required": required.len(), "registered": registered.len(),
        "missing": missing, "unexpected": unexpected, "failed": failed,
        "without_runner": inventory["M1"]["without_runner"],
        "other_m1_requirements": other,
        "offline_verified": false,
    });
    Ok(Coverage {
        report,
        mismatch,
        separate_requirements,
    })
}
