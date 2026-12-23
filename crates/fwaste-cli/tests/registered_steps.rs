//! BD-028. Check a real CLI success and a real milestone refusal against a fixed two-step
//! registration. Only the fault cases below edit the captured bytes or the public step stream.
use fwaste_verify::e2e::{check_registered, expectations};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

const RUN: &str = "bd-028-real-steps";
const GATE: &str = "GATE-VERIFY-01";
const CUT: &str = "2026-12-01T00:00:00Z";

fn plan() -> Value {
    json!([
        {"bead":"BD-028","step":"list","command":format!("fwaste robot-docs verb list --as-of {CUT}"),
         "exit_code":0,"verb":"robot-docs.verb.list","refusal_codes":[],"next_actions":[]},
        {"bead":"BD-028","step":"later","command":format!("fwaste gym baselines --as-of {CUT}"),
         "exit_code":2,"verb":"gym.baselines","refusal_codes":["FWASTE-REF-535"],
         "next_actions":[{"kind":"cmd","argv":["fwaste","robot-docs","verb","list","--milestone","M0"],
                          "why":"`fwaste robot-docs verb list --milestone <m>`"}]}
    ])
}

struct Capture(PathBuf);

impl Drop for Capture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("remove the test's own private capture");
    }
}

impl Capture {
    fn new() -> Self {
        let dir =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("steps-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }
    fn run_script(&self) -> String {
        let bin = Path::new(env!("CARGO_BIN_EXE_fwaste")).parent().unwrap();
        let path = std::env::var_os("PATH").unwrap();
        let search = std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&path));
        let out = Command::new("bash")
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/e2e/gate-verify-01/registered.sh"),
            )
            .env("PATH", std::env::join_paths(search).unwrap())
            .env("FWASTE_E2E_RUN_ID", RUN)
            .env("FWASTE_E2E_CAPTURE", &self.0)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(
            self.0
                .join(format!("{:x}", Sha256::digest(name.as_bytes()))),
        )
        .map_err(|e| e.to_string())
    }
}

#[test]
fn the_expected_usage_refusal_keeps_its_own_action_and_status() {
    let captures = Capture::new();
    let full = captures.run_script();
    let (first, remainder) = full.split_once('\n').unwrap();
    let a = format!("{first}\n");
    let b = remainder.to_owned();
    let registered = expectations(&plan()).unwrap();
    let check = |s: &str| check_registered(s, RUN, GATE, &registered, |name| captures.read(name));
    assert_eq!(check(&full), Ok(2));
    print!("\n{full}");
    for wrong in [
        a.clone(),
        format!("{a}{a}"),
        format!("{b}{a}"),
        format!("{full}{{\"step\":"),
        format!("{full}{b}"),
        full.replace("BD-028", "BD-027"),
        full.replace(GATE, "GATE-VERIFY-03"),
        full.replace(RUN, "yesterday"),
        full.replace("FWASTE-REF-535", "FWASTE-REF-534"),
        full.replace("gym baselines", "gym other"),
        full.replace("M0", "M1"),
        full.replacen("\"step\":", "\"step\":\"list\",\"step\":", 1),
    ] {
        assert_ne!(wrong, full);
        assert!(check(&wrong).is_err(), "{wrong}");
    }
    assert!(check_registered(&full, RUN, GATE, &registered, |_| Err("no bytes".into())).is_err());
    assert!(
        check_registered(&full, RUN, GATE, &registered, |name| {
            let mut bytes = captures.read(name)?;
            bytes.push(b' ');
            Ok(bytes)
        })
        .unwrap_err()
        .contains("envelope_digest")
    );

    // Simulate a transport rewriting both the digest and its payload. Each edited JSON object
    // still parses. Checking the envelope separately must expose the contradiction.
    let original: Value = serde_json::from_str(&b).unwrap();
    let raw = captures.read("later").unwrap();
    let env: Value = serde_json::from_slice(raw.strip_prefix(b.as_bytes()).unwrap()).unwrap();
    for field in ["nested", "outer", "verb", "status", "flags"] {
        let mut changed = env.clone();
        match field {
            "nested" => changed["refusals"][0]["next"]["why"] = json!("different reason"),
            "outer" => changed["next_actions"][0]["argv"][5] = json!("M1"),
            "verb" => changed["verb"] = json!("other.action"),
            "status" => changed["exit"] = json!(4),
            _ => {
                *changed["no_claim"]
                    .as_object_mut()
                    .unwrap()
                    .values_mut()
                    .next()
                    .unwrap() = json!(true)
            }
        }
        let bytes = serde_json::to_vec(&changed).unwrap();
        let mut row = original.clone();
        row["envelope_digest"] = json!(format!("sha256:{:x}", Sha256::digest(&bytes)));
        let line = format!("{row}\n");
        let error = check_registered(&format!("{a}{line}"), RUN, GATE, &registered, |name| {
            if name == "later" {
                Ok([line.as_bytes(), &bytes].concat())
            } else {
                captures.read(name)
            }
        })
        .unwrap_err();
        assert!(error.contains("step 2:"), "{field}: {error}");
    }
}

#[test]
fn a_runner_requires_an_unambiguous_approved_inventory() {
    let good = plan();
    for bad in [json!([]), json!([good[0], good[0]]), json!({}), json!([{}])] {
        assert!(expectations(&bad).is_err());
    }
    for (key, wrong) in [
        ("bead", json!("unknown")),
        ("step", json!("")),
        ("command", json!(" ")),
        ("extra", json!(true)),
        ("exit_code", json!(3)),
        ("exit_code", json!(0)),
        ("verb", Value::Null),
        ("refusal_codes", json!([])),
        ("refusal_codes", json!(["FWASTE-REF-999"])),
        ("next_actions", json!([])),
        ("next_actions", json!(["go"])),
        ("next_actions", json!([{"kind":"human","argv":[],"why":""}])),
        (
            "next_actions",
            json!([{"kind":"cmd","argv":["fwaste","<missing>"],"why":"bind"}]),
        ),
    ] {
        let mut bad = good.clone();
        bad[1][key] = wrong;
        assert!(expectations(&bad).is_err(), "{bad}");
    }
}
