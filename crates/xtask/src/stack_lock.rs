//! `check-stack-lock` (BD-009; ADR-SUB-06, the structural arm of GATE-SUB-QUAL-01): `franken-stack.lock` (plan H.6)
//! holds one qualification row per Consume pin, bound to what the build actually consumes. For each row it checks:
//!
//! 1. `consume-row`: every `class = "runtime"` dependency `registries/scope.toml` admits by the milestone has a
//!    `Consume` row for each of its closures, and every row is such a dependency;
//! 2. `version`: the row's requirement is the one `scope.toml` pins;
//! 3. `checksum`: the closure's `Cargo.lock` holds the crate at that version with the row's checksum;
//! 4. `commit`: the consumed package's `.cargo_vcs_info.json` names the row's commit (the commit the published crate
//!    was built from, which a source read of the upstream repository does not establish);
//! 5. `features`: every manifest in the closure that depends on the crate declares the row's `default-features` and
//!    feature set;
//! 6. `consumer`: the row's consumer command is reachable: an `fwaste …` command names a registered verb, and any
//!    other names a binary the closure's workspace builds, then its subcommand;
//! 7. `expiry`: `verified` ≤ today < `expires`; an expired row must be re-qualified before use;
//! 8. `qualified`: a passing GATE-SUB-QUAL-01 record from the gate runner (the consumer binary reproduced from the
//!    locked closure, one runtime identity, real cancellation and a durable retry through the consumer command).
//!    This check cannot see a run, so it reports `unproven`, never `pass`.
//!
//! The matrix is qualified only when all eight pass, so until the runner records a run the check refuses (exit 3).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

pub const LOCK: &str = "franken-stack.lock";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Features {
    pub default: bool,
    pub enable: Vec<String>,
}

/// One H.6 row.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    #[serde(rename = "crate")]
    pub krate: String,
    pub version: String,
    pub commit: String,
    pub checksum: String,
    pub features: Features,
    pub consumer: String,
    pub qualification: String,
    pub expires: String,
    pub posture: String,
    pub closure: String,
    pub fallback: String,
    pub verified: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LockFile {
    pin: Vec<Pin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pass,
    Fail,
    Unproven,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Condition {
    /// `<crate>/<closure>`, or `matrix` for the consume-row condition.
    pub pin: String,
    pub id: &'static str,
    pub status: Status,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub qualified: bool,
    pub conditions: Vec<Condition>,
}

fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Parse the lock: known postures, 40-hex commits, 64-hex checksums, `YYYY-MM-DD` dates, one row per
/// (crate, closure).
pub fn parse_lock(text: &str) -> Result<Vec<Pin>, String> {
    let f: LockFile = toml::from_str(text).map_err(|e| format!("{LOCK}: {e}"))?;
    let mut seen = BTreeSet::new();
    for p in &f.pin {
        let at = format!("{LOCK}: {} ({})", p.krate, p.closure);
        if !["Consume", "Worker"].contains(&p.posture.as_str()) {
            return Err(format!(
                "{at}: posture {:?} is not Consume or Worker",
                p.posture
            ));
        }
        if !hex(&p.commit, 40) || !hex(&p.checksum, 64) {
            return Err(format!(
                "{at}: commit must be 40 and checksum 64 lowercase hex digits"
            ));
        }
        if !date(&p.verified) || !date(&p.expires) {
            return Err(format!("{at}: verified and expires are YYYY-MM-DD"));
        }
        if p.qualification != "GATE-SUB-QUAL-01" {
            return Err(format!(
                "{at}: qualification {:?} is not GATE-SUB-QUAL-01",
                p.qualification
            ));
        }
        if [&p.krate, &p.version, &p.consumer, &p.closure, &p.fallback]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(format!(
                "{at}: crate, version, consumer, closure and fallback are required"
            ));
        }
        if !seen.insert((p.krate.clone(), p.closure.clone())) {
            return Err(format!("{at}: listed twice"));
        }
    }
    Ok(f.pin)
}

/// What one closure resolves for a pinned crate: its `Cargo.lock` checksum and the consumed package's commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consumed {
    pub checksum: Option<String>,
    pub commit: Option<String>,
    /// Each workspace member of the closure that depends on the crate: (package, default-features, features).
    pub declared: Vec<(String, bool, Vec<String>)>,
}

/// Everything the conditions read besides the lock.
pub struct Inputs<'a> {
    /// (crate, closures, version) of each admitted runtime dependency.
    pub runtime: Vec<(String, Vec<String>, String)>,
    /// What each (crate, closure) consumes.
    pub consumed: &'a dyn Fn(&str, &str, &str) -> Consumed,
    /// Is `words` a registered verb?
    pub registered: &'a dyn Fn(&[&str]) -> bool,
    /// The binaries a closure's workspace members build.
    pub binaries: &'a dyn Fn(&str) -> Vec<String>,
    /// Today, `YYYY-MM-DD`.
    pub today: String,
}

fn cond(pin: &str, id: &'static str, ok: bool, detail: String) -> Condition {
    Condition {
        pin: pin.to_string(),
        id,
        status: if ok { Status::Pass } else { Status::Fail },
        detail,
    }
}

/// The eight conditions over a parsed lock.
pub fn evaluate(pins: &[Pin], inputs: &Inputs<'_>) -> Report {
    let mut out = Vec::new();
    let want: BTreeSet<(String, String)> = inputs
        .runtime
        .iter()
        .flat_map(|(c, closures, _)| closures.iter().map(move |cl| (c.clone(), cl.clone())))
        .collect();
    let have: BTreeSet<(String, String)> = pins
        .iter()
        .filter(|p| p.posture == "Consume")
        .map(|p| (p.krate.clone(), p.closure.clone()))
        .collect();
    let missing: Vec<_> = want.difference(&have).collect();
    let extra: Vec<_> = have.difference(&want).collect();
    out.push(cond(
        "matrix",
        "consume-row",
        missing.is_empty() && extra.is_empty(),
        format!("admitted Consume pins {want:?}; rows missing {missing:?}; rows for no admitted pin {extra:?}"),
    ));
    for p in pins.iter().filter(|p| p.posture == "Consume") {
        let name = format!("{}/{}", p.krate, p.closure);
        let pinned = inputs
            .runtime
            .iter()
            .find(|(c, cl, _)| *c == p.krate && cl.contains(&p.closure))
            .map(|(_, _, v)| v.clone());
        out.push(cond(
            &name,
            "version",
            pinned.as_deref() == Some(p.version.as_str()),
            format!("row {} ; scope.toml {pinned:?}", p.version),
        ));
        let exact = p.version.trim_start_matches('=');
        let c = (inputs.consumed)(&p.krate, exact, &p.closure);
        out.push(cond(
            &name,
            "checksum",
            c.checksum.as_deref() == Some(p.checksum.as_str()),
            format!("row {}; Cargo.lock {:?}", p.checksum, c.checksum),
        ));
        out.push(cond(
            &name,
            "commit",
            c.commit.as_deref() == Some(p.commit.as_str()),
            format!(
                "row {}; consumed package's .cargo_vcs_info.json {:?}",
                p.commit, c.commit
            ),
        ));
        let want_features: BTreeSet<&str> = p.features.enable.iter().map(String::as_str).collect();
        let bad: Vec<&(String, bool, Vec<String>)> = c
            .declared
            .iter()
            .filter(|(_, d, f)| {
                *d != p.features.default
                    || f.iter().map(String::as_str).collect::<BTreeSet<_>>() != want_features
            })
            .collect();
        out.push(cond(
            &name,
            "features",
            !c.declared.is_empty() && bad.is_empty(),
            if c.declared.is_empty() {
                "no workspace member of the closure declares the crate".to_string()
            } else {
                format!(
                    "row default={} {:?}; members declaring otherwise {bad:?}",
                    p.features.default, p.features.enable
                )
            },
        ));
        let argv: Vec<&str> = p.consumer.split_whitespace().collect();
        let words: Vec<&str> = argv
            .iter()
            .skip(1)
            .take_while(|w| !w.starts_with('<') && !w.starts_with('-'))
            .copied()
            .collect();
        let reachable = match argv.first() {
            Some(&"fwaste") => (inputs.registered)(&words),
            Some(bin) => {
                !words.is_empty() && (inputs.binaries)(&p.closure).iter().any(|b| b == bin)
            }
            None => false,
        };
        out.push(cond(
            &name,
            "consumer",
            reachable,
            format!(
                "{:?}: binary {:?}, words {words:?}; the {} closure builds {:?}",
                p.consumer,
                argv.first(),
                p.closure,
                (inputs.binaries)(&p.closure)
            ),
        ));
        let live = p.verified.as_str() <= inputs.today.as_str()
            && inputs.today.as_str() < p.expires.as_str();
        out.push(cond(
            &name,
            "expiry",
            live,
            format!(
                "verified {}, expires {}, today {}",
                p.verified, p.expires, inputs.today
            ),
        ));
        out.push(Condition {
            pin: name,
            id: "qualified",
            status: Status::Unproven,
            detail: "needs a passing GATE-SUB-QUAL-01 record from fwaste-gaterun; this check cannot see a run".into(),
        });
    }
    let qualified = out.iter().all(|c| c.status == Status::Pass);
    Report {
        qualified,
        conditions: out,
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Today in UTC, `YYYY-MM-DD` (civil-from-days, proleptic Gregorian).
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The whole check over the repository at `root`.
pub fn check(root: &Path) -> Result<Report, String> {
    use crate::allowlist::{DepClass, Scope};
    let scope_text = read(&root.join("registries/scope.toml"))?;
    let scope = Scope::parse(&scope_text)?;
    let pins = parse_lock(&read(&root.join(LOCK))?)?;
    let registry = crate::verbs::parse(&read(&root.join(crate::verbs::TOML_PATH))?, &scope_text)
        .map_err(|e| e.join("; "))?;
    let runtime: Vec<(String, Vec<String>, String)> = scope
        .dependencies
        .iter()
        .filter(|d| d.class == DepClass::Runtime && d.from <= scope.milestone)
        .map(|d| {
            (
                d.name.clone(),
                d.closures.clone(),
                d.version.clone().unwrap_or_default(),
            )
        })
        .collect();
    let manifests: Vec<(String, String)> = scope
        .closures
        .iter()
        .map(|c| (c.name.clone(), c.manifest.clone()))
        .collect();
    // Each closure a pin names, with its lockfile and metadata (when its manifest exists).
    let mut closures: std::collections::BTreeMap<
        String,
        (Option<String>, Option<serde_json::Value>),
    > = std::collections::BTreeMap::new();
    for p in &pins {
        if closures.contains_key(&p.closure) {
            continue;
        }
        let entry = match manifests.iter().find(|(n, _)| *n == p.closure) {
            Some((_, m)) if root.join(m).exists() => {
                let manifest = root.join(m);
                (
                    read(&manifest.with_file_name("Cargo.lock")).ok(),
                    Some(cargo_metadata(&manifest)?),
                )
            }
            _ => (None, None),
        };
        closures.insert(p.closure.clone(), entry);
    }
    let consumed = |krate: &str, version: &str, closure: &str| -> Consumed {
        let (lock, meta) = closures
            .get(closure)
            .map_or((None, None), |(l, m)| (l.as_ref(), m.as_ref()));
        Consumed {
            checksum: lock.and_then(|t| lock_checksum(t, krate, version)),
            commit: meta.and_then(|m| vcs_commit(m, krate, version)),
            declared: meta.map(|m| declarations(m, krate)).unwrap_or_default(),
        }
    };
    let binaries = |closure: &str| -> Vec<String> {
        closures
            .get(closure)
            .and_then(|(_, m)| m.as_ref())
            .map(binaries_of)
            .unwrap_or_default()
    };
    let registered = |words: &[&str]| {
        registry
            .verbs
            .iter()
            .any(|v| v.words.iter().map(String::as_str).eq(words.iter().copied()))
    };
    Ok(evaluate(
        &pins,
        &Inputs {
            runtime,
            consumed: &consumed,
            registered: &registered,
            binaries: &binaries,
            today: today(),
        },
    ))
}

/// The checksum `Cargo.lock` records for `krate` at `version`.
pub fn lock_checksum(lock: &str, krate: &str, version: &str) -> Option<String> {
    let v: toml::Value = toml::from_str(lock).ok()?;
    v.get("package")?.as_array()?.iter().find_map(|p| {
        (p.get("name")?.as_str()? == krate && p.get("version")?.as_str()? == version)
            .then(|| p.get("checksum")?.as_str().map(str::to_string))
            .flatten()
    })
}

fn cargo_metadata(manifest: &Path) -> Result<serde_json::Value, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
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
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return serde_json::from_slice(&out.stdout).map_err(|e| e.to_string());
        }
    }
    Err(format!("cargo metadata failed for {}", manifest.display()))
}

/// The git commit the consumed package's `.cargo_vcs_info.json` names.
fn vcs_commit(meta: &serde_json::Value, krate: &str, version: &str) -> Option<String> {
    let p = meta["packages"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == krate && p["version"] == version && p["source"].is_string())?;
    let dir = Path::new(p["manifest_path"].as_str()?).parent()?;
    let info: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join(".cargo_vcs_info.json")).ok()?).ok()?;
    info["git"]["sha1"].as_str().map(str::to_string)
}

/// The binaries the workspace members build.
fn binaries_of(meta: &serde_json::Value) -> Vec<String> {
    let members: BTreeSet<&str> = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str())
        .collect();
    let mut out: Vec<String> = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(id)))
        .flat_map(|p| p["targets"].as_array().into_iter().flatten())
        .filter(|t| {
            t["kind"]
                .as_array()
                .is_some_and(|k| k.iter().any(|x| x == "bin"))
        })
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// Each workspace member's declaration of `krate`: (package, default-features, features).
fn declarations(meta: &serde_json::Value, krate: &str) -> Vec<(String, bool, Vec<String>)> {
    let members: BTreeSet<&str> = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str())
        .collect();
    let mut out = Vec::new();
    for p in meta["packages"].as_array().into_iter().flatten() {
        if !p["id"].as_str().is_some_and(|id| members.contains(id)) {
            continue;
        }
        for d in p["dependencies"].as_array().into_iter().flatten() {
            if d["name"] == krate {
                let mut f: Vec<String> = d["features"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect();
                f.sort();
                out.push((
                    p["name"].as_str().unwrap_or("").to_string(),
                    d["uses_default_features"].as_bool().unwrap_or(true),
                    f,
                ));
            }
        }
    }
    out
}
