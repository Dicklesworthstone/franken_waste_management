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
    ];
    let d = scratch("proposals");
    let (repo, home) = (d.join("repo"), d.join("home"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut entries = specs.map(|(_, script, _, _)| proposal(script));
    let mut files = std::collections::BTreeMap::new();
    for entry in &entries {
        for input in entry["inputs"].as_array().unwrap() {
            let path = input.as_str().unwrap();
            assert!(xtask::gaterun::is_input_path(path));
            files.insert(path, std::fs::read_to_string(root.join(path)).unwrap());
        }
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
    let (denied, exit) = call("bd-239", &["--candidate", &approvals[2]]);
    assert_eq!(exit, 7);
    assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-539");
    assert!(!home.join("records").exists());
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
