//! Exercise the installed binary and hand the original responses to the same
//! verifier used before a registered PASS. Only the full run adds BD-027.
use fwaste_verify::e2e::{ExpectedStep, check_registered, expectations, scenarios};
use fwaste_wire::canonical::from_strict_json;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{collections::BTreeMap, env, fmt::Write, path::Path, process::Command};

struct Visit {
    run: String,
    lines: Vec<String>,
    steps: Vec<ExpectedStep>,
    outputs: BTreeMap<String, String>,
}

impl Visit {
    fn replay(&self) -> Result<usize, String> {
        let captures: BTreeMap<_, _> = self
            .lines
            .iter()
            .map(|line| {
                let row: Value = serde_json::from_str(line).unwrap();
                let name = row["step"].as_str().unwrap().to_owned();
                let body = format!("{line}\n{}", self.outputs[&name]);
                (name, body.into_bytes())
            })
            .collect();
        check_registered(
            &self.lines.join("\n"),
            &self.run,
            "GATE-SCOPE-02",
            &self.steps,
            |name| captures.get(name).cloned().ok_or("missing reply".into()),
        )
    }

    fn alter(&mut self, name: &str, field: &str, value: Value) {
        let i = self
            .lines
            .iter()
            .position(|line| serde_json::from_str::<Value>(line).unwrap()["step"] == name)
            .unwrap();
        let mut step: Value = serde_json::from_str(&self.lines[i]).unwrap();
        let body = &self.outputs[name];
        let mut env: Value = serde_json::from_str(body).unwrap();
        let old = if let Some(path) = field.strip_prefix("response") {
            let slot = env.pointer_mut(path).unwrap();
            assert_ne!(*slot, value);
            *slot = value;
            let updated = format!("{env}\n");
            step["envelope_digest"] =
                json!(format!("sha256:{:x}", Sha256::digest(updated.as_bytes())));
            self.outputs.insert(name.to_owned(), updated)
        } else {
            let slot = step.pointer_mut(field).unwrap();
            assert_ne!(*slot, value);
            *slot = value;
            None
        };
        let original = std::mem::replace(&mut self.lines[i], step.to_string());
        assert!(self.replay().is_err(), "accepted {name} {field}");
        self.lines[i] = original;
        if let Some(body) = old {
            self.outputs.insert(name.to_owned(), body);
        }
    }

    fn relay(&self) {
        // Cargo prints a test name on the first line. Keep it out of the packet.
        let mut relay = String::new();
        for line in &self.lines {
            let row: Value = serde_json::from_str(line).unwrap();
            let name = row["step"].as_str().unwrap();
            write!(relay, "BD203-OUTPUT {name} ").unwrap();
            for byte in self.outputs[name].bytes() {
                write!(relay, "{byte:02x}").unwrap();
            }
            relay.push('\n');
        }
        println!("\n{relay}{}", self.lines.join("\n"));
    }
}

#[test]
fn an_empty_installation_recovers_the_quoted_offer_and_rejects_changed_provenance() {
    let run = env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd203".into());
    let out = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("FWASTE_E2E_RUN_ID", &run)
        .env("FWASTE_WASTEDB_ROOT", "must-not-inherit-an-operator-path")
        .args([
            "-k",
            "10",
            "360",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-203/tour.py",
            "--packet",
            env!("CARGO_BIN_EXE_fwaste"),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let packet: Value = from_strict_json(&out.stdout).unwrap();
    let spec = &packet["registration"];
    let mut steps = expectations(&spec["steps"]).unwrap();
    let strings = |key: &str| serde_json::from_value::<Vec<String>>(spec[key].clone()).unwrap();
    assert_eq!(spec["id"], "e2e:bd-203");
    assert_eq!(spec["gate"], "GATE-SCOPE-02");
    assert_eq!(spec["milestone"], "M0");
    let inputs = strings("inputs");
    let argv = strings("argv");
    let select = |inputs: &[String], steps: &[ExpectedStep]| {
        scenarios::check_selection("e2e:bd-203", "GATE-SCOPE-02", "M0", &argv, inputs, steps)
    };
    assert_eq!(steps.len(), 40);
    select(&inputs, &steps).unwrap();
    assert!(
        select(&inputs[1..], &steps).is_err(),
        "missing known answers"
    );
    assert!(select(&inputs, &steps[1..]).is_err(), "missing triage");
    steps.truncate(31);
    assert!(select(&inputs, &steps).is_err(), "missing ledger");
    let mut visit = Visit {
        run,
        steps,
        lines: serde_json::from_value(packet["lines"].clone()).unwrap(),
        outputs: serde_json::from_value(packet["outputs"].clone()).unwrap(),
    };
    assert_eq!(visit.outputs.len(), 31);
    assert_eq!(visit.replay(), Ok(31));
    // Recompute each substituted response digest. Merely checking the line
    // count, exit or cached SHA would miss a plausible but different tour.
    for (name, path, replacement) in [
        ("bare-triage", "/duration_ms", json!(1001)),
        (
            "bare-triage",
            "/next_actions/0/argv/2",
            json!("2026-02-30T00:00:00Z"),
        ),
        ("units", "/command", json!("fwaste robot-docs units")),
        (
            "tour",
            "response/result/examples/e124/scope",
            json!("pilot"),
        ),
        ("schema", "response/result/verbs/0/built", json!(false)),
        ("short-tons", "response/result/from/unit", json!("t")),
        (
            "density-preview",
            "/next_actions/0/argv/6",
            json!("density"),
        ),
        ("pinned", "response/mandate", json!("another.grant")),
        ("example", "response/result/example/name", json!("copy")),
        ("unapproved", "/exit_code", json!(0)),
        (
            "approved",
            "response/result/plan/commit_supported",
            json!(true),
        ),
        ("offer", "response/as_of", json!("2026-12-19T00:00:01Z")),
        (
            "swap",
            "response/result/sidecar_root_digest",
            json!(format!("sha256:{}", "0".repeat(64))),
        ),
        (
            "same-answer",
            "response/result/density_claim/bundle_digest",
            json!(format!("sha256:{}", "0".repeat(64))),
        ),
        ("stale-pack", "/refusal_codes/0", json!("FWASTE-REF-205")),
        (
            "restored",
            "response/result/knowledge/estimation",
            json!("measured"),
        ),
        ("flat-8500", "response/result/action", json!("accept")),
        (
            "normal-6177",
            "response/result/first_profitable_price_per_st",
            json!("61.77"),
        ),
    ] {
        visit.alter(name, path, replacement);
    }
    assert_eq!(visit.replay(), Ok(31));
    if env::var_os("FWASTE_E2E_CARD_STEP").is_some() {
        visit.relay();
    }
}
