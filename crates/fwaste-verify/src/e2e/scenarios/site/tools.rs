//! Build settings shared by the reviewed public maps. Check each map
//! against the selection before comparing it with the other map.

use serde_json::Value;

const MANIFEST: &str = "7f73e1cb86d022d07a989881863e4004a25b43f340e6372a91e46d31365cc6fc";
const LOCK: &str = "f34681a22584a0931e96dbda46fd118497cd3d95039b42d3e178874df6bf718e";
const PAGEFIND: &str = "1.6.0";
const RENDERERS: [(&str, &str); 4] = [
    ("@fontsource-variable/inter", "5.2.8"),
    ("@fontsource-variable/jetbrains-mono", "5.2.8"),
    ("markdown-it", "15.0.3"),
    ("three", "0.180.0"),
];

// A builder installs just one of the native packages in bun.lock.
const INDEXERS: [&str; 7] = [
    "@pagefind/darwin-arm64",
    "@pagefind/darwin-x64",
    "@pagefind/freebsd-x64",
    "@pagefind/linux-arm64",
    "@pagefind/linux-x64",
    "@pagefind/windows-arm64",
    "@pagefind/windows-x64",
];

// The order also enters buildDigest in web/src/engines.ts.
const PROFILE: [&str; 11] = [
    "-Ztrim-paths",
    "--config",
    "profile.release.lto=true",
    "--config",
    "profile.release.codegen-units=1",
    "--config",
    r#"profile.release.panic="abort""#,
    "--config",
    "profile.release.strip=true",
    "--config",
    "profile.release.trim-paths=true",
];

pub(super) fn selected(packages: &Value) -> bool {
    packages.as_object().map(|o| o.len()) == Some(2)
        && packages["package.json"] == MANIFEST
        && packages["bun.lock"] == LOCK
}

fn versions(v: &Value) -> bool {
    v.as_object().map(|o| o.len()) == Some(RENDERERS.len() + 2)
        && RENDERERS.iter().all(|&(name, version)| v[name] == version)
        && v["pagefind"] == PAGEFIND
        && INDEXERS.iter().any(|&name| v[name] == PAGEFIND)
}

// Bun and Binaryen are supplied by the builder. Require a reported version
// without pinning one machine's tool installation or its executable digest.
fn version(v: &Value, prefix: &str) -> bool {
    let Some(s) = v.as_str().and_then(|s| s.strip_prefix(prefix)) else {
        return false;
    };
    // Allow a build suffix or an optimizer's parenthesized build identifier.
    let core = s.split(['-', '+', ' ']).next().unwrap_or_default();
    !s.contains(char::is_control)
        && s.trim() == s
        && core
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn check(report: &Value, packages: &Value) -> bool {
    let p = &report["packages"];
    report["toolchain"] == "nightly-2026-08-31"
        && report["target"] == "wasm32-wasip1"
        && report["profile"].as_array().is_some_and(|args| {
            args.len() == PROFILE.len()
                && args
                    .iter()
                    .zip(PROFILE)
                    .all(|(arg, expected)| arg == expected)
        })
        && version(&report["optimizer"], "wasm-opt version ")
        && p.as_object().map(|o| o.len()) == Some(5)
        && p["lock"] == packages["bun.lock"]
        && p["manifest"] == packages["package.json"]
        && version(&p["bun"], "")
        && super::sha(&p["indexer"])
        && versions(&p["versions"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path};

    #[test]
    fn reviewed_tools_match_the_manifest_and_locked_indexers() {
        let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
        let raw = fs::read(web.join("package.json")).unwrap();
        let lock = fs::read_to_string(web.join("bun.lock")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&raw)), MANIFEST);
        assert_eq!(format!("{:x}", Sha256::digest(&lock)), LOCK);
        let manifest: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(manifest["devDependencies"]["pagefind"], PAGEFIND);
        let mut installed = manifest["dependencies"].clone();
        installed["pagefind"] = json!(PAGEFIND);
        for name in INDEXERS {
            let mut local = installed.clone();
            local[name] = json!(PAGEFIND);
            assert!(versions(&local), "{name}");
            for (module, release) in local.as_object().unwrap() {
                let release = release.as_str().unwrap();
                assert!(
                    lock.contains(&format!(r#""{module}@{release}""#)),
                    "{module}"
                );
            }
        }
        assert!(!versions(&installed));
        installed[INDEXERS[0]] = json!(PAGEFIND);
        installed[INDEXERS[1]] = json!(PAGEFIND);
        assert!(!versions(&installed));
    }

    #[test]
    fn matching_maps_still_need_the_whole_compiler_invocation_and_package_set() {
        let selection = json!({"package.json":MANIFEST, "bun.lock":LOCK});
        let report = json!({
            "toolchain":"nightly-2026-08-31", "target":"wasm32-wasip1",
            "profile":PROFILE,"optimizer":"wasm-opt version 125",
            "packages":{
                "manifest":MANIFEST, "lock":LOCK, "indexer":"4".repeat(64), "bun":"1.4.0",
                "versions":{
                    "@fontsource-variable/inter":"5.2.8",
                    "@fontsource-variable/jetbrains-mono":"5.2.8",
                    "markdown-it":"15.0.3", "three":"0.180.0",
                    "pagefind":"1.6.0", "@pagefind/linux-x64":"1.6.0"
                }
            }
        });
        assert!(selected(&selection) && check(&report, &selection));
        let reject = |changed: Value| assert!(!check(&changed, &selection));
        for i in 0..PROFILE.len() {
            let mut altered = report.clone();
            altered["profile"].as_array_mut().unwrap().remove(i);
            reject(altered);
            let mut swapped = report.clone();
            swapped["profile"]
                .as_array_mut()
                .unwrap()
                .swap(i, (i + 1) % PROFILE.len());
            reject(swapped);
        }
        let mut extra = report.clone();
        extra["profile"]
            .as_array_mut()
            .unwrap()
            .push(json!("--extra"));
        reject(extra);
        for name in report["packages"]["versions"].as_object().unwrap().keys() {
            let mut altered = report.clone();
            altered["packages"]["versions"][name] = json!("0.0.0");
            reject(altered);
        }
        for (key, bad) in [
            ("/optimizer", "wasm-opt version "),
            ("/optimizer", "wasm-opt version unknown"),
            ("/optimizer", "wasm-opt version 1x"),
            ("/packages/bun", ""),
            ("/packages/bun", "unreported"),
            ("/packages/bun", "1..0"),
        ] {
            let mut altered = report.clone();
            *altered.pointer_mut(key).unwrap() = json!(bad);
            reject(altered);
        }
    }
}
