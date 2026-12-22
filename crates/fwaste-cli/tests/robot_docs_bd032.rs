//! BD-032 integration tests: `fwaste robot-docs tour`, `nouns`, `units`, `refusals`, `study`
//! plus end-to-end execution of EVERY runnable command and drill embedded in those doc pages, and
//! `grammar::check_reference` validation over every command string they emit.

use fwaste_cli::grammar;
use fwaste_cli::verbs::VERBS;
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::Envelope;
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-bd032")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn run_fwaste(step: &str, cwd: &Path, args: &[String]) -> (i32, Envelope, Value) {
    let started = Instant::now();
    // The scratch folder is under cargo's target directory, which need not be inside this checkout. The CLI looks for
    // the material bundle in the folders above it, so it is told where the bundle is.
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wastedb");
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .env("FWASTE_WASTEDB_ROOT", bundle)
        .current_dir(cwd)
        .output()
        .expect("run fwaste");
    let exit = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(text.lines().count(), 1, "{step}: stdout not 1 line: {text}");
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: invalid envelope ({e:?}): {text}"));
    assert_eq!(exit, i32::from(env.exit.code()), "{step}: exit mismatch");
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &value),
        Vec::<String>::new(),
        "{step}: envelope schema mismatch: {value}"
    );
    assert_eq!(
        claimcheck::check_envelope(out.stdout.trim_ascii_end()).unwrap(),
        Vec::new(),
        "{step}: GATE-CLAIM-01 claim check failed: {value}"
    );
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "BD-032",
            "bead": "BD-032",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, env, value)
}

fn vec_str(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).to_string()).collect()
}

fn json_argv(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn verify_argv_binds(label: &str, argv: &[String]) {
    assert_eq!(argv.first().map(String::as_str), Some("fwaste"), "{label}");
    let (_globals, rest) = grammar::split_globals(&argv[1..])
        .unwrap_or_else(|e| panic!("{label}: split_globals failed on {argv:?}: {e:?}"));
    let (v, used) = grammar::resolve(&rest)
        .unwrap_or_else(|e| panic!("{label}: resolve failed on {argv:?}: {e:?}"));
    grammar::bind(v, &rest[used..])
        .unwrap_or_else(|e| panic!("{label}: bind failed on {argv:?}: {e:?}"));
}

#[test]
fn bd_032_all_five_robot_docs_topics_and_embedded_commands_execute_cleanly() {
    let d = fresh("topics");

    // 1. `robot-docs tour` — every step command binds against the grammar AND runs with exit 0!
    let (exit, _, tour_env) =
        run_fwaste("robot-docs-tour", &d.0, &vec_str(&["robot-docs", "tour"]));
    assert_eq!(exit, 0);
    let tour = &tour_env["result"];
    assert_eq!(tour["topic"], "tour");
    assert_eq!(tour["worlds"].as_array().unwrap().len(), 4);
    let steps = tour["steps"].as_array().unwrap();
    assert!(steps.len() >= 6);
    for (idx, step) in steps.iter().enumerate() {
        let argv = json_argv(&step["argv"]);
        verify_argv_binds(&format!("tour step {idx}"), &argv);
        let (c, _, _) = run_fwaste(&format!("tour-step-{idx}"), &d.0, &argv[1..]);
        assert_eq!(c, 0, "tour step {idx} ({argv:?}) must succeed");
    }

    // 2. `robot-docs nouns` — covers EVERY verb in VERBS, zero unclassified action classes, every synopsis parses!
    let (exit, _, nouns_env) =
        run_fwaste("robot-docs-nouns", &d.0, &vec_str(&["robot-docs", "nouns"]));
    assert_eq!(exit, 0);
    let nouns = &nouns_env["result"];
    assert_eq!(nouns["topic"], "nouns");
    assert_eq!(nouns["verb_count"].as_u64(), Some(VERBS.len() as u64));
    assert_eq!(
        nouns["built_verb_count"].as_u64(),
        Some(fwaste_cli::BUILT.len() as u64)
    );
    let mut counted_verbs = 0usize;
    for noun_entry in nouns["nouns"].as_array().unwrap() {
        for v in noun_entry["verbs"].as_array().unwrap() {
            counted_verbs += 1;
            assert_ne!(
                v["class"], "unclassified",
                "verb {} has unclassified action class",
                v["id"]
            );
            assert_ne!(
                v["class_on_commit"], "unclassified",
                "verb {} has unclassified commit action class",
                v["id"]
            );
            let cmd = v["command"].as_str().unwrap();
            grammar::check_reference(cmd)
                .unwrap_or_else(|e| panic!("nouns command {cmd:?} failed check_reference: {e}"));
        }
    }
    assert_eq!(counted_verbs, VERBS.len());

    // 3. `robot-docs units` — every embedded example binds against the grammar AND runs with exit 0!
    let (exit, _, units_env) =
        run_fwaste("robot-docs-units", &d.0, &vec_str(&["robot-docs", "units"]));
    assert_eq!(exit, 0);
    for (idx, ex) in units_env["result"]["examples"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let argv = json_argv(ex);
        verify_argv_binds(&format!("units example {idx}"), &argv);
        let (c, _, _) = run_fwaste(&format!("units-example-{idx}"), &d.0, &argv[1..]);
        assert_eq!(c, 0, "units example {argv:?} must exit 0");
    }

    // 4. `robot-docs refusals` — runs cleanly and reports registered refusal catalog.
    let (exit, _, ref_env) = run_fwaste(
        "robot-docs-refusals",
        &d.0,
        &vec_str(&["robot-docs", "refusals"]),
    );
    assert_eq!(exit, 0);
    assert!(ref_env["result"]["registered"].as_u64().unwrap() > 80);

    // 5. `robot-docs study` — every embedded drill binds against the grammar AND exits with its declared exit/refusal!
    let (exit, _, study_env) =
        run_fwaste("robot-docs-study", &d.0, &vec_str(&["robot-docs", "study"]));
    assert_eq!(exit, 0);
    let study = &study_env["result"];
    assert_eq!(study["topic"], "study");
    let drills = study["drills"].as_array().unwrap();
    assert!(drills.len() >= 5);
    for drill in drills {
        let name = drill["name"].as_str().unwrap();
        let argv = json_argv(&drill["argv"]);
        verify_argv_binds(&format!("study drill {name}"), &argv);
        let want_exit = drill["expect_exit"].as_i64().unwrap() as i32;
        let (got_exit, env, _) = run_fwaste(&format!("study-drill-{name}"), &d.0, &argv[1..]);
        assert_eq!(got_exit, want_exit, "study drill {name} exit mismatch");
        if let Some(want_ref) = drill.get("expect_refusal").and_then(Value::as_str) {
            assert_eq!(
                env.refusals.first().map(|r| r.code.as_str()),
                Some(want_ref),
                "study drill {name} refusal mismatch"
            );
        }
    }
}
