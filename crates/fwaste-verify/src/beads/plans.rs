//! Additional caller selection. The keys name the closed task and its required
//! check, the values come from the operator's approved `fwaste-gaterun --plan`
//! responses. Neither the tracker nor the record directory supplies these pins.
use super::{Audited, Bead, Standing, plan_id};
use crate::{VerifyError, is_digest};
use fwaste_wire::canonical::from_strict_json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) type Pins = BTreeMap<String, String>;
type Plans = BTreeMap<String, Pins>;

pub(super) fn read(file: &Path, beads: &[Bead]) -> Result<Plans, VerifyError> {
    let invalid = |why: String| VerifyError::Usage(format!("--plans {}: {why}", file.display()));
    let bytes = std::fs::read(file).map_err(|e| invalid(e.to_string()))?;
    let plans: Plans = from_strict_json(&bytes).map_err(|e| invalid(e.to_string()))?;
    if plans.is_empty() {
        return Err(invalid(
            "supply a nonempty map of task ids to approved checks".into(),
        ));
    }
    let mut tasks = BTreeSet::new();
    for b in beads.iter().filter(|b| !b.epic && b.status == "closed") {
        let id = plan_id(&b.title).ok_or_else(|| invalid(format!("{} has no task id", b.id)))?;
        if !tasks.insert(id.clone()) {
            return Err(invalid(format!("duplicate closed task {id}")));
        }
    }
    let mut seen = BTreeSet::new();
    for (task, pins) in &plans {
        if !tasks.contains(task) {
            return Err(invalid(format!(
                "{task} is not a closed task in this export"
            )));
        }
        for (check, pin) in pins {
            if !is_digest(pin) || !seen.insert(pin) {
                return Err(invalid(format!(
                    "{task} {check} needs a distinct sha256 plan_digest"
                )));
            }
        }
    }
    Ok(plans)
}

/// A historical inventory may contain several builds. An explicit selection
/// must describe a single candidate, even when each task is complete alone.
pub(super) fn require_one_build(closed: &mut [Audited]) {
    let builds: BTreeSet<_> = closed
        .iter()
        .filter_map(|b| match &b.standing {
            Standing::Record {
                checkout,
                closure,
                toolchain,
                ..
            } => Some((checkout, closure, toolchain)),
            _ => None,
        })
        .collect();
    if builds.len() > 1 {
        for b in closed {
            if let Standing::Record {
                checkout,
                closure,
                toolchain,
                ..
            } = &b.standing
            {
                b.standing = Standing::Unsupported {
                    why: format!(
                        "selected tasks span different builds. This task used checkout {checkout}, closure {closure}, toolchain {toolchain}"
                    ),
                };
            }
        }
    }
}
