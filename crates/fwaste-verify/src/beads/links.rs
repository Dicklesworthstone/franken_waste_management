//! A tracker link can require more evidence. It cannot excuse a missing
//! check from the plan. Start from the closures that survived verification.
use super::{Audited, Bead, REVIEWED, Standing, Value, VerifyError, text};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) fn read(
    row: &Value,
    id: &str,
) -> Result<(Option<String>, BTreeSet<String>), VerifyError> {
    let mut parent = None;
    let mut blockers = BTreeSet::new();
    let bad = |why: &str| VerifyError::Usage(format!("{id}: {why}"));
    if !row["dependencies"].is_null() {
        let links = row["dependencies"]
            .as_array()
            .ok_or_else(|| bad("dependencies must be an array"))?;
        for link in links {
            let kind = text(link, "type");
            let target = text(link, "depends_on_id");
            if kind.is_empty()
                || target.trim().is_empty()
                || link.get("issue_id").is_some_and(|owner| owner != id)
            {
                return Err(bad(
                    "each dependency needs its type, target and the correct issue id",
                ));
            }
            match kind.as_str() {
                "parent-child" => {
                    if parent.replace(target).is_some() {
                        return Err(bad("a bead cannot have two parents"));
                    }
                }
                "blocks" => {
                    blockers.insert(target);
                }
                // For example, a related issue is not a prerequisite.
                _ => {}
            }
        }
    }
    Ok((parent, blockers))
}

pub(super) fn require(beads: &[Bead], closed: &mut [Audited], selected: bool) {
    let mut waiting: BTreeMap<_, BTreeSet<String>> = closed
        .iter()
        .filter(|a| a.standing.stands())
        .map(|a| (a.id.clone(), BTreeSet::new()))
        .collect();
    let epics: BTreeSet<_> = beads.iter().filter(|b| b.epic).map(|b| &b.id).collect();
    for b in beads {
        if let Some(needs) = waiting.get_mut(&b.id) {
            needs.extend(b.blockers.iter().cloned());
        }
        if let Some(parent) = &b.parent
            && epics.contains(parent)
            && let Some(needs) = waiting.get_mut(parent)
        {
            needs.insert(b.id.clone());
        }
    }
    if selected {
        // The selected audit has checked each named prerequisite record and
        // ensured unique task ids. Keep those links even if the tracker drops
        // them. A later withdrawal must travel across both kinds of link.
        let records: BTreeMap<_, _> = closed
            .iter()
            .filter(|b| matches!(b.standing, Standing::Record { .. }))
            .filter_map(|b| b.plan_id.as_deref().map(|task| (task, &b.id)))
            .collect();
        for s in REVIEWED {
            if let Some(&id) = records.get(s.task)
                && let Some(needs) = waiting.get_mut(id)
            {
                for &(task, _) in s.prerequisites {
                    if let Some(&prerequisite) = records.get(task) {
                        needs.insert(prerequisite.clone());
                    }
                }
            }
        }
    }

    // Discharge an edge only after the prerequisite itself stands. A
    // missing, open or failed node cannot enter the queue. A cycle cannot
    // start itself, even across a mix of task and parent links.
    let mut ready = VecDeque::new();
    let mut users: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, needs) in &waiting {
        if needs.is_empty() {
            ready.push_back(id.clone());
        }
        for need in needs {
            users.entry(need.clone()).or_default().push(id.clone());
        }
    }
    while let Some(proved) = ready.pop_front() {
        for id in users.remove(&proved).unwrap_or_default() {
            if let Some(needs) = waiting.get_mut(&id)
                && needs.remove(&proved)
                && needs.is_empty()
            {
                ready.push_back(id);
            }
        }
    }
    for a in closed {
        if let Some(needs) = waiting.remove(&a.id)
            && !needs.is_empty()
        {
            a.standing = Standing::Unsupported {
                why: format!(
                    "missing, unsupported or cyclic prerequisites: {}",
                    needs.into_iter().collect::<Vec<_>>().join(", ")
                ),
            };
        }
    }
}
