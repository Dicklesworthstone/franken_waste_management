//! BD-008, GATE-REG-01: `fwaste-verify plan check [--plan <file>]` runs the plan's registry checks offline.
//!
//! - The plan passes. Its §51 equals the compiled gate register row for row, and every gate, refusal code, KA row and
//!   bead it names is defined: 158 gate rows, 248 refusal codes, 94 KA rows, 223 beads.
//! - Each planted defect is reported, by the real binary on a copy of the plan:
//!   - an undefined refusal code, KA row, bead and gate (FWASTE-REF-541);
//!   - a §51 row edited away from the compiled register, the case of a hand-edited generated table
//!     (FWASTE-REF-541);
//!   - a gate row without one of ADR-VER-08's classes, one that blocks a milestone earlier than its own, and a cap
//!     gate that blocks one (FWASTE-REF-540).
//! - Usage errors exit 2 with a next action.
//!
//! Each run logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use fwaste_core::gates::GATES;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const PLAN: &str = "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md";
const AS_OF: &str = "2026-12-01T00:00:00Z";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-plan-check")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn plan() -> String {
    std::fs::read_to_string(root().join(PLAN)).expect("the assembled plan")
}

/// Run `fwaste-verify` in `dir`; log the step and return its exit and envelope.
fn verify(step: &str, dir: &Path, args: &[&str]) -> (i32, Value) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run fwaste-verify");
    let exit = out.status.code().unwrap_or(-1);
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end()).unwrap_or_else(|e| {
        panic!(
            "{step}: not a checked envelope ({e:?}): {} | stderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(exit, i32::from(env.exit.code()), "{step}");
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-REG-01",
            "bead": "BD-008",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste-verify {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env
                .next_actions
                .iter()
                .map(|n| json!({"kind": n.kind, "argv": n.argv}))
                .collect::<Vec<_>>(),
        })
    );
    (exit, serde_json::from_slice(&out.stdout).unwrap())
}

fn codes(v: &Value) -> Vec<String> {
    v["refusals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["code"].as_str().unwrap().to_string())
        .collect()
}

fn evidence(v: &Value) -> String {
    v["refusals"].to_string()
}

/// The plan with the one line starting `prefix` changed by `edit`.
fn with_row(plan: &str, prefix: &str, edit: impl Fn(&str) -> String) -> String {
    let rows: Vec<&str> = plan.lines().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(rows.len(), 1, "{prefix}");
    let changed = edit(rows[0]);
    assert_ne!(changed, rows[0], "{prefix}: the edit changed nothing");
    plan.replacen(rows[0], &changed, 1)
}

#[test]
fn the_plan_passes_its_own_check() {
    let r = root();
    let p = r.join(PLAN);
    let (exit, v) = verify(
        "plan",
        &r,
        &[
            "plan",
            "check",
            "--plan",
            p.to_str().unwrap(),
            "--as-of",
            AS_OF,
        ],
    );
    assert_eq!(exit, 0, "{v}");
    let res = &v["result"];
    assert_eq!(res["report"], "plan");
    assert_eq!(res["gate_rows"], json!(GATES.len()), "{res}");
    assert_eq!(res["gate_rows"], json!(158));
    assert_eq!(res["refusal_codes"], json!(248));
    assert_eq!(res["ka_rows"], json!(94));
    assert_eq!(res["beads"], json!(223));
    let commands = res["scenario_commands"].as_object().unwrap();
    assert_eq!(commands.len(), 46);
    for (task, command) in commands {
        assert_eq!(command, &format!("e2e:{}", task.to_ascii_lowercase()));
    }
    let unmatched = res["scenarios_without_steps"].as_array().unwrap();
    assert_eq!(unmatched.len(), 30);
    for task in unmatched {
        let id = commands[task.as_str().unwrap()].as_str().unwrap();
        let why = fwaste_verify::e2e::scenarios::check_selection(
            id,
            "GATE-VERIFY-01",
            "M0",
            &[],
            &[],
            &[],
        )
        .unwrap_err();
        assert!(
            why.contains(id) && why.contains("No reviewed step inventory"),
            "{why}"
        );
        assert_eq!(
            fwaste_verify::e2e::scenarios::check_selection(
                &format!("{id}-diagnostic"),
                "GATE-VERIFY-01",
                "M0",
                &[],
                &[],
                &[]
            ),
            Ok(())
        );
    }
    assert!(!unmatched.contains(&json!("BD-038")));
    assert!(!unmatched.contains(&json!("BD-037")));
    assert!(!unmatched.contains(&json!("BD-039")));
    assert!(!unmatched.contains(&json!("BD-200")));
    assert!(!unmatched.contains(&json!("BD-202")));
    assert!(!unmatched.contains(&json!("BD-203")));
    assert!(!unmatched.contains(&json!("BD-241")));
    assert!(!unmatched.contains(&json!("BD-240")));
    assert!(unmatched.contains(&json!("BD-242")));
    assert!(!unmatched.contains(&json!("BD-239")));
    assert!(!unmatched.contains(&json!("BD-238")));
    assert!(!unmatched.contains(&json!("BD-227")));
    assert!(!unmatched.contains(&json!("BD-228")));
    assert!(!unmatched.contains(&json!("BD-229")));
    assert!(!unmatched.contains(&json!("BD-230")));
    assert!(!unmatched.contains(&json!("BD-231")));
    assert!(!unmatched.contains(&json!("BD-232")));
    assert!(unmatched.contains(&json!("BD-237")));
    assert_eq!(
        res["bootstrap_tasks"],
        json!([
            "BD-000", "BD-010", "BD-011", "BD-012", "BD-014", "BD-015", "BD-021", "BD-022",
            "BD-023", "BD-028", "BD-030"
        ])
    );
    assert_eq!(res["findings"], json!([]));
    // Run from the repository root, the plan needs no flag.
    let (exit, v) = verify("plan-default", &r, &["plan", "check", "--as-of", AS_OF]);
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["result"], *res);
}

#[test]
fn each_planted_defect_is_reported() {
    let d = fresh("planted");
    let text = plan();
    let run = |step: &str, planted: &str| {
        let p = d.0.join(format!("{step}.md"));
        std::fs::write(&p, planted).unwrap();
        verify(
            step,
            &d.0,
            &[
                "plan",
                "check",
                "--plan",
                p.to_str().unwrap(),
                "--as-of",
                AS_OF,
            ],
        )
    };

    // Ids no registry defines: each is reported once, with its line.
    let undefined = format!(
        "{text}\nPlanted: REF-999, KA-WST-99, BD-999 and GATE-NOPE-01, twice: REF-999 and GATE-NOPE-01.\n"
    );
    let (exit, v) = run("undefined", &undefined);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    let e = evidence(&v);
    for id in ["REF-999", "KA-WST-99", "BD-999", "GATE-NOPE-01"] {
        assert_eq!(e.matches(&format!("{id} ")).count(), 1, "{id} once: {e}");
    }
    assert!(e.contains("4 finding(s)"), "{e}");

    // Keep the table size constant. The quote and release checks still need the
    // missing producer, even if another valid id takes its place.
    let missing = with_row(&text, "| BD-238 |", |l| l.replacen("BD-238", "BD-998", 1));
    let (exit, v) = run("missing-quote-producer", &missing);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert_eq!(evidence(&v).matches("BD-238 ").count(), 1, "{v}");

    for (step, prefix, old, new, text_in_error) in [
        ("lost-scenario", "| BD-239 |", "§57.65", "§57.64", "§57.65"),
        (
            "borrowed-scenario",
            "### 57.65 ",
            "BD-239",
            "BD-238",
            "§57.65",
        ),
        (
            "lost-prerequisite",
            "| BD-239 |",
            "BD-012, BD-015",
            "BD-012",
            "BD-015",
        ),
        (
            "extra-prerequisite",
            "| BD-027 |",
            "BD-012, BD-015",
            "BD-012, BD-015, BD-028",
            "BD-028",
        ),
        (
            "missing-command",
            "| BD-239 |",
            "BD-239",
            "BD-004a",
            "no required e2e command",
        ),
    ] {
        let changed = with_row(&text, prefix, |line| line.replacen(old, new, 1));
        let (exit, v) = run(step, &changed);
        assert_eq!(exit, 8, "{step}: {v}");
        assert_eq!(codes(&v), ["FWASTE-REF-541"]);
        assert!(evidence(&v).contains(text_in_error), "{step}: {v}");
    }

    // Move one real edge without introducing any unknown task ids. A changed
    // grant, a lost prerequisite and a circular dependency all have to fail.
    for (step, task, old, new, why) in [
        (
            "extra-grant",
            "BD-028",
            "BD-021, BD-010",
            "BD-021, BD-008",
            "BD-008",
        ),
        ("lost-grant", "BD-021", "| BD-015 |", "| BD-012 |", "BD-015"),
        ("circular", "BD-010", "| — |", "| BD-021 |", "cycle"),
    ] {
        let changed = with_row(&text, &format!("| {task} |"), |line| {
            line.replacen(old, new, 1)
        });
        let (exit, v) = run(step, &changed);
        assert_eq!(exit, 8, "{v}");
        assert_eq!(codes(&v), ["FWASTE-REF-541"]);
        let e = evidence(&v);
        assert!(e.contains("bootstrap") && e.contains(why), "{e}");
    }

    // A §51 row that no longer matches the compiled register: the generated table is stale or was edited by hand.
    let edited = with_row(&text, "| GATE-SURF-01 |", |l| {
        l.replacen("| exit | SC |", "| exit | KA |", 1)
    });
    let (exit, v) = run("stale-register", &edited);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    let e = evidence(&v);
    assert!(
        e.contains("GATE-SURF-01: the compiled register's rung is not §51's"),
        "{e}"
    );
    assert!(e.contains("1 finding(s)"), "{e}");

    // A gate row without a class.
    let classless = with_row(&text, "| GATE-SURF-01 |", |l| {
        l.replacen("| exit | SC |", "| vibes | SC |", 1)
    });
    let (exit, v) = run("classless", &classless);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-540"], "{v}");
    assert!(
        evidence(&v).contains("GATE-SURF-01 has class \\\"vibes\\\""),
        "{v}"
    );

    // §55.3: a row that blocks a milestone earlier than its own, and a cap gate that blocks one.
    let delayed = text.replacen(
        "(GATE-DATA-03) passes by M0",
        "(GATE-DATA-03) passes by M1",
        1,
    );
    assert_ne!(delayed, text);
    let (exit, v) = run("lost-dialect-deadline", &delayed);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-540"], "{v}");
    assert!(evidence(&v).contains("§55.3 early exits"), "{v}");
    let early = with_row(&text, "| GATE-SURF-01 |", |l| {
        l.replacen("| Blocks M0 |", "| Blocks Week 1 |", 1)
    });
    let (exit, v) = run("blocks-earlier", &early);
    assert_eq!(exit, 8, "{v}");
    assert!(codes(&v).contains(&"FWASTE-REF-540".to_string()), "{v}");
    let e = evidence(&v);
    assert!(
        e.contains("GATE-SURF-01 blocks Week 1, but it is scheduled for M0"),
        "{e}"
    );
    let cap = with_row(&text, "| GATE-SURF-01 |", |l| {
        l.replacen("| exit | SC |", "| cap | SC |", 1)
    });
    let (exit, v) = run("cap-blocks", &cap);
    assert_eq!(exit, 8, "{v}");
    assert!(codes(&v).contains(&"FWASTE-REF-540".to_string()), "{v}");
    assert!(
        evidence(&v).contains("GATE-SURF-01 blocks M0, but its class is cap"),
        "{v}"
    );

    // Both kinds at once: both refusals, each with a next action.
    let both = format!("{classless}\nPlanted: BD-999.\n");
    let (exit, v) = run("both", &both);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541", "FWASTE-REF-540"], "{v}");
    assert_eq!(v["next_actions"].as_array().unwrap().len(), 2, "{v}");

    // GATE-REG-01: multiple active revisions in Appendix K, conflicting duplicate formula in Appendix D,
    // and §57 self-dependencies, non-bootstrap cycles, or backward milestone dependencies.
    let dup_active_rev = text.replacen(
        "- **KA-WST-04 rev 3**",
        "- **KA-WST-04 rev 3** (planted). Conflicting active revision.\n- **KA-WST-04 rev 3**",
        1,
    );
    assert_ne!(dup_active_rev, text);
    let (exit, v) = run("duplicate-active-revision", &dup_active_rev);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert!(evidence(&v).contains("repeats revision heading"), "{v}");

    let dup_ka_row = text.replacen(
        "- **KA-WST-01**",
        "- **KA-WST-01** (planted). Duplicate row.\n- **KA-WST-01**",
        1,
    );
    assert_ne!(dup_ka_row, text);
    let (exit, v) = run("duplicate-ka-row", &dup_ka_row);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert!(
        evidence(&v).contains("defines KA-WST-01 more than once"),
        "{v}"
    );

    let dup_formula = text.replacen(
        "**D.2 Moisture basis",
        "**D.2 Moisture basis (planted conflict).** w_dry = w_wet.\n**D.2 Moisture basis",
        1,
    );
    assert_ne!(dup_formula, text);
    let (exit, v) = run("duplicate-formula", &dup_formula);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert!(
        evidence(&v).contains("conflicting duplicate formula D.2"),
        "{v}"
    );

    let self_dep = with_row(&text, "| BD-060 |", |l| {
        l.replacen("| BD-012, BD-015 |", "| BD-012, BD-060 |", 1)
    });
    let (exit, v) = run("self-dependency", &self_dep);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert!(evidence(&v).contains("BD-060 depends on itself"), "{v}");

    let m1_cycle = with_row(&text, "| BD-060 |", |l| {
        l.replacen("| BD-012, BD-015 |", "| BD-012, BD-061 |", 1)
    });
    let (exit, v) = run("non-bootstrap-cycle", &m1_cycle);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert!(evidence(&v).contains("dependency cycle"), "{v}");

    let backward_ms = with_row(&text, "| BD-001 |", |l| {
        l.replacen("| BD-000 |", "| BD-000, BD-036 |", 1)
    });
    let (exit, v) = run("backward-milestone-dependency", &backward_ms);
    assert_eq!(exit, 8, "{v}");
    assert_eq!(codes(&v), ["FWASTE-REF-541"], "{v}");
    assert!(
        evidence(&v).contains("depends on later-milestone task BD-036"),
        "{v}"
    );
}

#[test]
fn plan_check_usage_errors_say_what_to_add() {
    let d = fresh("usage");
    for (step, args) in [
        ("no-subcommand", vec!["plan"]),
        ("wrong-subcommand", vec!["plan", "lint"]),
        ("unknown-flag", vec!["plan", "check", "--records", "x"]),
        ("flag-without-value", vec!["plan", "check", "--plan"]),
        (
            "no-such-plan",
            vec!["plan", "check", "--plan", "/nonexistent-fwaste-plan.md"],
        ),
        // The scratch directory holds no plan, so the default path does not resolve.
        ("no-default-plan", vec!["plan", "check"]),
    ] {
        let (exit, v) = verify(step, &d.0, &args);
        assert_eq!(exit, 2, "{step}: {v}");
        assert!(
            !v["next_actions"].as_array().unwrap().is_empty(),
            "{step}: {v}"
        );
    }
}
