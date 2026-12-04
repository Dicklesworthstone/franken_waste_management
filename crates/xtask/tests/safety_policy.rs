//! BD-009, GATE-SUB-SAFE-01: `cargo xtask check-safety-policy` fails on a planted `unsafe` block in product code,
//! an unadmitted native linked dependency and a `.github/workflows` file, and lists the inventoried upstream unsafe
//! boundaries with their reviewers (ADR-SUB-07). Each test logs one ADR-VER-04 line (run id from
//! `FWASTE_E2E_RUN_ID`).

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use xtask::safety::{
    self, Boundary, boundary_findings, lint_findings, native_packages, parse_inventory,
    workflow_findings,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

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
        .join("safety-policy")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn step(name: &str, started: Instant, exit: i32, artifact: &str) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-SUB-SAFE-01",
            "bead": "BD-009",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": name,
            "command": format!("cargo test -p xtask --test safety_policy {name}"),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact.as_bytes())),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": [],
            "next_actions": [],
        })
    );
}

const WORKSPACE: &str =
    "[workspace]\nmembers = [\"crates/a\"]\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n";
const MEMBER: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n\n[lints]\nworkspace = true\n";

fn row(package: &str, closure: &str, kind: &str, reviewed: bool) -> Boundary {
    Boundary {
        package: package.into(),
        closure: closure.into(),
        kind: kind.into(),
        detail: "planted".into(),
        reviewer: if reviewed {
            "a reviewer".into()
        } else {
            String::new()
        },
        reviewed: if reviewed {
            "2026-12-03".into()
        } else {
            String::new()
        },
    }
}

/// A `cargo metadata` resolve: `(name, links, build deps)` per package; every package is resolved.
fn metadata(packages: &[(&str, Option<&str>, &[&str])]) -> Value {
    let id = |n: &str| format!("registry+https://github.com/rust-lang/crates.io-index#{n}@1.0.0");
    let mut pkgs: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut names: BTreeSet<&str> = BTreeSet::new();
    for (n, _, build) in packages {
        names.insert(*n);
        names.extend(build.iter().copied());
    }
    for n in &names {
        let (links, build) = packages
            .iter()
            .find(|(p, _, _)| p == n)
            .map_or((None, &[][..]), |(_, l, b)| (*l, *b));
        pkgs.push(json!({"id": id(n), "name": n, "version": "1.0.0", "links": links}));
        nodes.push(json!({"id": id(n), "deps": build.iter().map(|b| json!({"pkg": id(b), "dep_kinds": [{"kind": "build", "target": null}]})).collect::<Vec<_>>()}));
    }
    json!({"packages": pkgs, "resolve": {"nodes": nodes}})
}

#[test]
fn the_repository_passes_every_arm_but_the_owners_review() {
    let t = Instant::now();
    let report = safety::check(&root()).unwrap_or_else(|e| panic!("{e}"));
    let not_review: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.arm != "boundary-reviewed")
        .collect();
    assert!(not_review.is_empty(), "{not_review:#?}");
    // Both admitted closures are checked, and the inventory lists each Consume substrate's unsafe boundary.
    assert!(
        report.native.contains_key("main") && report.native.contains_key("ingest"),
        "{report:?}"
    );
    let inventory =
        parse_inventory(&std::fs::read_to_string(root().join(safety::INVENTORY)).unwrap()).unwrap();
    for (closure, substrate) in [("main", "asupersync"), ("ingest", "fsqlite")] {
        assert!(
            inventory
                .iter()
                .any(|b| b.closure == closure && b.package == substrate && b.kind == "unsafe"),
            "{closure} {substrate}"
        );
    }
    // Every row is listed with its reviewer, or reported as unreviewed: until the owner reviews them, the gate fails.
    let unreviewed = inventory
        .iter()
        .filter(|b| b.reviewer.trim().is_empty() || b.reviewed.trim().is_empty())
        .count();
    assert_eq!(report.findings.len(), unreviewed, "{:#?}", report.findings);
    assert_eq!(report.pass, unreviewed == 0);
    println!("native: {:?}; unreviewed rows: {unreviewed}", report.native);
    step(
        "repository_policy",
        t,
        i32::from(!report.pass) * 3,
        &serde_json::to_string(&report).unwrap(),
    );
}

#[test]
fn the_binary_reports_the_policy_and_exits_3_while_a_boundary_is_unreviewed() {
    let t = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-safety-policy", "--root"])
        .arg(root())
        .output()
        .expect("run xtask");
    let code = out.status.code().unwrap_or(-1);
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!(code, if v["pass"] == json!(true) { 0 } else { 3 }, "{v}");
    assert!(
        v["findings"].as_array().is_some() && v["native"]["main"].is_array(),
        "{v}"
    );
    let usage = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-safety-policy", "--bogus"])
        .output()
        .unwrap();
    assert_eq!(usage.status.code(), Some(2));
    step("binary", t, code, &String::from_utf8_lossy(&out.stdout));
}

#[test]
fn a_planted_unsafe_block_does_not_compile_under_the_inherited_lint() {
    let t = Instant::now();
    let d = fresh("unsafe");
    // Cargo passes `[workspace.lints.rust] unsafe_code = "forbid"` to rustc as `-F unsafe_code` on every target.
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let compile = |name: &str, src: &str| {
        let f = d.0.join(format!("{name}.rs"));
        std::fs::write(&f, src).unwrap();
        Command::new(&rustc)
            .args([
                "--edition",
                "2024",
                "--crate-type",
                "lib",
                "-F",
                "unsafe_code",
                "--out-dir",
            ])
            .arg(&d.0)
            .arg(&f)
            .output()
            .expect("run rustc")
    };
    let clean = compile("clean", "pub fn f(x: &[u8]) -> u8 { x[0] }\n");
    assert!(
        clean.status.success(),
        "{}",
        String::from_utf8_lossy(&clean.stderr)
    );
    for (name, src) in [
        (
            "block",
            "pub fn f(x: &[u8]) -> u8 { unsafe { *x.get_unchecked(0) } }\n",
        ),
        (
            "allowed",
            "#[allow(unsafe_code)]\npub fn f(x: &[u8]) -> u8 { unsafe { *x.get_unchecked(0) } }\n",
        ),
        ("unsafe_fn", "pub unsafe fn f() {}\n"),
    ] {
        let out = compile(name, src);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{name} compiled");
        // rustc names the lint `unsafe-code` on the command line and `unsafe_code` in attributes.
        assert!(
            err.contains("unsafe-code") || err.contains("unsafe_code"),
            "{name}: {err}"
        );
    }
    step("planted_unsafe", t, 0, "");
}

#[test]
fn each_planted_lint_defect_is_reported() {
    let t = Instant::now();
    let member = |text: &str| vec![("crates/a/Cargo.toml".to_string(), text.to_string())];
    assert!(lint_findings("main", WORKSPACE, &member(MEMBER)).is_empty());
    for (what, ws, m) in [
        (
            "no workspace forbid",
            WORKSPACE.replace("forbid", "allow"),
            MEMBER.to_string(),
        ),
        (
            "no workspace lints",
            WORKSPACE.replace("[workspace.lints.rust]\nunsafe_code = \"forbid\"\n", ""),
            MEMBER.to_string(),
        ),
        (
            "member does not inherit",
            WORKSPACE.to_string(),
            MEMBER.replace("[lints]\nworkspace = true\n", ""),
        ),
        (
            "member inherits false",
            WORKSPACE.to_string(),
            MEMBER.replace("workspace = true", "workspace = false"),
        ),
        (
            "member sets its own",
            WORKSPACE.to_string(),
            format!("{MEMBER}\n[lints.rust]\nunsafe_code = \"allow\"\n"),
        ),
    ] {
        let f = lint_findings("main", &ws, &member(&m));
        assert_eq!(f.len(), 1, "{what}: {f:?}");
        assert_eq!(f[0].arm, "forbid-unsafe", "{what}");
    }
    step("planted_lint_defects", t, 0, "");
}

#[test]
fn a_workflow_file_is_reported_and_other_github_files_are_not() {
    let t = Instant::now();
    let d = fresh("workflows");
    assert!(workflow_findings(&d.0).is_empty());
    std::fs::create_dir_all(d.0.join(".github/ISSUE_TEMPLATE")).unwrap();
    std::fs::write(d.0.join(".github/ISSUE_TEMPLATE/bug.md"), "x").unwrap();
    assert!(workflow_findings(&d.0).is_empty());
    std::fs::create_dir_all(d.0.join(".github/workflows/nested")).unwrap();
    std::fs::write(d.0.join(".github/workflows/ci.yml"), "on: push\n").unwrap();
    std::fs::write(d.0.join(".github/workflows/nested/x.yaml"), "on: push\n").unwrap();
    let f = workflow_findings(&d.0);
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f.iter().all(|x| x.arm == "no-workflows"));
    assert!(f[0].detail.starts_with(".github/workflows/ci.yml"), "{f:?}");
    step("planted_workflow", t, 0, &format!("{f:?}"));
}

#[test]
fn native_packages_come_from_links_and_resolved_native_build_dependencies() {
    let t = Instant::now();
    let m = metadata(&[
        ("app", None, &[]),
        ("zlib-sys", Some("z"), &[]),
        ("fast-hash", None, &["cc"]),
        ("bound", None, &["bindgen"]),
        ("codegen", None, &["proc-macro2"]),
    ]);
    let names: Vec<String> = native_packages(&m)
        .unwrap()
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(names, ["bound", "fast-hash", "zlib-sys"]);
    // A cc dependency of a normal (not build) kind is not a native build.
    let (lib, cc) = (
        "registry+https://github.com/rust-lang/crates.io-index#lib@1.0.0",
        "registry+https://github.com/rust-lang/crates.io-index#cc@1.0.0",
    );
    let normal = json!({
        "packages": [
            {"id": lib, "name": "lib", "version": "1.0.0", "links": null},
            {"id": cc, "name": "cc", "version": "1.0.0", "links": null},
        ],
        "resolve": {"nodes": [
            {"id": lib, "deps": [{"pkg": cc, "dep_kinds": [{"kind": null, "target": null}]}]},
            {"id": cc, "deps": []},
        ]},
    });
    assert!(native_packages(&normal).unwrap().is_empty());
    step("native_detection", t, 0, &names.join(","));
}

#[test]
fn an_unadmitted_native_dependency_a_missing_substrate_and_a_stale_row_are_reported() {
    let t = Instant::now();
    let native = vec![("zlib-sys".to_string(), "1.0.0".to_string())];
    let resolved: BTreeSet<String> = ["zlib-sys", "asupersync"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let substrates = vec!["asupersync".to_string()];
    let good = vec![
        row("zlib-sys", "main", "native", true),
        row("asupersync", "main", "unsafe", true),
    ];
    assert!(boundary_findings("main", &native, &resolved, &substrates, &good).is_empty());

    // A native dependency nobody inventoried: the unadmitted native linked dependency.
    let f = boundary_findings("main", &native, &resolved, &substrates, &good[1..]);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].arm == "native-inventoried" && f[0].detail.contains("zlib-sys"),
        "{f:?}"
    );
    // Inventoried for another closure only.
    let other = vec![row("zlib-sys", "ingest", "native", true), good[1].clone()];
    assert_eq!(
        boundary_findings("main", &native, &resolved, &substrates, &other).len(),
        1
    );
    // The Consume substrate's unsafe boundary is missing.
    let f = boundary_findings("main", &native, &resolved, &substrates, &good[..1]);
    assert!(
        f.len() == 1 && f[0].detail.contains("Consume substrate"),
        "{f:?}"
    );
    // A stale native row and a stale unsafe row.
    let mut stale = good.clone();
    stale.push(row("gone-sys", "main", "native", true));
    stale.push(row("gone-runtime", "main", "unsafe", true));
    let f = boundary_findings("main", &native, &resolved, &substrates, &stale);
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f.iter().all(|x| x.detail.contains("no longer resolves")));
    // An unreviewed row: listed, but the gate fails until its reviewer and date are filled.
    let unreviewed = vec![row("zlib-sys", "main", "native", false), good[1].clone()];
    let f = boundary_findings("main", &native, &resolved, &substrates, &unreviewed);
    assert!(f.len() == 1 && f[0].arm == "boundary-reviewed", "{f:?}");
    // A reviewer without a review date is not a review.
    let mut undated = good.clone();
    undated[0].reviewed = String::new();
    let f = boundary_findings("main", &native, &resolved, &substrates, &undated);
    assert!(f.len() == 1 && f[0].arm == "boundary-reviewed", "{f:?}");
    step("planted_boundary_defects", t, 0, "");
}

#[test]
fn a_malformed_inventory_is_refused() {
    let t = Instant::now();
    let ok =
        "[[boundary]]\npackage = \"a\"\nclosure = \"main\"\nkind = \"native\"\ndetail = \"x\"\n";
    assert_eq!(parse_inventory(ok).unwrap().len(), 1);
    for bad in [
        ok.replace("native", "magic"),
        ok.replace("detail = \"x\"", "detail = \" \""),
        ok.replace("package = \"a\"", "package = \"\""),
        format!("{ok}extra = 1\n"),
        format!("{ok}{ok}"),
    ] {
        assert!(parse_inventory(&bad).is_err(), "{bad}");
    }
    step("malformed_inventory", t, 0, "");
}
