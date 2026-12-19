//! BD-008: `registries/gates.toml` and `fwaste_core::gates` equal the plan's §51 gate register, every gate the plan
//! names is registered (GATE-REG-01's "0 undefined references" for gates), and each kind of planted register defect
//! is reported. Each test logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;
use xtask::gates::{self, Gate};
use xtask::plan_refs;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn plan() -> String {
    std::fs::read_to_string(root().join(gates::PLAN)).expect("the plan is in the repository")
}

fn register() -> Vec<Gate> {
    gates::extract(&plan()).unwrap_or_else(|e| panic!("§51 does not parse: {e:#?}"))
}

fn step(name: &str, started: Instant, artifact: &str) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-REG-01",
            "bead": "BD-008",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": name,
            "command": format!("cargo test -p xtask --test gate_register {name}"),
            "exit_code": 0,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact.as_bytes())),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": [],
            "next_actions": [],
        })
    );
}

#[test]
fn the_committed_register_files_match_the_plans_section_51() {
    let t = Instant::now();
    let g = register();
    assert_eq!(g.len(), 158);
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    let mut milestones: BTreeMap<&str, usize> = BTreeMap::new();
    for x in &g {
        *classes.entry(x.class.as_str()).or_default() += 1;
        *milestones.entry(x.milestone.as_str()).or_default() += 1;
    }
    assert_eq!(
        classes,
        BTreeMap::from([("cap", 52), ("exit", 101), ("monitor", 3), ("review", 2)])
    );
    println!("milestones: {milestones:?}");
    // Rows the plan defines by hand, each derived by a different rule.
    let row = |id: &str, arm: Option<&str>| {
        g.iter()
            .find(|x| x.id == id && x.arm.as_deref() == arm)
            .unwrap_or_else(|| panic!("{id} {arm:?} is not registered"))
            .clone()
    };
    for (id, arm, class, rung, milestone) in [
        ("GATE-SURF-01", None, "exit", "SC", "M0"),
        ("GATE-STREAM-01", None, "exit", "KA", "M1"),
        ("GATE-DATA-01", None, "cap", "SC", "Week 1"),
        ("GATE-KILL-01", None, "exit", "FI", "M1.5"),
        ("GATE-DECIDE-01", Some("M0 arm"), "exit", "KA", "M0"),
        ("GATE-DECIDE-01", Some("M1 arm"), "exit", "KA", "M1"),
        ("GATE-AGENT-01", Some("dry run"), "cap", "ST", "M1"),
        ("GATE-AGENT-01", Some("exit"), "cap", "ST", "M2"),
        (
            "GATE-FIELD-02",
            Some("checkpoints 1 and 2"),
            "monitor",
            "SC",
            "standing",
        ),
    ] {
        let r = row(id, arm);
        assert_eq!(
            (r.class.as_str(), r.rung.as_str(), r.milestone.as_str()),
            (class, rung, milestone),
            "{id} {arm:?}"
        );
    }
    // A pass cell with absolute-value bars keeps them.
    assert!(
        row("GATE-ROUTE-02", None)
            .pass
            .contains("|insertion − Oracle|")
    );

    let mut stale = Vec::new();
    for (path, want) in [
        (gates::TOML_PATH, gates::render_toml(&g)),
        (gates::RUST_PATH, gates::render_rust(&g)),
    ] {
        let have = std::fs::read_to_string(root().join(path)).unwrap_or_default();
        if have != want {
            println!("=== BEGIN {path} ===\n{want}=== END {path} ===");
            stale.push(path);
        }
    }
    assert!(
        stale.is_empty(),
        "stale register files {stale:?}: regenerated above"
    );
    // The compiled-in table is the same register.
    assert_eq!(fwaste_core::gates::GATES.len(), g.len());
    for (a, b) in fwaste_core::gates::GATES.iter().zip(&g) {
        assert_eq!(
            (a.id, a.arm, a.class, a.rung, a.milestone, a.pass),
            (
                b.id.as_str(),
                b.arm.as_deref(),
                b.class.as_str(),
                b.rung.as_str(),
                b.milestone.as_str(),
                b.pass.as_str()
            )
        );
    }
    step("register_matches_section_51", t, &gates::render_toml(&g));
}

#[test]
fn every_gate_the_plan_names_is_registered() {
    let t = Instant::now();
    let text = plan();
    let g = register();
    let undefined = gates::undefined_references(&text, &g);
    assert!(
        undefined.is_empty(),
        "undefined gate references:\n{}",
        undefined.join("\n")
    );
    // The plan names families such as `GATE-SUB-*` (§45's gates); each stands for its registered members.
    for family in ["GATE-SUB-*", "GATE-GYM-*", "GATE-TWIN-*"] {
        assert!(text.contains(family), "the plan names {family}");
    }
    // A planted reference to an unregistered gate is reported once, with its line, and so is a family with no
    // registered member.
    let planted = format!(
        "{text}\nSee GATE-NOPE-01 and GATE-NOPE-01 again; GATE-… is a pattern, not an id.\n\
         GATE-SUB-* has members; GATE-NOPE-* has none.\n"
    );
    let found = gates::undefined_references(&planted, &g);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].ends_with("GATE-NOPE-01 is not in the gate register"),
        "{found:?}"
    );
    assert!(
        found[1].ends_with("GATE-NOPE-* names no gate in the gate register"),
        "{found:?}"
    );
    step("no_undefined_gate_references", t, &found.join("\n"));
}

#[test]
fn each_planted_register_defect_is_reported() {
    let t = Instant::now();
    let text = plan();
    let anchor = "| GATE-CLAIM-01 | 8.7 | exit | SC |";
    assert!(text.contains(anchor));
    let swap = |from: &str, to: &str| {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text.replacen(from, to, 1)
    };
    let extra = |row: &str| text.replacen(anchor, &format!("{row}\n{anchor}"), 1);
    let cases = [
        (
            "a class outside ADR-VER-08",
            swap(anchor, "| GATE-CLAIM-01 | 8.7 | blocking | SC |"),
            "has class \"blocking\"",
        ),
        (
            "a gate without a class",
            swap(anchor, "| GATE-CLAIM-01 | 8.7 |  | SC |"),
            "has class \"\"",
        ),
        (
            "an unknown rung",
            swap(anchor, "| GATE-CLAIM-01 | 8.7 | exit | ZZ |"),
            "has rung \"ZZ\"",
        ),
        (
            "a gate registered twice",
            extra("| GATE-CLAIM-01 | 8.7 | exit | SC | again | Blocks M0 |"),
            "GATE-CLAIM-01 is registered twice",
        ),
        (
            "a row missing a cell",
            extra("| GATE-SHORT-01 | 1.1 | exit | SC |"),
            "a gate row has 6 cells, not 4",
        ),
        (
            "an empty pass",
            extra("| GATE-EMPTY-01 | 1.1 | exit | SC |  | Blocks M0 |"),
            "GATE-EMPTY-01 has no pass",
        ),
        (
            "a malformed id",
            extra("| GATE-bad | 1.1 | exit | SC | x | y |"),
            "\"GATE-bad\" is not a gate id",
        ),
    ];
    for (what, planted, needle) in &cases {
        match gates::extract(planted) {
            Ok(_) => panic!("planted {what} was not reported"),
            Err(errs) => assert!(
                errs.iter().any(|e| e.contains(needle)),
                "{what}: {errs:#?} lacks {needle:?}"
            ),
        }
    }
    // A §51.5 row whose gate defines no milestone has none to inherit.
    let dated = text.replacen(
        "| GATE-WEDGE-01 |",
        "| GATE-UNDATED-01 | 6 | review | AS | someday | nothing |\n| GATE-WEDGE-01 |",
        1,
    );
    let errs = gates::extract(&dated).expect_err("an undated §51.5 row");
    assert!(
        errs.iter()
            .any(|e| e.contains("GATE-UNDATED-01 has no milestone")),
        "{errs:#?}"
    );
    step(
        "planted_register_defects",
        t,
        &format!("{} cases", cases.len() + 1),
    );
}

#[test]
fn a_gate_is_dated_by_its_own_definition_not_by_a_mention_in_sections_50_to_54() {
    let t = Instant::now();
    let text = plan();
    // GATE-REG-01 is defined in §60.3, after the verification part (§50–54) that mentions gates in passing.
    let real = text
        .find("- **GATE-REG-01 (M0; exit).**")
        .expect("GATE-REG-01 is defined in the plan");
    let heading = "### 50.5 Gates\n";
    let at = text.find(heading).expect("§50.5 exists") + heading.len();
    assert!(at < real, "§50.5 comes before GATE-REG-01's definition");
    // A definition-shaped line for it in §50.5, dated M3, comes first in the file; the register still dates the gate
    // by its own definition.
    let planted = format!(
        "{}- **GATE-REG-01 (M3).** A planted mention.\n{}",
        &text[..at],
        &text[at..]
    );
    let g = gates::extract(&planted).unwrap_or_else(|e| panic!("{e:#?}"));
    let reg = g.iter().find(|x| x.id == "GATE-REG-01").unwrap();
    assert_eq!(reg.milestone, "M0", "{reg:?}");
    step(
        "definition_outside_sections_50_to_54_wins",
        t,
        &format!("{reg:?}"),
    );
}

#[test]
fn every_refusal_code_ka_row_and_bead_the_plan_names_is_defined() {
    let t = Instant::now();
    let text = plan();
    let ka = xtask::ka::Register::load(&root()).unwrap_or_else(|e| panic!("{e:?}"));
    let defined = |plan: &str| plan_refs::Defined {
        refusals: fwaste_core::registry::REFUSALS
            .iter()
            .map(|r| r.code)
            .collect(),
        ka: ka.rows().iter().map(|r| r.id.clone()).collect(),
        beads: plan_refs::beads(plan),
    };
    let d = defined(&text);
    let mut original = d.beads.clone();
    for n in (37..=39).chain(200..=237) {
        assert!(
            original.remove(&format!("BD-{n:03}")),
            "missing §57.21 row {n}"
        );
    }
    assert_eq!(original.len(), 177, "original §57 tasks");
    assert_eq!(
        d.beads.len(),
        218,
        "the §57 bead table including integration"
    );
    assert_eq!(d.refusals.len(), 248);
    let undefined = plan_refs::undefined(&text, &d);
    assert!(
        undefined.is_empty(),
        "undefined references:\n{}",
        undefined.join("\n")
    );
    // Planted: an unregistered refusal code, KA row and bead, named twice; and a bead row outside §57, which
    // defines nothing.
    let planted = format!(
        "{text}\nSee FWASTE-REF-999, KA-99, BD-999, and BD-999 again.\n## 99. Elsewhere\n| BD-998 | not the bead table |\n"
    );
    let found = plan_refs::undefined(&planted, &defined(&planted));
    let ids: Vec<&str> = found
        .iter()
        .map(|f| f.split(": ").nth(1).unwrap().split(' ').next().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["REF-999", "KA-WST-99", "BD-999", "BD-998"],
        "{found:?}"
    );
    step(
        "no_undefined_refusal_ka_or_bead_references",
        t,
        &found.join("\n"),
    );
}
