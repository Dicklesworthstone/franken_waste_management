//! §57.21 names one integration command per scenario. The task id and the
//! section go together. Changing either side must also change the other.
//! Assignment reserves the exact command name. A local diagnostic can use a
//! different name until the independent checks for that command are reviewed.

use crate::e2e::scenarios::REVIEWED;
use std::collections::{BTreeMap, BTreeSet};

// In order of the scenario headings starting at §57.23. The offline auditor
// does not have to read the plan or trust the task description in the export.
const TASKS: [&str; 46] = [
    "BD-037", "BD-038", "BD-039", "BD-200", "BD-201", "BD-202", "BD-203", "BD-204", "BD-205",
    "BD-206", "BD-207", "BD-208", "BD-209", "BD-210", "BD-211", "BD-212", "BD-213", "BD-214",
    "BD-215", "BD-216", "BD-217", "BD-218", "BD-219", "BD-220", "BD-221", "BD-222", "BD-223",
    "BD-224", "BD-225", "BD-226", "BD-227", "BD-228", "BD-229", "BD-230", "BD-231", "BD-232",
    "BD-233", "BD-234", "BD-235", "BD-236", "BD-237", "BD-238", "BD-239", "BD-240", "BD-241",
    "BD-242",
];

pub(crate) fn command(task: &str) -> Option<String> {
    TASKS
        .contains(&task)
        .then(|| format!("e2e:{}", task.to_ascii_lowercase()))
}

pub(super) fn inventory() -> BTreeMap<&'static str, String> {
    TASKS
        .into_iter()
        .map(|id| (id, command(id).expect("listed task")))
        .collect()
}

pub(super) fn unmatched() -> Vec<&'static str> {
    TASKS
        .into_iter()
        .filter(|id| !REVIEWED.iter().any(|s| s.task == *id))
        .collect()
}

/// Standalone diagnostics remain available. A private registration alone
/// cannot assign a meaning to a required §57.21 integration command.
pub(crate) fn require_inventory(id: &str) -> Result<(), String> {
    if let Some(suffix) = id.strip_prefix("e2e:bd-") {
        let task = format!("BD-{suffix}");
        if command(&task).as_deref() == Some(id) && !REVIEWED.iter().any(|s| s.command == id) {
            return Err(format!(
                "{task} reserves {id} under §57.21. No reviewed step inventory is available. Run a diagnostic under its own name."
            ));
        }
    }
    Ok(())
}

pub(super) fn check(plan: &str) -> Result<(), String> {
    let mut rows = BTreeMap::new();
    let mut headings = BTreeMap::new();
    let mut table = false;
    let mut inside = false;
    for line in plan.lines() {
        if line.starts_with("## ") {
            inside = line.starts_with("## 57.");
            table = false;
        }
        if !inside {
            continue;
        }
        if let Some(head) = line.strip_prefix("### ") {
            table = head.starts_with("57.21 ");
            let mut words = head.split_whitespace();
            if let (Some(section), Some(task)) = (words.next(), words.next())
                && task.starts_with("BD-")
                && headings.insert(section, task).is_some()
            {
                return Err(format!("duplicate scenario heading §{section}"));
            }
        }
        if table && line.starts_with("| BD-") {
            let (id, rest) = line[2..].split_once(" | ").ok_or("malformed §57.21 row")?;
            if command(id).is_none() {
                return Err(format!("no required e2e command for §57.21 task {id}"));
            }
            if rows.insert(id, rest).is_some() {
                return Err(format!("duplicate scenario command for {id}"));
            }
        }
    }
    for (i, task) in TASKS.into_iter().enumerate() {
        let section = format!("57.{}", i + 23);
        let row = rows
            .get(task)
            .ok_or_else(|| format!("§57.21 lacks the row for {task}"))?;
        if !row.ends_with(&format!("(§57.22, §{section}) |"))
            || headings.remove(section.as_str()) != Some(task)
        {
            return Err(format!(
                "the §57.22 command for {task} must check its own scenario §{section}"
            ));
        }
    }
    if let Some((section, task)) = headings.first_key_value() {
        return Err(format!("scenario §{section} for {task} has no command"));
    }
    for scenario in REVIEWED {
        let task = scenario.task;
        let deps = super::task_rows(plan)
            .find(|(id, _)| *id == task)
            .and_then(|(_, rest)| rest.split(" | ").nth(1))
            .ok_or_else(|| format!("no dependencies for {}", scenario.command))?;
        let actual = deps.split(", ").collect::<BTreeSet<_>>();
        let expected: BTreeSet<_> = scenario.prerequisites.iter().map(|&(id, _)| id).collect();
        if actual != expected || actual.len() != deps.split(", ").count() {
            return Err(format!(
                "{task} prerequisites {deps:?} disagree with {}: {expected:?}",
                scenario.command
            ));
        }
        if scenario.command != format!("e2e:{}", task.to_ascii_lowercase()) {
            return Err(format!("wrong registered command for {task}"));
        }
        scenario.steps()?;
    }
    Ok(())
}
