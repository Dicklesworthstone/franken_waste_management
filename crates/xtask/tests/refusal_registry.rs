//! BD-014: `registries/refusals.toml` and `fwaste-core`'s registry table equal the plan's Appendix I catalog, and
//! GATE-CORE-02's static conditions are measured on that catalog.
//!
//! GATE-CORE-02 also caps `human` next actions at 25% and requires every `cmd` action to run. The cap is measured
//! and printed here, not asserted: on plan v1.2 it fails, which BD-014 records. Running the `cmd` actions needs
//! the verbs (BD-030).

use serde_json::json;
use std::path::PathBuf;
use xtask::refusals::{self, Catalog};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn catalog() -> Catalog {
    let plan = std::fs::read_to_string(root().join(refusals::PLAN))
        .expect("the plan is in the repository");
    refusals::extract(&plan).unwrap_or_else(|e| panic!("Appendix I does not parse: {e:#?}"))
}

#[test]
fn the_committed_registry_files_match_the_plan_catalog() {
    let cat = catalog();
    let mut stale = Vec::new();
    for (path, want) in [
        (refusals::TOML_PATH, refusals::render_toml(&cat)),
        (refusals::RUST_PATH, refusals::render_rust(&cat)),
    ] {
        let have = std::fs::read_to_string(root().join(path)).unwrap_or_default();
        if have != want {
            println!("=== BEGIN {path} ===\n{want}=== END {path} ===");
            stale.push(path);
        }
    }
    assert!(
        stale.is_empty(),
        "stale registry files {stale:?}: the regenerated contents are printed above"
    );
}

#[test]
fn gate_core_02_static_conditions_on_the_plan_catalog() {
    let cat = catalog();
    let l = refusals::lint(&cat);
    println!(
        "{}",
        json!({
            "check": "gate-core-02-static",
            "codes": l.total,
            "blocks": cat.blocks.len(),
            "defects": l.defects,
            "human": l.human.len(),
            "human_percent": format!("{:.1}", l.human_percent()),
            "human_cap_percent": refusals::HUMAN_CAP_PERCENT,
            "human_cap_met": l.human_cap_met(),
            "cmd_with_placeholders": l.cmd_with_placeholders,
            "human_codes": l.human,
        })
    );
    assert!(l.defects.is_empty(), "structural defects: {:#?}", l.defects);
    assert!(l.total >= 200, "Appendix I lists {} codes", l.total);
    // The wording guards fwaste-core implements are all registered with exit 3.
    for code in 490..=497 {
        let r = cat.refusals.iter().find(|r| r.code == code);
        assert_eq!(r.map(|r| r.exit), Some(3), "FWASTE-REF-{code}");
    }
}
