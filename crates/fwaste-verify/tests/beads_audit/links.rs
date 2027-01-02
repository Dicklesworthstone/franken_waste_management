//! These rows close on five distinct whole-gate commands. A later signed
//! failure removes credit for one gate. None of the other four records change.
use super::*;
use std::collections::BTreeSet;

const IDS: [&str; 5] = ["base", "left", "right", "join", "separate"];
const GATES: [&str; 5] = [
    "GATE-VERIFY-01",
    "GATE-VERIFY-02",
    "GATE-SUB-QUAL-01",
    "GATE-SUB-SAFE-01",
    "GATE-DECIDE-01",
];
const EDGES: [(usize, usize); 4] = [(0, 1), (0, 2), (1, 3), (2, 3)];

fn rows(records: &Path) -> Vec<Value> {
    let mut tasks = Vec::new();
    for (i, name) in IDS.iter().copied().enumerate() {
        let gate = GATES[i];
        let record = record(
            records,
            name,
            gate,
            &format!("gate:{gate}"),
            json!({"kind":"pass"}),
            RUNNER_SEED,
        );
        let mut task = bead(
            name,
            &format!("BD-98{i} closure"),
            "closed",
            &format!("{gate} (M0 arm)"),
            false,
            &format!("gate_record:{record}"),
            None,
        );
        task["dependencies"] = json!([]);
        tasks.push(task);
    }
    for (from, to) in EDGES {
        tasks[to]["dependencies"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"blocks","issue_id":IDS[to],"depends_on_id":IDS[from]}));
    }
    tasks[4]["dependencies"] = json!([{"type":"related","depends_on_id":"base"}]);
    tasks
}

fn save(path: &Path, tasks: &[Value]) {
    let data = tasks
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(path, data).unwrap();
}

fn check(root: &Path, tasks: &[Value]) -> Audit {
    let input = root.join("tracker.jsonl");
    save(&input, tasks);
    audit(
        &input,
        root,
        Some(Records {
            dir: &root.join("records"),
            trust: &trust(),
        }),
    )
    .unwrap()
}

fn failed(a: &Audit) -> Vec<&str> {
    let mut rejected: Vec<_> = a.unsupported().iter().map(|b| b.id.as_str()).collect();
    rejected.sort();
    rejected
}

#[test]
fn a_withdrawal_reaches_exactly_the_descendants_once() {
    // Independent transitive closure by intermediate vertex, including
    // length-zero paths. No dependence on export order or audit results.
    let mut reaches = [[false; IDS.len()]; IDS.len()];
    for (i, row) in reaches.iter_mut().enumerate() {
        row[i] = true;
    }
    for (from, to) in EDGES {
        reaches[from][to] = true;
    }
    for via in 0..IDS.len() {
        let downstream = reaches[via];
        for row in &mut reaches {
            if row[via] {
                for (target, reachable) in row.iter_mut().zip(downstream) {
                    *target |= reachable;
                }
            }
        }
    }
    for (withdrawn, expected) in reaches.iter().enumerate() {
        let dir = fresh("diamond");
        let records = dir.0.join("records");
        let mut tasks = rows(&records);
        assert!(failed(&check(&dir.0, &tasks)).is_empty());
        let expected: BTreeSet<_> = IDS
            .into_iter()
            .zip(expected)
            .filter_map(|(id, &affected)| affected.then_some(id))
            .collect();
        let gate = GATES[withdrawn];
        let command = format!("gate:{gate}");
        record_at(
            &records,
            "withdrawn",
            gate,
            &command,
            json!({"kind":"fail","detail":"new failure"}),
            RUNNER_SEED,
            (CHECKOUT, "2027-01-16T08:00:00Z"),
        );
        for _ in 0..2 {
            let a = check(&dir.0, &tasks);
            assert_eq!(a.closed.len(), 5);
            let actual = failed(&a);
            assert_eq!(actual, expected.iter().copied().collect::<Vec<_>>());
            let Err(VerifyError::Refused(reason)) = beads::outcome(&a) else {
                panic!("withdrawn pass counted")
            };
            assert_eq!(reason.evidence.len(), expected.len());
            if withdrawn == 0 {
                unsupported(&a, "join", "left, right");
                assert_eq!(
                    reason
                        .evidence
                        .iter()
                        .filter(|e| e.starts_with("join "))
                        .count(),
                    1
                );
            }
            tasks.reverse();
            for b in &mut tasks {
                b["dependencies"].as_array_mut().unwrap().reverse();
            }
        }
        let recovered = record_at(
            &records,
            "recovered",
            gate,
            &command,
            json!({"kind":"pass"}),
            RUNNER_SEED,
            (CHECKOUT, "2027-01-17T08:00:00Z"),
        );
        // A later success still needs the recovered citation.
        assert_eq!(failed(&check(&dir.0, &tasks)).len(), expected.len());
        tasks[withdrawn]["close_reason"] = json!(format!("gate_record:{recovered}"));
        assert!(failed(&check(&dir.0, &tasks)).is_empty());
    }
}

#[test]
fn every_level_of_a_closed_epic_needs_real_support() {
    let dir = fresh("epics");
    let mut tasks = rows(&dir.0.join("records"));
    tasks[3]["dependencies"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"parent-child","depends_on_id":"inner"}));
    tasks.push(json!({"id":"outer","issue_type":"epic","status":"closed"}));
    tasks.push(json!({"id":"inner","issue_type":"epic","status":"closed",
        "dependencies":[{"type":"parent-child","depends_on_id":"outer"}]}));
    assert!(failed(&check(&dir.0, &tasks)).is_empty());
    let absent = ["inner", "join", "left", "outer", "right"];
    let mut reopened = tasks.clone();
    reopened[0]["status"] = json!("open");
    assert_eq!(failed(&check(&dir.0, &reopened)), absent);
    reopened.remove(0);
    assert_eq!(failed(&check(&dir.0, &reopened)), absent);
    let mut cycle = tasks.clone();
    cycle[5]["dependencies"] = json!([{"type":"parent-child","depends_on_id":"inner"}]);
    assert_eq!(failed(&check(&dir.0, &cycle)), ["inner", "outer"]);
    // Only a mix of link types completes this cycle.
    tasks[0]["dependencies"] = json!([{"type":"blocks","depends_on_id":"outer"}]);
    let a = check(&dir.0, &tasks);
    assert_eq!(
        failed(&a),
        ["base", "inner", "join", "left", "outer", "right"]
    );
    assert!(standing(&a, "separate").stands());
}

#[test]
fn ambiguous_tracker_links_are_usage_errors() {
    let d = fresh("bad-links");
    let path = d.0.join("bad-export");
    let bad = |name: &str, text: String| {
        std::fs::write(&path, text).unwrap();
        let result = audit(&path, &d.0, None);
        assert!(
            matches!(result, Err(VerifyError::Usage(_))),
            "{name}: {result:?}"
        );
    };
    let mut row = json!({"id":"a","status":"closed"});
    bad("duplicate id", format!("{row}\n{row}"));
    bad("overwritten dependency",r#"{"id":"a","status":"closed","dependencies":[{"type":"blocks","depends_on_id":"b"}],"dependencies":[]}"#.into());
    for invalid in [
        json!("b"),
        json!([{"type":"blocks"}]),
        json!([{"type":"blocks","issue_id":"wrong","depends_on_id":"b"}]),
        json!([{"depends_on_id":"b"}]),
        json!([{"type":"parent-child","depends_on_id":"one"},{"type":"parent-child","depends_on_id":"two"}]),
    ] {
        row["dependencies"] = invalid;
        bad("links", row.to_string());
    }
}
