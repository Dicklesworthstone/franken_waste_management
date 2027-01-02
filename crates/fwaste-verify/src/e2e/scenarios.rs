//! Independent requirements for the reviewed scenario scripts. Keep the
//! runner's private registration separate: matching a proposal never approves it.
//! Both the runner and the offline reader compare against this inventory.

use super::{ExpectedStep, expectations, registered::checked_lines};
use fwaste_core::registry::{self, NextDef};
use fwaste_wire::canonical::from_strict_json;
use serde_json::{Value, json};

pub(super) mod atlas;
pub(super) mod bootstrap;
pub(super) mod calibration;
pub mod capacity;
pub(super) mod diagnostics;
pub(super) mod f3;
pub(super) mod forecast;
pub(super) mod install;
pub(super) mod mirror;
pub(super) mod outage;
pub(super) mod paid_stop;
pub(super) mod quotes;
pub(super) mod regional;
pub(super) mod site;
pub(super) mod source;
pub mod texas;
pub(super) mod trace;
pub(super) mod twin;

/// Reproducible public response commitment, also checkable when the private
/// capture directory is no longer mounted alongside the signed log.
pub(super) struct Answer {
    pub(super) step: Value,
    pub(super) digest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scenario {
    pub task: &'static str,
    pub command: &'static str,
    pub gate: &'static str,
    pub milestone: &'static str,
    pub inputs: &'static [&'static str],
    pub prerequisites: &'static [(&'static str, &'static str)],
}

const CARD: &str = "crates/fwaste-verify/tests/golden/thin_trace_card.json";
const CASES: &str = "tests/e2e/bd-239/insertion.py";
const REFUSALS: &str = "registries/refusals.toml";

pub(crate) static REVIEWED: &[Scenario] = &[
    Scenario {
        task: "BD-001",
        command: "e2e:bd-001",
        gate: "GATE-DATA-02",
        milestone: "M0",
        inputs: mirror::INPUTS,
        prerequisites: &[("BD-000", "GATE-DATA-01")],
    },
    Scenario {
        task: "BD-016",
        command: "e2e:bd-016",
        gate: "GATE-LEDGER-01",
        milestone: "M0",
        inputs: &[
            "registries/verbs.toml",
            REFUSALS,
            "tests/e2e/bd-202/case.json",
            "tests/e2e/bd-202/check.py",
            "tests/e2e/step_log.py",
            "tests/e2e/bd-027/cargo_wait.sh",
            "tests/e2e/bd-202/run.sh",
        ],
        prerequisites: &[("BD-015", "GATE-LEDGER-01")],
    },
    Scenario {
        task: "BD-018",
        command: "e2e:bd-018",
        gate: "GATE-DATA-02",
        milestone: "M0",
        inputs: &[
            "registries/verbs.toml",
            REFUSALS,
            "tests/e2e/gate-data-02/monthly.json",
            "tests/e2e/gate-data-02/check.py",
            "tests/e2e/step_log.py",
            "tests/e2e/bd-027/cargo_wait.sh",
        ],
        prerequisites: &[("BD-015", "GATE-LEDGER-01"), ("BD-001", "e2e:bd-001")],
    },
    Scenario {
        task: "BD-037",
        command: "e2e:bd-037",
        gate: "GATE-SURF-01",
        milestone: "M0",
        inputs: source::INPUTS,
        prerequisites: &[
            ("BD-001", "e2e:bd-001"),
            ("BD-003", "GATE-TWIN-09 (M0 arm)"),
            ("BD-004", "GATE-DATA-02"),
            ("BD-005", "GATE-DATA-03"),
            ("BD-018", "e2e:bd-018"),
            ("BD-030", "GATE-SURF-01"),
            ("BD-033", "GATE-AUTH-01"),
        ],
    },
    Scenario {
        task: "BD-038",
        command: "e2e:bd-038",
        gate: "GATE-SURF-01",
        milestone: "M0",
        inputs: twin::INPUTS,
        prerequisites: &[
            ("BD-016", "e2e:bd-016"),
            ("BD-033", "GATE-AUTH-01"),
            ("BD-037", "e2e:bd-037"),
            ("BD-043", "KA-WST-76"),
            ("BD-043", "KA-WST-92"),
        ],
    },
    Scenario {
        task: "BD-039",
        command: "e2e:bd-039",
        gate: "GATE-SURF-01",
        milestone: "M0",
        inputs: diagnostics::INPUTS,
        prerequisites: &[
            ("BD-030", "GATE-SURF-01"),
            ("BD-033", "GATE-AUTH-01"),
            ("BD-043", "KA-WST-76"),
            ("BD-043", "KA-WST-92"),
        ],
    },
    Scenario {
        task: "BD-140a",
        command: "e2e:bd-140a",
        gate: "GATE-TWIN-01",
        milestone: "M1",
        inputs: capacity::INPUTS,
        prerequisites: &[
            ("BD-043", "KA-WST-76"),
            ("BD-043", "KA-WST-92"),
            ("BD-005", "GATE-DATA-03"),
        ],
    },
    Scenario {
        task: "BD-200",
        command: "e2e:bd-200",
        gate: "GATE-DATA-05",
        milestone: "M0",
        inputs: outage::INPUTS,
        prerequisites: &[
            ("BD-000", "GATE-DATA-01"),
            ("BD-001", "e2e:bd-001"),
            ("BD-002", "e2e:bd-002"),
            ("BD-003", "GATE-TWIN-09 (M0 arm)"),
            ("BD-004", "GATE-DATA-02"),
            ("BD-005", "GATE-DATA-03"),
            ("BD-006", "GATE-DATA-05"),
            ("BD-037", "e2e:bd-037"),
        ],
    },
    Scenario {
        task: "BD-202",
        command: "e2e:bd-202",
        gate: "GATE-LEDGER-01",
        milestone: "M0",
        inputs: &[
            "registries/verbs.toml",
            REFUSALS,
            "tests/e2e/bd-202/case.json",
            "tests/e2e/bd-202/check.py",
            "tests/e2e/step_log.py",
            "tests/e2e/bd-027/cargo_wait.sh",
        ],
        prerequisites: &[
            ("BD-011", "GATE-CORE-03"),
            ("BD-012", "GATE-CORE-01"),
            ("BD-013", "GATE-CLAIM-01"),
            ("BD-015", "GATE-LEDGER-01"),
            ("BD-016", "e2e:bd-016"),
            ("BD-017", "GATE-SUB-ADMIT-01"),
            ("BD-017", "GATE-SUB-STABLE-01"),
            ("BD-018", "e2e:bd-018"),
            ("BD-033", "GATE-AUTH-01"),
        ],
    },
    Scenario {
        task: "BD-027",
        command: "e2e:bd-027",
        gate: "GATE-SCOPE-02",
        milestone: "M0",
        inputs: &[CARD, REFUSALS],
        prerequisites: &[
            ("BD-012", "GATE-CORE-01"),
            ("BD-015", "GATE-LEDGER-01"),
            ("BD-021", "GATE-VERIFY-01"),
        ],
    },
    Scenario {
        task: "BD-203",
        command: "e2e:bd-203",
        gate: "GATE-SCOPE-02",
        milestone: "M0",
        inputs: &[
            "registries/ka.toml",
            "registries/ka.lock",
            "registries/verbs.toml",
            "tests/e2e/gate-decide-01-m0-arm/e124.json",
            "tests/e2e/bd-203/tour.py",
            "tests/e2e/bd-203/offers.py",
            "tests/e2e/bd-203/relay.py",
            "tests/e2e/bd-238/replay.py",
            "tools/decision_checks/e124.py",
            "tools/decision_checks/measurement.py",
            "tests/e2e/harness.py",
            "tests/e2e/step_log.py",
            "tests/e2e/bd-027/card_check.js",
            "tests/e2e/bd-027/check_trace.py",
            CARD,
            REFUSALS,
        ],
        prerequisites: &[
            ("BD-014", "GATE-CORE-02"),
            ("BD-014", "GATE-CORE-03"),
            // BD-024 standing requires the complete §57.12 set, including this row.
            ("BD-024", "KA-WST-60"),
            ("BD-025", "GATE-SCOPE-02"),
            ("BD-027", "e2e:bd-027"),
            ("BD-030", "GATE-SURF-01"),
            ("BD-031", "GATE-SURF-01"),
            ("BD-032", "GATE-SURF-01"),
            ("BD-050", "GATE-MAT-01"),
            ("BD-084a", "GATE-DECIDE-01 (M0 arm)"),
            ("BD-238", "e2e:bd-238"),
        ],
    },
    Scenario {
        task: "BD-227",
        command: "e2e:bd-227",
        gate: "GATE-TWIN-01",
        milestone: "M1",
        inputs: f3::INPUTS,
        prerequisites: &[("BD-011", "GATE-CORE-03"), ("BD-012", "GATE-CORE-01")],
    },
    Scenario {
        task: "BD-228",
        command: "e2e:bd-228",
        gate: "GATE-TWIN-01",
        milestone: "M1",
        inputs: regional::INPUTS,
        prerequisites: &[
            ("BD-227", "e2e:bd-227"),
            ("BD-018", "e2e:bd-018"),
            ("BD-040b", "GATE-TWIN-09 (M1 arm)"),
            ("BD-140a", "e2e:bd-140a"),
        ],
    },
    Scenario {
        task: "BD-229",
        command: "e2e:bd-229",
        gate: "GATE-TWIN-01",
        milestone: "M1",
        inputs: f3::PAIR_INPUTS,
        prerequisites: &[("BD-227", "e2e:bd-227")],
    },
    Scenario {
        task: "BD-230",
        command: "e2e:bd-230",
        gate: "GATE-TWIN-01",
        milestone: "M1",
        inputs: bootstrap::INPUTS,
        prerequisites: &[("BD-012", "GATE-CORE-01")],
    },
    Scenario {
        task: "BD-231",
        command: "e2e:bd-231",
        gate: "GATE-TWIN-06",
        milestone: "M1",
        inputs: texas::COMPARISON,
        prerequisites: &[("BD-012", "GATE-CORE-01")],
    },
    Scenario {
        task: "BD-232",
        command: "e2e:bd-232",
        gate: "GATE-TWIN-06",
        milestone: "M1",
        inputs: texas::COVER,
        prerequisites: &[("BD-231", "e2e:bd-231")],
    },
    Scenario {
        task: "BD-238",
        command: "e2e:bd-238",
        gate: "GATE-DECIDE-01",
        milestone: "M0",
        inputs: &[
            "tests/e2e/gate-decide-01-m0-arm/e124.json",
            "tests/e2e/bd-238/replay.py",
            "tests/e2e/bd-238/wasm.ts",
            "tests/e2e/harness.py",
            "tests/e2e/step_log.py",
            "tools/decision_checks/e124.py",
            "web/src/engines.ts",
            "web/src/wasm.ts",
            "web/src/wasi.ts",
            REFUSALS,
        ],
        prerequisites: &[("BD-012", "GATE-CORE-01"), ("BD-030", "GATE-SURF-01")],
    },
    Scenario {
        task: "BD-239",
        command: "e2e:bd-239",
        gate: "GATE-ROUTE-01",
        milestone: "M1",
        inputs: &[CASES, REFUSALS],
        prerequisites: &[("BD-012", "GATE-CORE-01"), ("BD-015", "GATE-LEDGER-01")],
    },
    Scenario {
        task: "BD-240",
        command: "e2e:bd-240",
        gate: "GATE-TWIN-08",
        milestone: "M1",
        inputs: site::INPUTS,
        prerequisites: &[("BD-030", "GATE-SURF-01")],
    },
    Scenario {
        task: "BD-241",
        command: "e2e:bd-241",
        gate: "GATE-TWIN-06",
        milestone: "M1",
        inputs: atlas::INPUTS,
        prerequisites: &[("BD-011", "GATE-CORE-03")],
    },
];

pub(crate) fn by_command(command: &str) -> Option<&'static Scenario> {
    REVIEWED.iter().find(|s| s.command == command)
}

/// Recheck original outputs against a compiled scenario without a runner key.
/// This diagnostic cannot select a registration, issue a record or establish approval.
pub fn replay(
    command: &str,
    run: &str,
    stream: &str,
    read_capture: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<usize, String> {
    let spec = by_command(command).ok_or("no reviewed inventory for that command")?;
    super::check_registered(stream, run, spec.gate, &spec.steps()?, read_capture)
}

/// A changed proposal may still be inspected. Even a new approval of a
/// shortened list must not let a partial scenario run as the full command.
pub fn check_selection(
    command: &str,
    gate: &str,
    milestone: &str,
    argv: &[String],
    inputs: &[String],
    steps: &[ExpectedStep],
) -> Result<(), String> {
    let Some(spec) = by_command(command) else {
        return crate::plan::scenarios::require_inventory(command);
    };
    let script = format!("tests/e2e/{}/run.sh", spec.task.to_ascii_lowercase());
    let launch = match spec.task {
        "BD-001" => mirror::ARGV.to_vec(),
        "BD-018" => vec!["bash", "tests/e2e/gate-data-02/bd-018.sh", "--registered"],
        // The standalone modes also accept operator-selected inputs or seeds.
        "BD-016" | "BD-039" | "BD-140a" | "BD-200" | "BD-227" | "BD-228" | "BD-229" | "BD-230"
        | "BD-231" | "BD-232" => {
            vec!["bash", script.as_str(), "--registered"]
        }
        _ => vec!["bash", script.as_str()],
    };
    if gate != spec.gate || milestone != spec.milestone || argv != launch || inputs != spec.inputs {
        return Err(format!(
            "{command} needs {} at {} with {} and inputs {:?}",
            spec.gate,
            spec.milestone,
            launch.join(" "),
            spec.inputs
        ));
    }
    let expected = spec.steps()?;
    if steps != expected {
        let i = steps
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| steps.len().min(expected.len()));
        return Err(format!(
            "{command} requires {} ordered steps, first difference at step {}",
            expected.len(),
            i + 1
        ));
    }
    Ok(())
}

impl Scenario {
    pub fn steps(&self) -> Result<Vec<ExpectedStep>, String> {
        let rows = match self.task {
            "BD-001" => mirror::steps(),
            "BD-018" => calibration::steps(),
            "BD-037" => source::inventory()?
                .into_iter()
                .map(|item| item.step)
                .collect(),
            "BD-038" => twin::steps()?,
            "BD-039" => diagnostics::inventory()?
                .into_iter()
                .map(|row| row.step)
                .collect(),
            "BD-140a" => capacity::steps(capacity::CLOCK),
            "BD-200" => outage::steps(),
            "BD-227" => f3::inventory()?.into_iter().map(|row| row.step).collect(),
            "BD-228" => regional::inventory()
                .into_iter()
                .map(|row| row.step)
                .collect(),
            "BD-229" => f3::pair_inventory()
                .into_iter()
                .map(|row| row.step)
                .collect(),
            "BD-230" => bootstrap::inventory()?
                .into_iter()
                .map(|row| row.step)
                .collect(),
            "BD-231" | "BD-232" => texas::inventory(self.task == "BD-232")
                .into_iter()
                .map(|row| row.step)
                .collect(),
            "BD-016" | "BD-202" => forecast::steps(self.task)?,
            "BD-240" => site::steps(),
            "BD-241" => atlas::steps(),
            "BD-239" => paid_stop(),
            "BD-238" => quotes::steps(),
            "BD-203" => {
                let mut rows = install::steps(install::CLOCK)?;
                rows.extend(thin_trace()?);
                rows
            }
            "BD-027" => thin_trace()?,
            _ => return Err(format!("{} has no step inventory", self.command)),
        };
        let steps = expectations(&Value::Array(rows))?;
        ExpectedStep::check_task(self.command, &steps)?;
        Ok(steps)
    }

    /// Read the runner's authenticated output. Only the independent runner
    /// sees the private captures and checks their original stdout and verbs.
    pub fn check_log(&self, stream: &str, checkout: &str) -> Result<(), String> {
        let first: Value = from_strict_json(stream.lines().next().ok_or("no steps")?.as_bytes())
            .map_err(|_| "malformed first scenario step")?;
        let run = first["run_id"].as_str().ok_or("missing scenario run id")?;
        let short = checkout.get(..12).ok_or("missing scenario checkout")?;
        let prefix = format!("{}-{short}-", self.command.replace(':', "-"));
        if !run
            .strip_prefix(&prefix)
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(format!(
                "run id does not identify {} at {checkout}",
                self.command
            ));
        }
        let expected = self.steps()?;
        let bound = super::registered::bind_clock(&expected, stream)?;
        checked_lines(stream, run, self.gate, &bound, &expected)?;
        Ok(())
    }
}

fn paid_stop() -> Vec<Value> {
    let mut steps = Vec::new();
    for name in paid_stop::CASES {
        let mut step = json!({
            "bead":"BD-239", "step":name, "verb":"reference.paid-stop",
            "command":format!("python3 -I -B {CASES} {name} --require-lift --wire"),
            "exit_code":0, "refusal_codes":[], "next_actions":[],
        });
        if name == "early" {
            step["exit_code"] = json!(7);
            step["refusal_codes"] = json!(["FWASTE-REF-815"]);
            step["next_actions"] = json!([{
                "kind":"human", "argv":[], "why":"Keep mandatory service and reschedule the lift."
            }]);
        }
        steps.push(step);
    }
    steps.push(json!({
        "bead":"BD-239", "step":"custody", "verb":null, "exit_code":0,
        "command":"cargo test -j 1 --locked -p fwaste-verify --test paid_stop -- --nocapture --test-threads 1",
        "refusal_codes":[], "next_actions":[],
    }));
    steps
}

fn thin_trace() -> Result<Vec<Value>, String> {
    let card: Value = from_strict_json(trace::GOLDEN).map_err(|_| "invalid BD-027 card")?;
    let endpoint = |k: &str| {
        card["airspace_cy"][k]
            .as_str()
            .ok_or("missing finite card interval")
    };
    let interval = format!("{}..{}", endpoint("lo")?, endpoint("hi")?);
    let mut steps = vec![json!({
        "bead":"BD-027", "step":"card_recomputed_independently", "verb":null, "exit_code":0,
        "command":format!("node tests/e2e/bd-027/card_check.js check {CARD}"),
        "refusal_codes":[], "next_actions":[],
    })];
    for (name, code, verb) in [
        (
            "the_card_matches_the_independently_computed_golden",
            None,
            None,
        ),
        (trace::ROOT, None, None),
        ("the_trace_replays_from_the_bundle_alone", None, None),
        (
            "the_trace_runs_from_ticket_to_a_verified_receipt",
            None,
            Some("verify.bundle"),
        ),
        (
            "a_point_decision_inside_the_flip_is_refused",
            Some(400),
            Some("trace.card"),
        ),
        (
            "a_reused_ticket_occurrence_reaches_the_caller_unchanged",
            Some(532),
            Some("trace.card"),
        ),
        (
            "lambda_per_ton_needs_a_measured_density",
            Some(170),
            Some("trace.card"),
        ),
        (
            "lambda_times_airspace_is_never_offered_as_the_opportunity_cost",
            Some(124),
            Some("trace.card"),
        ),
    ] {
        let mut row = json!({
            "bead":"BD-027", "step":name, "verb":verb, "exit_code":0,
            "command":format!("cargo test -j 1 --locked -p fwaste-verify --test thin_trace {name}"),
            "refusal_codes":[], "next_actions":[],
        });
        if let Some(code) = code {
            let r = registry::lookup(code).ok_or_else(|| format!("unknown refusal {code}"))?;
            let action = match r.next {
                NextDef::Human { text } => json!({"kind":"human","argv":[],"why":text}),
                NextDef::Cmd { argv, text } => {
                    let args: Vec<_> = argv
                        .iter()
                        .map(|arg| arg.replace("<dk>", &interval))
                        .collect();
                    json!({"kind":"cmd","argv":args,"why":text})
                }
            };
            row["exit_code"] = json!(r.exit);
            row["refusal_codes"] = json!([format!("FWASTE-REF-{code}")]);
            row["next_actions"] = json!([action]);
        }
        steps.push(row);
    }
    Ok(steps)
}
