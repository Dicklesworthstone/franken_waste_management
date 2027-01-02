//! Use the same build identity for every gate at a revision, including gates
//! which call more than one workspace. No command chooses its own lock set.
use super::{RunError, checked_file, digest, to_canonical_bytes};
use std::collections::BTreeMap;
use std::path::Path;

// Paths belong to the runner, not the candidate. Require each workspace's
// lock as soon as its manifest exists. Older checkouts may predate it.
const CARGO: &[(&str, &str)] = &[
    ("Cargo.toml", "Cargo.lock"),
    ("ingest/Cargo.toml", "ingest/Cargo.lock"),
    ("mcp/Cargo.toml", "mcp/Cargo.lock"),
    ("oracle/Cargo.toml", "oracle/Cargo.lock"),
];

pub(super) type Locks = BTreeMap<&'static str, String>;

pub(super) fn closure(work: &Path) -> Result<(String, Locks), RunError> {
    let file = |name: &str| {
        checked_file(work, name).map_err(|e| RunError::Missing(format!("{name}: {e}")))
    };
    let mut locks = Locks::new();
    let mut bind = |name: &'static str, kind: &str, required: bool| {
        let Some(path) = file(name)? else {
            return if required {
                Err(RunError::Missing(format!(
                    "The checkout has no {name}. Restore its dependency lock before selecting a run."
                )))
            } else {
                Ok(())
            };
        };
        let bytes = std::fs::read(path).map_err(|e| RunError::Missing(format!("{name}: {e}")))?;
        if bytes.is_empty() {
            return Err(RunError::Missing(format!(
                "The dependency lock {name} is empty."
            )));
        }
        locks.insert(name, digest(kind, &bytes));
        Ok(())
    };
    for &(manifest, lock) in CARGO {
        bind(
            lock,
            "cargo_lock",
            file(manifest)?.is_some() || lock == "Cargo.lock",
        )?;
    }
    bind("franken-stack.lock", "stack_lock", false)?;
    bind(
        "web/bun.lock",
        "bun_lock",
        file("web/package.json")?.is_some(),
    )?;
    // A root-only build keeps the v1 digest. A second lock with identical
    // bytes still adds a distinct path to the canonical object.
    let id = if locks.len() == 1 {
        locks["Cargo.lock"].clone()
    } else {
        let named = to_canonical_bytes(&locks).map_err(|e| RunError::Usage(e.to_string()))?;
        digest("gate_dependency_locks", &named)
    };
    Ok((id, locks))
}

#[cfg(test)]
mod tests {
    use super::CARGO;
    use crate::allowlist::Scope;
    use std::collections::BTreeMap;

    #[test]
    fn each_admitted_closure_is_bound_by_the_runner() {
        let scope = Scope::parse(include_str!("../../../../registries/scope.toml")).unwrap();
        let registered = scope
            .closures
            .iter()
            .map(|c| {
                let stem = c.manifest.strip_suffix("Cargo.toml").unwrap();
                (c.manifest.as_str(), format!("{stem}Cargo.lock"))
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(
            registered,
            CARGO.iter().map(|&(m, l)| (m, l.to_owned())).collect()
        );
    }
}
