//! `check-allowlist`: milestone-locked crate, closure, dependency and verb allowlists.
//!
//! Plan: ADR-SCOPE-02 (≤ 7 main crates at M0, ≤ 12 through M1, excluding `xtask`; ingest ≤ 2), ADR-SCOPE-04
//! (refuse a crate, verb or dependency not allowed at the current milestone; FWASTE-REF-535 for verbs),
//! ADR-SUB-02 (closures), ADR-SUB-05 (FrankenSim and franken_accounting never linked), §46.2 (atlas),
//! GATE-SCOPE-01 and KILL-SCOPE-1 (a crate outside the allowlist).
//!
//! The rules are a pure function ([`check`]) of the parsed allowlist ([`Scope`]) and the observed workspace
//! ([`Inputs`]). [`gather`] builds the inputs from `cargo metadata --no-deps` (declared dependencies with their
//! kinds), each closure's `Cargo.lock` (the resolved closure, for transitive bans) and a scan of every
//! `Cargo.toml` under the root (so a crate cannot hide outside a workspace).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

// ------------------------------------------------------------------------------------------------ milestones

/// Plan milestones in order (§55.1). M1.5 is a checkpoint between M1 and M2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Milestone {
    Week1,
    M0,
    M1,
    M1Point5,
    M2,
    M3,
    M4,
}

impl Milestone {
    pub const ALL: [Milestone; 7] = [
        Milestone::Week1,
        Milestone::M0,
        Milestone::M1,
        Milestone::M1Point5,
        Milestone::M2,
        Milestone::M3,
        Milestone::M4,
    ];

    pub fn parse(s: &str) -> Option<Milestone> {
        Milestone::ALL.into_iter().find(|m| m.as_str() == s.trim())
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Milestone::Week1 => "Week1",
            Milestone::M0 => "M0",
            Milestone::M1 => "M1",
            Milestone::M1Point5 => "M1.5",
            Milestone::M2 => "M2",
            Milestone::M3 => "M3",
            Milestone::M4 => "M4",
        }
    }
}

impl fmt::Display for Milestone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Milestone {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Milestone::parse(&s).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "unknown milestone {s:?}; expected one of Week1, M0, M1, M1.5, M2, M3, M4"
            ))
        })
    }
}

impl Serialize for Milestone {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

// ------------------------------------------------------------------------------------------------ the allowlist

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub milestone: Milestone,
    #[serde(default)]
    pub ignore_paths: Vec<String>,
    #[serde(default, rename = "closure")]
    pub closures: Vec<ClosureSpec>,
    #[serde(default, rename = "crate")]
    pub crates: Vec<CrateSpec>,
    #[serde(default, rename = "dependency")]
    pub dependencies: Vec<DepSpec>,
    #[serde(default, rename = "forbidden")]
    pub forbidden: Vec<ForbiddenSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureSpec {
    pub name: String,
    pub manifest: String,
    pub from: Milestone,
    #[serde(default)]
    pub may_link: Vec<String>,
    #[serde(default)]
    pub uncounted: Vec<String>,
    #[serde(default)]
    pub caps: Vec<Cap>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cap {
    pub through: Milestone,
    pub max: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateSpec {
    pub name: String,
    pub closure: String,
    pub from: Milestone,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DepClass {
    #[default]
    Library,
    Runtime,
    Test,
    Oracle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DepKind {
    Normal,
    Dev,
    Build,
}

impl DepKind {
    fn as_str(self) -> &'static str {
        match self {
            DepKind::Normal => "normal",
            DepKind::Dev => "dev",
            DepKind::Build => "build",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepSpec {
    pub name: String,
    #[serde(default)]
    pub class: DepClass,
    pub closures: Vec<String>,
    pub from: Milestone,
    pub version: Option<String>,
    pub users: Option<Vec<String>>,
    pub kinds: Option<Vec<DepKind>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForbiddenSpec {
    pub name: String,
    pub closures: Vec<String>,
    pub reason: String,
    pub next: String,
}

/// `name` matches `pattern` exactly, or by prefix when the pattern ends in `*`.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => pattern == name,
    }
}

impl Scope {
    pub fn parse(text: &str) -> Result<Scope, String> {
        let scope: Scope =
            toml::from_str(text).map_err(|e| format!("registries/scope.toml: {e}"))?;
        scope.validate()?;
        Ok(scope)
    }

    /// Internal consistency of the allowlist itself.
    pub fn validate(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for c in &self.closures {
            if !seen.insert(c.name.as_str()) {
                return Err(format!("closure {:?} is declared twice", c.name));
            }
        }
        let closure_ok = |n: &str| n == "*" || self.closures.iter().any(|c| c.name == n);
        for c in &self.closures {
            if let Some(bad) = c.may_link.iter().find(|n| !closure_ok(n)) {
                return Err(format!(
                    "closure {:?} may_link names unknown closure {bad:?}",
                    c.name
                ));
            }
        }
        let mut crates = BTreeSet::new();
        for k in &self.crates {
            if !crates.insert(k.name.as_str()) {
                return Err(format!("crate {:?} is declared twice", k.name));
            }
            if !closure_ok(&k.closure) || k.closure == "*" {
                return Err(format!(
                    "crate {:?} names unknown closure {:?}",
                    k.name, k.closure
                ));
            }
        }
        for d in &self.dependencies {
            if let Some(bad) = d.closures.iter().find(|n| !closure_ok(n)) {
                return Err(format!(
                    "dependency {:?} names unknown closure {bad:?}",
                    d.name
                ));
            }
        }
        for f in &self.forbidden {
            if let Some(bad) = f.closures.iter().find(|n| !closure_ok(n)) {
                return Err(format!(
                    "forbidden {:?} names unknown closure {bad:?}",
                    f.name
                ));
            }
        }
        Ok(())
    }

    fn crate_spec(&self, name: &str) -> Option<&CrateSpec> {
        self.crates.iter().find(|k| k.name == name)
    }

    fn dep_spec(&self, name: &str) -> Option<&DepSpec> {
        self.dependencies.iter().find(|d| glob_match(&d.name, name))
    }

    fn forbidden_in(&self, name: &str, closure: &str) -> Option<&ForbiddenSpec> {
        self.forbidden.iter().find(|f| {
            glob_match(&f.name, name) && f.closures.iter().any(|c| c == "*" || c == closure)
        })
    }

    /// The crate cap in force at `m` for this closure: the first cap whose `through` is not earlier than `m`.
    fn cap_at(spec: &ClosureSpec, m: Milestone) -> Option<usize> {
        let mut caps: Vec<&Cap> = spec.caps.iter().collect();
        caps.sort_by_key(|c| c.through);
        caps.into_iter().find(|c| m <= c.through).map(|c| c.max)
    }
}

// ------------------------------------------------------------------------------------------------ observed inputs

#[derive(Debug, Default)]
pub struct Inputs {
    pub closures: Vec<ClosureInput>,
    /// Packages whose manifest sits under the root but in no present closure workspace.
    pub stray: Vec<StrayManifest>,
    /// `None` until a CLI exposes verbs (BD-014, BD-030); the verb rule then has nothing to check.
    pub verbs: Option<VerbInputs>,
}

#[derive(Debug, Default)]
pub struct ClosureInput {
    pub name: String,
    pub present: bool,
    pub members: Vec<Member>,
    /// Package names in the closure's `Cargo.lock`; `None` when the lockfile is missing.
    pub lock: Option<Vec<String>>,
}

#[derive(Debug)]
pub struct Member {
    pub name: String,
    pub deps: Vec<Dep>,
}

#[derive(Debug)]
pub struct Dep {
    pub name: String,
    pub kind: DepKind,
    pub req: String,
    /// A `path =` dependency (a crate in some FrankenWaste workspace).
    pub path: bool,
}

#[derive(Debug)]
pub struct StrayManifest {
    pub path: String,
    pub package: String,
}

#[derive(Debug, Default)]
pub struct VerbInputs {
    /// `registries/verbs.toml`: verb id → the milestone it is registered for.
    pub registry: BTreeMap<String, Milestone>,
    /// The verbs the CLI exposes.
    pub exposed: Vec<String>,
    pub source: String,
}

// ------------------------------------------------------------------------------------------------ the report

pub const KILL_SCOPE_1: &str = "KILL-SCOPE-1";
pub const REF_535: &str = "FWASTE-REF-535";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Violation {
    pub rule: &'static str,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closure: Option<String>,
    pub detail: String,
    pub next: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<&'static str>,
    /// Set when the violation meets KILL-SCOPE-1's trigger (a crate outside the allowlist).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kill: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct ClosureSummary {
    pub name: String,
    pub present: bool,
    pub members: Vec<String>,
    pub counted: usize,
    pub cap: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct VerbSummary {
    pub checked: bool,
    pub source: String,
    pub exposed: usize,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub check: &'static str,
    pub milestone: Milestone,
    pub ok: bool,
    /// `Some("KILL-SCOPE-1")` when any violation meets the kill's trigger; otherwise a failure is a failed cap only.
    pub kill: Option<&'static str>,
    pub closures: Vec<ClosureSummary>,
    pub verbs: VerbSummary,
    pub violations: Vec<Violation>,
}

const NEXT_SCOPE: &str = "remove it, or amend registries/scope.toml and the spine together through change control (plan §0.5)";

fn v(
    rule: &'static str,
    subject: &str,
    closure: Option<&str>,
    detail: String,
    next: &str,
) -> Violation {
    Violation {
        rule,
        subject: subject.to_string(),
        closure: closure.map(str::to_string),
        detail,
        next: next.to_string(),
        refusal: None,
        kill: None,
    }
}

fn killing(mut x: Violation) -> Violation {
    x.kill = Some(KILL_SCOPE_1);
    x
}

/// Apply every allowlist rule. Pure: the same scope and inputs give the same report.
pub fn check(scope: &Scope, inputs: &Inputs, milestone: Milestone) -> Report {
    let mut out: Vec<Violation> = Vec::new();
    let mut summaries = Vec::new();
    let present: BTreeMap<&str, &ClosureInput> = inputs
        .closures
        .iter()
        .filter(|c| c.present)
        .map(|c| (c.name.as_str(), c))
        .collect();

    for spec in &scope.closures {
        let cname = spec.name.as_str();
        let Some(input) = present.get(cname) else {
            summaries.push(ClosureSummary {
                name: spec.name.clone(),
                present: false,
                members: vec![],
                counted: 0,
                cap: Scope::cap_at(spec, milestone),
            });
            continue;
        };
        if spec.from > milestone {
            out.push(v(
                "closure-before-milestone",
                cname,
                Some(cname),
                format!("closure `{cname}` exists at {milestone}; it is allowed from {}", spec.from),
                "a closure is created only when an admitted consumer needs it (ADR-SUB-02); remove the workspace",
            ));
        }

        // Crates: allowlisted, in this closure, unlocked by this milestone; and within the cap.
        for m in &input.members {
            match scope.crate_spec(&m.name) {
                None => out.push(killing(v(
                    "crate-not-allowlisted",
                    &m.name,
                    Some(cname),
                    format!("crate `{}` is a member of `{cname}` but has no row in registries/scope.toml", m.name),
                    NEXT_SCOPE,
                ))),
                Some(k) if k.closure != cname => out.push(killing(v(
                    "crate-in-wrong-closure",
                    &m.name,
                    Some(cname),
                    format!("crate `{}` is allowlisted in closure `{}`, not `{cname}`", m.name, k.closure),
                    NEXT_SCOPE,
                ))),
                Some(k) if k.from > milestone => out.push(killing(v(
                    "crate-before-milestone",
                    &m.name,
                    Some(cname),
                    format!("crate `{}` is allowed from {}; the current milestone is {milestone}", m.name, k.from),
                    NEXT_SCOPE,
                ))),
                Some(_) => {}
            }
        }
        let counted = input
            .members
            .iter()
            .filter(|m| !spec.uncounted.contains(&m.name))
            .count();
        let cap = Scope::cap_at(spec, milestone);
        if let Some(max) = cap
            && counted > max
        {
            out.push(v(
                "crate-cap-exceeded",
                cname,
                Some(cname),
                format!("closure `{cname}` has {counted} counted crates at {milestone}; the cap is {max} (ADR-SCOPE-02)"),
                "write the code as a module with its future crate boundary until the boundary is earned (ADR-SCOPE-02)",
            ));
        }

        // Declared dependencies.
        let mut has_external = false;
        for m in &input.members {
            for d in &m.deps {
                if d.path || scope.crate_spec(&d.name).is_some() {
                    check_path_dep(scope, spec, m, d, milestone, &mut out);
                    continue;
                }
                has_external = true;
                check_external_dep(scope, cname, m, d, milestone, &mut out);
            }
        }

        // The resolved closure: banned crates anywhere, even transitively.
        let member_names: BTreeSet<&str> = input.members.iter().map(|m| m.name.as_str()).collect();
        match &input.lock {
            None if has_external => out.push(v(
                "lockfile-missing",
                cname,
                Some(cname),
                format!("closure `{cname}` has external dependencies but no Cargo.lock, so its closure is unknown"),
                "generate the lockfile with `cargo generate-lockfile` and commit it",
            )),
            None => {}
            Some(lock) => {
                for name in lock.iter().filter(|n| !member_names.contains(n.as_str())) {
                    if let Some(f) = scope.forbidden_in(name, cname) {
                        out.push(v(
                            "forbidden-crate-in-closure",
                            name,
                            Some(cname),
                            format!("`{name}` is in the resolved `{cname}` closure (Cargo.lock): {}", f.reason),
                            &f.next,
                        ));
                    }
                }
            }
        }

        let mut members: Vec<String> = input.members.iter().map(|m| m.name.clone()).collect();
        members.sort();
        summaries.push(ClosureSummary {
            name: spec.name.clone(),
            present: true,
            members,
            counted,
            cap,
        });
    }

    for s in &inputs.stray {
        out.push(killing(v(
            "crate-outside-closures",
            &s.package,
            None,
            format!(
                "package `{}` ({}) is in no declared closure workspace",
                s.package, s.path
            ),
            NEXT_SCOPE,
        )));
    }

    let verbs = match &inputs.verbs {
        None => VerbSummary {
            checked: false,
            source:
                "no exposed verb list: the CLI and its verb registry arrive with BD-014 and BD-030"
                    .into(),
            exposed: 0,
        },
        Some(vi) => {
            let next = format!("fwaste robot-docs verb list --milestone {milestone}");
            for verb in &vi.exposed {
                let detail = match vi.registry.get(verb) {
                    None => Some(format!(
                        "verb `{verb}` is exposed but not in registries/verbs.toml"
                    )),
                    Some(m) if *m > milestone => Some(format!(
                        "verb `{verb}` is registered for {m}; the current milestone is {milestone}"
                    )),
                    Some(_) => None,
                };
                if let Some(detail) = detail {
                    let mut x = v(
                        "verb-not-registered-for-milestone",
                        verb,
                        None,
                        detail,
                        &next,
                    );
                    x.refusal = Some(REF_535);
                    out.push(x);
                }
            }
            VerbSummary {
                checked: true,
                source: vi.source.clone(),
                exposed: vi.exposed.len(),
            }
        }
    };

    out.sort();
    out.dedup_by(|a, b| a.rule == b.rule && a.subject == b.subject && a.closure == b.closure);
    let kill = out.iter().find_map(|x| x.kill);
    Report {
        check: "allowlist",
        milestone,
        ok: out.is_empty(),
        kill,
        closures: summaries,
        verbs,
        violations: out,
    }
}

fn check_path_dep(
    scope: &Scope,
    spec: &ClosureSpec,
    m: &Member,
    d: &Dep,
    milestone: Milestone,
    out: &mut Vec<Violation>,
) {
    let cname = spec.name.as_str();
    match scope.crate_spec(&d.name) {
        None => out.push(killing(v(
            "crate-not-allowlisted",
            &d.name,
            Some(cname),
            format!(
                "`{}` depends by path on `{}`, which has no row in registries/scope.toml",
                m.name, d.name
            ),
            NEXT_SCOPE,
        ))),
        Some(k) => {
            if k.closure != cname && !spec.may_link.contains(&k.closure) {
                let detail = if k.closure == "ingest" && cname == "main" {
                    format!(
                        "ingest linked into the core: `{}` depends on `{}` (ADR-SUB-02)",
                        m.name, d.name
                    )
                } else {
                    format!(
                        "`{}` in closure `{cname}` depends on `{}` from closure `{}`, which `{cname}` may not link",
                        m.name, d.name, k.closure
                    )
                };
                out.push(v(
                    "cross-closure-link",
                    &d.name,
                    Some(cname),
                    detail,
                    "exchange data across the closure boundary (snapshots, envelopes), never by linking",
                ));
            }
            if k.from > milestone {
                out.push(killing(v(
                    "crate-before-milestone",
                    &d.name,
                    Some(cname),
                    format!(
                        "`{}` depends on `{}`, allowed from {}; the milestone is {milestone}",
                        m.name, d.name, k.from
                    ),
                    NEXT_SCOPE,
                )));
            }
        }
    }
}

fn check_external_dep(
    scope: &Scope,
    cname: &str,
    m: &Member,
    d: &Dep,
    milestone: Milestone,
    out: &mut Vec<Violation>,
) {
    if let Some(f) = scope.forbidden_in(&d.name, cname) {
        out.push(v(
            "forbidden-crate",
            &d.name,
            Some(cname),
            format!("`{}` depends on `{}`: {}", m.name, d.name, f.reason),
            &f.next,
        ));
        return;
    }
    let Some(spec) = scope.dep_spec(&d.name) else {
        out.push(v(
            "dependency-not-allowlisted",
            &d.name,
            Some(cname),
            format!("`{}` depends on `{}`, which has no [[dependency]] row in registries/scope.toml", m.name, d.name),
            "add a [[dependency]] row through change control and qualify it in franken-stack.lock (ADR-SUB-06)",
        ));
        return;
    };
    if !spec.closures.iter().any(|c| c == cname) {
        out.push(v(
            "dependency-wrong-closure",
            &d.name,
            Some(cname),
            format!(
                "`{}` is allowed only in closure(s) {:?}; `{}` is in `{cname}`",
                d.name, spec.closures, m.name
            ),
            "move the code that needs it into its closure, or exchange data across the boundary",
        ));
    }
    if spec.from > milestone {
        out.push(v(
            "dependency-before-milestone",
            &d.name,
            Some(cname),
            format!("`{}` is allowed from {}; the current milestone is {milestone}", d.name, spec.from),
            "wait for the milestone that unlocks it, or amend the allowlist through change control (§0.5)",
        ));
    }
    if let Some(users) = &spec.users
        && !users.contains(&m.name)
    {
        let rule = if spec.class == DepClass::Runtime {
            "runtime-dependency-outside-owner"
        } else {
            "dependency-user-not-allowed"
        };
        out.push(v(
            rule,
            &d.name,
            Some(cname),
            format!("`{}` depends on `{}`; only {:?} may (§46.2)", m.name, d.name, users),
            "call the owning crate's API instead (for asupersync: fwaste-runtime is the sole owner, ADR-SUB-04)",
        ));
    }
    if let Some(kinds) = &spec.kinds
        && !kinds.contains(&d.kind)
    {
        let rule = if spec.class == DepClass::Oracle {
            "oracle-outside-dev-dependencies"
        } else {
            "dependency-kind-not-allowed"
        };
        out.push(v(
            rule,
            &d.name,
            Some(cname),
            format!(
                "`{}` takes `{}` as a {} dependency; allowed kinds: {:?}",
                m.name,
                d.name,
                d.kind.as_str(),
                kinds.iter().map(|k| k.as_str()).collect::<Vec<_>>()
            ),
            "oracles and test tools are dev-dependencies only, never runtime dependencies (ADR-SUB-01)",
        ));
    }
    if let Some(want) = &spec.version
        && d.req.trim() != want
    {
        out.push(v(
            "dependency-version-not-exact",
            &d.name,
            Some(cname),
            format!(
                "`{}` requires `{}` {:?}; the pin is {want:?}",
                m.name, d.name, d.req
            ),
            "pin the exact version recorded in franken-stack.lock (ADR-SUB-06)",
        ));
    }
}

// ------------------------------------------------------------------------------------------------ gathering

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<MetaPackage>,
}

#[derive(Deserialize)]
struct MetaPackage {
    name: String,
    manifest_path: PathBuf,
    dependencies: Vec<MetaDep>,
}

#[derive(Deserialize)]
struct MetaDep {
    name: String,
    kind: Option<String>,
    req: String,
    path: Option<PathBuf>,
}

/// Read every input the rules need from the workspace under `root`.
pub fn gather(scope: &Scope, root: &Path, exposed_verbs: Option<&Path>) -> Result<Inputs, String> {
    let mut inputs = Inputs::default();
    let mut member_manifests: BTreeSet<PathBuf> = BTreeSet::new();
    for spec in &scope.closures {
        let manifest = root.join(&spec.manifest);
        if !manifest.is_file() {
            inputs.closures.push(ClosureInput {
                name: spec.name.clone(),
                ..ClosureInput::default()
            });
            continue;
        }
        let meta = cargo_metadata(&manifest)?;
        let mut members = Vec::new();
        for p in meta.packages {
            member_manifests.insert(canon(&p.manifest_path));
            let deps = p
                .dependencies
                .into_iter()
                .map(|d| Dep {
                    name: d.name,
                    kind: match d.kind.as_deref() {
                        Some("dev") => DepKind::Dev,
                        Some("build") => DepKind::Build,
                        _ => DepKind::Normal,
                    },
                    req: d.req,
                    path: d.path.is_some(),
                })
                .collect();
            members.push(Member { name: p.name, deps });
        }
        let lock_path = manifest.parent().unwrap_or(root).join("Cargo.lock");
        let lock = if lock_path.is_file() {
            Some(lock_packages(&lock_path)?)
        } else {
            None
        };
        inputs.closures.push(ClosureInput {
            name: spec.name.clone(),
            present: true,
            members,
            lock,
        });
    }

    let ignore: Vec<PathBuf> = scope.ignore_paths.iter().map(|p| root.join(p)).collect();
    let mut manifests = Vec::new();
    find_manifests(root, &ignore, &mut manifests)?;
    for path in manifests {
        if member_manifests.contains(&canon(&path)) {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: toml::Value =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(name) = value
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
        {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            inputs.stray.push(StrayManifest {
                path: rel,
                package: name.to_string(),
            });
        }
    }

    if let Some(file) = exposed_verbs {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let exposed = text
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        let registry_path = root.join("registries/verbs.toml");
        let registry = if registry_path.is_file() {
            verb_registry(&registry_path)?
        } else {
            BTreeMap::new()
        };
        inputs.verbs = Some(VerbInputs {
            registry,
            exposed,
            source: file.display().to_string(),
        });
    }
    Ok(inputs)
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn cargo_metadata(manifest: &Path) -> Result<Metadata, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(&cargo)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
            "--manifest-path",
        ])
        .arg(manifest)
        .output()
        .map_err(|e| format!("running cargo metadata for {}: {e}", manifest.display()))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata failed for {}: {}",
            manifest.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("cargo metadata output for {}: {e}", manifest.display()))
}

fn lock_packages(path: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: toml::Value =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(value
        .get("package")
        .and_then(|p| p.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| p.get("name")?.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

fn verb_registry(path: &Path) -> Result<BTreeMap<String, Milestone>, String> {
    #[derive(Deserialize)]
    struct Verbs {
        #[serde(default)]
        verb: Vec<VerbRow>,
    }
    #[derive(Deserialize)]
    struct VerbRow {
        id: String,
        milestone: Milestone,
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let verbs: Verbs = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(verbs
        .verb
        .into_iter()
        .map(|r| (r.id, r.milestone))
        .collect())
}

fn find_manifests(dir: &Path, ignore: &[PathBuf], out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            let name = entry.file_name();
            // Build output is skipped by Cargo's own markers, not by name: remote builders (rch) use target
            // directories such as `.rch-target-<worker>-pool-<hash>` inside the tree. Cargo writes
            // `.rustc_info.json` into every target directory it uses, and `CACHEDIR.TAG` into those it creates.
            if name == "target"
                || name == ".git"
                || path.join("CACHEDIR.TAG").is_file()
                || path.join(".rustc_info.json").is_file()
                || ignore.contains(&path)
            {
                continue;
            }
            find_manifests(&path, ignore, out)?;
        } else if ft.is_file() && entry.file_name() == "Cargo.toml" {
            out.push(path);
        }
    }
    Ok(())
}

/// Find the repository root: the nearest ancestor of `start` holding `registries/scope.toml`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|p| p.join("registries/scope.toml").is_file())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(text: &str) -> Scope {
        Scope::parse(text).expect("valid test scope")
    }

    const TWO_CRATE_CAP: &str = r#"
milestone = "M0"
[[closure]]
name = "main"
manifest = "Cargo.toml"
from = "M0"
uncounted = ["xtask"]
caps = [{ through = "M1", max = 12 }, { through = "M0", max = 2 }]
[[crate]]
name = "xtask"
closure = "main"
from = "M0"
[[crate]]
name = "a"
closure = "main"
from = "M0"
[[crate]]
name = "b"
closure = "main"
from = "M0"
[[crate]]
name = "c"
closure = "main"
from = "M0"
"#;

    fn members(names: &[&str]) -> Inputs {
        Inputs {
            closures: vec![ClosureInput {
                name: "main".into(),
                present: true,
                members: names
                    .iter()
                    .map(|n| Member {
                        name: n.to_string(),
                        deps: vec![],
                    })
                    .collect(),
                lock: Some(names.iter().map(|n| n.to_string()).collect()),
            }],
            ..Inputs::default()
        }
    }

    #[test]
    fn milestones_parse_and_order() {
        assert_eq!(Milestone::parse("M1.5"), Some(Milestone::M1Point5));
        assert_eq!(Milestone::parse(" Week1 "), Some(Milestone::Week1));
        assert_eq!(Milestone::parse("M5"), None);
        let ordered: Vec<&str> = Milestone::ALL.iter().map(|m| m.as_str()).collect();
        assert_eq!(ordered, ["Week1", "M0", "M1", "M1.5", "M2", "M3", "M4"]);
        assert!(Milestone::M1 < Milestone::M1Point5 && Milestone::M1Point5 < Milestone::M2);
    }

    #[test]
    fn globs_match_exact_names_and_prefixes() {
        assert!(glob_match("fa", "fa"));
        assert!(!glob_match("fa", "fastrand"));
        assert!(glob_match("fa-*", "fa-journal"));
        assert!(!glob_match("fa-*", "fastmcp"));
        assert!(!glob_match("fs-*", "fsqlite-types"));
    }

    #[test]
    fn the_cap_in_force_is_the_earliest_that_covers_the_milestone() {
        let s = scope(TWO_CRATE_CAP);
        let at = |m| Scope::cap_at(&s.closures[0], m);
        assert_eq!(
            (at(Milestone::M0), at(Milestone::M1), at(Milestone::M2)),
            (Some(2), Some(12), None)
        );
    }

    #[test]
    fn exceeding_the_cap_is_a_failed_cap_without_the_kill() {
        let s = scope(TWO_CRATE_CAP);
        let ok = check(&s, &members(&["xtask", "a", "b"]), Milestone::M0);
        assert!(ok.ok, "xtask is uncounted: {:?}", ok.violations);
        let over = check(&s, &members(&["xtask", "a", "b", "c"]), Milestone::M0);
        assert_eq!(
            over.violations.iter().map(|v| v.rule).collect::<Vec<_>>(),
            ["crate-cap-exceeded"]
        );
        assert_eq!(over.kill, None);
        assert!(check(&s, &members(&["xtask", "a", "b", "c"]), Milestone::M1).ok);
    }

    #[test]
    fn the_allowlist_itself_is_validated() {
        let dup = format!(
            "{TWO_CRATE_CAP}\n[[crate]]\nname = \"a\"\nclosure = \"main\"\nfrom = \"M0\"\n"
        );
        assert!(Scope::parse(&dup).unwrap_err().contains("declared twice"));
        let unknown = TWO_CRATE_CAP.replace("uncounted", "uncountd");
        assert!(
            Scope::parse(&unknown).is_err(),
            "unknown fields are refused"
        );
        let bad_ms = TWO_CRATE_CAP.replacen("milestone = \"M0\"", "milestone = \"M9\"", 1);
        assert!(
            Scope::parse(&bad_ms)
                .unwrap_err()
                .contains("unknown milestone")
        );
    }

    #[test]
    fn the_repository_allowlist_matches_the_atlas() {
        let s = scope(include_str!("../../../registries/scope.toml"));
        let at = |m: Milestone, closure: &str| {
            s.crates
                .iter()
                .filter(|k| k.closure == closure && k.from <= m && k.name != "xtask")
                .count()
        };
        // GATE-SCOPE-01: 7 main crates at M0; ≤ 12 through M1 (11 planned); ingest ≤ 2.
        assert_eq!(at(Milestone::M0, "main"), 7);
        assert_eq!(at(Milestone::M1, "main"), 11);
        assert_eq!(at(Milestone::M1, "ingest"), 2);
        let main = s
            .closures
            .iter()
            .find(|c| c.name == "main")
            .expect("main closure");
        assert_eq!(
            (
                Scope::cap_at(main, Milestone::M0),
                Scope::cap_at(main, Milestone::M1)
            ),
            (Some(7), Some(12))
        );
        assert_eq!(
            s.dep_spec("asupersync").and_then(|d| d.version.as_deref()),
            Some("=0.7.0")
        );
        assert_eq!(
            s.dep_spec("fsqlite").and_then(|d| d.version.as_deref()),
            Some("=0.5.1")
        );
        assert_eq!(s.dep_spec("fastmcp").map(|d| d.from), Some(Milestone::M2));
    }
}
