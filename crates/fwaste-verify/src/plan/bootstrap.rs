//! The bootstrap exception belongs to the dependency graph in §57. It cannot
//! be granted by editing a tracker export. Keep the small checked result in
//! the offline reader, which need not have access to the plan at audit time.

use std::collections::{BTreeMap, BTreeSet};

/// ADR-VER-05. The four tools, their transitive prerequisites, and the
/// day-one capture. Dated records also need a signed filing and its check.
pub(crate) const ELIGIBLE: [&str; 11] = [
    "BD-000", "BD-010", "BD-011", "BD-012", "BD-014", "BD-015", "BD-021", "BD-022", "BD-023",
    "BD-028", "BD-030",
];

/// Walk only the dependency column. A mention in the title or the acceptance
/// criteria does not create an edge. Use a work list even for a cyclic input.
pub(super) fn check(plan: &str) -> Result<(), String> {
    let mut graph = BTreeMap::new();
    for (id, rest) in super::task_rows(plan) {
        let deps = rest
            .split(" | ")
            .nth(1)
            .ok_or_else(|| format!("{id} has no dependency column"))?;
        if graph.insert(id, deps).is_some() {
            return Err(format!("duplicate §57 task {id}"));
        }
    }

    let mut pending = vec!["BD-021", "BD-022", "BD-023", "BD-028"];
    let mut needed = BTreeMap::new();
    while let Some(id) = pending.pop() {
        if needed.contains_key(id) {
            continue;
        }
        let deps = graph
            .get(id)
            .ok_or_else(|| format!("missing §57 bootstrap prerequisite {id}"))?;
        let mut edges = BTreeSet::new();
        if *deps != "—" {
            for dep in deps.split(',').map(str::trim) {
                if !graph.contains_key(dep) || !edges.insert(dep) {
                    return Err(format!(
                        "{id} has an unknown or repeated prerequisite {dep:?}"
                    ));
                }
                pending.push(dep);
            }
        }
        needed.insert(id, edges);
    }
    if !graph.contains_key("BD-000") {
        return Err("missing day-one capture BD-000".into());
    }
    let mut actual = BTreeSet::from(["BD-000"]);
    while !needed.is_empty() {
        let Some((&id, _)) = needed.iter().find(|(_, deps)| deps.is_empty()) else {
            return Err(format!(
                "bootstrap dependency cycle blocks {:?}",
                needed.keys()
            ));
        };
        actual.insert(id);
        needed.remove(id);
        for edges in needed.values_mut() {
            edges.remove(id);
        }
    }
    if actual.iter().copied().ne(ELIGIBLE) {
        return Err(format!(
            "§57 bootstrap tasks {actual:?} differ from the compiled ADR-VER-05 list {ELIGIBLE:?}"
        ));
    }
    Ok(())
}
