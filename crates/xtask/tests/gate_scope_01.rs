//! GATE-SCOPE-01 / BD-010: `xtask check-allowlist` end to end.
//!
//! Each test writes a real fixture repository (Cargo workspaces, `Cargo.lock`, the real
//! `registries/scope.toml`), runs the compiled `xtask` binary on it, and asserts the report. No mocks: the binary
//! reads the fixtures through `cargo metadata` exactly as it reads the real repository. Every step prints one
//! ADR-VER-04 JSON line (run id, step, command, exit code, envelope digest, duration, refusal codes, next actions);
//! `tests/e2e/gate-scope-01/bd-010.sh` collects them into the evidence bundle.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const SCOPE: &str = include_str!("../../../registries/scope.toml");

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("gate-scope-01")
            .join(name);
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clear old fixture");
        }
        std::fs::create_dir_all(root.join("registries")).expect("fixture dir");
        let f = Fixture { root };
        f.write("registries/scope.toml", SCOPE);
        f
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        std::fs::write(p, text).expect("write fixture file");
    }

    /// A workspace at `dir` ("" for the root) whose members are `crates/<name>`.
    fn workspace(&self, dir: &str, members: &[&str], exclude: &[&str]) {
        let quote = |v: &[&str]| {
            v.iter()
                .map(|m| format!("{m:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let members: Vec<String> = members.iter().map(|m| format!("crates/{m}")).collect();
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let text = format!(
            "[workspace]\nresolver = \"3\"\nmembers = [{}]\nexclude = [{}]\n",
            quote(&members),
            quote(exclude)
        );
        self.write(&join(dir, "Cargo.toml"), &text);
    }

    /// A crate `crates/<name>` inside workspace `dir` with the given dependency tables (TOML text).
    fn krate(&self, dir: &str, name: &str, deps: &str) {
        let text = format!(
            "[package]\nname = {name:?}\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{deps}\n"
        );
        self.write(&join(dir, &format!("crates/{name}/Cargo.toml")), &text);
        self.write(&join(dir, &format!("crates/{name}/src/lib.rs")), "");
    }

    /// A `Cargo.lock` for workspace `dir` listing these package names (the resolved closure).
    fn lock(&self, dir: &str, names: &[&str]) {
        let mut text = String::from("version = 4\n");
        for n in names {
            text.push_str(&format!(
                "\n[[package]]\nname = {n:?}\nversion = \"1.0.0\"\n"
            ));
        }
        self.write(&join(dir, "Cargo.lock"), &text);
    }

    /// The clean M0 main closure every scenario starts from.
    fn clean_main(&self) {
        self.workspace(
            "",
            &["xtask", "fwaste-wire", "fwaste-runtime", "fwaste-verify"],
            &["ingest", "mcp", "oracle"],
        );
        self.krate(
            "",
            "xtask",
            "[dependencies]\ntoml = \"0.8\"\nserde = \"1\"\n",
        );
        self.krate(
            "",
            "fwaste-wire",
            "[dependencies]\nserde = \"1\"\nserde_json = \"1\"\n",
        );
        self.krate(
            "",
            "fwaste-runtime",
            "[dependencies]\nasupersync = \"=0.7.0\"\n",
        );
        self.krate("", "fwaste-verify", "[dependencies]\nfwaste-wire = { path = \"../fwaste-wire\" }\n\n[dev-dependencies]\nhighs = \"1\"\nproptest = \"1\"\n");
        self.lock(
            "",
            &[
                "xtask",
                "fwaste-wire",
                "fwaste-runtime",
                "fwaste-verify",
                "serde",
                "serde_json",
                "toml",
                "asupersync",
                "highs",
                "proptest",
            ],
        );
    }
}

fn join(dir: &str, rel: &str) -> String {
    if dir.is_empty() {
        rel.to_string()
    } else {
        format!("{dir}/{rel}")
    }
}

struct Run {
    exit: i32,
    report: Value,
    stdout: String,
    stderr: String,
}

/// Run the real `xtask check-allowlist` binary and log one ADR-VER-04 line for this step.
fn run(step: &str, root: &Path, extra: &[&str]) -> Run {
    let mut args = vec![
        "check-allowlist".to_string(),
        "--root".to_string(),
        root.display().to_string(),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(&args)
        .output()
        .expect("run xtask");
    let duration_ms = started.elapsed().as_millis();
    let exit = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let report: Value = serde_json::from_str(stdout.trim()).unwrap_or(Value::Null);
    let violations = report["violations"].as_array().cloned().unwrap_or_default();
    let mut codes: Vec<String> = violations
        .iter()
        .filter_map(|v| {
            v["refusal"]
                .as_str()
                .or(v["kill"].as_str())
                .map(str::to_string)
        })
        .collect();
    codes.extend(
        violations
            .iter()
            .filter_map(|v| v["rule"].as_str().map(|r| format!("rule:{r}"))),
    );
    codes.sort();
    codes.dedup();
    let mut next: Vec<String> = violations
        .iter()
        .filter_map(|v| v["next"].as_str().map(str::to_string))
        .collect();
    next.sort();
    next.dedup();
    let line = serde_json::json!({
        "log": "ADR-VER-04",
        "gate": "GATE-SCOPE-01",
        "bead": "BD-010",
        "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
        "step": step,
        "command": format!("xtask {}", args.join(" ").replace(&root.display().to_string(), "<fixture>")),
        "exit_code": exit,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(stdout.trim().as_bytes())),
        "duration_ms": duration_ms,
        "refusal_codes": codes,
        "next_actions": next,
    });
    println!("{line}");
    Run {
        exit,
        report,
        stdout,
        stderr,
    }
}

impl Run {
    fn rules(&self) -> Vec<String> {
        let mut r: Vec<String> = self.report["violations"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v["rule"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        r.sort();
        r
    }

    fn violation(&self, rule: &str, subject: &str) -> &Value {
        self.report["violations"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|v| v["rule"] == rule && v["subject"] == subject)
            })
            .unwrap_or_else(|| panic!("no {rule} violation for {subject}\n{}", self.explain()))
    }

    /// A failing step prints its last envelope and its next actions (ADR-VER-04).
    fn explain(&self) -> String {
        format!(
            "exit {}\nenvelope: {}\nstderr:\n{}",
            self.exit,
            self.stdout.trim(),
            self.stderr
        )
    }

    fn expect(&self, exit: i32, rules: &[&str]) {
        let mut want: Vec<String> = rules.iter().map(|s| s.to_string()).collect();
        want.sort();
        assert_eq!(
            (self.exit, self.rules()),
            (exit, want),
            "\n{}",
            self.explain()
        );
    }
}

#[test]
fn clean_m0_workspace_passes() {
    let f = Fixture::new("clean");
    f.clean_main();
    let r = run("clean-m0-workspace", &f.root, &[]);
    r.expect(0, &[]);
    assert_eq!(r.report["ok"], true);
    assert_eq!(r.report["kill"], Value::Null);
    assert_eq!(
        r.report["closures"][0]["counted"],
        3,
        "xtask is not counted: {}",
        r.explain()
    );
}

#[test]
fn forbidden_crates_are_refused_directly_and_transitively() {
    let f = Fixture::new("forbidden");
    f.clean_main();
    f.krate(
        "",
        "fwaste-wire",
        "[dependencies]\nserde = \"1\"\nfa-journal = \"1\"\n",
    );
    f.lock(
        "",
        &[
            "xtask",
            "fwaste-wire",
            "fwaste-runtime",
            "fwaste-verify",
            "serde",
            "toml",
            "asupersync",
            "highs",
            "proptest",
            "fa-journal",
            "fs-matdb",
        ],
    );
    let r = run("forbidden-crate-in-closure", &f.root, &[]);
    r.expect(
        3,
        &[
            "forbidden-crate",
            "forbidden-crate-in-closure",
            "forbidden-crate-in-closure",
        ],
    );
    assert!(
        r.violation("forbidden-crate", "fa-journal")["next"]
            .as_str()
            .unwrap()
            .contains("fa --json")
    );
    assert!(
        r.violation("forbidden-crate-in-closure", "fs-matdb")["detail"]
            .as_str()
            .unwrap()
            .contains("ADR-SUB-05")
    );
    assert_eq!(
        r.report["kill"],
        Value::Null,
        "a banned dependency is a failed cap, not KILL-SCOPE-1"
    );
}

#[test]
fn verbs_outside_the_milestone_allowlist_are_ref_535() {
    let f = Fixture::new("verbs");
    f.clean_main();
    f.write(
        "registries/verbs.toml",
        "[[verb]]\nid = \"triage\"\nmilestone = \"M0\"\n\n[[verb]]\nid = \"decide.card\"\nmilestone = \"M1\"\n",
    );
    f.write(
        "exposed.txt",
        "triage\ndecide.card   # an M1 verb exposed at M0\nghost.verb\n",
    );
    let exposed = f.root.join("exposed.txt").display().to_string();
    let r = run(
        "verb-outside-milestone",
        &f.root,
        &["--exposed-verbs", &exposed],
    );
    r.expect(
        3,
        &[
            "verb-not-registered-for-milestone",
            "verb-not-registered-for-milestone",
        ],
    );
    for verb in ["decide.card", "ghost.verb"] {
        let v = r.violation("verb-not-registered-for-milestone", verb);
        assert_eq!(v["refusal"], "FWASTE-REF-535");
        assert_eq!(v["next"], "fwaste robot-docs verb list --milestone M0");
    }
    // At M1 the M1 verb is allowed; the unregistered one still is not.
    let r = run(
        "verb-at-m1",
        &f.root,
        &["--exposed-verbs", &exposed, "--milestone", "M1"],
    );
    r.expect(3, &["verb-not-registered-for-milestone"]);
    r.violation("verb-not-registered-for-milestone", "ghost.verb");
}

#[test]
fn runtime_dependency_outside_its_owner_is_refused() {
    let f = Fixture::new("runtime-owner");
    f.clean_main();
    f.krate(
        "",
        "fwaste-wire",
        "[dependencies]\nserde = \"1\"\nasupersync = \"=0.7.0\"\n",
    );
    let r = run("runtime-dependency-outside-owner", &f.root, &[]);
    r.expect(3, &["runtime-dependency-outside-owner"]);
    assert!(
        r.violation("runtime-dependency-outside-owner", "asupersync")["detail"]
            .as_str()
            .unwrap()
            .contains("fwaste-wire")
    );
}

#[test]
fn ingest_linked_into_the_core_is_refused() {
    let f = Fixture::new("ingest-link");
    f.clean_main();
    f.workspace("ingest", &["fwaste-ingest"], &[]);
    f.krate("ingest", "fwaste-ingest", "[dependencies]\nfsqlite = \"=0.5.1\"\nfwaste-wire = { path = \"../../../crates/fwaste-wire\" }\n");
    f.lock(
        "ingest",
        &[
            "fwaste-ingest",
            "fwaste-wire",
            "fsqlite",
            "asupersync",
            "serde",
            "serde_json",
        ],
    );
    // Ingest may link main's types: that alone passes.
    run("ingest-links-main", &f.root, &[]).expect(0, &[]);
    // Main may never link ingest.
    f.krate("", "fwaste-wire", "[dependencies]\nserde = \"1\"\nfwaste-ingest = { path = \"../../ingest/crates/fwaste-ingest\" }\n");
    let r = run("ingest-linked-into-core", &f.root, &[]);
    r.expect(3, &["cross-closure-link"]);
    assert!(
        r.violation("cross-closure-link", "fwaste-ingest")["detail"]
            .as_str()
            .unwrap()
            .contains("ingest linked into the core")
    );
}

#[test]
fn mcp_before_m2_is_refused_and_allowed_from_m2() {
    let f = Fixture::new("mcp");
    f.clean_main();
    f.workspace("mcp", &["fwaste-mcp"], &[]);
    f.krate(
        "mcp",
        "fwaste-mcp",
        "[dependencies]\nfastmcp = \"=0.14.0\"\nserde = \"1\"\n",
    );
    f.lock("mcp", &["fwaste-mcp", "fastmcp", "serde"]);
    let r = run("mcp-crate-before-m2", &f.root, &[]);
    r.expect(
        3,
        &[
            "closure-before-milestone",
            "crate-before-milestone",
            "dependency-before-milestone",
        ],
    );
    assert_eq!(
        r.report["kill"], "KILL-SCOPE-1",
        "an M2 crate at M0 is outside the M0 allowlist"
    );
    run("mcp-at-m2", &f.root, &["--milestone", "M2"]).expect(0, &[]);
}

#[test]
fn oracle_crates_are_dev_dependencies_only() {
    let f = Fixture::new("oracle");
    f.clean_main();
    f.krate("", "fwaste-verify", "[dependencies]\nhighs = \"1\"\n");
    let r = run("oracle-outside-dev-dependencies", &f.root, &[]);
    r.expect(3, &["oracle-outside-dev-dependencies"]);
    f.krate(
        "",
        "fwaste-verify",
        "[build-dependencies]\nfsci-linalg = \"1\"\n",
    );
    run("oracle-as-build-dependency", &f.root, &[]).expect(3, &["oracle-outside-dev-dependencies"]);
}

#[test]
fn crate_outside_the_allowlist_meets_the_kill_trigger() {
    let f = Fixture::new("kill");
    f.clean_main();
    f.workspace(
        "",
        &[
            "xtask",
            "fwaste-wire",
            "fwaste-runtime",
            "fwaste-verify",
            "fwaste-foo",
            "fwaste-gym",
        ],
        &["ingest", "mcp", "oracle"],
    );
    f.krate("", "fwaste-foo", "");
    f.krate("", "fwaste-gym", "");
    let r = run("crate-outside-allowlist", &f.root, &[]);
    r.expect(3, &["crate-before-milestone", "crate-not-allowlisted"]);
    assert_eq!(r.report["kill"], "KILL-SCOPE-1");
    assert_eq!(
        r.violation("crate-not-allowlisted", "fwaste-foo")["kill"],
        "KILL-SCOPE-1"
    );
    assert_eq!(
        r.violation("crate-before-milestone", "fwaste-gym")["kill"],
        "KILL-SCOPE-1"
    );
}

#[test]
fn failure_short_of_the_trigger_is_a_failed_cap_without_the_kill() {
    let f = Fixture::new("failed-cap");
    f.clean_main();
    f.krate(
        "",
        "fwaste-wire",
        "[dependencies]\nserde = \"1\"\nrand = \"0.9\"\n",
    );
    let r = run("failed-cap-without-kill", &f.root, &[]);
    r.expect(3, &["dependency-not-allowlisted"]);
    assert_eq!(r.report["ok"], false);
    assert_eq!(r.report["kill"], Value::Null);
}

#[test]
fn a_crate_hidden_outside_every_workspace_is_found() {
    let f = Fixture::new("stray");
    f.clean_main();
    f.write(
        "tools/sneaky/Cargo.toml",
        "[package]\nname = \"sneaky\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    f.write("tools/sneaky/src/main.rs", "fn main() {}\n");
    let r = run("crate-outside-closures", &f.root, &[]);
    r.expect(3, &["crate-outside-closures"]);
    assert_eq!(
        r.violation("crate-outside-closures", "sneaky")["kill"],
        "KILL-SCOPE-1"
    );
}

#[test]
fn build_output_directories_are_not_scanned_whatever_their_name() {
    let f = Fixture::new("cachedir");
    f.clean_main();
    // A crate inside a Cargo target directory with a non-standard name (rch uses `.rch-target-*`).
    f.write(
        ".rch-target-x-pool-1/CACHEDIR.TAG",
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    );
    f.write(
        ".rch-target-x-pool-1/tmp/fixture/Cargo.toml",
        "[package]\nname = \"built-fixture\"\nversion = \"0.1.0\"\n",
    );
    // A target directory Cargo did not create carries only `.rustc_info.json`.
    f.write(".rch-target-y-pool-2/.rustc_info.json", "{}\n");
    f.write(
        ".rch-target-y-pool-2/tmp/fixture/Cargo.toml",
        "[package]\nname = \"built-fixture-2\"\nversion = \"0.1.0\"\n",
    );
    run("build-output-skipped", &f.root, &[]).expect(0, &[]);
    // The same crate outside a marked directory is a stray.
    f.write(
        "elsewhere/Cargo.toml",
        "[package]\nname = \"built-fixture\"\nversion = \"0.1.0\"\n",
    );
    run("unmarked-directory-scanned", &f.root, &[]).expect(3, &["crate-outside-closures"]);
}

#[test]
fn pinned_runtime_versions_must_be_exact() {
    let f = Fixture::new("version");
    f.clean_main();
    f.krate(
        "",
        "fwaste-runtime",
        "[dependencies]\nasupersync = \"0.7.0\"\n",
    );
    run("dependency-version-not-exact", &f.root, &[]).expect(3, &["dependency-version-not-exact"]);
}

#[test]
fn a_closure_without_a_lockfile_is_refused() {
    let f = Fixture::new("nolock");
    f.clean_main();
    std::fs::remove_file(f.root.join("Cargo.lock")).expect("remove fixture lock");
    run("lockfile-missing", &f.root, &[]).expect(3, &["lockfile-missing"]);
}

#[test]
fn an_invalid_allowlist_is_a_usage_error_and_a_missing_one_is_missing_input() {
    let f = Fixture::new("bad-scope");
    f.clean_main();
    f.write(
        "registries/scope.toml",
        &format!("{SCOPE}\n[[crate]]\nname = \"fwaste-x\"\nclosure = \"nowhere\"\nfrom = \"M0\"\n"),
    );
    let r = run("invalid-allowlist", &f.root, &[]);
    assert_eq!(r.exit, 2, "{}", r.explain());
    assert!(r.stderr.contains("unknown closure"), "{}", r.explain());

    let empty = Fixture::new("no-scope");
    std::fs::remove_file(empty.root.join("registries/scope.toml")).expect("remove fixture scope");
    assert_eq!(run("missing-allowlist", &empty.root, &[]).exit, 5);
}

#[test]
fn the_repository_itself_passes_at_its_milestone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // The verbs the real CLI exposes, held to registries/verbs.toml at the milestone (FWASTE-REF-535).
    let exposed = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("exposed-verbs-{}.txt", std::process::id()));
    std::fs::write(&exposed, fwaste_cli::BUILT.join("\n")).expect("write the exposed verb list");
    let r = run(
        "repository-at-m0",
        &std::fs::canonicalize(root).expect("repo root"),
        &["--exposed-verbs", &exposed.display().to_string()],
    );
    let _ = std::fs::remove_file(&exposed);
    r.expect(0, &[]);
    assert_eq!(r.report["milestone"], "M0");
    assert_eq!(r.report["verbs"]["checked"], true);
    assert_eq!(r.report["verbs"]["exposed"], fwaste_cli::BUILT.len());
}
