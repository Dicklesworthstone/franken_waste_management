//! BD-017: `cargo xtask check-stack-use` (ADR-SUB-03) on this repository and on planted repositories.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use xtask::stack_use::{Report, Status, check};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn status(r: &Report, id: &str) -> Status {
    r.conditions.iter().find(|c| c.id == id).unwrap().status
}

#[test]
fn this_repository_pins_one_runtime_and_is_not_yet_admitted() {
    let r = check(&repo_root()).unwrap();
    assert_eq!(status(&r, "one-runtime-package-id"), Status::Pass, "{r:?}");
    let reached = r
        .conditions
        .iter()
        .find(|c| c.id == "cx-call-site-reached")
        .unwrap();
    assert_eq!(
        reached.status,
        Status::Pass,
        "fwaste-cli must reach fwaste-runtime's non-test Cx call site: {reached:?}"
    );
    for id in [
        "one-durable-event-through-retry",
        "native-timeout-and-reap",
        "exact-retry-after-lost-ack",
        "lab-determinism",
    ] {
        assert_eq!(status(&r, id), Status::Unproven, "{id}");
    }
    assert!(!r.admitted, "a check that cannot see runs must never admit");
}

/// A planted repository, removed when dropped.
struct Planted(PathBuf);

impl Drop for Planted {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Plant<'a> {
    /// `(name, version, direct dependencies)` in the main lockfile.
    lock: Vec<(&'a str, &'a str, Vec<&'a str>)>,
    ingest_lock: Option<Vec<(&'a str, &'a str, Vec<&'a str>)>>,
    runtime_src: &'a str,
    cli_main: bool,
}

fn lockfile(pkgs: &[(&str, &str, Vec<&str>)]) -> String {
    let mut s = String::from("version = 4\n");
    for (name, version, deps) in pkgs {
        s += &format!("\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n");
        if !deps.is_empty() {
            let ds: Vec<String> = deps.iter().map(|d| format!("\"{d}\"")).collect();
            s += &format!("dependencies = [{}]\n", ds.join(", "));
        }
    }
    s
}

fn plant(name: &str, p: &Plant) -> Planted {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("stack-use")
        .join(format!("{name}-{}-{n}", std::process::id()));
    let w = |rel: &str, body: &str| {
        let f = root.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, body).unwrap();
    };
    w(
        "registries/scope.toml",
        "milestone = \"M0\"\n\n[[closure]]\nname = \"main\"\nmanifest = \"Cargo.toml\"\n\n[[closure]]\nname = \"ingest\"\n\
         manifest = \"ingest/Cargo.toml\"\n\n[[dependency]]\nname = \"asupersync\"\nversion = \"=0.7.0\"\n",
    );
    w(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/fwaste-runtime\", \"crates/fwaste-cli\", \"crates/xtask\"]\n",
    );
    w(
        "crates/fwaste-runtime/Cargo.toml",
        "[package]\nname = \"fwaste-runtime\"\n",
    );
    w("crates/fwaste-runtime/src/lib.rs", p.runtime_src);
    w(
        "crates/fwaste-cli/Cargo.toml",
        "[package]\nname = \"fwaste-cli\"\n",
    );
    w(
        if p.cli_main {
            "crates/fwaste-cli/src/main.rs"
        } else {
            "crates/fwaste-cli/src/lib.rs"
        },
        include_str!("../../fwaste-cli/src/main.rs"),
    );
    w("crates/xtask/Cargo.toml", "[package]\nname = \"xtask\"\n");
    w("crates/xtask/src/main.rs", "fn main() {}\n");
    w("Cargo.lock", &lockfile(&p.lock));
    if let Some(l) = &p.ingest_lock {
        w("ingest/Cargo.lock", &lockfile(l));
    }
    Planted(root)
}

const RUNTIME_SRC: &str = include_str!("../../fwaste-runtime/src/lib.rs");

fn good() -> Plant<'static> {
    Plant {
        lock: vec![
            ("asupersync", "0.7.0", vec![]),
            ("fwaste-runtime", "0.1.0", vec!["asupersync"]),
            ("fwaste-cli", "0.1.0", vec!["fwaste-runtime"]),
            ("xtask", "0.1.0", vec![]),
        ],
        ingest_lock: Some(vec![
            ("fsqlite", "0.5.1", vec!["asupersync"]),
            ("asupersync", "0.6.2", vec![]),
        ]),
        runtime_src: RUNTIME_SRC,
        cli_main: true,
    }
}

#[test]
fn a_planted_good_repository_passes_both_static_conditions() {
    let dir = plant("good", &good());
    let r = check(&dir.0).unwrap();
    assert_eq!(status(&r, "one-runtime-package-id"), Status::Pass, "{r:?}");
    assert_eq!(status(&r, "cx-call-site-reached"), Status::Pass, "{r:?}");
    assert!(!r.admitted);
}

#[test]
fn every_planted_package_id_violation_fails() {
    let cases: Vec<(&str, Plant)> = vec![
        ("two versions", {
            let mut p = good();
            p.lock.push(("asupersync", "0.6.2", vec![]));
            p
        }),
        ("wrong version", {
            let mut p = good();
            p.lock[0].1 = "0.6.2";
            p
        }),
        ("a second direct user", {
            let mut p = good();
            p.lock[2].2.push("asupersync");
            p
        }),
        ("absent from main", {
            let mut p = good();
            p.lock.remove(0);
            p.lock[0].2.clear();
            p
        }),
        ("absent from ingest", {
            let mut p = good();
            p.ingest_lock = Some(vec![("fsqlite", "0.5.1", vec![])]);
            p
        }),
        ("no ingest lock", {
            let mut p = good();
            p.ingest_lock = None;
            p
        }),
        ("two in the ingest closure", {
            let mut p = good();
            p.ingest_lock = Some(vec![
                ("asupersync", "0.7.0", vec![]),
                ("asupersync", "0.6.2", vec![]),
            ]);
            p
        }),
    ];
    for (name, p) in cases {
        let dir = plant(&name.replace(' ', "-"), &p);
        let r = check(&dir.0).unwrap();
        assert_eq!(
            status(&r, "one-runtime-package-id"),
            Status::Fail,
            "{name}: {r:?}"
        );
        assert!(!r.admitted, "{name}");
    }
}

#[test]
fn a_call_site_only_in_tests_or_no_command_reaching_it_fails() {
    let mut only_tests = good();
    only_tests.runtime_src = "pub fn f() {}\n// asupersync::cx::Cx in a comment\n#[cfg(test)]\nmod t { use asupersync::cx::Cx; }\n";
    let mut no_binary = good();
    no_binary.cli_main = false;
    let mut not_linked = good();
    not_linked.lock[2].2.clear();
    let mut import_only = good();
    import_only.runtime_src =
        "use asupersync::cx::Cx;\npub fn run_checked() { /* Cx::current(); cx.checkpoint(); */ }\n";
    for (name, p) in [
        ("only-tests", only_tests),
        ("no-binary", no_binary),
        ("not-linked", not_linked),
        ("import-only", import_only),
    ] {
        let dir = plant(name, &p);
        let r = check(&dir.0).unwrap();
        assert_eq!(
            status(&r, "cx-call-site-reached"),
            Status::Fail,
            "{name}: {r:?}"
        );
        assert_eq!(status(&r, "one-runtime-package-id"), Status::Pass, "{name}");
    }
    let planted = plant("unreached", &good());
    let main = include_str!("../../fwaste-cli/src/main.rs");
    for replacement in ["/* .run_checked( */.other(", r#".other(".run_checked(", "#] {
        let edited = main.replace(".run_checked(", replacement);
        assert_ne!(edited, main);
        std::fs::write(planted.0.join("crates/fwaste-cli/src/main.rs"), edited).unwrap();
        let report = check(&planted.0).unwrap();
        assert_eq!(status(&report, "cx-call-site-reached"), Status::Fail);
    }
}
