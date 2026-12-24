//! Additional caller selection. The keys name the closed task and its required
//! check, the values come from the operator's approved `fwaste-gaterun --plan`
//! responses. Neither the tracker nor the record directory supplies these pins.
use super::{Audited, Bead, Check, REVIEWED, Standing, closes_on, known_answers, plan_id};
use crate::{VerifyError, is_digest};
use fwaste_wire::canonical::from_strict_json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) type Pins = BTreeMap<String, String>;
type Plans = BTreeMap<String, Pins>;

/// Keep the prerequisites and the multi-check cases in §57.11 independent
/// of line wrapping, extra headings and omitted text in a tracker export.
pub(super) fn requirements(bead: &Bead, selected: bool) -> Result<Vec<Check>, String> {
    let id = plan_id(&bead.title).unwrap_or_default();
    if let Some(s) = REVIEWED.iter().find(|s| s.task == id) {
        return if selected {
            Ok(vec![Check::Scenario(s)])
        } else {
            Err(format!(
                "{id} needs {} and its prerequisites selected with --plans",
                s.command
            ))
        };
    }
    if let Some(command) = crate::plan::scenarios::command(&id) {
        return Err(format!(
            "{id} needs {command}. No reviewed step inventory is available for this command"
        ));
    }
    let gate = |name, arm| {
        fwaste_core::gates::rows(name)
            .find(|r| r.arm == arm)
            .map(Check::Gate)
            .ok_or_else(|| format!("no registered {name} arm {arm:?} for {id}"))
    };
    match id.as_str() {
        "BD-009" => Ok(vec![
            gate("GATE-SUB-QUAL-01", None)?,
            gate("GATE-SUB-SAFE-01", None)?,
        ]),
        "BD-084" => Ok(vec![gate("GATE-DECIDE-01", Some("M1 arm"))?]),
        "BD-084a" => Ok(vec![gate("GATE-DECIDE-01", Some("M0 arm"))?]),
        "BD-024" => Ok(known_answers("KA-01/02/03, 60–66, 76 and 92")?
            .into_iter()
            .map(Check::Ka)
            .collect()),
        "BD-152" | "BD-136a" | "BD-026" | "BD-162" => Err(format!(
            "{id} needs the dated signed record and its authorized check (§57.71)"
        )),
        _ => {
            if let Some(&(_, name)) = REVIEWED
                .iter()
                .flat_map(|s| s.prerequisites)
                .find(|(task, _)| *task == id)
            {
                let mut required = vec![gate(name, None)?];
                // Keep extra historical rerun checks for provisional bundles.
                if !selected && let Ok(extra) = closes_on(&bead.description) {
                    for item in extra {
                        if !required.contains(&item) {
                            required.push(item);
                        }
                    }
                }
                return Ok(required);
            }
            closes_on(&bead.description)
        }
    }
}

/// A prerequisite needs its own approved closure in the supplied export.
/// Open tasks, bootstrap claims and self-verified passes are not records.
pub(super) fn require_prerequisites(closed: &mut [Audited]) {
    let matched: BTreeSet<_> = closed
        .iter()
        .filter_map(|b| {
            let Standing::Record { records, .. } = &b.standing else {
                return None;
            };
            Some(
                records
                    .iter()
                    .map(|(check, _)| (b.plan_id.clone().unwrap_or_default(), check.clone())),
            )
        })
        .flatten()
        .collect();
    for b in closed {
        if !matches!(b.standing, Standing::Record { .. }) {
            continue;
        }
        let Some(s) = REVIEWED
            .iter()
            .find(|s| Some(s.task) == b.plan_id.as_deref())
        else {
            continue;
        };
        let missing: Vec<_> = s
            .prerequisites
            .iter()
            .filter(|(task, gate)| !matched.contains(&(task.to_string(), gate.to_string())))
            .map(|(task, gate)| format!("{task} ({gate})"))
            .collect();
        if !missing.is_empty() {
            b.standing = Standing::Unsupported {
                why: format!(
                    "{} lacks verified prerequisites: {}",
                    s.command,
                    missing.join(", ")
                ),
            };
        }
    }
}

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
