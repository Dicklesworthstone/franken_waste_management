//! One gate inventory and one effective deadline check for both status commands.
//! Scope is the caller's record directory. This cannot detect an omitted rerun.
use super::{RECORD, RecordReport, Trust, VerifyError, record_rows, verify_registered};
use crate::plan::EARLY_EXITS;
use fwaste_core::gates::{GATES, GateDef, MILESTONES};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

// Two rows of a gate cannot share class, rung and milestone. Gate inputs
// differ from gate to gate, but the build under test must stay the same.
type Row = [String; 4];
type Build = [String; 3];

fn key(g: &GateDef) -> Row {
    [g.id, g.class, g.rung, g.milestone].map(str::to_owned)
}

struct Attempt {
    dir: String,
    result: RecordReport,
}

impl Attempt {
    fn field(&self, k: &str) -> &str {
        self.result.body[k].as_str().expect("verified record field")
    }

    fn withheld(&self, why: &str) -> Value {
        json!({
            "dir": self.dir,
            "record": self.result.record,
            "gate": self.field("gate"),
            "command": self.field("command"),
            "result": self.result.body["result"]["kind"],
            "at": self.field("at"),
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
    fn read(dir: &Path, trust: &Trust) -> Result<Self, VerifyError> {
        let unreadable = |e| VerifyError::Usage(format!("{}: {e}", dir.display()));
        let mut dirs = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            if entry.file_type().map_err(unreadable)?.is_dir() {
                dirs.push(entry.path());
            }
        }
        dirs.sort();
        let mut evidence = Self::default();
        let mut attempts: BTreeMap<(Row, Build), Vec<Attempt>> = BTreeMap::new();
        for d in dirs {
            let name = d
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // The initial read provides only the expected gate and checkout.
            // Classify exclusively from the body returned by verification.
            let hint = std::fs::read(d.join(RECORD))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .unwrap_or(Value::Null);
            let expected = |k: &str| hint["body"][k].as_str().unwrap_or("");
            let record = match verify_registered(&d, expected("gate"), expected("checkout"), trust)
            {
                Ok(r) => r,
                Err(VerifyError::Refused(r)) => {
                    evidence
                        .rejected
                        .push(json!({"dir": name, "why": r.cause, "findings": r.evidence}));
                    continue;
                }
                Err(VerifyError::Usage(why)) => {
                    evidence.rejected.push(json!({"dir": name, "why": why}));
                    continue;
                }
            };
            let attempt = Attempt {
                dir: name,
                result: record,
            };
            if attempt.field("command").strip_prefix("gate:") != Some(attempt.field("gate")) {
                evidence
                    .not_counting
                    .push(attempt.withheld("not a whole-gate run"));
                continue;
            }
            let value = |k| attempt.field(k).to_owned();
            let row = ["gate", "class", "rung", "milestone"].map(value);
            let build = ["checkout", "closure", "toolchain"].map(value);
            attempts.entry((row, build)).or_default().push(attempt);
        }
        // check_as_of requires fixed-width UTC down to the second. If two
        // results tie at the latest instant, every one must be a pass.
        for ((row, build), group) in attempts {
            let ids = evidence
                .by_row
                .entry(row)
                .or_default()
                .entry(build)
                .or_default();
            let latest = group
                .iter()
                .map(|a| a.field("at"))
                .max()
                .expect("nonempty group");
            let blocked = group
                .iter()
                .any(|a| a.field("at") == latest && !a.result.counts);
            for a in &group {
                let why = if a.field("at") != latest {
                    "superseded by a later verified run"
                } else if !a.result.counts {
                    "latest result is not a pass"
                } else if blocked {
                    "another result at this instant is not a pass"
                } else {
                    ids.insert(a.result.record.clone());
                    continue;
                };
                evidence.not_counting.push(a.withheld(why));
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
        Some((dir, trust)) => Evidence::read(dir, trust)?,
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
    let closable = candidates
        .iter()
        .any(|c| c["missing"].as_array().is_some_and(Vec::is_empty));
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
    Ok(json!({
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
    }))
}
