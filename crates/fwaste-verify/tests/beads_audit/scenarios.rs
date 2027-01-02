//! Test-only trust, signatures and run ids. A signed synthetic log exercises
//! the offline verifier. Actual script captures are checked by the runner.
#![cfg(test)]

use super::history::{body, pass};
use super::selection::pin;
use super::*;
use std::collections::BTreeSet;

struct Case {
    p: Planted,
    task: String,
    spec: Value,
    candidate: Value,
    header: String,
    steps: Vec<Value>,
    approvals: Value,
    prerequisites: Vec<Value>,
}

impl Case {
    fn new(script: &str) -> Self {
        Self::with_join(script, false)
    }

    fn with_join(script: &str, changed_join: bool) -> Self {
        let mut p = planted();
        // Use a scenario-only directory. The other fixture has unrelated
        // rejected attempts signed by an author outside this trust file.
        p.records = p.root.join("scenario-records");
        std::fs::create_dir(&p.records).unwrap();
        let out = Command::new("timeout")
            .args([
                "-k",
                "10",
                "30",
                "python3",
                "-I",
                "-B",
                script,
                "--registration",
            ])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        let spec: Value = serde_json::from_slice(&out.stdout).unwrap();
        let command = spec["id"].as_str().unwrap();
        let directory = script
            .strip_prefix("tests/e2e/")
            .unwrap()
            .split_once('/')
            .unwrap()
            .0;
        let expected = match directory {
            "gate-data-02" => "bd-018",
            other => other,
        };
        assert_eq!(command, format!("e2e:{expected}"), "{script}");
        // A letter after the number keeps its case: BD-140a.
        let task = command.replacen("e2e:bd-", "BD-", 1);
        let mut approvals = json!({});
        let mut prerequisites = Vec::new();
        let mut commands = vec![command.to_string()];
        let deps: &[(&str, &str)] = match task.as_str() {
            "BD-001" => &[("BD-000", "GATE-DATA-01")],
            "BD-018" => &[("BD-015", "GATE-LEDGER-01"), ("BD-000", "GATE-DATA-01")],
            "BD-240" => &[("BD-030", "GATE-SURF-01")],
            "BD-140a" | "BD-241" => &[("BD-011", "GATE-CORE-03")],
            "BD-227" | "BD-228" | "BD-229" => {
                &[("BD-011", "GATE-CORE-03"), ("BD-012", "GATE-CORE-01")]
            }
            "BD-230" | "BD-231" | "BD-232" => &[("BD-012", "GATE-CORE-01")],
            "BD-238" => &[("BD-012", "GATE-CORE-01"), ("BD-030", "GATE-SURF-01")],
            "BD-239" => &[("BD-012", "GATE-CORE-01"), ("BD-015", "GATE-LEDGER-01")],
            "BD-027" => &[
                ("BD-012", "GATE-CORE-01"),
                ("BD-015", "GATE-LEDGER-01"),
                ("BD-021", "GATE-VERIFY-01"),
            ],
            _ => panic!("unexpected scenario {task}"),
        };
        for &(id, gate) in deps {
            commands.push(format!("gate:{gate}"));
            let reason = pass(&p, id, gate);
            approvals[id] = json!({(gate):pin(&p,id)});
            prerequisites.push(bead(id, id, "closed", gate, false, &reason, None));
        }
        if matches!(task.as_str(), "BD-018" | "BD-229" | "BD-232") {
            // A prerequisite scenario needs its own signed header and steps.
            let (prior, gate, import) = if task == "BD-018" {
                (
                    "BD-001",
                    "GATE-DATA-02",
                    Self::new("tests/e2e/bd-001/registered.py"),
                )
            } else if task == "BD-232" {
                ("BD-231", "GATE-TWIN-06", texas_case(false, false))
            } else {
                ("BD-227", "GATE-TWIN-01", f3_case(false))
            };
            let prior_command = import.spec["id"].as_str().unwrap();
            let log = import.log(&import.steps);
            let mut signed_body = import.candidate;
            signed_body["log"] = json!(digest(LOG_KIND, log.as_bytes()));
            let id = signed_with_log(&p.records, prior, signed_body, RUNNER_SEED, log.as_bytes());
            let reason = format!("gate_record:{id}");
            approvals[prior] = json!({(prior_command):pin(&p,prior)});
            prerequisites.push(bead(prior, prior, "closed", gate, false, &reason, None));
            commands.push(prior_command.to_owned());
        }
        if deps.len() == 1 && deps[0].1 != "GATE-CORE-01" {
            // A single prerequisite still needs a trusted, unrelated record for the swap test.
            commands.push("gate:GATE-CORE-01".into());
        }
        let trust = json!({
            "format":gates::TRUST_FORMAT,
            "runners":[{"runner":RUNNER, "key":public(RUNNER_SEED), "from":"2026-12-01T00:00:00Z", "until":"2027-06-01T00:00:00Z"}],
            "commands":commands,
        });
        std::fs::write(&p.trust_file, to_canonical_bytes(&trust).unwrap()).unwrap();

        let mut header = String::new();
        let mut files = Vec::new();
        let mut inputs = BTreeSet::new();
        for path in spec["inputs"].as_array().unwrap() {
            let path = path.as_str().unwrap();
            let d = if path == "bin/fwaste-mirror" {
                // This test only signs a log. There is no executable on this
                // path in the checkout and no assertion of actual execution.
                digest("gate_input", b"synthetic runner executable identity")
            } else if path.ends_with("/tx_joined.csv") {
                if changed_join {
                    digest("gate_input", b"substitute join\n")
                } else {
                    "sha256:64579c4fbf1b83494daf18eb9d1918e5afc12aff1f550b6ae16c2758ddef9201"
                        .to_owned()
                }
            } else if path == "retained/mi.rswl/known-from.txt" {
                digest("gate_input", b"2026-12-02T00:00:00Z\n")
            } else if matches!(
                path,
                "retained/mi.rswl/rights.json" | "retained/mi.rswl/table4.csv"
            ) {
                digest(
                    "gate_input",
                    format!("synthetic input for {path}").as_bytes(),
                )
            } else {
                digest("gate_input", &std::fs::read(root().join(path)).unwrap())
            };
            header.push_str(&format!("input {path} {d}\n"));
            inputs.insert(d.clone());
            files.push((path, d));
        }
        let policy = json!({"format":"fwaste.gaterun_commands.v1","commands":[spec]});
        let registration = digest("gate_commands", &to_canonical_bytes(&policy).unwrap());
        let manifest = json!({"registration":registration,"files":files});
        let named = digest(
            "gate_input_manifest",
            &to_canonical_bytes(&manifest).unwrap(),
        );
        header.push_str(&format!("registration {registration}\nmanifest {named}\n"));
        inputs.insert(named);
        let mut candidate = body(&p, deps[0].0);
        candidate["command"] = json!(command);
        for k in ["gate", "class", "rung", "milestone"] {
            candidate[k] = spec[k].clone();
        }
        candidate["inputs"] = json!(inputs);
        let mut steps = spec["steps"].as_array().unwrap().clone();
        for (index, row) in steps.iter_mut().enumerate() {
            row.as_object_mut().unwrap().remove("verb");
            row.as_object_mut().unwrap().remove("usage_error");
            row["log"] = json!("ADR-VER-04");
            row["gate"] = spec["gate"].clone();
            row["run_id"] = json!(format!(
                "{}-{}-42",
                command.replace(':', "-"),
                &CHECKOUT[..12]
            ));
            row["duration_ms"] = json!(10);
            let hash = if task == "BD-027" && matches!(index, 0 | 1 | 3) {
                Sha256::digest(include_bytes!("../golden/thin_trace_card.json"))
            } else {
                Sha256::digest(row.to_string().as_bytes())
            };
            row["envelope_digest"] = json!(format!("sha256:{hash:x}"));
            if task == "BD-001" && index == 0 {
                row["envelope_digest"] = json!(
                    "sha256:4058015c34d7db80f2e234cc80d6cd32f5988ea98177065843dea21d7e96923d"
                );
            }
        }
        Self {
            p,
            task,
            spec,
            candidate,
            header,
            steps,
            approvals,
            prerequisites,
        }
    }

    fn log(&self, rows: &[Value]) -> String {
        let mut text = self.header.clone();
        for row in rows {
            text.push_str(&row.to_string());
            text.push('\n');
        }
        text
    }

    fn run(&self, name: &str, log: &str, deps: &[Value], selected: bool) -> (i32, Envelope) {
        self.run_ordered(name, log, deps, selected, false)
    }

    fn run_ordered(
        &self,
        name: &str,
        log: &str,
        deps: &[Value],
        selected: bool,
        dependencies_first: bool,
    ) -> (i32, Envelope) {
        let mut b = self.candidate.clone();
        b["log"] = json!(digest(LOG_KIND, log.as_bytes()));
        let id = signed_with_log(&self.p.records, name, b, RUNNER_SEED, log.as_bytes());
        let approved = pin(&self.p, name);
        let command = self.spec["id"].as_str().unwrap();
        let mut approvals = self.approvals.clone();
        approvals[&self.task] = json!({(command):approved});
        let mut tasks = vec![bead(
            &self.task,
            &self.task,
            "closed",
            "GATE-VERIFY-02",
            false,
            &format!("gate_record:{id}"),
            None,
        )];
        tasks.extend_from_slice(deps);
        if dependencies_first {
            tasks.reverse();
        }
        approvals
            .as_object_mut()
            .unwrap()
            .retain(|key, _| tasks.iter().any(|b| b["id"] == *key));
        let pins = self.p.root.join("approved.json");
        std::fs::write(&pins, to_canonical_bytes(&approvals).unwrap()).unwrap();
        std::fs::write(
            &self.p.issues,
            tasks
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        let mut args = vec![
            "beads",
            "audit",
            s(&self.p.issues),
            "--records",
            s(&self.p.records),
            "--trust",
            s(&self.p.trust_file),
        ];
        if selected {
            args.extend(["--plans", s(&pins)]);
        }
        verify(name, &args)
    }

    fn inspect_record(&self, name: &str) -> (i32, Envelope) {
        verify(
            &format!("{name}-inspect"),
            &[
                "record",
                s(&self.p.records.join(name)),
                "--gate",
                self.spec["gate"].as_str().unwrap(),
                "--checkout",
                CHECKOUT,
                "--trust",
                s(&self.p.trust_file),
            ],
        )
    }

    fn check_record(&self, name: &str) -> (i32, Envelope) {
        verify(
            &format!("{name}-record"),
            &[
                "record",
                s(&self.p.records.join(name)),
                "--gate",
                self.spec["gate"].as_str().unwrap(),
                "--checkout",
                CHECKOUT,
                "--trust",
                s(&self.p.trust_file),
                "--candidate",
                &pin(&self.p, name),
            ],
        )
    }
}

#[track_caller]
fn refused((exit, env): (i32, Envelope), reason: &str) {
    assert_eq!(exit, 8, "{env:?}");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-537");
    assert!(
        env.refusals[0].evidence.join(" ").contains(reason),
        "{reason}: {env:?}"
    );
    assert!(!env.next_actions.is_empty());
}

#[test]
fn a_named_gate_and_a_shorter_description_cannot_replace_the_plan() {
    let p = planted();
    let cited = pass(&p, "quality", "GATE-SUB-QUAL-01");
    let pin = pin(&p, "quality");
    for (task, why) in [
        ("BD-001", "e2e:bd-001"),
        ("BD-002", "weekly"),
        ("BD-009", "GATE-SUB-SAFE-01"),
        ("BD-084", "GATE-DECIDE-01 (M1 arm)"),
        ("BD-024", "KA-WST-64c"),
        ("BD-152", "dated signed record"),
        ("BD-016", "e2e:bd-016"),
        ("BD-018", "e2e:bd-018"),
        ("BD-037", "e2e:bd-037"),
        ("BD-038", "e2e:bd-038"),
        ("BD-039", "e2e:bd-039"),
        ("BD-140a", "e2e:bd-140a"),
        ("BD-200", "e2e:bd-200"),
        ("BD-043", "KA-WST-76"),
        ("BD-202", "e2e:bd-202"),
        ("BD-203", "e2e:bd-203"),
        ("BD-227", "e2e:bd-227"),
        ("BD-228", "e2e:bd-228"),
        ("BD-229", "e2e:bd-229"),
        ("BD-230", "e2e:bd-230"),
        ("BD-231", "e2e:bd-231"),
        ("BD-232", "e2e:bd-232"),
        ("BD-238", "e2e:bd-238"),
        ("BD-239", "e2e:bd-239"),
        ("BD-240", "e2e:bd-240"),
        ("BD-241", "e2e:bd-241"),
    ] {
        let claim = bead(
            task,
            task,
            "closed",
            "GATE-SUB-QUAL-01",
            false,
            &cited,
            None,
        );
        std::fs::write(&p.issues, claim.to_string()).unwrap();
        let plans = p.root.join("chosen.json");
        std::fs::write(&plans, json!({(task):{"GATE-SUB-QUAL-01":pin}}).to_string()).unwrap();
        refused(
            verify(
                &format!("substitution-{task}"),
                &[
                    "beads",
                    "audit",
                    s(&p.issues),
                    "--records",
                    s(&p.records),
                    "--trust",
                    s(&p.trust_file),
                    "--plans",
                    s(&plans),
                ],
            ),
            why,
        );
    }
}

#[test]
fn a_withdrawal_crosses_from_a_tracker_link_to_an_implicit_review_requirement() {
    let c = Case::new("tests/e2e/bd-239/replay.py");
    let log = c.log(&c.steps);
    let mut deps = c.prerequisites.clone();
    let core = deps.iter_mut().find(|b| b["id"] == "BD-012").unwrap();
    core["dependencies"] = json!([{"type":"blocks","depends_on_id":"unavailable"}]);
    for reverse in [false, true] {
        let (exit, env) =
            c.run_ordered(&format!("withdrawn-{reverse}"), &log, &deps, true, reverse);
        assert_eq!(exit, 8, "{env:?}");
        let r = &env.refusals[0];
        assert_eq!(r.code, "FWASTE-REF-537");
        assert_eq!(r.evidence.len(), 2);
        assert!(
            r.evidence
                .iter()
                .any(|e| e.starts_with("BD-012 ") && e.contains("unavailable"))
        );
        assert!(
            r.evidence
                .iter()
                .any(|e| e.starts_with("BD-239 ") && e.contains("BD-012"))
        );
    }
    // The selected script still needs its own input even when the only
    // tracker edge points in the opposite direction.
    let mut cycle = c.prerequisites.clone();
    let core = cycle.iter_mut().find(|b| b["id"] == "BD-012").unwrap();
    core["dependencies"] = json!([{"type":"blocks","depends_on_id":"BD-239"}]);
    refused(c.run("mixed-cycle", &log, &cycle, true), "cyclic");
    let (exit, env) = c.run("dependencies-restored", &log, &c.prerequisites, true);
    assert_eq!(exit, 0, "{env:?}");
    assert_eq!(env.result.unwrap()["standing"], 3);
}

#[test]
fn selected_scenarios_require_their_own_signed_run_and_verified_prerequisites() {
    for script in [
        "tests/e2e/bd-001/registered.py",
        "tests/e2e/gate-data-02/check.py",
        "tests/e2e/bd-238/replay.py",
        "tests/e2e/bd-239/replay.py",
        "tests/e2e/bd-240/replay.py",
        "tests/e2e/bd-241/replay.py",
        "tests/e2e/bd-027/check_trace.py",
    ] {
        let c = Case::new(script);
        let log = c.log(&c.steps);
        let (exit, env) = c.run("all-checks", &log, &c.prerequisites, true);
        assert_eq!(exit, 0, "{env:?}");
        let report = env.result.unwrap();
        assert_eq!(report["plans_checked"], true);
        assert_eq!(report["standing"], c.prerequisites.len() + 1);
        assert_eq!(report["closures"][0]["records"][0]["check"], c.spec["id"]);
        assert_eq!(c.check_record("all-checks").0, 0);
        let (exit, inspected) = c.inspect_record("all-checks");
        assert_eq!(exit, 0, "{inspected:?}");
        assert_eq!(inspected.result.unwrap()["counts"], true);
        refused(
            c.run("no-selection", &log, &c.prerequisites, false),
            "--plans",
        );
        for i in 0..c.prerequisites.len() {
            let mut deps = c.prerequisites.clone();
            let missing = deps.remove(i);
            refused(
                c.run(&format!("without-{i}"), &log, &deps, true),
                missing["id"].as_str().unwrap(),
            );
        }
        let mut deps = c.prerequisites.clone();
        let other = deps.get(1).cloned().unwrap_or_else(|| {
            let reason = pass(&c.p, "foreign", "GATE-CORE-01");
            bead(
                "BD-012",
                "BD-012",
                "closed",
                "GATE-CORE-01",
                false,
                &reason,
                None,
            )
        });
        assert_ne!(deps[0]["id"], other["id"]);
        deps[0]["close_reason"] = other["close_reason"].clone();
        deps[0]["description"] = other["description"].clone();
        refused(
            c.run("borrowed-prerequisite", &log, &deps, true),
            "lacks verified prerequisites",
        );
    }
}

#[test]
fn the_m0_calibration_is_a_fixture_and_never_the_m1_exit() {
    let mut c = Case::new("tests/e2e/gate-data-02/check.py");
    let log = c.log(&c.steps);
    assert_eq!(c.steps.len(), 21);
    let (exit, env) = c.run_ordered("fixture", &log, &c.prerequisites, true, true);
    assert_eq!(exit, 0, "{env:?}");
    assert_eq!(env.result.unwrap()["standing"], c.prerequisites.len() + 1);
    for date in ["M0", "M1"] {
        let (exit, env) = verify(
            &format!("fixture-{date}"),
            &[
                "gates",
                "--milestone",
                date,
                "--records",
                s(&c.p.records),
                "--trust",
                s(&c.p.trust_file),
            ],
        );
        assert_eq!(exit, 0, "{env:?}");
        let view = env.result.unwrap();
        assert_eq!(view["rejected"], json!([]));
        let withheld = view["not_counting"].as_array().unwrap();
        assert!(
            withheld
                .iter()
                .any(|a| a["dir"] == "BD-001" && a["why"] == "not a whole-gate run")
        );
        assert!(
            withheld
                .iter()
                .any(|a| a["dir"] == "fixture" && a["why"] == "not a whole-gate run")
        );
        if date == "M1" {
            let row = view["gates"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["gate"] == "GATE-DATA-02")
                .unwrap();
            assert_eq!(row["records"], json!([]));
        } else {
            assert!(
                view["fixture_only"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["task"] == "BD-018" && row["counts"] == false)
            );
        }
    }
    for (name, rows) in [("cli-only", &c.steps[6..]), ("ledger-only", &c.steps[..6])] {
        refused(
            c.run(name, &c.log(rows), &c.prerequisites, true),
            "expected 21",
        );
    }
    let mut changed = c.steps.clone();
    changed.swap(9, 10);
    refused(
        c.run("retrieval", &c.log(&changed), &c.prerequisites, true),
        "step 10",
    );
    let foreign = log.replace("e2e-bd-018-0123456789ab-", "e2e-bd-018-ffffffffffff-");
    assert_ne!(log, foreign);
    refused(
        c.run("other-build", &foreign, &c.prerequisites, true),
        "run id",
    );
    c.candidate["milestone"] = json!("M1");
    let (exit, env) = c.run("later", &log, &c.prerequisites, true);
    assert_eq!(exit, 8, "{env:?}");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-537");
    let (exit, env) = c.check_record("later");
    assert_eq!(exit, 8, "{env:?}");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
}

#[test]
fn the_archive_record_needs_the_selected_mirror_and_a_complete_reconciliation() {
    let c = Case::new("tests/e2e/bd-001/registered.py");
    let log = c.log(&c.steps);
    assert_eq!(c.steps.len(), 12);
    let (exit, env) = c.run_ordered("ok", &log, &c.prerequisites, true, true);
    assert_eq!(exit, 0, "{env:?}");
    for (name, changed, why) in [
        ("no-repeat", c.log(&c.steps[..4]), "expected 12"),
        ("no-controls", c.log(&c.steps[..6]), "expected 12"),
        (
            "no-binary",
            log.replace("input bin/fwaste-mirror ", "input other-mirror "),
            "bin/fwaste-mirror",
        ),
        (
            "no-inventory",
            log.replace("BD-000/WARC.sha256 ", "BD-000/report.json "),
            "WARC.sha256",
        ),
    ] {
        assert_ne!(log, changed);
        refused(c.run(name, &changed, &c.prerequisites, true), why);
    }
    let mut stale = c.steps.clone();
    stale[0]["envelope_digest"] = json!(digest("different_inventory", b"later release"));
    refused(
        c.run("changed-release", &c.log(&stale), &c.prerequisites, true),
        "admitted December inventory",
    );
    let mut stale = c.steps.clone();
    stale[1]["command"] = json!("fwaste-mirror snapshots --store other");
    refused(
        c.run("other-store", &c.log(&stale), &c.prerequisites, true),
        "step 2",
    );
}

fn f3_case(pairs: bool) -> Case {
    let (driver, reference, count) = if pairs {
        (
            "tests/e2e/bd-229/pair_replay.py",
            "tests/e2e/bd-229/pair_reference.py",
            293,
        )
    } else {
        (
            "tests/e2e/bd-227/registered.py",
            "tests/e2e/bd-227/reference.py",
            257,
        )
    };
    computed_case(driver, reference, count)
}

fn computed_case(driver: &str, reference: &str, count: usize) -> Case {
    let mut c = Case::new(driver);
    // Test signatures only. Compute expectations from the Python evaluator.
    // The installed mirror must be exercised separately by the runner.
    let out = Command::new("timeout")
        .args(["-k", "10", "125", "python3", "-I", "-B", reference])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut pins: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(c.steps.len(), count);
    for row in &mut c.steps {
        let expected = pins.remove(row["step"].as_str().unwrap()).unwrap();
        row["envelope_digest"] = json!(expected);
    }
    assert!(pins.is_empty());
    c
}

#[test]
fn f3_needs_the_complete_roster_exercise_and_both_core_records() {
    let c = f3_case(false);
    let log = c.log(&c.steps);
    let (exit, outcome) = c.run("correct-f3", &log, &c.prerequisites, true);
    assert_eq!(exit, 0, "{outcome:?}");
    assert_eq!(c.inspect_record("correct-f3").0, 0);
    assert_eq!(c.check_record("correct-f3").0, 0);
    refused(
        c.run("no-wire", &log, &c.prerequisites[1..], true),
        "BD-011",
    );
    refused(
        c.run("no-core", &log, &c.prerequisites[..1], true),
        "BD-012",
    );
    for (i, other) in [
        (0, 226),
        (225, 226),
        (231, 0),
        (247, 248),
        (253, 247),
        (255, 254),
        (256, 255),
    ] {
        let mut changed = c.steps.clone();
        let digest = &c.steps[other]["envelope_digest"];
        assert_ne!(changed[i]["envelope_digest"], *digest);
        changed[i]["envelope_digest"] = digest.clone();
        let name = format!("different-answer-{i}");
        refused(
            c.run(&name, &c.log(&changed), &c.prerequisites, true),
            &format!("step {} (", i + 1),
        );
        for (exit, env) in [c.inspect_record(&name), c.check_record(&name)] {
            assert_eq!(exit, 8, "{env:?}");
            assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
        }
    }
    let mut short = c.steps.clone();
    short.remove(225);
    refused(
        c.run("short-f3", &c.log(&short), &c.prerequisites, true),
        "order-226",
    );
    let mut duplicate = c.steps.clone();
    duplicate[1] = duplicate[0].clone();
    refused(
        c.run("twice-f3", &c.log(&duplicate), &c.prerequisites, true),
        "step 2",
    );
}

#[test]
fn table_record_requires_the_selected_observation_all_controls_and_dialect_evidence() {
    // Test signatures only. The pins come from the independent Table 4
    // summary and the Python refusal calculations at this synthetic cut.
    let mut c = Case::new("tests/e2e/bd-140a/installed.py");
    assert_eq!(c.steps.len(), 6);
    let known = "2026-12-02T00:00:00Z";
    for row in &mut c.steps {
        row["command"] = json!(
            row["command"]
                .as_str()
                .unwrap()
                .replace("<known-from>", known)
        );
        let pin = match row["step"].as_str().unwrap() {
            "table" | "reordered" | "recover" => {
                "1e67013f1319579805948aa2e984be8d716efd94e7278f47a6c0fa9013e7dede"
            }
            "backdated" => "2a9ab50589af1bce185ca4de5bab9148c0d04df8390e569d7c4924e5bad3b1d4",
            "changed" => "317036596678bea25242890f251e6ea38522361e976333c3f485fddc1d302393",
            "stale" => "3b983c7e177832dad2bec6d890904ef9421c5d0fb2b488ebf8dbee65c9a48e85",
            other => panic!("unexpected control {other}"),
        };
        row["envelope_digest"] = json!(format!("sha256:{pin}"));
    }
    let original = c.log(&c.steps);
    let (exit, env) = c.run("table", &original, &[], true);
    assert_eq!(exit, 8, "{env:?}");
    let evidence = env.refusals[0].evidence.join(" ");
    for missing in ["KA-WST-76", "KA-WST-92", "BD-005"] {
        assert!(evidence.contains(missing), "{evidence}");
    }
    assert_eq!(c.inspect_record("table").0, 0);
    assert_eq!(c.check_record("table").0, 0);
    let mut swapped = c.steps.clone();
    swapped[3]["envelope_digest"] = c.steps[4]["envelope_digest"].clone();
    for (name, attack, why) in [
        ("no-table-recovery", c.log(&c.steps[..5]), "recover"),
        ("wrong-refusal", c.log(&swapped), "step 4"),
        (
            "moved-observation",
            original.replace(known, "2026-12-02T00:00:01Z"),
            "observation",
        ),
        (
            "before-publication",
            original.replace(known, "2026-03-10T23:59:59Z"),
            "observation",
        ),
    ] {
        assert_ne!(attack, original);
        refused(c.run(name, &attack, &[], true), why);
        for (status, report) in [c.inspect_record(name), c.check_record(name)] {
            assert_eq!(status, 8, "{report:?}");
            assert_eq!(report.refusals[0].code, "FWASTE-REF-536");
        }
    }
}

#[test]
fn regional_record_binds_the_archive_both_states_and_recovery_but_cannot_stand_alone() {
    let c = computed_case(
        "tests/e2e/bd-228/replay.py",
        "tests/e2e/bd-228/expected.py",
        27,
    );
    // The signature and every original response agree. The two core
    // records alone still establish none of the four direct prerequisites.
    let log = c.log(&c.steps);
    let (exit, outcome) = c.run("regional", &log, &c.prerequisites, true);
    assert_eq!(exit, 8, "{outcome:?}");
    let why = outcome.refusals[0].evidence.join(" ");
    for task in ["BD-227", "BD-018", "BD-040b", "BD-140a"] {
        assert!(why.contains(task), "{why}");
    }
    assert_eq!(c.inspect_record("regional").0, 0);
    assert_eq!(c.check_record("regional").0, 0);

    // Sign the changed logs again. Whole-record authentication alone
    // cannot detect a substituted answer or an omitted recovery.
    for (i, other) in [
        (0, 21),
        (2, 4),
        (11, 10),
        (15, 22),
        (16, 23),
        (18, 19),
        (20, 24),
        (25, 18),
        (26, 17),
    ] {
        let mut changed = c.steps.clone();
        let digest = &c.steps[other]["envelope_digest"];
        assert_ne!(changed[i]["envelope_digest"], *digest);
        changed[i]["envelope_digest"] = digest.clone();
        let name = format!("wrong-region-{i}");
        refused(
            c.run(&name, &c.log(&changed), &c.prerequisites, true),
            &format!("step {} (", i + 1),
        );
        for (status, env) in [c.inspect_record(&name), c.check_record(&name)] {
            assert_eq!(status, 8, "{env:?}");
            assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
        }
    }
    refused(
        c.run(
            "no-restoration",
            &c.log(&c.steps[..26]),
            &c.prerequisites,
            true,
        ),
        "restore-cap",
    );
    let mut changed = c.steps.clone();
    let command = changed[15]["command"]
        .as_str()
        .unwrap()
        .replace("2026-01-04", "2026-03-11");
    assert_ne!(changed[15]["command"], command);
    changed[15]["command"] = json!(command);
    refused(
        c.run("later-cut", &c.log(&changed), &c.prerequisites, true),
        "step 16",
    );
}

#[test]
fn pair_count_replay_needs_the_roster_record_and_every_draw_in_order() {
    let c = f3_case(true);
    let log = c.log(&c.steps);
    let (exit, result) = c.run("pairs", &log, &c.prerequisites, true);
    assert_eq!(exit, 0, "{result:?}");
    assert_eq!(c.inspect_record("pairs").0, 0);
    assert_eq!(c.check_record("pairs").0, 0);
    refused(
        c.run("no-roster", &log, &c.prerequisites[..2], true),
        "BD-227",
    );
    refused(
        c.run("no-ancestor", &log, &c.prerequisites[1..], true),
        "BD-011",
    );
    for (i, other) in [
        (0, 20),
        (39, 40),
        (79, 80),
        (100, 60),
        (289, 40),
        (291, 290),
        (292, 291),
    ] {
        let mut changed = c.steps.clone();
        let digest = &c.steps[other]["envelope_digest"];
        assert_ne!(changed[i]["envelope_digest"], *digest);
        changed[i]["envelope_digest"] = digest.clone();
        let name = format!("wrong-pair-answer-{i}");
        refused(
            c.run(&name, &c.log(&changed), &c.prerequisites, true),
            &format!("step {} (", i + 1),
        );
        for (exit, env) in [c.inspect_record(&name), c.check_record(&name)] {
            assert_eq!(exit, 8, "{env:?}");
            assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
        }
    }
    let mut missing = c.steps.clone();
    missing.remove(289);
    refused(
        c.run("missing-swap", &c.log(&missing), &c.prerequisites, true),
        "swap-18-19",
    );
    let mut duplicate = c.steps.clone();
    duplicate[1] = duplicate[0].clone();
    refused(
        c.run("repeat-order", &c.log(&duplicate), &c.prerequisites, true),
        "step 2",
    );
    let mut foreign = c.steps.clone();
    foreign[0]["command"] = json!("fwaste-mirror twin-f3-eval --markets /dev/stdin");
    refused(
        c.run("ordinary-run", &c.log(&foreign), &c.prerequisites, true),
        "step 1",
    );
}

#[test]
fn exact_bootstrap_requires_its_own_calculation_refusal_recovery_and_core_record() {
    let mut c = Case::new("tests/e2e/bd-230/replay.py");
    // Original reply digests from the Python registered run. The verifier
    // reconstructs the answers from market blocks, without these constants.
    let success = "sha256:a90c4cafca5477a4b155961e44b4449b0ab9da1bf7a461f88743776f27c16148";
    let refusal = "sha256:639eade67392419d79651dfada29e303bbf292588a31505bf30dbab3431317b3";
    assert_eq!(c.steps.len(), 3);
    for (step, pin) in c.steps.iter_mut().zip([success, refusal, success]) {
        step["envelope_digest"] = json!(pin);
    }
    let log = c.log(&c.steps);
    let (exit, outcome) = c.run("full-law", &log, &c.prerequisites, true);
    assert_eq!(exit, 0, "{outcome:?}");
    assert_eq!(c.inspect_record("full-law").0, 0);
    assert_eq!(c.check_record("full-law").0, 0);
    refused(c.run("no-core", &log, &[], true), "BD-012");
    for i in 0..3 {
        let mut changed = c.steps.clone();
        changed[i]["envelope_digest"] = json!(if i == 1 { success } else { refusal });
        let name = format!("another-law-{i}");
        refused(
            c.run(&name, &c.log(&changed), &c.prerequisites, true),
            "BD-230 bootstrap calculation",
        );
        for (exit, env) in [c.inspect_record(&name), c.check_record(&name)] {
            assert_eq!(exit, 8, "{env:?}");
            assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
        }
    }
    let mut repeated = c.steps.clone();
    repeated[1] = c.steps[0].clone();
    refused(
        c.run("replace-refusal", &c.log(&repeated), &c.prerequisites, true),
        "step 2",
    );
}

fn texas_case(cover: bool, changed: bool) -> Case {
    // Independent captures from the two installed comparisons. No CSV,
    // operator file or state capture is required by a worker-side audit.
    let (script, hashes): (&str, &[&str]) = if cover {
        (
            "tests/e2e/bd-232/cover.py",
            &[
                "6039dd203b4f3ea1da0dc0cb8958f3e970d3f70484383c0c27de68f2b09ffca0",
                "b225e31c3c88512de5b60bc53a25faed3b8b7cfaad971dd246614ee8624238ef",
                "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
                "b7a07d33ca68f4fd3ea1f5939bccfe3bf01ec64db81576734c2ac74bc5597e10",
                "7e5c34d0fa512589b23b8b22025c18f6370651611433f4d5b360382e2308eb03",
                "fa417fd8c392ca9e92a8ef74161b39651d53dfa82dacedea6c2478c3d2d33139",
                "e40d2dd7bd5431fd27d98d32f85f7a916eb878a3aa270d3d8721236999d6b7f1",
                "b9b3a0246a22ba8f90c7378ed3aab75bbe999b8f8a906773f9dd0b18d5002190",
                "bc1789bd6eb65579428dcfb67023ffc43a28956528d0228308c9c29e9f5d6cf7",
                "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
            ],
        )
    } else {
        (
            "tests/e2e/bd-231/replay.py",
            &[
                "6039dd203b4f3ea1da0dc0cb8958f3e970d3f70484383c0c27de68f2b09ffca0",
                "03e809374e510600ca8b1318dc6758a3d7dafeaf109352dae8d585b090e58c56",
                "00c18dfbdc032983c2a2e0728e3caee620a68b30afb46ca1b0c00a9349d45528",
                "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
                "ec83e231ba6ce93de24354750e284591accddef1d565563fb7da7f8c178e9474",
                "64218c4b21f0b2819c1a18779855c8cb09396706a156f2353341cb370a9345e5",
                "716eb781573fa4153d7a49f08d5dcaee60ec7f4d72e6e902c668053b08c90f15",
                "0cb55adc062ba20affba737f3b447777bfbdb0095a1b04e59c56a91b774f9eab",
                "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
            ],
        )
    };
    let mut case = Case::with_join(script, changed);
    assert_eq!(hashes.len(), case.steps.len());
    for (row, hash) in case.steps.iter_mut().zip(hashes) {
        row["envelope_digest"] = json!(format!("sha256:{hash}"));
    }
    case
}

#[test]
fn texas_records_bind_the_original_join_search_stress_and_recovery() {
    for (cover, prerequisite, label) in [
        (false, "BD-012", "BD-231 comparison"),
        (true, "BD-231", "BD-232 cover"),
    ] {
        let c = texas_case(cover, false);
        let log = c.log(&c.steps);
        let (exit, env) = c.run("checked", &log, &c.prerequisites, true);
        assert_eq!(exit, 0, "{env:?}");
        assert_eq!(c.check_record("checked").0, 0);
        refused(
            c.run(
                "no-prior",
                &log,
                &c.prerequisites[..c.prerequisites.len() - 1],
                true,
            ),
            prerequisite,
        );

        let mut changed = c.steps.clone();
        // Reuse a genuine but different refusal that has the same code,
        // command and status. A schema check alone would accept it.
        let i = changed.len() - 2;
        assert_eq!(changed[i]["refusal_codes"], changed[i - 1]["refusal_codes"]);
        assert_eq!(changed[i]["command"], changed[i - 1]["command"]);
        changed[i]["envelope_digest"] = c.steps[i - 1]["envelope_digest"].clone();
        refused(
            c.run("old-refusal", &c.log(&changed), &c.prerequisites, true),
            label,
        );
        assert_eq!(c.inspect_record("old-refusal").0, 8);
        let mut missing = c.steps.clone();
        missing.pop();
        refused(
            c.run("missing-recovery", &c.log(&missing), &c.prerequisites, true),
            "recover",
        );

        // Change the file hash, rebuild both the ordered manifest and
        // candidate, and sign all of it with the accepted test key.
        let stale = texas_case(cover, true);
        refused(
            stale.run(
                "fresh-approval",
                &stale.log(&stale.steps),
                &stale.prerequisites,
                true,
            ),
            "Texas comparison needs the registered",
        );
        assert_eq!(stale.check_record("fresh-approval").0, 8);
    }
}

#[test]
fn a_signed_trace_log_must_reproduce_the_public_card_three_times() {
    let c = Case::new("tests/e2e/bd-027/check_trace.py");
    for i in [0, 1, 3] {
        let mut changed = c.steps.clone();
        changed[i]["envelope_digest"] = json!(format!("sha256:{:x}", Sha256::digest(b"{}")));
        let label = format!("substituted-card-{i}");
        refused(
            c.run(&label, &c.log(&changed), &c.prerequisites, true),
            "reviewed trace card",
        );
        let (exit, env) = c.check_record(&label);
        assert_eq!(exit, 8);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
        assert!(
            env.refusals[0]
                .evidence
                .join(" ")
                .contains("reviewed trace card")
        );
    }
}

#[test]
fn a_quote_needs_both_consumers_and_the_m0_gate_arm() {
    let mut c = Case::new("tests/e2e/bd-238/replay.py");
    assert_eq!(c.steps.len(), 74);
    for (name, partial) in [
        ("native-only", &c.steps[..37]),
        ("browser-only", &c.steps[37..]),
    ] {
        refused(
            c.run(name, &c.log(partial), &c.prerequisites, true),
            "expected 74",
        );
    }
    let mut wrong = c.steps.clone();
    wrong[37] = wrong[0].clone();
    refused(
        c.run("crossed", &c.log(&wrong), &c.prerequisites, true),
        "step 38",
    );
    c.candidate["milestone"] = json!("M1");
    let (exit, env) = c.run("later-arm", &c.log(&c.steps), &c.prerequisites, true);
    assert_eq!(exit, 8, "{env:?}");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-537");
    let (exit, env) = c.check_record("later-arm");
    assert_eq!(exit, 8, "{env:?}");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
}

#[test]
fn fresh_signatures_do_not_excuse_changed_steps_or_crossed_input_headers() {
    let c = Case::new("tests/e2e/bd-239/replay.py");
    let log = c.log(&c.steps);
    let reject = |name: &str, changed: String, why: &str| {
        assert_ne!(log, changed);
        refused(c.run(name, &changed, &c.prerequisites, true), why);
        let (exit, env) = c.check_record(name);
        assert_eq!(exit, 8, "{name}: {env:?}");
        assert_eq!(env.refusals[0].code, "FWASTE-REF-536");
        let (exit, plain) = c.inspect_record(name);
        assert_eq!(exit, 8, "{name}: {plain:?}");
        assert_eq!(plain.refusals[0].code, "FWASTE-REF-536");
        assert_eq!(plain.refusals[0].evidence, env.refusals[0].evidence);
        assert!(!plain.next_actions.is_empty());
        assert!(
            env.refusals[0].evidence.join(" ").contains(why),
            "{name}: {env:?}"
        );
    };
    reject(
        "without-custody",
        c.log(&c.steps[..6]),
        "7 registered steps",
    );
    reject(
        "missing-terminator",
        log.strip_suffix('\n').unwrap().into(),
        "final line feed",
    );
    let mut reordered = c.steps.clone();
    reordered.swap(0, 1);
    reject("shuffled", c.log(&reordered), "step 1");
    for (name, field, value, why) in [
        (
            "other-run",
            "run_id",
            json!("e2e-bd-239-0123456789ab-100"),
            "run id",
        ),
        ("other-bead", "bead", json!("BD-027"), "step 5"),
        ("other-gate", "gate", json!("GATE-SCOPE-02"), "wrong log"),
        (
            "wrong-command",
            "command",
            json!("cargo test -j 1"),
            "step 5",
        ),
        ("lost-refusal", "refusal_codes", json!([]), "step 5"),
        ("lost-recovery", "next_actions", json!([]), "step 5"),
        ("wrong-exit", "exit_code", json!(0), "step 5"),
    ] {
        let mut rows = c.steps.clone();
        rows[4][field] = value;
        reject(name, c.log(&rows), why);
    }
    reject(
        "other-checkout",
        log.replace("e2e-bd-239-0123456789ab-", "e2e-bd-239-ffffffffffff-"),
        "run id",
    );
    reject(
        "wrong-input",
        log.replacen("insertion.py", "replay.py", 1),
        "insertion.py",
    );
    reject(
        "unbound",
        log.lines()
            .filter(|l| !l.starts_with("manifest "))
            .map(|l| format!("{l}\n"))
            .collect(),
        "manifest",
    );
    let registered = log
        .lines()
        .find_map(|l| l.strip_prefix("registration "))
        .unwrap();
    reject(
        "different-registration",
        log.replacen(registered, &digest("gate_commands", b"other policy"), 1),
        "approved manifest",
    );
}
