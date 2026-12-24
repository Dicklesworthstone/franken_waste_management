//! Synthetic operator approval over the same fixed fields as fwaste-gaterun.
//! Each step invokes the built verifier in a fresh directory with test-only trust.
use super::history::{BOTH, QUAL, SAFE, body, pass};
use super::*;
use fwaste_verify::e2e::{check_registered, expectations};
use fwaste_wire::canonical::from_strict_json;

pub(super) fn pin(p: &Planted, name: &str) -> String {
    let mut b = body(p, name);
    for field in ["at", "log", "result"] {
        b.as_object_mut().unwrap().remove(field).unwrap();
    }
    let planned = json!({"candidate":b, "key":public(RUNNER_SEED)});
    digest("gate_candidate", &to_canonical_bytes(&planned).unwrap())
}

fn write(p: &Planted, file: &str, data: &Value) {
    std::fs::write(p.root.join(file), to_canonical_bytes(data).unwrap()).unwrap();
}

fn selected() -> Planted {
    let p = planted();
    let q = pass(&p, "qual", QUAL);
    let s = pass(&p, "safe", SAFE);
    let mut changed = body(&p, "safe");
    changed["inputs"] = json!([digest("gate_input_manifest", b"other inputs")]);
    let other_input = signed(&p.records, "other-input", changed, RUNNER_SEED);
    let mut different = body(&p, "safe");
    different["closure"] = json!(digest("cargo_lock", b"other lock"));
    let other_lock = signed(&p.records, "other-lock", different, RUNNER_SEED);
    for (name, reason) in [
        ("complete", format!("{q} {s}")),
        ("reversed", format!("{s} {q}")),
        ("partial", q.clone()),
        ("unapproved", format!("{q} gate_record:{other_input}")),
        ("split", format!("{q} gate_record:{other_lock}")),
    ] {
        let task = bead(
            "task",
            "BD-009 substrate",
            "closed",
            BOTH,
            false,
            &reason,
            None,
        );
        write(&p, &format!("{name}.jsonl"), &task);
    }
    let plans = |safe| json!({"BD-009":{(QUAL):pin(&p,"qual"),(SAFE):safe}});
    write(&p, "approved.json", &plans(pin(&p, "safe")));
    write(&p, "split.json", &plans(pin(&p, "other-lock")));
    write(
        &p,
        "partial.json",
        &json!({"BD-009":{(QUAL):pin(&p,"qual")}}),
    );
    p
}

#[test]
fn selected_audit_runs_the_registered_steps() {
    let p = selected();
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd022".into());
    let bin = Path::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .parent()
        .unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin.to_owned())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let script = root().join("tests/e2e/gate-verify-02/audit.py");
    let child = Command::new("timeout")
        .args(["-k", "10", "300", "python3", "-I", "-B"])
        .arg(script)
        .arg("--exercise")
        .current_dir(&p.root)
        .env("PATH", path)
        .env("FWASTE_E2E_RUN_ID", &run)
        .env_remove("FWASTE_E2E_CAPTURE")
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    let packet: Value = from_strict_json(&child.stdout).unwrap();
    let steps = expectations(&packet["steps"]).unwrap();
    let captures = packet["captures"].as_object().unwrap();
    let log = packet["log"].as_str().unwrap();
    assert_eq!(captures.len(), 7);
    assert_eq!(
        check_registered(log, &run, "GATE-VERIFY-02", &steps, |name| {
            Ok(captures[name].as_str().unwrap().as_bytes().to_vec())
        }),
        Ok(7)
    );
    let response = |step: &str| {
        let (_, raw) = captures[step].as_str().unwrap().split_once('\n').unwrap();
        Envelope::<Value>::decode(raw.as_bytes().trim_ascii_end()).unwrap()
    };
    let complete = response("complete").result.unwrap();
    assert_eq!(complete, response("reversed").result.unwrap());
    assert_eq!(complete["plans_checked"], true);
    assert_eq!(
        complete["closures"][0]["records"].as_array().unwrap().len(),
        2
    );
    let evidence = |name: &str| response(name).refusals[0].evidence.join("\n");
    assert!(evidence("planted").contains("pass_self_verified"));
    assert!(evidence("planted").contains("cites no gate_record"));
    assert!(evidence("partial").contains(SAFE));
    assert!(evidence("unapproved").contains("differs from the approved plan"));
    assert!(evidence("split").contains(&digest("cargo_lock", b"other lock")));
    assert!(evidence("missing-plan").contains(SAFE));
    if std::env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        println!(
            "\nBD022-CAPTURE {}",
            std::str::from_utf8(&child.stdout).unwrap().trim_end()
        );
    }
}

#[test]
fn selection_requires_distinct_pins_and_one_build_across_tasks() {
    let p = selected();
    let issues = p.root.join("two.jsonl");
    let cite = |name: &str| {
        let bytes = std::fs::read(p.records.join(name).join(RECORD)).unwrap();
        format!("gate_record:{}", digest(RECORD_KIND, &bytes))
    };
    let a = bead("a", "BD-101 x", "closed", QUAL, false, &cite("qual"), None);
    let b = bead(
        "b",
        "BD-102 y",
        "closed",
        SAFE,
        false,
        &cite("other-lock"),
        None,
    );
    std::fs::write(&issues, format!("{a}\n{b}\n")).unwrap();
    let plans = p.root.join("two.json");
    let audit = |step: &str| {
        verify(
            step,
            &[
                "beads",
                "audit",
                s(&issues),
                "--records",
                s(&p.records),
                "--trust",
                s(&p.trust_file),
                "--plans",
                s(&plans),
            ],
        )
    };
    let both = |second| json!({"BD-101":{(QUAL):pin(&p, "qual")},"BD-102":{(SAFE):second}});
    write(&p, "two.json", &both(pin(&p, "other-lock")));
    let (exit, reply) = audit("cross-task");
    assert_eq!(exit, 8);
    assert_eq!(reply.refusals[0].evidence.len(), 2);
    assert!(
        reply.refusals[0]
            .evidence
            .iter()
            .all(|s| s.contains("different builds"))
    );
    write(&p, "two.json", &both(pin(&p, "qual")));
    assert_eq!(audit("reused-pin").0, 2);
    std::fs::write(&plans, br#"{"BD-101":{},"BD-101":{}}"#).unwrap();
    assert_eq!(audit("duplicate-task").0, 2);
    write(&p, "two.json", &json!({"BD-101":{(QUAL):pin(&p, "qual")}}));
    let (exit, reply) = audit("unselected-task");
    assert_eq!(exit, 8);
    assert!(reply.refusals[0].evidence[0].contains("no approved plans supplied for BD-102"));
    assert_eq!(
        verify(
            "plans-alone",
            &["beads", "audit", s(&issues), "--plans", s(&plans)]
        )
        .0,
        2
    );
}
