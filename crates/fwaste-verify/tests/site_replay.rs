//! Contract tests only. A real build also needs the separately selected web inputs,
//! returned CLI and a browser. These synthetic reports can never authorize a release.
use fwaste_verify::e2e::{check_registered, expectations, scenarios};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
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

// Recompute every digest, including those on changed outputs. The scenario test
// above and the runner separately require the whole ordered inventory.
fn responses(spec: &Value, steps: &[(&str, &str)]) -> Result<usize, String> {
    let mut expected = Vec::new();
    let mut log = String::new();
    let mut captures = BTreeMap::new();
    for &(step, stdout) in steps {
        let selected = spec["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["step"] == step)
            .unwrap();
        expected.push(selected);
        let mut row = selected.clone();
        row.as_object_mut().unwrap().remove("verb");
        row["log"] = json!("ADR-VER-04");
        row["gate"] = json!(GATE);
        row["run_id"] = json!("local-site");
        row["duration_ms"] = json!(100);
        row["envelope_digest"] = json!(format!("sha256:{:x}", Sha256::digest(stdout)));
        let line = format!("{row}\n");
        log.push_str(&line);
        assert!(
            captures
                .insert(step, format!("{line}{stdout}").into_bytes())
                .is_none()
        );
    }
    let checks = expectations(&json!(expected))?;
    check_registered(&log, "local-site", GATE, &checks, |name| {
        Ok(captures.remove(name).unwrap())
    })
}

fn single(spec: &Value, step: &str, stdout: &str) -> Result<usize, String> {
    responses(spec, &[(step, stdout)])
}

fn paired(spec: &Value, selection: &Value, step: &str, stdout: &str) -> Result<usize, String> {
    responses(spec, &[("inputs", &selection.to_string()), (step, stdout)])
}

const LEVEL: &str = "Built plan 1.2: 74 entries, 138,742 words, 1099 linked identifiers; 59 of 252 verbs, 248 refusals.\nVerified both engines, 894 landfill files and 0 aerial assets against the build inputs.\nChecked 74 indexed reader entries, 7081 internal references and the exact Markdown download.\n";

#[test]
fn a_correct_digest_cannot_excuse_lost_links_or_the_wrong_map() {
    let spec = proposal();
    let level = LEVEL;
    let selected = earlier();
    let check = |step: &str, raw: &str| paired(&spec, &selected, step, raw);
    let illustrated = level.replace("0 aerial", "1464 aerial");
    assert!(single(&spec, "level-build", level).is_err());
    assert_eq!(check("level-build", level).unwrap(), 2);
    assert_eq!(check("illustrated-build", &illustrated).unwrap(), 2);
    assert!(check("illustrated-build", level).is_err());
    for bad in [
        level.replace("7081", "7080"),
        level.replace("894", "893"),
        level.replace("74 entries", "73 entries"),
        level.replace("138,742 words", "138,741 words"),
        level.replace("1099 linked identifiers", "1098 linked identifiers"),
    ] {
        assert!(check("level-build", &bad).is_err());
    }
    let success = "Everything works at http://127.0.0.1:8001\n";
    assert!(check("level-smoke", success).is_err());
    let repeated =
        "ok   the map runs through the years and finds a landfill (1.0 s)\n".repeat(29) + success;
    assert!(check("illustrated-smoke", &repeated).is_err());
}

fn earlier() -> Value {
    let sha = "1".repeat(64);
    json!({
        "count":1543,"revision":"2".repeat(40),"decisionRevision":"3".repeat(40),
        "kit":sha,"inputs":sha,"packages":{
            "package.json":format!("{:x}",Sha256::digest(include_bytes!("../../../web/package.json"))),
            "bun.lock":format!("{:x}",Sha256::digest(include_bytes!("../../../web/bun.lock")))
        },
        "aerial":"de3cdd24b2c2c2aac5aa4d863a1a8940d27a44a6060a83a6e4f253fc22466d08",
        "engines":{"decision/engine.json":sha,"decision/engine.wasm":sha,"machine/landfill.js":sha,
                   "machine/landfill.wasm":sha,"machine/landfill.json":sha},
        "federal":{
            "fleet.json.br":"def388e13ca1c06c6300cb01103dd9c4d4f9fc8b0fd778d5e36dd14917476b76",
            "flown.json.br":"925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
            "rain.bin.br":"de9ac3855b614f202037f5457fca1c352b31c3ff44b3d82a2a6e6017100a94b2",
            "terrain.bin.br":"97a85a883b1c0221bb7fd2dddadfca45e5945942f2985f558362c82013b3e190"
        }
    })
}

fn nclimgrid() -> Value {
    let mut selected = earlier();
    selected["count"] = json!(1925);
    selected["aerial"] = json!("28c1ad0d26a99e2e1849d2214fdfa7d1a6c54d58a721f48218133e1133e14745");
    selected["federal"] = json!({
        "fleet.json.br":"c660d43587880794a55a5b3efdbc49d49e370ef0f4f98f794725f0ef3fed96b0",
        "flown.json.br":"925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
        "rain.bin.br":"044060dc85a99932a1ca224842b2dd3377f745d02450660d1bcd2868f3f65e2e",
        "terrain.bin.br":"f6cf34efc699943845ba369573995014bd88ab2948601a0c07bb24ca669dd612"
    });
    selected
}

fn daymet() -> Value {
    let mut selected = nclimgrid();
    selected["federal"]["fleet.json.br"] =
        json!("be0eb987ba74222f673720a01be0754e36f65977043d192549bc936fd5171fb8");
    selected["federal"]["rain.bin.br"] =
        json!("27df7fcad29ec3197dda990cc22919864f5dcbda8160a59f6db2aecc317e44dd");
    selected["federal"]["terrain.bin.br"] =
        json!("fe6ec7ed0d9233bcf262da20d9288b4eb102e7cf8aa5720c028073bd2b6daf83");
    selected
}

fn photographed() -> Value {
    let mut selected = daymet();
    selected["count"] = json!(9947);
    selected["aerial"] = json!("a3a9c407d7eb7e56284850a0c8da75df22ed1b527d831d1f9428152232ced99f");
    selected
}

fn releveled() -> Value {
    let mut selected = photographed();
    selected["count"] = json!(9846);
    selected["aerial"] = json!("018ebfd2334b986126c17c4daebd7a121dd5968b982eded651e2a6f1dab3f113");
    selected["federal"]["fleet.json.br"] =
        json!("819618a368a1106b6e9e48e664be6be27bbb2feb5d1422446a3ee0fbe1a8f4c4");
    selected["federal"]["rain.bin.br"] =
        json!("35c2ec351af2e595433378755e0e2a6dea9453990e6873fffaee1b125cc03eb1");
    selected["federal"]["terrain.bin.br"] =
        json!("0994d146edfbf886c31d219a1b05bc2ff69d0af0f7855f4e0978289400725ba6");
    selected
}

fn current() -> Value {
    let mut selected = releveled();
    selected["count"] = json!(10908);
    selected["aerial"] = json!("a5f88e4cbe9ad627399a873d6eb21e09f3d1866dcf4378553b0e615e1d88f30f");
    selected
}

fn editions() -> [Value; 6] {
    [
        earlier(),
        nclimgrid(),
        daymet(),
        photographed(),
        releveled(),
        current(),
    ]
}

#[test]
fn a_release_keeps_the_reviewed_packages_and_federal_files() {
    let spec = proposal();
    let sha = "1".repeat(64);
    for mut selected in editions() {
        assert_eq!(single(&spec, "inputs", &selected.to_string()).unwrap(), 1);
        for key in ["package.json", "bun.lock", "unlisted"] {
            let mut changed = selected.clone();
            changed["packages"][key] = json!(sha);
            assert!(single(&spec, "inputs", &changed.to_string()).is_err());
        }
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
}

#[test]
fn a_release_must_be_recognized_as_a_whole_even_when_the_images_match() {
    let spec = proposal();
    let new = current();
    // A new reviewed release in the builder must also get offline replay coverage.
    let release = include_str!("../../../web/src/release.ts");
    assert!(release.contains(&format!("const illustrated = {}", new["aerial"])));
    for (name, hash) in new["federal"].as_object().unwrap() {
        assert!(release.contains(&format!("\"{name}\": {hash}")));
    }
    let reviewed = editions();
    for selected in &reviewed {
        for other in &reviewed {
            if other == selected {
                continue;
            }
            for (name, hash) in other["federal"].as_object().unwrap() {
                if *hash != selected["federal"][name] {
                    let mut mixed = selected.clone();
                    mixed["federal"][name] = hash.clone();
                    assert!(single(&spec, "inputs", &mixed.to_string()).is_err());
                }
            }
            // Two editions share their photos, and two share all four federal
            // files. A swap can produce another reviewed selection.
            for key in ["count", "aerial", "federal"] {
                let mut mixed = selected.clone();
                mixed[key] = other[key].clone();
                assert_eq!(
                    single(&spec, "inputs", &mixed.to_string()).is_ok(),
                    reviewed.contains(&mixed)
                );
            }
        }
    }
}

#[test]
fn site_counts_and_test_coverage_follow_the_selected_edition() {
    let spec = proposal();
    let old = earlier();
    for (selected, sites, images, links, minimum) in [
        (nclimgrid(), "2297", 1846, "7159", 432),
        (daymet(), "4386", 1846, "7159", 434),
        (photographed(), "4386", 9868, "7159", 436),
        (releveled(), "4330", 9767, "7181", 476),
        (current(), "4330", 10829, "7181", 487),
    ] {
        let level = LEVEL.replace("894", sites).replace("7081", links);
        let illustrated = level.replace("0 aerial", &format!("{images} aerial"));
        let pictures = json!({"images":{"count":images,"sha256":selected["aerial"]}}).to_string();
        for (step, raw) in [
            ("level-build", &level),
            ("illustrated-build", &illustrated),
            ("pictures", &pictures),
        ] {
            assert_eq!(paired(&spec, &selected, step, raw).unwrap(), 2);
            assert!(paired(&spec, &old, step, raw).is_err());
        }
        assert!(paired(&spec, &selected, "level-build", LEVEL).is_err());
        for other in [1464, 1846, 9868, 9767, 10829] {
            if other != images {
                let wrong = level.replace("0 aerial", &format!("{other} aerial"));
                assert!(paired(&spec, &selected, "illustrated-build", &wrong).is_err());
                let report = json!({"images":{"count":other,"sha256":selected["aerial"]}});
                assert!(paired(&spec, &selected, "pictures", &report.to_string()).is_err());
            }
        }
        for mixed in [
            illustrated.replace(links, "7081"),
            illustrated.replace(sites, "894"),
        ] {
            assert!(paired(&spec, &selected, "illustrated-build", &mixed).is_err());
        }
        for other in ["2297", "4202", "4386", "4330"] {
            if other != sites {
                for (step, raw) in [("level-build", &level), ("illustrated-build", &illustrated)] {
                    assert!(paired(&spec, &selected, step, &raw.replace(sites, other)).is_err());
                }
            }
        }
        let mut tests = json!({"revision":selected["revision"], "pass":minimum,"fail":0,"skip":1,"log_sha256":"4".repeat(64)});
        assert_eq!(
            paired(&spec, &selected, "tests", &tests.to_string()).unwrap(),
            2
        );
        tests["pass"] = json!(minimum - 1);
        assert!(paired(&spec, &selected, "tests", &tests.to_string()).is_err());
    }
}
