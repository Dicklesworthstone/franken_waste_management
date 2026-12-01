//! `check-stack-use` (BD-017; ADR-SUB-03, GATE-SUB-ADMIT-01; the package-id arm of GATE-SUB-STABLE-01): is the
//! asupersync Consume row admitted? ADR-SUB-03 admits it only when all six conditions are proven:
//!
//! 1. `one-runtime-package-id`: each closure's lockfile holds at most one asupersync package, the main closure exactly
//!    one, at the version `registries/scope.toml` pins, and `fwaste-runtime` is its only direct dependent. A lockfile
//!    is the resolve `cargo metadata` reports, for every target at once.
//! 2. `cx-call-site-reached`: `fwaste-runtime`'s non-test source calls into `asupersync::`, and a product binary (a
//!    workspace package with a `main`, other than xtask) depends on `fwaste-runtime`.
//! 3. to 6. `one-durable-event-through-retry`, `native-timeout-and-reap`, `exact-retry-after-lost-ack` and
//!    `lab-determinism`: these need runtime evidence (test runs recorded by `fwaste-gaterun`, BD-028). This check
//!    cannot see a run, so it reports them `unproven`, never `pass`.
//!
//! The row is admitted only when all six pass, so until BD-028 records those runs the check refuses (exit 3).

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const RUNTIME: &str = "asupersync";
pub const OWNER: &str = "fwaste-runtime";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pass,
    Fail,
    Unproven,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Condition {
    pub id: &'static str,
    pub status: Status,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub admitted: bool,
    pub conditions: Vec<Condition>,
}

fn read_toml(p: &Path) -> Result<toml::Value, String> {
    let s = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    toml::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}

/// One lockfile package: name, version, and the names of its direct dependencies.
struct Locked {
    name: String,
    version: String,
    deps: Vec<String>,
}

fn lock_packages(lock: &toml::Value) -> Vec<Locked> {
    let Some(pkgs) = lock.get("package").and_then(toml::Value::as_array) else {
        return Vec::new();
    };
    pkgs.iter()
        .map(|p| Locked {
            name: p
                .get("name")
                .and_then(toml::Value::as_str)
                .unwrap_or("")
                .to_string(),
            version: p
                .get("version")
                .and_then(toml::Value::as_str)
                .unwrap_or("")
                .to_string(),
            // A dependency is "name" or "name version" (or "name version (source)") when the name is ambiguous.
            deps: p
                .get("dependencies")
                .and_then(toml::Value::as_array)
                .map(|ds| {
                    ds.iter()
                        .filter_map(toml::Value::as_str)
                        .map(|d| d.split(' ').next().unwrap_or(d).to_string())
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect()
}

fn pinned_version(scope: &toml::Value) -> Option<String> {
    scope
        .get("dependency")?
        .as_array()?
        .iter()
        .find(|d| d.get("name").and_then(toml::Value::as_str) == Some(RUNTIME))?
        .get("version")?
        .as_str()
        .map(|v| v.trim_start_matches('=').to_string())
}

fn package_ids(root: &Path, scope: &toml::Value) -> Result<Condition, String> {
    let want =
        pinned_version(scope).ok_or("registries/scope.toml has no pinned asupersync version")?;
    let closures = scope
        .get("closure")
        .and_then(toml::Value::as_array)
        .ok_or("registries/scope.toml lists no closures")?;
    let mut problems = Vec::new();
    let mut seen = Vec::new();
    for c in closures {
        let name = c.get("name").and_then(toml::Value::as_str).unwrap_or("?");
        let manifest = c
            .get("manifest")
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        let lock = root.join(manifest).with_file_name("Cargo.lock");
        if !lock.is_file() {
            if name == "main" {
                problems.push(format!(
                    "the main closure has no lockfile at {}",
                    lock.display()
                ));
            }
            continue;
        }
        let pkgs = lock_packages(&read_toml(&lock)?);
        let runtimes: Vec<&Locked> = pkgs.iter().filter(|p| p.name == RUNTIME).collect();
        seen.push(format!("{name}: {}", runtimes.len()));
        if runtimes.len() > 1 {
            let vs: Vec<&str> = runtimes.iter().map(|p| p.version.as_str()).collect();
            problems.push(format!(
                "closure {name} resolves {} asupersync packages ({vs:?})",
                runtimes.len()
            ));
        }
        if name == "main" {
            match runtimes.as_slice() {
                [] => problems.push("the main closure resolves no asupersync package".into()),
                [one] if one.version != want => problems.push(format!(
                    "the main closure resolves asupersync {}; registries/scope.toml pins ={want}",
                    one.version
                )),
                _ => {}
            }
            let users: BTreeSet<&str> = pkgs
                .iter()
                .filter(|p| p.deps.iter().any(|d| d == RUNTIME))
                .map(|p| p.name.as_str())
                .collect();
            if !runtimes.is_empty() && users != BTreeSet::from([OWNER]) {
                problems.push(format!(
                    "asupersync's direct dependents are {users:?}; only {OWNER} may be"
                ));
            }
        }
    }
    Ok(Condition {
        id: "one-runtime-package-id",
        status: if problems.is_empty() {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: if problems.is_empty() {
            format!(
                "asupersync {want}, owned by {OWNER}; packages per closure lockfile: {}",
                seen.join(", ")
            )
        } else {
            problems.join("; ")
        },
    })
}

/// Lines of `src/**/*.rs` before any `#[cfg(test)]` that name `asupersync::`.
fn call_sites(src: &Path) -> Result<usize, String> {
    let mut n = 0;
    let mut stack = vec![src.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))? {
            let p = e.map_err(|e| e.to_string())?.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                n += s
                    .lines()
                    .take_while(|l| !l.trim_start().starts_with("#[cfg(test)]"))
                    .filter(|l| !l.trim_start().starts_with("//") && l.contains("asupersync::"))
                    .count();
            }
        }
    }
    Ok(n)
}

fn reached(root: &Path) -> Result<Condition, String> {
    let ws = read_toml(&root.join("Cargo.toml"))?;
    let members: Vec<String> = ws
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .map(|m| {
            m.iter()
                .filter_map(toml::Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let mut dir_of: BTreeMap<String, String> = BTreeMap::new();
    for m in &members {
        let manifest = read_toml(&root.join(m).join("Cargo.toml"))?;
        if let Some(name) = manifest
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
        {
            dir_of.insert(name.to_string(), m.clone());
        }
    }
    let Some(owner_dir) = dir_of.get(OWNER) else {
        return Ok(Condition {
            id: "cx-call-site-reached",
            status: Status::Fail,
            detail: format!("{OWNER} is not a workspace member"),
        });
    };
    let sites = call_sites(&root.join(owner_dir).join("src"))?;
    // Who reaches the owner, through the lockfile's dependency graph.
    let lock = root.join("Cargo.lock");
    let pkgs = if lock.is_file() {
        lock_packages(&read_toml(&lock)?)
    } else {
        Vec::new()
    };
    let graph: BTreeMap<&str, &Vec<String>> =
        pkgs.iter().map(|p| (p.name.as_str(), &p.deps)).collect();
    let reaches = |from: &str| {
        let mut seen = BTreeSet::new();
        let mut todo = vec![from.to_string()];
        while let Some(n) = todo.pop() {
            if n == OWNER {
                return true;
            }
            if seen.insert(n.clone())
                && let Some(ds) = graph.get(n.as_str())
            {
                todo.extend(ds.iter().cloned());
            }
        }
        false
    };
    let commands: Vec<&String> = dir_of
        .iter()
        .filter(|(name, dir)| {
            name.as_str() != "xtask"
                && name.as_str() != OWNER
                && (root.join(dir).join("src/main.rs").is_file()
                    || root.join(dir).join("src/bin").is_dir())
                && reaches(name)
        })
        .map(|(name, _)| name)
        .collect();
    let mut problems = Vec::new();
    if sites == 0 {
        problems.push(format!(
            "{OWNER}'s non-test source has no asupersync:: call site"
        ));
    }
    if commands.is_empty() {
        problems.push(format!(
            "no product binary depends on {OWNER}, so no normal command reaches a Cx"
        ));
    }
    Ok(Condition {
        id: "cx-call-site-reached",
        status: if problems.is_empty() {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: if problems.is_empty() {
            format!("{sites} non-test asupersync:: lines in {OWNER}; reached from {commands:?}")
        } else {
            format!(
                "{} ({sites} non-test asupersync:: lines in {OWNER})",
                problems.join("; ")
            )
        },
    })
}

pub fn check(root: &Path) -> Result<Report, String> {
    let scope = read_toml(&root.join("registries/scope.toml"))?;
    let mut conditions = vec![package_ids(root, &scope)?, reached(root)?];
    for (id, needs) in [
        (
            "one-durable-event-through-retry",
            "a recorded run admitting one effect through the runtime with retries",
        ),
        (
            "native-timeout-and-reap",
            "a recorded run of fwaste-runtime's supervise tests (tests/supervise.rs)",
        ),
        (
            "exact-retry-after-lost-ack",
            "a recorded run of a lost acknowledgement after commit, retried through the runtime",
        ),
        (
            "lab-determinism",
            "a recorded LabRuntime determinism protocol run",
        ),
    ] {
        conditions.push(Condition {
            id,
            status: Status::Unproven,
            detail: format!("needs {needs}; runs are recorded by fwaste-gaterun (BD-028)"),
        });
    }
    Ok(Report {
        admitted: conditions.iter().all(|c| c.status == Status::Pass),
        conditions,
    })
}
