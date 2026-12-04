//! `check-safety-policy` (BD-009; ADR-SUB-07, GATE-SUB-SAFE-01): memory safety and release are executable
//! boundaries. The policy fails on any finding of four kinds:
//!
//! 1. `forbid-unsafe`: a closure's workspace manifest without `[workspace.lints.rust] unsafe_code = "forbid"`, or a
//!    member crate that does not inherit it (`[lints] workspace = true`) or sets `[lints.rust]` itself. Cargo passes
//!    the inherited lint to rustc as `-F unsafe_code` for every target, so an `unsafe` block anywhere in product code
//!    does not compile, and `#[allow(unsafe_code)]` cannot bring it back.
//! 2. `no-workflows`: a file under `.github/workflows/`. GitHub Actions is not used; build, test, gate and release
//!    jobs run in dsr.
//! 3. `native-inventoried`: a package in a closure's resolved dependency graph (`cargo metadata`, every target at
//!    once) that declares `links`, or whose resolved build dependencies include `cc`, `cmake`, `pkg-config` or
//!    `bindgen`, without a `native` row for that closure in [`INVENTORY`]. Each Consume substrate (a `class =
//!    "runtime"` dependency in `registries/scope.toml` admitted for that closure by the milestone) needs an `unsafe`
//!    row: its permitted low-level modules are its unsafe boundary. A row for a package the closure no longer
//!    resolves is stale.
//! 4. `boundary-reviewed`: an inventory row without its reviewer and review date. A person reviews a boundary; the
//!    check only refuses an unreviewed one.
//!
//! Does not claim: that a dependency without `links` or a native build dependency contains no `unsafe` code. The
//! inventory covers the boundaries ADR-SUB-07 names (the Consume substrates' unsafe modules and native code); a
//! crate-by-crate unsafe audit of the whole closure is not this check.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// The reviewed inventory of native and unsafe boundaries, per closure.
pub const INVENTORY: &str = "registries/boundaries.toml";
/// Build dependencies that compile or bind native code.
pub const NATIVE_BUILD: [&str; 4] = ["bindgen", "cc", "cmake", "pkg-config"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// `forbid-unsafe`, `no-workflows`, `native-inventoried` or `boundary-reviewed`.
    pub arm: &'static str,
    pub detail: String,
}

fn finding(arm: &'static str, detail: String) -> Finding {
    Finding { arm, detail }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub pass: bool,
    pub findings: Vec<Finding>,
    /// Per closure, the natively built packages its graph resolves.
    pub native: BTreeMap<String, Vec<String>>,
}

/// One inventory row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boundary {
    pub package: String,
    pub closure: String,
    /// `native` or `unsafe`.
    pub kind: String,
    pub detail: String,
    #[serde(default)]
    pub reviewer: String,
    #[serde(default)]
    pub reviewed: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct InventoryFile {
    boundary: Vec<Boundary>,
}

/// Parse the inventory: every row has a known kind, a non-empty package, closure and detail, and is unique by
/// (closure, package, kind).
pub fn parse_inventory(text: &str) -> Result<Vec<Boundary>, String> {
    let f: InventoryFile = toml::from_str(text).map_err(|e| format!("{INVENTORY}: {e}"))?;
    let mut seen = BTreeSet::new();
    for b in &f.boundary {
        if !["native", "unsafe"].contains(&b.kind.as_str()) {
            return Err(format!(
                "{INVENTORY}: {} has kind {:?}, not native or unsafe",
                b.package, b.kind
            ));
        }
        if b.package.is_empty() || b.closure.is_empty() || b.detail.trim().is_empty() {
            return Err(format!(
                "{INVENTORY}: a row lacks its package, closure or detail: {b:?}"
            ));
        }
        if !seen.insert((b.closure.clone(), b.package.clone(), b.kind.clone())) {
            return Err(format!(
                "{INVENTORY}: {} {} {} is listed twice",
                b.closure, b.package, b.kind
            ));
        }
    }
    Ok(f.boundary)
}

/// Arm 1 on one closure: its workspace manifest and its members' manifests, as (member path, text).
pub fn lint_findings(closure: &str, workspace: &str, members: &[(String, String)]) -> Vec<Finding> {
    let mut out = Vec::new();
    let forbid = toml::from_str::<toml::Value>(workspace).ok().and_then(|v| {
        v.get("workspace")?
            .get("lints")?
            .get("rust")?
            .get("unsafe_code")
            .and_then(|u| u.as_str().map(str::to_string))
    });
    if forbid.as_deref() != Some("forbid") {
        out.push(finding(
            "forbid-unsafe",
            format!("the {closure} workspace does not set [workspace.lints.rust] unsafe_code = \"forbid\""),
        ));
    }
    for (path, text) in members {
        let v = match toml::from_str::<toml::Value>(text) {
            Ok(v) => v,
            Err(e) => {
                out.push(finding("forbid-unsafe", format!("{path}: {e}")));
                continue;
            }
        };
        let lints = v.get("lints");
        if lints
            .and_then(|l| l.get("workspace"))
            .and_then(toml::Value::as_bool)
            != Some(true)
        {
            out.push(finding(
                "forbid-unsafe",
                format!("{path} does not inherit the workspace lints ([lints] workspace = true)"),
            ));
        }
        if lints.and_then(|l| l.get("rust")).is_some() {
            out.push(finding(
                "forbid-unsafe",
                format!(
                    "{path} sets [lints.rust] itself instead of inheriting unsafe_code = \"forbid\""
                ),
            ));
        }
    }
    out
}

/// Arm 2: every file under `<root>/.github/workflows/`, walked without following links.
pub fn workflow_findings(root: &Path) -> Vec<Finding> {
    let dir = root.join(".github").join("workflows");
    let mut out = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            match std::fs::symlink_metadata(&p) {
                Ok(m) if m.is_dir() => stack.push(p),
                Ok(_) => out.push(finding(
                    "no-workflows",
                    format!(
                        "{} is a GitHub Actions workflow file; jobs are registered in dsr (ADR-SUB-07)",
                        p.strip_prefix(root).unwrap_or(&p).display()
                    ),
                )),
                Err(_) => {}
            }
        }
    }
    out
}

/// The natively built packages of one `cargo metadata` resolve (`name version`, sorted): a package that declares
/// `links`, or one whose resolved build dependencies include a [`NATIVE_BUILD`] crate.
pub fn native_packages(metadata: &serde_json::Value) -> Result<Vec<(String, String)>, String> {
    let packages = metadata["packages"]
        .as_array()
        .ok_or("cargo metadata has no packages")?;
    let by_id: BTreeMap<&str, &serde_json::Value> = packages
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let nodes = metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("cargo metadata has no resolve graph")?;
    let mut out = BTreeSet::new();
    for n in nodes {
        let Some(p) = n["id"].as_str().and_then(|id| by_id.get(id)) else {
            return Err(format!("resolve node {} has no package", n["id"]));
        };
        let links = !p["links"].is_null();
        let native_build = n["deps"].as_array().into_iter().flatten().any(|d| {
            let build = d["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"] == "build");
            let name = d["pkg"]
                .as_str()
                .and_then(|id| by_id.get(id))
                .and_then(|q| q["name"].as_str())
                .unwrap_or("");
            build && NATIVE_BUILD.contains(&name)
        });
        if links || native_build {
            out.insert((
                p["name"].as_str().unwrap_or("").to_string(),
                p["version"].as_str().unwrap_or("").to_string(),
            ));
        }
    }
    Ok(out.into_iter().collect())
}

/// Every package name one `cargo metadata` resolve holds.
pub fn resolved_names(metadata: &serde_json::Value) -> BTreeSet<String> {
    let ids: BTreeSet<&str> = metadata["resolve"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n["id"].as_str())
        .collect();
    metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["id"].as_str().is_some_and(|i| ids.contains(i)))
        .filter_map(|p| p["name"].as_str().map(str::to_string))
        .collect()
}

/// Arms 3 and 4 on one closure: its natively built packages, the names its graph resolves, the Consume substrates
/// it must inventory, and the inventory.
pub fn boundary_findings(
    closure: &str,
    native: &[(String, String)],
    resolved: &BTreeSet<String>,
    substrates: &[String],
    inventory: &[Boundary],
) -> Vec<Finding> {
    let mut out = Vec::new();
    let rows: Vec<&Boundary> = inventory.iter().filter(|b| b.closure == closure).collect();
    let has =
        |package: &str, kind: &str| rows.iter().any(|b| b.package == package && b.kind == kind);
    for (name, version) in native {
        if !has(name, "native") {
            out.push(finding(
                "native-inventoried",
                format!("{name} {version} builds or links native code in the {closure} closure and has no native row in {INVENTORY}"),
            ));
        }
    }
    for s in substrates {
        if !has(s, "unsafe") {
            out.push(finding(
                "native-inventoried",
                format!("{s}, a Consume substrate of the {closure} closure, has no unsafe row in {INVENTORY}"),
            ));
        }
    }
    let native_names: BTreeSet<&str> = native.iter().map(|(n, _)| n.as_str()).collect();
    for b in &rows {
        let stale = match b.kind.as_str() {
            "native" => !native_names.contains(b.package.as_str()),
            _ => !resolved.contains(&b.package),
        };
        if stale {
            out.push(finding(
                "native-inventoried",
                format!("{INVENTORY} lists {} ({}) for the {closure} closure, which no longer resolves it as such", b.package, b.kind),
            ));
        }
        if b.reviewer.trim().is_empty() || b.reviewed.trim().is_empty() {
            out.push(finding(
                "boundary-reviewed",
                format!(
                    "{} ({}, {closure}) has no reviewer and review date",
                    b.package, b.kind
                ),
            ));
        }
    }
    out
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A workspace manifest's explicit member paths. A glob is refused: every member is named.
fn members(closure: &str, workspace: &str) -> Result<Vec<String>, String> {
    let v: toml::Value =
        toml::from_str(workspace).map_err(|e| format!("the {closure} workspace manifest: {e}"))?;
    let list = v
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .ok_or_else(|| format!("the {closure} workspace manifest has no [workspace] members"))?;
    list.iter()
        .map(|m| match m.as_str() {
            Some(s) if !s.contains(['*', '?', '[']) => Ok(s.to_string()),
            _ => Err(format!(
                "the {closure} workspace member {m} is not an explicit path"
            )),
        })
        .collect()
}

/// `cargo metadata` with every dependency, for every target, from the closure's lockfile: offline first, then
/// allowed to fetch what the lockfile pins.
fn cargo_metadata(manifest: &Path) -> Result<serde_json::Value, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut last = String::new();
    for offline in [true, false] {
        let mut cmd = Command::new(&cargo);
        cmd.args(["metadata", "--format-version", "1", "--locked"]);
        if offline {
            cmd.arg("--offline");
        }
        let out = cmd
            .arg("--manifest-path")
            .arg(manifest)
            .output()
            .map_err(|e| format!("running cargo metadata for {}: {e}", manifest.display()))?;
        if out.status.success() {
            return serde_json::from_slice(&out.stdout)
                .map_err(|e| format!("cargo metadata output for {}: {e}", manifest.display()));
        }
        last = String::from_utf8_lossy(&out.stderr).trim().to_string();
    }
    Err(format!(
        "cargo metadata failed for {}: {last}",
        manifest.display()
    ))
}

/// The whole policy over the repository at `root`, for every closure `registries/scope.toml` admits by its
/// milestone and whose manifest exists.
pub fn check(root: &Path) -> Result<Report, String> {
    use crate::allowlist::{DepClass, Scope};
    let scope = Scope::parse(&read(&root.join("registries/scope.toml"))?)?;
    let inventory = parse_inventory(&read(&root.join(INVENTORY))?)?;
    let mut findings = workflow_findings(root);
    let mut native = BTreeMap::new();
    for c in scope.closures.iter().filter(|c| c.from <= scope.milestone) {
        let manifest = root.join(&c.manifest);
        if !manifest.exists() {
            continue;
        }
        let ws = read(&manifest)?;
        let dir = manifest.parent().unwrap_or(root);
        let mut texts = Vec::new();
        for m in members(&c.name, &ws)? {
            let p = dir.join(&m).join("Cargo.toml");
            let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
            texts.push((rel, read(&p)?));
        }
        findings.extend(lint_findings(&c.name, &ws, &texts));
        let meta = cargo_metadata(&manifest)?;
        let nat = native_packages(&meta)?;
        let substrates: Vec<String> = scope
            .dependencies
            .iter()
            .filter(|d| {
                d.class == DepClass::Runtime
                    && d.from <= scope.milestone
                    && d.closures.contains(&c.name)
            })
            .map(|d| d.name.clone())
            .collect();
        findings.extend(boundary_findings(
            &c.name,
            &nat,
            &resolved_names(&meta),
            &substrates,
            &inventory,
        ));
        native.insert(
            c.name.clone(),
            nat.iter().map(|(n, v)| format!("{n} {v}")).collect(),
        );
    }
    for b in &inventory {
        if !native.contains_key(&b.closure) {
            findings.push(finding(
                "native-inventoried",
                format!(
                    "{INVENTORY} lists {} for the {} closure, which is not checked at {}",
                    b.package,
                    b.closure,
                    scope.milestone.as_str()
                ),
            ));
        }
    }
    Ok(Report {
        pass: findings.is_empty(),
        findings,
        native,
    })
}
