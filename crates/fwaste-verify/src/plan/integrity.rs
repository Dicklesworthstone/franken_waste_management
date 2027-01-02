//! Additional `GATE-REG-01` plan-consistency checks (BD-008; plan §60.3, v1.2 R03):
//! - zero multiple active revisions (duplicate row, duplicate revision heading, non-contiguous revisions) in Appendix K;
//! - zero conflicting duplicate formula definitions (`**D.<n>...**`) in Appendix D;
//! - zero §57 self-dependencies, dependency cycles, or dependencies on a strictly later milestone.

use super::{Bullet, Finding, Gate, MILESTONES, rank, word_milestone};
use std::collections::{BTreeMap, BTreeSet};

const BASE_MILESTONES: [(&str, &str); 6] = [
    ("57.2", "M0"),
    ("57.3", "M1"),
    ("57.4", "M2"),
    ("57.5", "M3"),
    ("57.6", "M2"),
    ("57.21", "M0"),
];

/// Appendix K must define each `KA-WST-nn` row once, number its revisions contiguously (`1..=max`),
/// and never declare two separate bullets with the same revision heading (multiple active revisions).
pub(super) fn check_appendix_k_revisions(bullets: &[Bullet], findings: &mut Vec<Finding>) {
    let mut row_seen = BTreeSet::new();
    let mut heading_seen = BTreeSet::new();
    let mut revisions_by_id: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();

    for b in bullets {
        if b.is_row() {
            if !row_seen.insert(b.heading.as_str()) {
                findings.push(Finding {
                    arm: "revisions",
                    detail: format!(
                        "Appendix K defines {} more than once (multiple active rev 1 rows)",
                        b.heading
                    ),
                });
            }
            revisions_by_id
                .entry(b.heading.as_str())
                .or_default()
                .insert(1);
            continue;
        }
        if let Some(rev) = b.revision {
            if rev <= 1 {
                findings.push(Finding {
                    arm: "revisions",
                    detail: format!(
                        "Appendix K heading {:?} declares revision {rev}; corrections start at rev 2",
                        b.heading
                    ),
                });
            }
            if !heading_seen.insert(b.heading.as_str()) {
                findings.push(Finding {
                    arm: "revisions",
                    detail: format!(
                        "Appendix K repeats revision heading {:?} (multiple active revisions)",
                        b.heading
                    ),
                });
            }
            for id in &b.ids {
                revisions_by_id.entry(id.as_str()).or_default().insert(rev);
            }
        }
    }

    for (id, revs) in revisions_by_id {
        if !revs.contains(&1) {
            findings.push(Finding {
                arm: "revisions",
                detail: format!("Appendix K has revisions {revs:?} for {id} without a rev 1 row"),
            });
            continue;
        }
        let max_rev = *revs.iter().next_back().unwrap_or(&1);
        for want in 1..=max_rev {
            if !revs.contains(&want) {
                findings.push(Finding {
                    arm: "revisions",
                    detail: format!(
                        "Appendix K for {id} skips revision {want} (revisions present: {revs:?})"
                    ),
                });
            }
        }
    }
}

/// Appendix D (`**D.<n>...**`) must define each numbered formula section at most once, with no
/// conflicting duplicate definition.
pub(super) fn check_appendix_d_formulas(plan: &str, findings: &mut Vec<Finding>) {
    let mut in_d = false;
    let mut seen: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (idx, line) in plan.lines().enumerate() {
        if line.starts_with("## Appendix D") {
            in_d = true;
            continue;
        }
        if in_d && line.starts_with("## ") {
            break;
        }
        if !in_d {
            continue;
        }
        let Some(rest) = line.strip_prefix("**D.") else {
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let after = &rest[digits.len()..];
        if !after.starts_with([' ', '.', '*']) {
            continue;
        }
        let formula_id = format!("D.{digits}");
        let line_no = idx + 1;
        if let Some((first_line, first_text)) = seen.get(&formula_id) {
            let kind = if first_text == line {
                "duplicate"
            } else {
                "conflicting duplicate"
            };
            findings.push(Finding {
                arm: "formulas",
                detail: format!(
                    "Appendix D line {line_no}: {kind} formula {formula_id} (first defined on line {first_line})"
                ),
            });
        } else {
            seen.insert(formula_id, (line_no, line.to_string()));
        }
    }
}

struct TaskRow<'a> {
    id: &'a str,
    group: &'a str,
    title: &'a str,
    deps: Vec<&'a str>,
    done: &'a str,
}

fn base_milestone(group: &str) -> Option<&'static str> {
    BASE_MILESTONES
        .iter()
        .find_map(|&(g, m)| (g == group).then_some(m))
}

fn parse_task_rows(plan: &str) -> Vec<TaskRow<'_>> {
    let mut out = Vec::new();
    let mut inside = false;
    let mut group: Option<&str> = None;
    for line in plan.lines() {
        if line.starts_with("## ") {
            inside = line.starts_with("## 57.");
            group = None;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(head) = line.strip_prefix("### ") {
            let tok = head.split_whitespace().next().unwrap_or("");
            group = base_milestone(tok).map(|_| tok);
            continue;
        }
        let Some(grp) = group else {
            continue;
        };
        if !line.starts_with("| BD-") {
            continue;
        }
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.len() < 4 {
            continue;
        }
        let deps = if cells[2] == "—" || cells[2].is_empty() {
            Vec::new()
        } else {
            cells[2]
                .split(',')
                .map(str::trim)
                .filter(|d| !d.is_empty())
                .collect()
        };
        out.push(TaskRow {
            id: cells[0],
            group: grp,
            title: cells[1],
            deps,
            done: cells[3],
        });
    }
    out
}

/// Extract explicit milestone annotations `(M0)`, `(M1.5)`, `at M2` from a task's "Done when" text,
/// matching `planning/beads_gen/gen.py`.
fn explicit_annotations(done: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for (i, _) in done.match_indices('(') {
        if let Some(rest) = done.get(i + 1..)
            && let Some(m) = MILESTONES
                .iter()
                .filter(|&&m| m != "Week 1" && m != "standing")
                .find(|&&m| rest.starts_with(m) && rest[m.len()..].starts_with(')'))
        {
            found.push(*m);
        }
    }
    for (i, _) in done.match_indices("at ") {
        let word_before = i == 0
            || !done[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if !word_before {
            continue;
        }
        if let Some(rest) = done.get(i + 3..)
            && let Some(m) = word_milestone(rest)
            && rest.starts_with(&m)
            && let Some(&canonical) = MILESTONES.iter().find(|&&x| x == m)
        {
            found.push(canonical);
        }
    }
    found
}

fn gate_ids_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in text.match_indices("GATE-") {
        if text[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
        {
            continue;
        }
        let raw: String = text[i..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
            .collect();
        let id = raw.trim_end_matches('-');
        if id.len() > 5 {
            out.push(id.to_string());
        }
    }
    out
}

fn is_qualified_done(done: &str) -> bool {
    let lower = done.to_ascii_lowercase();
    lower.contains(" arm")
        || lower.contains(" arms")
        || lower.contains("harness")
        || lower.contains("dry run")
        || lower.contains("first pass")
        || lower.contains("checkpoint")
        || lower.contains("on the m0")
        || lower.contains("on the m1")
        || lower.contains("on the m2")
        || lower.contains("on the m3")
        || lower.contains("on the m4")
        || lower.contains("decision recorded")
}

/// Check the full §57 task dependency graph:
/// - zero self-dependencies (`BD-xxx -> BD-xxx`),
/// - zero dependency cycles across all §57 tasks,
/// - zero dependencies on a strictly later milestone (using `planning/beads_gen/gen.py`'s milestone rule).
pub(super) fn check_task_dependencies(plan: &str, register: &[Gate], findings: &mut Vec<Finding>) {
    let rows = parse_task_rows(plan);
    if rows.is_empty() {
        return;
    }

    let mut gate_ms: BTreeMap<&str, Vec<&'static str>> = BTreeMap::new();
    for g in register {
        if let Some(&m) = MILESTONES
            .iter()
            .find(|&&m| m != "standing" && m == g.milestone)
        {
            gate_ms.entry(g.id.as_str()).or_default().push(m);
        }
    }

    // 1. Derive each task's milestone (`gen.py` lines 671..706).
    let mut ms: BTreeMap<&str, &'static str> = BTreeMap::new();
    let mut how: BTreeMap<&str, &'static str> = BTreeMap::new();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for row in &rows {
        let base = base_milestone(row.group).unwrap_or("M0");
        let ann = explicit_annotations(row.done);
        let gms: Vec<&'static str> = if row.id == "BD-002" {
            Vec::new()
        } else {
            let combined = format!("{} {}", row.title, row.done);
            gate_ids_in(&combined)
                .into_iter()
                .flat_map(|gid| gate_ms.get(gid.as_str()).cloned().unwrap_or_default())
                .collect()
        };
        let qualified = is_qualified_done(row.done);
        let (chosen, source) = if let Some(&earliest) = ann.iter().min_by_key(|&&m| rank(m)) {
            (earliest, "explicit")
        } else if !gms.is_empty() && gms.iter().all(|&m| m == "Week 1") {
            ("Week 1", "gate")
        } else if !gms.is_empty() && !qualified {
            let min_gate = *gms.iter().min_by_key(|&&m| rank(m)).expect("non-empty");
            let max_ms = if rank(base) >= rank(min_gate) {
                base
            } else {
                min_gate
            };
            (max_ms, "gate")
        } else {
            (base, "table")
        };
        ms.insert(row.id, chosen);
        how.insert(row.id, source);
        for &d in &row.deps {
            dependents.entry(d).or_default().push(row.id);
        }
    }

    loop {
        let mut changed = false;
        for row in &rows {
            if how.get(row.id) != Some(&"gate") {
                continue;
            }
            let Some(children) = dependents.get(row.id) else {
                continue;
            };
            let Some(low) = children
                .iter()
                .filter_map(|c| ms.get(c).copied())
                .min_by_key(|&m| rank(m))
            else {
                continue;
            };
            let base = base_milestone(row.group).unwrap_or("M0");
            let pulled = if rank(base) >= rank(low) { base } else { low };
            if rank(pulled) < rank(ms[row.id]) {
                ms.insert(row.id, pulled);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // 2. Self-dependencies and backward milestone dependencies.
    let mut indegree: BTreeMap<&str, usize> = rows.iter().map(|r| (r.id, 0usize)).collect();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for row in &rows {
        let mut seen_dep = BTreeSet::new();
        for &dep in &row.deps {
            if dep == row.id {
                findings.push(Finding {
                    arm: "dependencies",
                    detail: format!("§57 task {} depends on itself", row.id),
                });
                continue;
            }
            if !seen_dep.insert(dep) {
                continue;
            }
            if let Some(&dep_ms) = ms.get(dep) {
                let task_ms = ms[row.id];
                if rank(dep_ms) > rank(task_ms) {
                    findings.push(Finding {
                        arm: "dependencies",
                        detail: format!(
                            "§57 task {} ({task_ms}) depends on later-milestone task {dep} ({dep_ms})",
                            row.id
                        ),
                    });
                }
                adj.entry(dep).or_default().push(row.id);
                *indegree.entry(row.id).or_insert(0) += 1;
            }
        }
    }

    // 3. Whole-graph cycle check (Kahn's algorithm).
    let mut queue: Vec<&str> = indegree
        .iter()
        .filter_map(|(&id, &deg)| (deg == 0).then_some(id))
        .collect();
    let mut visited = 0usize;
    while let Some(node) = queue.pop() {
        visited += 1;
        if let Some(nexts) = adj.get(node) {
            for &nxt in nexts {
                let deg = indegree.get_mut(nxt).expect("registered node");
                *deg -= 1;
                if *deg == 0 {
                    queue.push(nxt);
                }
            }
        }
    }
    if visited < indegree.len() {
        let stuck: Vec<&str> = indegree
            .into_iter()
            .filter_map(|(id, deg)| (deg > 0).then_some(id))
            .collect();
        findings.push(Finding {
            arm: "dependencies",
            detail: format!("§57 task dependency cycle involves {stuck:?}"),
        });
    }
}
