//! BD-030: `registries/verbs.toml` is a clean registry, and `fwaste-cli`'s generated table equals it (ADR-SURF-01:
//! one source). On a mismatch the regenerated `crates/fwaste-cli/src/verbs.rs` is printed.

use std::path::PathBuf;
use xtask::verbs;

fn read(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn the_generated_verb_table_matches_the_registry() {
    let r =
        verbs::parse(&read(verbs::TOML_PATH), &read(verbs::SCOPE_PATH)).unwrap_or_else(|errs| {
            panic!(
                "{} is not a clean registry:\n{}",
                verbs::TOML_PATH,
                errs.join("\n")
            )
        });
    let want = verbs::render_rust(&r);
    let have = read(verbs::RUST_PATH);
    if have != want {
        println!(
            "=== BEGIN {} ===\n{want}=== END {} ===",
            verbs::RUST_PATH,
            verbs::RUST_PATH
        );
    }
    assert!(
        have == want,
        "{} is stale: the regenerated contents are printed above",
        verbs::RUST_PATH
    );
    // The table the CLI runs from is the one checked here.
    assert_eq!(fwaste_cli::verbs::VERBS.len(), r.verbs.len());
    assert_eq!(fwaste_cli::verbs::MILESTONE, r.milestone.as_str());
}
