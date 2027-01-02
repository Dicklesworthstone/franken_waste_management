//! One gate inventory and one effective deadline check for both status commands.
//! Scope is the caller's record directory. This cannot detect an omitted rerun.
use super::history::{Attempt, Build, History, Row, latest};
use super::selection::Selection;
use super::{Trust, VerifyError, record_rows};
use crate::plan::EARLY_EXITS;
use crate::{envelope_with, refusal};
use fwaste_core::gates::{GATES, GateDef, MILESTONES};
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn key(g: &GateDef) -> Row {
    [g.id, g.class, g.rung, g.milestone].map(str::to_owned)
}

impl Attempt {
    fn rejected_row(&self, why: &str) -> Value {
        json!({
            "dir": self.dir,
            "record": self.result.record,
            "gate": self.result.field("gate"),
            "command": self.result.field("command"),
            "result": self.result.body["result"]["kind"],
            "at": self.result.field("at"),
            "why": why,
        })
    }
}
#[derive(Default)]
struct Evidence {
    // A key with no passing ids identifies an attempted but missing gate.
    by_row: BTreeMap<Row, BTreeMap<Build, BTreeSet<String>>>,
    not_counting: Vec<Value>,
    rejected: Vec<Value>,
}

impl Evidence {
    fn read(dir: &Path, trust: &Trust, choice: Option<&Selection>) -> Result<Self, VerifyError> {
        let history = History::read(dir, trust)?;
        let mut evidence = Self::default();
        for rejected in history.rejected {
            let name = rejected.dir;
            evidence.rejected.push(match rejected.error {
                VerifyError::Refused(r) => {
                    json!({"dir": name, "why": r.cause, "findings": r.evidence})
                }
                VerifyError::Usage(why) => json!({"dir": name, "why": why}),
            });
        }
        for ((row, build, command), group) in history.groups {
            if command.strip_prefix("gate:") != Some(row[0].as_str()) {
                evidence
                    .not_counting
                    .extend(group.iter().map(|a| a.rejected_row("not a whole-gate run")));
                continue;
            }
            let ids = evidence
                .by_row
                .entry(row)
                .or_default()
                .entry(build)
                .or_default();
            let last = latest(group.iter().map(|a| &a.result)).expect("nonempty group");
            for a in &group {
                if let Some(why) = a.result.withheld(last) {
                    evidence.not_counting.push(a.rejected_row(why));
                } else if let Some(selected) = choice
                    && let Some(why) = selected.mismatch(&a.result)?
                {
                    evidence.not_counting.push(a.rejected_row(why));
                } else {
                    ids.insert(a.result.record.clone());
                }
            }
        }
        evidence
            .not_counting
            .sort_by(|a, b| a["dir"].as_str().cmp(&b["dir"].as_str()));
        Ok(evidence)
    }

    fn row(&self, g: &GateDef) -> Value {
        let records: Vec<_> = self
            .by_row
            .get(&key(g))
            .into_iter()
            .flat_map(|b| b.values().flatten())
            .collect();
        json!({
            "gate": g.id,
            "arm": g.arm,
            "section": g.section,
            "class": g.class,
            "rung": g.rung,
            "milestone": g.milestone,
            "pass": g.pass,
            "fail": g.fail,
            "records": records,
        })
    }

    fn candidates(&self, nominal: &[GateDef], early: &[GateDef]) -> Vec<Value> {
        let builds: BTreeSet<_> = nominal
            .iter()
            .chain(early)
            .filter_map(|g| self.by_row.get(&key(g)))
            .flat_map(|b| b.keys())
            .collect();
        builds
            .into_iter()
            .map(|build| {
                let lacks = |g: &&GateDef| {
                    self.by_row
                        .get(&key(g))
                        .and_then(|b| b.get(build))
                        .is_none_or(BTreeSet::is_empty)
                };
                let mut missing: Vec<_> = nominal.iter().filter(lacks).map(|g| g.id).collect();
                let credited = nominal.len() - missing.len();
                missing.extend(early.iter().filter(lacks).map(|g| g.id));
                json!({
                    "checkout": build[0], "closure": build[1], "toolchain": build[2],
                    "exit_rows_with_record": credited,
                    "due_exit_rows_with_record": nominal.len() + early.len() - missing.len(),
                    "missing": missing,
                })
            })
            .collect()
    }
}

/// The §51 register counts stay comparable with earlier reports. At a
/// selected milestone also show the extra §55.3 exits and require them in
/// each candidate. Without a milestone or records this is only an inventory.
/// M4 needs a decision under §55.2 and never closes on an empty list.
pub fn gates_view(
    milestone: Option<&str>,
    records: Option<(&Path, &Trust)>,
) -> Result<Value, VerifyError> {
    assess(milestone, records, None).map(|(report, _)| report)
}

/// Use the same evidence, result and refusal on the agent and verifier
/// surfaces. Retain the diagnostic view on a failed selection.
pub fn gates_envelope(
    verb: &str,
    as_of: &str,
    milestone: Option<&str>,
    records: Option<(&Path, &Trust)>,
    selected: Option<&Path>,
) -> Result<Envelope, VerifyError> {
    if selected.is_some() && (milestone.is_none() || records.is_none()) {
        return Err(VerifyError::Usage(
            "--selected requires --milestone, --records and --trust".into(),
        ));
    }
    let selection = selected.map(Selection::read).transpose()?;
    let (report, issue) = assess(milestone, records, selection.as_ref())?;
    if let Some(issue) = issue {
        let mut env = issue.envelope(verb, as_of);
        env.result = Some(report);
        Ok(env)
    } else {
        Ok(envelope_with(verb, Ok(report), as_of).0)
    }
}

fn assess(
    milestone: Option<&str>,
    records: Option<(&Path, &Trust)>,
    choice: Option<&Selection>,
) -> Result<(Value, Option<Refusal>), VerifyError> {
    if let Some(m) = milestone
        && !MILESTONES.contains(&m)
    {
        return Err(VerifyError::Usage(format!(
            "--milestone takes one of {MILESTONES:?}, not {m:?}"
        )));
    }
    let in_view = |m: &str| match milestone {
        None => true,
        Some("M0") => m == "M0" || m == "Week 1",
        Some(want) => m == want,
    };
    let evidence = match records {
        Some((dir, trust)) => Evidence::read(dir, trust, choice)?,
        None => Evidence::default(),
    };
    let selected = GATES.iter().filter(|g| in_view(g.milestone));
    let rows: Vec<_> = selected.clone().map(|g| evidence.row(g)).collect();
    let exits: Vec<_> = selected.filter(|g| g.class == "exit").copied().collect();
    let mut early = Vec::new();
    let mut extra = Vec::new();
    for (task, id, due) in EARLY_EXITS {
        if !in_view(due) {
            continue;
        }
        let command = format!("gate:{id}");
        let dates: Vec<_> = record_rows(id, &command).collect();
        let [scheduled, earlier] = dates.as_slice() else {
            return Err(VerifyError::Usage(format!(
                "missing registered run of {id} at {due}"
            )));
        };
        let mut row = evidence.row(earlier);
        row["task"] = json!(task);
        row["fail"] = json!(format!("Blocks {due} under §55.3"));
        row["scheduled_rerun"] = json!(scheduled.milestone);
        early.push(*earlier);
        extra.push(row);
    }
    let credited =
        |r: &&Value| r["class"] == "exit" && r["records"].as_array().is_some_and(|a| !a.is_empty());
    let passed = rows.iter().filter(credited).count();
    let candidates = if milestone.is_some() {
        evidence.candidates(&exits, &early)
    } else {
        Vec::new()
    };
    let mut closable = candidates
        .iter()
        .any(|c| c["missing"].as_array().is_some_and(Vec::is_empty));
    let mut issue = None;
    let mut selection = None;
    if let Some(pins) = choice {
        let due: BTreeSet<_> = exits.iter().chain(&early).map(|g| g.id).collect();
        let Some(&first) = due.first() else {
            return Err(VerifyError::Usage(
                "This milestone has no exit gates to select. Omit --selected for the decision required under §55.2.".into()
            ));
        };
        let missing: Vec<_> = exits
            .iter()
            .chain(&early)
            .filter(|g| {
                evidence
                    .by_row
                    .get(&key(g))
                    .is_none_or(|builds| builds.values().all(BTreeSet::is_empty))
            })
            .map(|g| g.id)
            .collect();
        let outside = pins.outside(&due);
        let mut findings = Vec::new();
        if !missing.is_empty() {
            findings.push(format!(
                "no matching current pass for {}",
                missing.join(", ")
            ));
        } else if !closable {
            findings.push(
                "the selected passes span different checkouts, dependency locks or toolchains"
                    .into(),
            );
        }
        if !outside.is_empty() {
            findings.push(format!("not due at this milestone: {}", outside.join(", ")));
        }
        if !evidence.rejected.is_empty() {
            findings.push("the supplied history contains records that failed verification".into());
        }
        if !findings.is_empty() {
            closable = false;
            issue = Some(refusal(RefCode::Ref536,
                "The selected evidence does not establish every due exit on one build. Check the missing gates, rejected records and superseding runs.".into(),
                findings,
            ).with_arg("<id>", missing.first().copied().unwrap_or(first)));
        }
        selection = Some(json!({"requested":pins.summary(),"missing":missing,"outside":outside}));
    }
    let decision = milestone.filter(|_| exits.is_empty() && early.is_empty());
    let assessment = if milestone.is_none() || records.is_none() {
        "inventory"
    } else if decision.is_some() {
        "decision_required"
    } else if closable {
        "complete"
    } else {
        "incomplete"
    };
    let fixtures = if in_view("M0") {
        vec![json!({"gate":"GATE-DATA-02","task":"BD-018","exit_at":"M1","counts":false})]
    } else {
        Vec::new()
    };
    let mut report = json!({
        "kind": "report",
        "report": "gates",
        "milestone": milestone,
        "rows": rows.len(),
        "exit_rows": exits.len(),
        "exit_rows_with_record": passed,
        "early_exits": extra,
        "fixture_only": fixtures,
        "due_exit_rows": exits.len() + early.len(),
        "due_exit_rows_with_record": passed + extra.iter().filter(credited).count(),
        "records_checked": records.is_some(),
        "exit_assessment": assessment,
        "closable": closable,
        "candidates": candidates,
        "needs_decision": decision
            .map(|m| format!("no exit gate is registered for {m}. Plan §55.2 states the decision it closes on")),
        "not_counting": evidence.not_counting,
        "rejected": evidence.rejected,
        "gates": rows,
    });
    if let Some(selection) = selection {
        report["selection"] = selection;
    }
    Ok((report, issue))
}
