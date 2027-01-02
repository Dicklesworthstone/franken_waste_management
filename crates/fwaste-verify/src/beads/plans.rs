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
        // §57.2 assigns the day-one record exclusively to BD-000. A
        // successful counts replay cannot establish weekly coverage of
        // GHGRP, LMOP, ECHO and SWIS. Require a separate reviewed run.
        "BD-002" => Err(
            "BD-002 needs an approved weekly mirror run (e2e:bd-002) covering every source".into(),
        ),
        "BD-003" => Ok(vec![gate("GATE-TWIN-09", Some("M0 arm"))?]),
        "BD-040b" => Ok(vec![gate("GATE-TWIN-09", Some("M1 arm"))?]),
        "BD-043" => Ok(vec![Check::Ka("KA-WST-76"), Check::Ka("KA-WST-92")]),
        "BD-084" => Ok(vec![gate("GATE-DECIDE-01", Some("M1 arm"))?]),
        "BD-084a" => Ok(vec![gate("GATE-DECIDE-01", Some("M0 arm"))?]),
        "BD-024" => Ok(known_answers("KA-01/02/03, 60–66, 76 and 92")?
            .into_iter()
            .map(Check::Ka)
            .collect()),
        "BD-010a" | "BD-152" | "BD-136a" | "BD-026" | "BD-162" => Err(format!(
            "{id} needs the dated signed record and its authorized check (§57.71)"
        )),
        _ => {
            let mut required = Vec::new();
            for &(task, name) in REVIEWED.iter().flat_map(|s| s.prerequisites) {
                if task == id {
                    let check = gate(name, None)?;
                    if !required.contains(&check) {
                        required.push(check);
                    }
                }
            }
            if !required.is_empty() {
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

/// Only unconditional proofs can start a chain. A scenario is available to its
/// dependents once all its own prerequisites have been proved. Export order
/// cannot make a missing ancestor (or a cycle of signatures) admissible.
fn supported(
    candidates: Vec<(String, String)>,
    scenarios: &[super::Scenario],
) -> BTreeSet<(String, String)> {
    let mut proved = BTreeSet::new();
    loop {
        let before = proved.len();
        for pair in &candidates {
            if proved.contains(pair) {
                continue;
            }
            if let Some(s) = scenarios.iter().find(|s| s.task == pair.0)
                && s.prerequisites
                    .iter()
                    .any(|&(task, check)| !proved.contains(&(task.to_owned(), check.to_owned())))
            {
                continue;
            }
            proved.insert(pair.clone());
        }
        if proved.len() == before {
            return proved;
        }
    }
}

/// A prerequisite needs its own approved closure in the supplied export.
/// Open tasks, bootstrap claims and self-verified passes are not records.
pub(super) fn require_prerequisites(closed: &mut [Audited]) {
    let candidates = closed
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
    let matched = supported(candidates, REVIEWED);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::scenarios::Scenario;

    fn requirements_for(task: &str) -> Vec<String> {
        let bead = Bead {
            id: task.into(),
            title: format!("{task} shortened title"),
            status: "open".into(),
            epic: false,
            description: "GATE-SURF-01".into(),
            close_reason: String::new(),
            parent: None,
            blockers: BTreeSet::new(),
        };
        requirements(&bead, true)
            .unwrap()
            .iter()
            .map(Check::name)
            .collect()
    }

    #[test]
    fn release_rights_and_identity_are_separate_checks_even_in_a_short_export() {
        assert_eq!(requirements_for("BD-003"), ["GATE-TWIN-09 (M0 arm)"]);
        assert_eq!(requirements_for("BD-040b"), ["GATE-TWIN-09 (M1 arm)"]);
    }

    #[test]
    fn a_forecast_recovery_requires_both_runtime_gates_and_a_separate_registry_run() {
        let spec = REVIEWED.iter().find(|s| s.task == "BD-202").unwrap();
        assert_eq!(
            requirements_for("BD-017"),
            ["GATE-SUB-ADMIT-01", "GATE-SUB-STABLE-01"]
        );
        assert_eq!(requirements_for("BD-016"), ["e2e:bd-016"]);
        assert_eq!(requirements_for("BD-018"), ["e2e:bd-018"]);
        assert_eq!(requirements_for("BD-001"), ["e2e:bd-001"]);
        assert_eq!(requirements_for("BD-000"), ["GATE-DATA-01"]);
        let mut all = vec![(spec.task.to_owned(), spec.command.to_owned())];
        for &(task, check) in spec.prerequisites {
            assert!(requirements_for(task).iter().any(|k| k == check));
            all.push((task.to_owned(), check.to_owned()));
        }
        assert!(!supported(all.clone(), REVIEWED).contains(&all[0]));
        all.push(("BD-001".into(), "e2e:bd-001".into()));
        assert!(!supported(all.clone(), REVIEWED).contains(&all[0]));
        all.push(("BD-000".into(), "GATE-DATA-01".into()));
        assert!(supported(all.clone(), REVIEWED).contains(&all[0]));
        let reversed = all.iter().rev().cloned().collect();
        assert!(supported(reversed, REVIEWED).contains(&all[0]));
        for omitted in 1..all.len() {
            let mut missing = all.clone();
            missing.remove(omitted);
            assert!(
                !supported(missing, REVIEWED).contains(&all[0]),
                "accepted without {:?}",
                all[omitted]
            );
        }
    }

    #[test]
    fn the_installation_needs_both_refusal_gates_and_all_known_answers() {
        assert_eq!(requirements_for("BD-014"), ["GATE-CORE-02", "GATE-CORE-03"]);
        assert_eq!(requirements_for("BD-084a"), ["GATE-DECIDE-01 (M0 arm)"]);
        assert_eq!(
            requirements_for("BD-024"),
            [
                "KA-WST-01",
                "KA-WST-02",
                "KA-WST-03",
                "KA-WST-60",
                "KA-WST-61",
                "KA-WST-61b",
                "KA-WST-61c",
                "KA-WST-62",
                "KA-WST-63",
                "KA-WST-64",
                "KA-WST-64b",
                "KA-WST-64c",
                "KA-WST-65",
                "KA-WST-66",
                "KA-WST-76",
                "KA-WST-92",
            ]
        );
        let tour = REVIEWED.iter().find(|s| s.task == "BD-203").unwrap();
        for &(task, check) in tour.prerequisites {
            assert!(
                requirements_for(task).iter().any(|s| s == check),
                "{task} requires {check}"
            );
        }
    }

    #[test]
    fn pilot_diagnostics_need_authority_and_both_state_cards() {
        let pilot = REVIEWED.iter().find(|s| s.task == "BD-039").unwrap();
        assert_eq!(requirements_for("BD-039"), ["e2e:bd-039"]);
        assert_eq!(
            pilot.prerequisites,
            [
                ("BD-030", "GATE-SURF-01"),
                ("BD-033", "GATE-AUTH-01"),
                ("BD-043", "KA-WST-76"),
                ("BD-043", "KA-WST-92"),
            ]
        );
        let key = (pilot.task.to_owned(), pilot.command.to_owned());
        let mut proofs = vec![key.clone()];
        for &(task, check) in pilot.prerequisites {
            assert!(requirements_for(task).iter().any(|name| name == check));
            proofs.push((task.to_owned(), check.to_owned()));
        }
        assert!(supported(proofs.clone(), REVIEWED).contains(&key));
        for i in 1..proofs.len() {
            let mut missing = proofs.clone();
            missing.remove(i);
            assert!(!supported(missing, REVIEWED).contains(&key));
        }
    }

    #[test]
    fn the_source_handoff_needs_both_time_checks_and_the_original_mirror() {
        assert_eq!(requirements_for("BD-037"), ["e2e:bd-037"]);
        let source = REVIEWED.iter().find(|s| s.task == "BD-037").unwrap();
        let key = (source.task.to_owned(), source.command.to_owned());
        let mut proofs = vec![key.clone()];
        assert_eq!(source.prerequisites.len(), 7);
        for &(task, check) in source.prerequisites {
            assert!(
                requirements_for(task).iter().any(|name| name == check),
                "{task} {check}"
            );
            proofs.push((task.to_owned(), check.to_owned()));
        }
        // The cited import and bitemporal scenario carry their own
        // prerequisites even when the export lists the reader first.
        for (task, check) in [("BD-000", "GATE-DATA-01"), ("BD-015", "GATE-LEDGER-01")] {
            proofs.push((task.to_owned(), check.to_owned()));
        }
        for _ in 0..2 {
            assert!(supported(proofs.clone(), REVIEWED).contains(&key));
            for i in 0..proofs.len() {
                let mut partial = proofs.clone();
                let absent = partial.remove(i);
                assert!(
                    !supported(partial, REVIEWED).contains(&key),
                    "missing {absent:?}"
                );
            }
            proofs.reverse();
        }
    }

    #[test]
    fn a_twin_investigation_needs_both_pilots_authority_sources_and_a_registry() {
        assert_eq!(requirements_for("BD-038"), ["e2e:bd-038"]);
        assert_eq!(requirements_for("BD-043"), ["KA-WST-76", "KA-WST-92"]);
        let twin = REVIEWED.iter().find(|s| s.task == "BD-038").unwrap();
        let key = ("BD-038".to_owned(), "e2e:bd-038".to_owned());
        let mut rows = vec![key.clone()];
        rows.extend(
            twin.prerequisites
                .iter()
                .map(|&(a, b)| (a.to_owned(), b.to_owned())),
        );
        assert_eq!(rows.len(), 6);
        assert!(supported(rows.clone(), &[*twin]).contains(&key));
        for i in 1..rows.len() {
            let mut partial = rows.clone();
            partial.remove(i);
            assert!(!supported(partial, &[*twin]).contains(&key));
        }
    }

    #[test]
    fn a_texas_cover_needs_the_actual_comparison_and_its_numeric_prerequisite() {
        assert_eq!(requirements_for("BD-231"), ["e2e:bd-231"]);
        assert_eq!(requirements_for("BD-232"), ["e2e:bd-232"]);
        let key = ("BD-232".to_owned(), "e2e:bd-232".to_owned());
        let mut proofs = vec![
            key.clone(),
            ("BD-231".to_owned(), "e2e:bd-231".to_owned()),
            ("BD-012".to_owned(), "GATE-CORE-01".to_owned()),
        ];
        for _ in 0..2 {
            assert!(supported(proofs.clone(), REVIEWED).contains(&key));
            for i in 0..proofs.len() {
                let mut partial = proofs.clone();
                partial[i].1 = "GATE-TWIN-06".to_owned();
                assert!(!supported(partial, REVIEWED).contains(&key));
            }
            proofs.reverse();
        }
    }

    #[test]
    fn regional_review_needs_calibration_state_rights_and_the_original_score() {
        assert_eq!(requirements_for("BD-228"), ["e2e:bd-228"]);
        assert_eq!(requirements_for("BD-140a"), ["e2e:bd-140a"]);
        let key = ("BD-228".to_owned(), "e2e:bd-228".to_owned());
        let mut proofs = vec![key.clone()];
        for (task, check) in [
            ("BD-227", "e2e:bd-227"),
            ("BD-011", "GATE-CORE-03"),
            ("BD-012", "GATE-CORE-01"),
            ("BD-018", "e2e:bd-018"),
            ("BD-015", "GATE-LEDGER-01"),
            ("BD-001", "e2e:bd-001"),
            ("BD-000", "GATE-DATA-01"),
            ("BD-040b", "GATE-TWIN-09 (M1 arm)"),
            ("BD-140a", "e2e:bd-140a"),
            ("BD-043", "KA-WST-76"),
            ("BD-043", "KA-WST-92"),
            ("BD-005", "GATE-DATA-03"),
        ] {
            proofs.push((task.to_owned(), check.to_owned()));
        }
        for _ in 0..2 {
            assert!(supported(proofs.clone(), REVIEWED).contains(&key));
            for i in 0..proofs.len() {
                let mut partial = proofs.clone();
                let missing = partial.remove(i);
                partial.push(("BD-040b".into(), "GATE-TWIN-09 (M0 arm)".into()));
                partial.push(("BD-140a".into(), "GATE-TWIN-01".into()));
                assert!(
                    !supported(partial, REVIEWED).contains(&key),
                    "accepted without {missing:?}"
                );
            }
            proofs.reverse();
        }
    }

    #[test]
    fn restore_needs_both_the_original_inventory_and_a_separate_weekly_run() {
        assert_eq!(requirements_for("BD-200"), ["e2e:bd-200"]);
        let key = ("BD-200".to_owned(), "e2e:bd-200".to_owned());
        let mut proofs = vec![key.clone()];
        for (task, check) in [
            ("BD-000", "GATE-DATA-01"),
            ("BD-001", "e2e:bd-001"),
            ("BD-002", "e2e:bd-002"),
            ("BD-003", "GATE-TWIN-09 (M0 arm)"),
            ("BD-004", "GATE-DATA-02"),
            ("BD-005", "GATE-DATA-03"),
            ("BD-006", "GATE-DATA-05"),
            ("BD-037", "e2e:bd-037"),
            ("BD-015", "GATE-LEDGER-01"),
            ("BD-018", "e2e:bd-018"),
            ("BD-030", "GATE-SURF-01"),
            ("BD-033", "GATE-AUTH-01"),
        ] {
            if task != "BD-002" {
                assert!(
                    requirements_for(task).iter().any(|name| name == check),
                    "{task}"
                );
            }
            proofs.push((task.to_owned(), check.to_owned()));
        }
        for _ in 0..2 {
            assert!(supported(proofs.clone(), REVIEWED).contains(&key));
            for i in 0..proofs.len() {
                let mut partial = proofs.clone();
                let missing = partial.remove(i);
                partial.push(("BD-002".into(), "GATE-DATA-01".into()));
                assert!(
                    !supported(partial, REVIEWED).contains(&key),
                    "accepted without {missing:?}"
                );
            }
            proofs.reverse();
        }
    }

    #[test]
    fn only_fully_supported_scenarios_can_satisfy_the_tour() {
        let tour = REVIEWED.iter().find(|s| s.task == "BD-203").unwrap();
        let key = (tour.task.to_owned(), tour.command.to_owned());
        let mut checks = vec![key.clone()];
        for s in REVIEWED
            .iter()
            .filter(|s| matches!(s.task, "BD-203" | "BD-027" | "BD-238"))
        {
            for &(task, name) in s.prerequisites {
                checks.push((task.to_owned(), name.to_owned()));
            }
        }
        checks.sort();
        checks.dedup();
        for _ in 0..2 {
            checks.reverse();
            let proved = supported(checks.clone(), REVIEWED);
            assert!(proved.contains(&key));
            for i in 0..checks.len() {
                let mut partial = checks.clone();
                let missing = partial.remove(i);
                assert!(
                    !supported(partial, REVIEWED).contains(&key),
                    "accepted without {missing:?}"
                );
            }
        }
        // A dependency back to its own parent cannot bootstrap either scenario.
        let cycle = Scenario {
            prerequisites: &[("BD-203", "e2e:bd-203")],
            ..*REVIEWED.iter().find(|s| s.task == "BD-027").unwrap()
        };
        let proved = supported(checks, &[*tour, cycle]);
        assert!(!proved.contains(&key));
        assert!(!proved.contains(&("BD-027".into(), "e2e:bd-027".into())));
    }
}
