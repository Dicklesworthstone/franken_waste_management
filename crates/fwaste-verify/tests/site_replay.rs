//! Contract tests only. A real build also needs the separately selected web inputs,
//! returned CLI and a browser. These synthetic reports can never authorize a release.
use fwaste_verify::e2e::{check_registered, expectations, scenarios};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::Command;

const COMMAND: &str = "e2e:bd-240";
const GATE: &str = "GATE-TWIN-08";

fn proposal() -> Value {
    let output = Command::new("timeout")
        .args([
            "-k",
            "10",
            "30",
            "python3",
            "-I",
            "-B",
            "-S",
            "tests/e2e/bd-240/replay.py",
            "--registration",
        ])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    serde_json::from_slice(&output.stdout).unwrap()
}

fn select(spec: &Value) -> Result<(), String> {
    scenarios::check_selection(
        COMMAND,
        GATE,
        "M1",
        &serde_json::from_value::<Vec<String>>(spec["argv"].clone()).unwrap(),
        &serde_json::from_value::<Vec<String>>(spec["inputs"].clone()).unwrap(),
        &expectations(&spec["steps"])?,
    )
}

#[test]
fn a_checked_checkout_needs_both_builds_and_all_controls() {
    let spec = proposal();
    assert_eq!(spec["id"], COMMAND);
    assert_eq!(spec["gate"], GATE);
    assert_eq!(spec["steps"].as_array().unwrap().len(), 15);
    select(&spec).unwrap();
    for i in 0..15 {
        let mut shortened = spec.clone();
        shortened["steps"].as_array_mut().unwrap().remove(i);
        assert!(select(&shortened).is_err());
    }
    let mut changed = spec.clone();
    changed["steps"][8]["command"] = json!("bun src/site-proof.ts --published");
    assert!(select(&changed).is_err());
    let mut missing = spec;
    missing["inputs"].as_array_mut().unwrap().pop();
    assert!(select(&missing).is_err());
}

// Unit-test one registered response at a time, including its newly computed digest.
// The scenario test above and the runner require the whole ordered inventory.
fn single(spec: &Value, step: &str, stdout: &str) -> Result<usize, String> {
    let expected = spec["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["step"] == step)
        .unwrap();
    let checks = expectations(&json!([expected]))?;
    let mut row = expected.clone();
    row.as_object_mut().unwrap().remove("verb");
    row["log"] = json!("ADR-VER-04");
    row["gate"] = json!(GATE);
    row["run_id"] = json!("local-site");
    row["duration_ms"] = json!(100);
    row["envelope_digest"] = json!(format!("sha256:{:x}", Sha256::digest(stdout)));
    let log = format!("{row}\n");
    check_registered(&log, "local-site", GATE, &checks, |name| {
        assert_eq!(name, step);
        Ok(format!("{log}{stdout}").into_bytes())
    })
}

#[test]
fn a_correct_digest_cannot_excuse_lost_links_or_the_wrong_map() {
    let spec = proposal();
    let level = "Built plan 1.2: 74 entries, 138,742 words, 1099 linked identifiers; 59 of 252 verbs, 248 refusals.\nVerified both engines, 894 landfill files and 0 aerial assets against the build inputs.\nChecked 74 indexed reader entries, 7081 internal references and the exact Markdown download.\n";
    let illustrated = level.replace("0 aerial", "1464 aerial");
    assert_eq!(single(&spec, "level-build", level).unwrap(), 1);
    assert_eq!(single(&spec, "illustrated-build", &illustrated).unwrap(), 1);
    assert!(single(&spec, "illustrated-build", level).is_err());
    for bad in [
        level.replace("7081", "7080"),
        level.replace("894", "893"),
        level.replace("74 entries", "73 entries"),
    ] {
        assert!(single(&spec, "level-build", &bad).is_err());
    }
    let success = "Everything works at http://127.0.0.1:8001\n";
    assert!(single(&spec, "level-smoke", success).is_err());
    let repeated =
        "ok   the map runs through the years and finds a landfill (1.0 s)\n".repeat(29) + success;
    assert!(single(&spec, "illustrated-smoke", &repeated).is_err());
}

#[test]
fn a_foreign_record_cannot_replace_a_reviewed_federal_file() {
    let spec = proposal();
    let sha = "1".repeat(64);
    let mut selected = json!({
        "count":1543,"revision":"2".repeat(40),"decisionRevision":"3".repeat(40),
        "kit":sha,"inputs":sha,"aerial":sha,"packages":{"package.json":sha,"bun.lock":sha},
        "engines":{"decision/engine.json":sha,"decision/engine.wasm":sha,"machine/landfill.js":sha,
                   "machine/landfill.wasm":sha,"machine/landfill.json":sha},
        "federal":{
            "fleet.json.br":"def388e13ca1c06c6300cb01103dd9c4d4f9fc8b0fd778d5e36dd14917476b76",
            "flown.json.br":"925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
            "rain.bin.br":"de9ac3855b614f202037f5457fca1c352b31c3ff44b3d82a2a6e6017100a94b2",
            "terrain.bin.br":"97a85a883b1c0221bb7fd2dddadfca45e5945942f2985f558362c82013b3e190"
        }
    });
    assert_eq!(single(&spec, "inputs", &selected.to_string()).unwrap(), 1);
    for key in [
        "fleet.json.br",
        "flown.json.br",
        "rain.bin.br",
        "terrain.bin.br",
        "unlisted.json",
    ] {
        let mut changed = selected.clone();
        changed["federal"][key] = json!(sha);
        assert!(single(&spec, "inputs", &changed.to_string()).is_err());
    }
    selected["engines"]["decision/engine.wasm"] = Value::Null;
    assert!(single(&spec, "inputs", &selected.to_string()).is_err());
}
