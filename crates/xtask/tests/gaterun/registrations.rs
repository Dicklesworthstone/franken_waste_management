//! Exercise the actual proposals before any expensive command runs. The scratch
//! checkout contains the named public inputs, never another nested Cargo build.
use super::*;
use fwaste_wire::canonical::from_strict_json;

fn proposal(script: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("timeout")
        .current_dir(root)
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
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{script}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    from_strict_json(&out.stdout).unwrap()
}

fn approved_text(command: &Value) -> Vec<(&str, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    command["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| {
            let path = path.as_str().unwrap();
            assert!(xtask::gaterun::is_input_path(path));
            (path, std::fs::read_to_string(root.join(path)).unwrap())
        })
        .collect()
}

#[test]
fn an_arm_selects_the_approved_row_and_never_changes_the_program_arguments() {
    let d = scratch("rights-arm");
    let (repo, home, out) = (d.join("repo"), d.join("home"), d.join("out"));
    let rights = proposal("tests/e2e/gate-twin-09-m0-arm/check.py");
    let files = approved_text(&rights);
    let mut inputs: Vec<_> = files.iter().map(|(p, text)| (*p, text.as_str())).collect();
    inputs.extend([("left", "same\n"), ("right", "same\n")]);
    let commit = repo_with(&repo, &inputs);
    let key = home_with(&home, vec![rights.clone()]);
    let call = |extra: &[&str]| {
        let mut args = vec![
            "gate",
            "GATE-TWIN-09",
            "--commit",
            &commit,
            "--repo",
            repo.to_str().unwrap(),
            "--home",
            home.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        cli_run(&args)
    };
    let (m0, status) = call(&["--arm", "m0-arm", "--plan"]);
    assert_eq!(status, 0, "{m0}");
    assert_eq!(m0["result"]["arm"], "m0-arm");
    assert_eq!(m0["result"]["candidate"]["milestone"], "M0");
    assert_eq!(
        m0["result"]["input_files"].as_array().unwrap().len(),
        files.len()
    );
    assert_eq!(call(&["--plan"]).0["plan_digest"], m0["plan_digest"]);
    let m0_pin = m0["plan_digest"].as_str().unwrap();
    for flags in [
        &["--plan", "--arm", "m1-arm"][..],
        &["--arm", "M0 arm", "--plan"],
        &["--arm", ""],
        &["--arm"],
        &["--arm", "m0-arm", "--arm", "m0-arm"],
        &["--candidate", m0_pin, "--arm", "m1-arm"],
    ] {
        let (env, status) = call(flags);
        assert_eq!(status, 2, "{flags:?} {env}");
        assert!(!env["next_actions"].as_array().unwrap().is_empty());
    }
    for args in [
        &["e2e", "bd-018", "--arm", "m0-arm"][..],
        &["ka", "run", "KA-WST-61", "--arm", "m0-arm"],
        &["monitor", "checkpoint", "--arm", "m0-arm"],
    ] {
        let (env, status) = cli_run(args);
        assert_eq!(status, 2, "{args:?} {env}");
        assert!(
            env["next_actions"]
                .to_string()
                .contains("unknown flag --arm")
        );
    }
    // This test-only registration compares two files from the checkout.
    // It will fail if the runner forwards any selector to the approved program.
    let mut second = entry(
        "gate:GATE-TWIN-09",
        "exit",
        "KA",
        "M1",
        &["cmp", "left", "right"],
    );
    second["gate"] = json!("GATE-TWIN-09");
    let replace = |rows: Vec<Value>| {
        let data = json!({"format":xtask::gaterun::COMMANDS_FORMAT, "commands":rows});
        std::fs::write(home.join(COMMANDS), data.to_string()).unwrap();
    };
    replace(vec![rights, second.clone()]);
    assert_eq!(call(&["--arm", "m0-arm", "--plan"]).1, 2);
    replace(vec![second]);
    let (m1, status) = call(&["--plan", "--arm", "m1-arm"]);
    assert_eq!(status, 0, "{m1}");
    assert_eq!(m1["result"]["candidate"]["milestone"], "M1");
    let m1_pin = m1["plan_digest"].as_str().unwrap();
    assert_ne!(m0_pin, m1_pin);
    let (denial, status) = call(&["--arm", "m1-arm", "--candidate", m0_pin]);
    assert_eq!(status, 7, "{denial}");
    assert_eq!(denial["refusals"][0]["code"], "FWASTE-REF-539");
    assert_eq!(call(&["--candidate", m1_pin, "--arm", "m0-arm"]).1, 2);
    assert!(!home.join("records").exists());
    let (run, status) = call(&[
        "--candidate",
        m1_pin,
        "--arm",
        "m1-arm",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(status, 0, "{run}");
    assert_eq!(run["result"]["arm"], "m1-arm");
    assert_eq!(run["plan_digest"], m1_pin);
    let trust = trust_for(&key, &["gate:GATE-TWIN-09"]);
    let report = verify_record(&out, "GATE-TWIN-09", &commit, &trust).unwrap();
    assert!(report.counts);
    assert_eq!(run["result"]["record"], report.record);
}

#[test]
fn bootstrap_runs_from_only_the_approved_inputs_and_signs_three_steps() {
    let d = scratch("bootstrap-inputs");
    let (repo, home, out) = (d.join("repo"), d.join("home"), d.join("out"));
    let command = proposal("tests/e2e/bd-230/replay.py");
    // A complete developer checkout can mask an undeclared import.
    let files = approved_text(&command);
    let inputs: Vec<_> = files.iter().map(|(p, text)| (*p, text.as_str())).collect();
    let commit = repo_with(&repo, &inputs);
    let key = home_with(&home, vec![command]);
    let call = |args: &[&str]| {
        let mut words = vec![
            "e2e",
            "bd-230",
            "--commit",
            &commit,
            "--repo",
            repo.to_str().unwrap(),
            "--home",
            home.to_str().unwrap(),
        ];
        words.extend_from_slice(args);
        cli_run(&words)
    };
    let (plan, status) = call(&["--plan"]);
    assert_eq!(status, 0, "{plan}");
    assert_eq!(plan["result"]["steps"], 3);
    assert_eq!(plan["result"]["executed"], false);
    let pin = plan["plan_digest"].as_str().unwrap();
    let (run, status) = call(&["--candidate", pin, "--out", out.to_str().unwrap()]);
    assert_eq!(status, 0, "{run}");
    assert_eq!(run["plan_digest"], pin);
    let trust = trust_for(&key, &["e2e:bd-230"]);
    let record = verify_record(&out, "GATE-TWIN-01", &commit, &trust).unwrap();
    assert!(record.counts);
    assert_eq!(run["result"]["record"], record.record);
}

#[test]
fn a_plan_shows_each_registered_step_and_approval_cannot_survive_a_shorter_run() {
    let specs = [
        (
            "bd-022",
            "tests/e2e/gate-verify-02/audit.py",
            "GATE-VERIFY-02",
            7,
        ),
        (
            "bd-027",
            "tests/e2e/bd-027/check_trace.py",
            "GATE-SCOPE-02",
            9,
        ),
        ("bd-239", "tests/e2e/bd-239/replay.py", "GATE-ROUTE-01", 7),
        ("bd-238", "tests/e2e/bd-238/replay.py", "GATE-DECIDE-01", 74),
        ("bd-230", "tests/e2e/bd-230/replay.py", "GATE-TWIN-01", 3),
    ];
    let d = scratch("proposals");
    let (repo, home) = (d.join("repo"), d.join("home"));
    let mut entries = specs.map(|(_, script, _, _)| proposal(script));
    let mut files = std::collections::BTreeMap::new();
    for entry in &entries {
        files.extend(approved_text(entry));
    }
    let inputs: Vec<_> = files.iter().map(|(&p, text)| (p, text.as_str())).collect();
    let commit = repo_with(&repo, &inputs);
    home_with(&home, entries.to_vec());
    let call = |name: &str, extra: &[&str]| {
        let mut args = vec![
            "e2e",
            name,
            "--commit",
            &commit,
            "--repo",
            repo.to_str().unwrap(),
            "--home",
            home.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        cli_run(&args)
    };
    let mut approvals = vec![];
    for ((name, _, gate, count), entry) in specs.into_iter().zip(&entries) {
        let (env, exit) = call(name, &["--plan"]);
        assert_eq!(exit, 0, "{env}");
        let report = &env["result"];
        assert_eq!(report["executed"], false);
        assert_eq!(report["candidate"]["command"], format!("e2e:{name}"));
        assert_eq!(report["candidate"]["gate"], gate);
        assert_eq!(report["candidate"]["checkout"], commit);
        assert_eq!(report["steps"], count);
        assert_eq!(report["expected_steps"], entry["steps"]);
        assert!(report.get("scenario_mismatch").is_none(), "{report}");
        let named: Vec<_> = entry["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|path| {
                let bytes = files[path.as_str().unwrap()].as_bytes();
                json!([path, fwaste_verify::digest(INPUT_KIND, bytes)])
            })
            .collect();
        assert_eq!(report["input_files"], json!(named));
        approvals.push(env["plan_digest"].as_str().unwrap().to_owned());
    }
    assert!(!home.join("records").exists());

    // Drop only custody. The reference still runs six complete steps.
    let removed = entries[2]["steps"].as_array_mut().unwrap().pop().unwrap();
    assert_eq!(removed["step"], "custody");
    let shorter = json!({"format":xtask::gaterun::COMMANDS_FORMAT, "commands":entries});
    std::fs::write(home.join(COMMANDS), shorter.to_string()).unwrap();
    let (changed, exit) = call("bd-239", &["--plan"]);
    assert_eq!(exit, 0);
    assert_eq!(
        changed["result"]["expected_steps"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_ne!(changed["plan_digest"], approvals[2]);
    assert!(
        changed["result"]["scenario_mismatch"]
            .as_str()
            .unwrap()
            .contains("step 7")
    );
    let (denied, exit) = call("bd-239", &["--candidate", &approvals[2]]);
    assert_eq!(exit, 7);
    assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-539");
    assert!(!home.join("records").exists());
    // A fresh approval does not make a shortened script complete either.
    let new_pin = changed["plan_digest"].as_str().unwrap();
    let (denied, exit) = call("bd-239", &["--candidate", new_pin]);
    assert_eq!(exit, 7, "{denied}");
    assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-539");
    assert!(denied["refusals"][0].to_string().contains("step 7"));
    assert!(!home.join("records").exists());
    // Omitting --candidate must not mint an unselected pass for the short script.
    let (unselected, exit) = call("bd-239", &[]);
    assert_eq!(exit, 7, "{unselected}");
    assert_eq!(unselected["refusals"][0]["code"], "FWASTE-REF-539");
    assert!(unselected["refusals"][0].to_string().contains("step 7"));
    assert!(!home.join("records").exists());
}

#[test]
fn only_an_explicit_malformed_request_may_omit_a_refusal_at_exit_two() {
    use fwaste_verify::e2e::expectations;
    let quote = proposal("tests/e2e/bd-238/replay.py");
    let bad_input = &quote["steps"][34];
    assert_eq!(bad_input["step"], "cli-zero-value");
    assert_eq!(bad_input["usage_error"], true);
    let one = expectations(&json!([bad_input])).unwrap();
    assert_eq!(one[0].to_json(), *bad_input);
    let mut implicit = bad_input.clone();
    implicit.as_object_mut().unwrap().remove("usage_error");
    assert!(expectations(&json!([implicit])).is_err());
    for (field, value) in [
        ("usage_error", json!(false)),
        ("usage_error", json!("true")),
        ("verb", Value::Null),
        ("exit_code", json!(0)),
        ("exit_code", json!(3)),
        ("refusal_codes", json!(["FWASTE-REF-535"])),
        ("next_actions", json!([])),
    ] {
        let mut changed = bad_input.clone();
        changed[field] = value;
        assert!(expectations(&json!([changed])).is_err(), "{field}");
    }
}

#[test]
fn mirror_approval_does_not_take_an_executable_from_the_checkout() {
    check_installed_mirror("bd-001");
}

#[test]
fn outage_approval_requires_the_installed_binary_and_original_count_pair() {
    check_installed_mirror("bd-200");
}

#[test]
fn f3_approval_needs_the_installed_binary_and_no_capture() {
    check_installed_mirror("bd-227");
    check_installed_mirror("bd-228");
    check_installed_mirror("bd-229");
}

fn check_installed_mirror(task: &str) {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let d = scratch(&format!("mirror-input-{task}"));
    let repo = d.join("source");
    let hd = d.join("home");
    let (driver, synthetic_steps) = match task {
        "bd-227" => ("registered.py", Some(257)),
        "bd-228" => ("replay.py", Some(27)),
        "bd-229" => ("pair_replay.py", Some(293)),
        _ => ("registered.py", None),
    };
    let spec = proposal(&format!("tests/e2e/{task}/{driver}"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut contents = Vec::new();
    for name in spec["inputs"].as_array().unwrap() {
        let path = name.as_str().unwrap();
        let bytes = if path == "bin/fwaste-mirror" {
            "the checkout cannot supply this executable".to_owned()
        } else {
            std::fs::read_to_string(root.join(path)).unwrap()
        };
        contents.push((path, bytes));
    }
    let files = contents
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_str()))
        .collect::<Vec<_>>();
    repo_with(&repo, &files);
    home_with(&hd, vec![spec]);
    let call = |extra: &[&str]| {
        let mut args = vec![
            "e2e",
            task,
            "--home",
            hd.to_str().unwrap(),
            "--repo",
            repo.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        cli_run(&args)
    };
    let select = |status: i32, code: &str| {
        let (env, exit) = call(&["--plan"]);
        assert_eq!(exit, status, "{env:?}");
        assert_eq!(env["refusals"][0]["code"], code, "{env:?}");
        assert!(env["result"].is_null());
        env
    };
    select(7, "FWASTE-REF-539");
    std::fs::create_dir(hd.join("bin")).unwrap();
    let binary = hd.join("bin/fwaste-mirror");
    symlink(repo.join("bin/fwaste-mirror"), &binary).unwrap();
    select(7, "FWASTE-REF-539");
    std::fs::rename(&binary, hd.join("link")).unwrap();
    // This is a planning test with no mirror execution. Use the runner
    // executable to exercise mode and identity checks on actual binary bytes.
    std::fs::copy(env!("CARGO_BIN_EXE_fwaste-gaterun"), &binary).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o400)).unwrap();
    select(7, "FWASTE-REF-539");
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o500)).unwrap();
    if let Some(expected) = synthetic_steps {
        let (env, exit) = call(&["--plan"]);
        assert_eq!(exit, 0, "{env}");
        let result = &env["result"];
        assert_eq!(result["executed"], false);
        assert_eq!(result["steps"], expected);
        assert!(result.get("retained_capture").is_none());
        assert!(result.get("scenario_mismatch").is_none());
        let reviewed = fwaste_verify::digest(INPUT_KIND, &std::fs::read(&binary).unwrap());
        assert_eq!(
            result["input_files"].as_array().unwrap().last(),
            Some(&json!(["bin/fwaste-mirror", reviewed]))
        );
        let pin = env["plan_digest"].as_str().unwrap();
        assert_eq!(call(&[]).1, 7);
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(&binary, b"changed after review").unwrap();
        let (denied, status) = call(&["--candidate", pin]);
        assert_eq!(status, 7, "{denied}");
        assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-539");
        assert!(!hd.join("records").exists());
        return;
    }
    // A linked, unapproved SWIS file is not even inspected. No public data
    // exists here, so selection must stop at the first missing T1 input.
    let folder = repo.join("data/week1/week1-20261201/warc");
    std::fs::create_dir_all(&folder).unwrap();
    symlink(&binary, folder.join("ca.swis-fetch.warc.gz")).unwrap();
    if task == "bd-200" {
        symlink(&binary, folder.join("epa.echo-fetch.warc.gz")).unwrap();
    }
    let missing = select(5, "FWASTE-REF-253");
    assert!(
        missing["refusals"][0]["cause"]
            .as_str()
            .unwrap()
            .contains("/warc/epa.")
    );
    if task == "bd-200" {
        let cause = missing["refusals"][0]["cause"].as_str().unwrap();
        assert!(cause.contains("/warc/epa.ghgrp_hh_tt-counts."), "{cause}");
        for extension in ["cdx", "warc.gz"] {
            let name = format!("epa.ghgrp_hh_tt-counts.{extension}");
            symlink(&binary, folder.join(name)).unwrap();
        }
        select(8, "FWASTE-REF-530");
    }
    assert!(
        !hd.join("records").exists()
            || std::fs::read_dir(hd.join("records"))
                .unwrap()
                .next()
                .is_none()
    );
}

#[test]
fn the_state_bench_requires_isolated_release_rights_and_the_selected_files() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let d = scratch("michigan-plan");
    let (repo, home) = (d.join("repo"), d.join("home"));
    let spec = proposal("tests/e2e/bd-140a/installed.py");
    // Only public inputs are available from the checkout. Even a matching
    // name under retained/ cannot replace the separately approved files.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let named = spec["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| {
            let name = name.as_str().unwrap();
            let bytes = if name.starts_with("retained/") || name.starts_with("bin/") {
                "unapproved checkout copy".to_owned()
            } else {
                std::fs::read_to_string(root.join(name)).unwrap()
            };
            (name, bytes)
        })
        .collect::<Vec<_>>();
    let paths = named
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect::<Vec<_>>();
    repo_with(&repo, &paths);
    home_with(&home, vec![spec.clone()]);
    let call = |extra: &[&str]| {
        let mut args = vec![
            "e2e",
            "bd-140a",
            "--home",
            home.to_str().unwrap(),
            "--repo",
            repo.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        cli_run(&args)
    };
    let refused = |args: &[&str], status: i32, code: &str| {
        let (env, exit) = call(args);
        assert_eq!(exit, status, "{env}");
        assert_eq!(env["refusals"][0]["code"], code);
        assert!(!env["next_actions"].as_array().unwrap().is_empty());
        assert!(env["result"].is_null());
        assert!(!env.to_string().contains("private-marker"));
        assert!(!home.join("records").exists());
    };
    std::fs::create_dir(home.join("bin")).unwrap();
    let binary = home.join("bin/fwaste-mirror");
    // Selection only. The test never executes this binary as a mirror.
    std::fs::copy(env!("CARGO_BIN_EXE_fwaste-gaterun"), &binary).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o500)).unwrap();
    let retained = home.join("retained/mi.rswl");
    std::fs::create_dir_all(&retained).unwrap();
    let rights = retained.join("rights.json");
    let clock = retained.join("known-from.txt");
    let table = retained.join("table4.csv");
    let plan = &["--plan"];
    refused(plan, 5, "FWASTE-REF-253");
    // Synthetic permissions for selection tests only, never a release grant.
    let terms = json!({
        "rights_ref":"rights:mi.rswl@FY2025:table4", "release":"FY2025:table4",
        "licence":"facts_only_state", "tier_summary":"T3", "t3_isolated_lane":true,
        "attribution":{"kind":"required","notice":"private-marker"},
        "redistribution":"prohibited","derivative_db":"prohibited","commercial":"prohibited",
        "tenant_confidential":false, "export":"prohibited"
    });
    for (field, other) in [
        ("licence", json!("unresolved")),
        ("export", json!("rights_unresolved")),
        ("release", json!("FY2024:table4")),
        ("rights_ref", json!("rights:nc.swar@FY2025:table4")),
        ("theme", json!("other")),
        ("t3_isolated_lane", json!(false)),
    ] {
        let mut unreviewed = terms.clone();
        unreviewed[field] = other;
        std::fs::write(&rights, unreviewed.to_string()).unwrap();
        refused(plan, 7, "FWASTE-REF-250");
    }
    std::fs::write(&rights, terms.to_string()).unwrap();
    for when in [
        "2026-03-10T23:59:59Z\n",
        "9999-01-01T00:00:00Z\n",
        "2026-03-11T00:00:00Z",
    ] {
        std::fs::write(&clock, when).unwrap();
        refused(plan, 3, "FWASTE-REF-208");
    }
    std::fs::write(&clock, "2026-03-11T00:00:00Z\n").unwrap();
    refused(plan, 5, "FWASTE-REF-253");
    symlink(repo.join("retained/mi.rswl/table4.csv"), &table).unwrap();
    refused(plan, 7, "FWASTE-REF-539");
    std::fs::rename(&table, retained.join("old-link")).unwrap();
    std::fs::write(&table, "private-marker").unwrap();
    let (env, exit) = call(plan);
    assert_eq!(exit, 0, "{env}");
    assert_eq!(env["result"]["executed"], false);
    assert_eq!(env["result"]["steps"], 6);
    assert!(env["result"].get("scenario_mismatch").is_none());
    assert!(!env.to_string().contains("private-marker"));
    let files = env["result"]["input_files"].as_array().unwrap();
    for name in ["rights.json", "known-from.txt", "table4.csv"] {
        let hash = fwaste_verify::digest(INPUT_KIND, &std::fs::read(retained.join(name)).unwrap());
        assert!(files.contains(&json!([format!("retained/mi.rswl/{name}"), hash])));
    }
    let pin = env["plan_digest"].as_str().unwrap();
    refused(&[], 7, "FWASTE-REF-539");
    let changed_terms = format!("{terms}\n");
    for (path, new) in [
        (&table, "different"),
        (&clock, "2026-03-11T00:00:01Z\n"),
        (&rights, changed_terms.as_str()),
    ] {
        let original = std::fs::read(path).unwrap();
        std::fs::write(path, new).unwrap();
        refused(&["--candidate", pin], 7, "FWASTE-REF-539");
        std::fs::write(path, original).unwrap();
    }
    assert_eq!(call(plan).0["plan_digest"], pin);
}

#[test]
fn calibration_registration_has_only_one_m0_fixture_row() {
    let spec = proposal("tests/e2e/gate-data-02/check.py");
    let mut policy = json!({"format":xtask::gaterun::COMMANDS_FORMAT,"commands":[spec]});
    let check = |policy: &Value| parse_commands(policy.to_string().as_bytes());
    assert!(check(&policy).is_ok());
    for (field, changed) in [
        ("gate", "GATE-LEDGER-01"),
        ("rung", "KA"),
        ("class", "monitor"),
        ("milestone", "M1"),
    ] {
        let old = policy["commands"][0][field].clone();
        policy["commands"][0][field] = json!(changed);
        assert!(check(&policy).is_err(), "{field}");
        policy["commands"][0][field] = old;
    }
    let rows = |command: &str| {
        fwaste_verify::gates::record_rows("GATE-DATA-02", command)
            .map(|g| (g.milestone, g.arm))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows("e2e:bd-018"), [("M0", Some("M0 fixture"))]);
    assert_eq!(
        rows("e2e:bd-001"),
        [("M0", Some("M0 public archive import"))]
    );
    assert_eq!(rows("gate:GATE-DATA-02"), [("M1", None)]);
    assert_eq!(rows("e2e:bd-018-other"), [("M1", None)]);
}

#[test]
fn scenario_approval_binds_the_script_gate_inputs_and_each_registered_step() {
    use fwaste_verify::e2e::scenarios::check_selection;
    for script in [
        "tests/e2e/bd-001/registered.py",
        "tests/e2e/gate-data-02/check.py",
        "tests/e2e/bd-027/check_trace.py",
        "tests/e2e/bd-037/check.py",
        "tests/e2e/bd-038/twin.py",
        "tests/e2e/bd-039/pilot.py",
        "tests/e2e/bd-140a/installed.py",
        "tests/e2e/bd-200/registered.py",
        "tests/e2e/bd-227/registered.py",
        "tests/e2e/bd-228/replay.py",
        "tests/e2e/bd-229/pair_replay.py",
        "tests/e2e/bd-230/replay.py",
        "tests/e2e/bd-231/replay.py",
        "tests/e2e/bd-232/cover.py",
        "tests/e2e/bd-239/replay.py",
        "tests/e2e/bd-238/replay.py",
    ] {
        let spec = proposal(script);
        let rows = json!({"format":xtask::gaterun::COMMANDS_FORMAT,"commands":[spec]});
        let mut commands = parse_commands(rows.to_string().as_bytes()).unwrap();
        let c = commands.pop().unwrap();
        let check = |entry: &xtask::gaterun::Registered| {
            check_selection(
                &entry.id,
                &entry.gate,
                &entry.milestone,
                &entry.argv,
                &entry.inputs,
                &entry.steps,
            )
        };
        assert_eq!(check(&c), Ok(()));
        let mut wrong = c.clone();
        wrong.inputs.reverse();
        assert!(check(&wrong).is_err());
        let mut wrong = c.clone();
        wrong.gate = "GATE-VERIFY-02".into();
        assert!(check(&wrong).is_err());
        let mut wrong = c.clone();
        wrong.milestone = if c.milestone == "M0" { "M1" } else { "M0" }.to_owned();
        assert!(check(&wrong).is_err());
        let mut wrong = c.clone();
        wrong.argv.push("--reference-only".into());
        assert!(check(&wrong).is_err());
        for i in 0..c.steps.len() {
            let mut short = c.clone();
            short.steps.remove(i);
            assert!(
                check(&short)
                    .unwrap_err()
                    .contains(&format!("step {}", i + 1))
            );
        }
        let mut shuffled = c.clone();
        shuffled.steps.swap(0, 1);
        assert!(check(&shuffled).is_err());
    }
}

#[test]
fn a_texas_proposal_cannot_select_another_cut_even_in_a_fresh_checkout() {
    for (task, script) in [
        ("bd-231", "tests/e2e/bd-231/replay.py"),
        ("bd-232", "tests/e2e/bd-232/cover.py"),
    ] {
        let d = scratch(task);
        let (repo, home) = (d.join("repo"), d.join("home"));
        let command = proposal(script);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let files: Vec<_> = command["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|input| {
                let path = input.as_str().unwrap();
                let text = if path.ends_with("/tx_joined.csv") {
                    "substitute join\n".to_owned()
                } else {
                    std::fs::read_to_string(root.join(path)).unwrap()
                };
                (path, text)
            })
            .collect();
        let inputs: Vec<_> = files.iter().map(|(p, text)| (*p, text.as_str())).collect();
        let commit = repo_with(&repo, &inputs);
        home_with(&home, vec![command]);
        let (denied, status) = cli_run(&[
            "e2e",
            task,
            "--commit",
            &commit,
            "--repo",
            repo.to_str().unwrap(),
            "--home",
            home.to_str().unwrap(),
            "--plan",
        ]);
        assert_eq!(status, 7, "{denied}");
        assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-539");
        assert!(
            denied["refusals"][0]["cause"]
                .as_str()
                .unwrap()
                .contains("registered 20261130T2200Z join")
        );
    }
}

#[test]
fn a_private_registration_cannot_supply_a_missing_integration_inventory() {
    let room = scratch("reserved");
    let repo = room.join("repo");
    let home = room.join("home");
    let commit = repo_with(&repo, &HARNESS_FILES);
    let gate = "GATE-VERIFY-01";
    let command = |name: &str| {
        let mut registration = entry(
            &format!("e2e:{name}"),
            "exit",
            "SC",
            "M0",
            &[
                "python3",
                "-I",
                "-B",
                "harness.py",
                "step",
                "--gate",
                gate,
                "--bead",
                "BD-205",
                "--step",
                "version",
                "--",
                "python3",
                "--version",
            ],
        );
        registration["gate"] = json!(gate);
        registration["steps"] = json!([{"bead":"BD-205","step":"version","verb":null,
            "command":"python3 --version","exit_code":0,"refusal_codes":[],"next_actions":[]}]);
        registration["inputs"] = json!(["harness.py", "step_log.py"]);
        registration
    };
    home_with(&home, vec![command("bd-205"), command("version-only")]);
    let call = |name: &str, extra: &[&str]| {
        let mut args = vec![
            "e2e",
            name,
            "--home",
            home.to_str().unwrap(),
            "--repo",
            repo.to_str().unwrap(),
            "--commit",
            &commit,
        ];
        args.extend_from_slice(extra);
        cli_run(&args)
    };
    let (plan, exit) = call("bd-205", &["--plan"]);
    assert_eq!(exit, 0, "{plan}");
    assert_eq!(plan["result"]["steps"], 1);
    assert_eq!(plan["result"]["executed"], false);
    let reason = plan["result"]["scenario_mismatch"].as_str().unwrap();
    assert!(reason.contains("e2e:bd-205") && reason.contains("No reviewed step inventory"));
    let pin = plan["plan_digest"].as_str().unwrap();
    for flags in [&["--candidate", pin][..], &[][..]] {
        let (denied, exit) = call("bd-205", flags);
        assert_eq!(exit, 7, "{denied}");
        assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-539");
        assert!(denied["refusals"][0].to_string().contains("e2e:bd-205"));
        assert!(!home.join("records").exists());
    }
    let (allowed, exit) = call("version-only", &["--plan"]);
    assert_eq!(exit, 0);
    assert!(allowed["result"].get("scenario_mismatch").is_none());
    let (run, exit) = call(
        "version-only",
        &["--candidate", allowed["plan_digest"].as_str().unwrap()],
    );
    assert_eq!(exit, 0, "{run}");
    assert_eq!(run["result"]["counts"], true);
}

#[test]
fn a_task_name_cannot_be_assigned_another_tasks_entire_inventory() {
    let mut entry = proposal("tests/e2e/bd-027/check_trace.py");
    let parse = |entry: &Value| {
        let commands = json!({"format":xtask::gaterun::COMMANDS_FORMAT,"commands":[entry]});
        parse_commands(commands.to_string().as_bytes())
    };
    for id in ["e2e:bd-084a", "e2e:bd-084a-admit"] {
        entry["id"] = json!(id);
        let reason = parse(&entry).unwrap_err();
        assert!(
            reason.contains(id) && reason.contains("BD-084a"),
            "{reason}"
        );
    }
    // A prerequisite keeps its own attribution when the task also has a step.
    entry["steps"][0]["bead"] = json!("BD-084a");
    let proposed = parse(&entry).unwrap();
    assert_eq!(proposed[0].steps[1].to_json()["bead"], "BD-027");
}
