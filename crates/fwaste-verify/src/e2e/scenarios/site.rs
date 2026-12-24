//! Check the BD-240 public build on the runner's original captures. Both maps must
//! load the selected engines and federal data. No checkout, browser or network here.

use crate::is_hex;
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{Determinism, Envelope, World};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-240/replay.py",
    "tests/e2e/bd-240/kit.py",
    "tests/e2e/bd-240/rebuild.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py",
    "tests/e2e/gate-decide-01-m0-arm/e124.json",
    "web/package.json",
    "web/bun.lock",
    "web/src/build.ts",
    "web/src/check.ts",
    "web/src/release.ts",
    "web/src/machine.ts",
    "web/src/models/gull-flight.json",
    "web/src/engines.ts",
    "web/src/site-proof.ts",
    "web/src/smoke.ts",
    "web/src/data.ts",
    super::REFUSALS,
];

const ORDER: [&str; 15] = [
    "inputs",
    "missing",
    "crossed",
    "stale",
    "unlisted",
    "recover",
    "native",
    "level-build",
    "level-proof",
    "level-smoke",
    "pictures",
    "illustrated-build",
    "illustrated-proof",
    "illustrated-smoke",
    "tests",
];
const CUT: &str = "2026-01-01T00:00:00Z";
const EXAMPLE: &str = "sha256:a9eb20968ee7285e2c604250bbfcf3a6071ecbdd1478104afcdda559f6443cb4";

fn negative(name: &str) -> Option<(u16, &'static str, &'static str)> {
    Some(match name {
        "missing" => (
            253,
            "both site engines are missing",
            "Restore the selected decision and machine files in a fresh checkout.",
        ),
        "crossed" => (
            530,
            "machine script and module do not match",
            "Restore landfill.js and landfill.wasm from the same approved build.",
        ),
        "stale" => (
            530,
            "decision sources changed",
            "Rebuild with bun run wasm and check the source revision.",
        ),
        "unlisted" => (
            530,
            "unlisted public data",
            "Restore only the four reviewed federal files from the extractor.",
        ),
        _ => return None,
    })
}

pub(super) fn steps() -> Vec<Value> {
    let human = |why: &str| json!({"kind":"human", "argv":[], "why":why});
    ORDER.into_iter().map(|name| {
        let command = match name {
            "native" => format!("fwaste quote special --profile fwaste:example/e124 --plan --as-of {CUT}"),
            "level-build" | "illustrated-build" => "bun run build".into(),
            "level-proof" | "illustrated-proof" => "bun src/site-proof.ts".into(),
            "level-smoke" | "illustrated-smoke" => "bun run smoke".into(),
            _ => format!("python3 -I -B -S tests/e2e/bd-240/rebuild.py {name}"),
        };
        let mut row = json!({"bead":"BD-240","step":name,"command":command,"verb":null,
                            "exit_code":0,"refusal_codes":[],"next_actions":[]});
        if let Some((code, _, remedy)) = negative(name) {
            row["verb"] = json!("site.rebuild");
            row["exit_code"] = json!(if code == 253 { 5 } else { 8 });
            row["refusal_codes"] = json!([format!("FWASTE-REF-{code}")]);
            row["next_actions"] = json!([human(remedy)]);
        } else if name == "native" {
            row["verb"] = json!("quote.special");
            row["next_actions"] = json!([
                human("Check remaining life against T* = 13.18 yr. The displayed threshold is rounded. Requote with the supported bounds."),
                human("Counter at $61.78/st or more for positive net value across every stated life and density."),
            ]);
        }
        row
    }).collect()
}

type Check = Result<(), &'static str>;

pub(in crate::e2e) fn response(name: &str, env: Envelope) -> Check {
    if env.determinism != Determinism::Bitwise
        || env.as_of != CUT
        || env.principal.is_some()
        || env.mandate.is_some()
        || !env.receipts.is_empty()
        || env.plan_digest.is_some()
    {
        return Err("unexpected authority, effects or cut on the public example");
    }
    if let Some((_, cause, _)) = negative(name) {
        let [refusal] = env.refusals.as_slice() else {
            return Err("expected one build refusal");
        };
        if env.world != World::Replay
            || env.result.is_some()
            || refusal.cause != cause
            || !refusal.evidence.is_empty()
            || refusal.retry != "after_correction"
        {
            return Err("the release refused for a different reason or exposed input");
        }
    } else {
        let result = env.result.ok_or("missing native quote")?;
        if name != "native"
            || env.world != World::Sim
            || result["example"]
                != json!({"name":"fwaste:example/e124", "scope":"synthetic","profile_sha256":EXAMPLE})
            || result["plan"]["profile_sha256"] != EXAMPLE
            || result["plan"]["commit_supported"] != false
            || result["plan"]["effects"] != json!([])
            || result["action"] != Value::Null
            || result["kind"] != "indeterminate"
            || result["verdict"] != "indeterminate"
            || result["robust_accept_price_per_st"] != "61.78"
            || result["first_profitable_price_per_st"] != "61.78"
            || result["never_accept_at_or_below_per_st"] != "30.21"
            || result["lambda"]["certified"] != false
        {
            return Err(
                "native E124 example disagrees with the displayed quote or grants an effect",
            );
        }
    }
    Ok(())
}

fn checked_text(raw: &[u8]) -> Result<&str, &'static str> {
    std::str::from_utf8(raw).map_err(|_| "invalid site output")
}

fn build(raw: &[u8], images: usize) -> Check {
    let text = checked_text(raw)?;
    let survey = format!(
        "Verified both engines, 894 landfill files and {images} aerial assets against the build inputs."
    );
    let mut lines = text.lines();
    if !lines.next().is_some_and(|s| {
        s.starts_with("Built plan 1.2: 74 entries, ")
            && s.ends_with("59 of 252 verbs, 248 refusals.")
    }) || lines.next() != Some(survey.as_str())
        || lines.next()
            != Some(
                "Checked 74 indexed reader entries, 7081 internal references and the exact Markdown download.",
            )
        || lines.next().is_some()
    {
        return Err("incomplete build or wrong page, link or site inventory");
    }
    Ok(())
}

fn browser(raw: &[u8]) -> Check {
    let mut lines = checked_text(raw)?.lines();
    let port = lines
        .next_back()
        .and_then(|s| s.strip_prefix("Everything works at http://127.0.0.1:"));
    if port
        .and_then(|p| p.parse::<u16>().ok())
        .is_none_or(|p| p == 0)
    {
        return Err("browser did not complete on a local server");
    }
    let mut seen = BTreeSet::new();
    for line in lines {
        let Some((name, elapsed)) = line.strip_prefix("ok   ").and_then(|s| s.rsplit_once(" ("))
        else {
            return Err("incomplete browser test");
        };
        let seconds = elapsed
            .strip_suffix(" s)")
            .and_then(|s| s.parse::<f64>().ok());
        if !seconds.is_some_and(|s| s.is_finite() && s >= 0.)
            || name.is_empty()
            || !seen.insert(name)
        {
            return Err("invalid duration or repeated browser test");
        }
    }
    if seen.len() != 29
        || ![
            "the map runs through the years and finds a landfill",
            "the storm twin runs a year for every change",
            "the lidar twin measures what's in the box",
            "the calculator answers, refuses and names a bad field",
            "a shared quote keeps both strict cents on the live dial",
            "an offer survives in the address",
            "it reads without scripts",
            "it works without WebGL",
        ]
        .into_iter()
        .all(|name| seen.contains(name))
    {
        return Err("missing map, pricing, text or browser coverage");
    }
    Ok(())
}

fn sha(v: &Value) -> bool {
    v.as_str().is_some_and(|s| is_hex(s, 64))
}

fn inputs(v: &Value) -> Check {
    let engines = &v["engines"];
    if v["count"] != 1543
        || !v["revision"].as_str().is_some_and(|s| is_hex(s, 40))
        || !v["decisionRevision"]
            .as_str()
            .is_some_and(|s| is_hex(s, 40))
        || !["kit", "inputs", "aerial"].iter().all(|k| sha(&v[*k]))
        || !["package.json", "bun.lock"]
            .iter()
            .all(|k| sha(&v["packages"][*k]))
        || engines.as_object().map(|m| m.len()) != Some(5)
        || ![
            "decision/engine.json",
            "decision/engine.wasm",
            "machine/landfill.js",
            "machine/landfill.wasm",
            "machine/landfill.json",
        ]
        .iter()
        .all(|k| sha(&engines[*k]))
        || v["federal"]
            != json!({
                "fleet.json.br":"def388e13ca1c06c6300cb01103dd9c4d4f9fc8b0fd778d5e36dd14917476b76",
                "flown.json.br":"925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
                "rain.bin.br":"de9ac3855b614f202037f5457fca1c352b31c3ff44b3d82a2a6e6017100a94b2",
                "terrain.bin.br":"97a85a883b1c0221bb7fd2dddadfca45e5945942f2985f558362c82013b3e190"
            })
    {
        return Err("unrecognized release selection, incomplete engines or changed public data");
    }
    Ok(())
}

// The external Cargo receipt identifies the tree. It does not bind the returned
// module. Check the retained module replay separately and never invent that link.
fn machine(v: &Value, selected: &Value) -> Check {
    let inputs = &selected["engines"];
    let build = &v["build"];
    // Recompute the ordered selection from the two modules, generated flights and build.
    let pin = json!([
        "fwaste.landfill.v1",
        v["files"]["landfill.js"],
        v["files"]["landfill.wasm"],
        v["flightTable"],
        v["source"]["revision"],
        v["source"]["uncommitted"],
        v["tools"]["wasm-bindgen"],
        v["tools"]["wasm-opt"],
        [
            build["target"],
            build["raw"],
            build["beforeOptimization"],
            build["compiler"],
            build["sourceTree"],
            build["cargoLock"]
        ]
    ]);
    if v["pin"] != format!("{:x}", Sha256::digest(pin.to_string()))
        || v["pin"] != "b17263f65eabcc5ac14dd6196ea278f1e2fbe56a814ddd7f74111ed48c0103b0"
        || v["source"] != json!({"revision":null,"uncommitted":null})
        || v["files"]["landfill.js"] != inputs["machine/landfill.js"]
        || v["files"]["landfill.wasm"] != inputs["machine/landfill.wasm"]
        || build.get("sourceTree") != Some(&Value::Null)
        || build.get("cargoLock") != Some(&Value::Null)
        || v["sourceReceipt"]
            != json!({
                "revision":"39fe6c8ee57dd11f5c7d851d95d173c110a8a9b5",
                "sourceTree":"f839673147a0f64893847ffcf25832552024ece1",
                "cargoLock":"ff337340c3f79e40cfed23762d7e9cb9ed7d60b7679b25e7938d9b8f2bdf66ae",
                "toolchain":"nightly-2026-07-06"
            })
    {
        return Err("machine pair, flights or external replay provenance changed");
    }
    Ok(())
}

#[derive(Default)]
pub(in crate::e2e) struct Rebuild {
    selected: Value,
    machine: Value,
    level: Value,
}

impl Rebuild {
    fn proof(&self, report: &Value, illustrated: bool) -> Check {
        let (s, m) = (&self.selected, &self.machine);
        let built = &report["built"];
        let package = &report["packages"];
        if built["decision"] != s["engines"]["decision/engine.wasm"]
            || built["script"] != m["files"]["landfill.js"]
            || built["machine"] != m["files"]["landfill.wasm"]
            || !sha(&built["atlas"])
            || !sha(&built["survey"])
            || report["decisionRevision"] != s["decisionRevision"]
            || report["inputs"] != s["inputs"]
            || report["toolchain"] != "nightly-2026-08-31"
            || report["target"] != "wasm32-wasip1"
            || !report["profile"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == "profile.release.trim-paths=true"))
            || !report["optimizer"]
                .as_str()
                .is_some_and(|s| s.starts_with("wasm-opt version "))
            || report["machinePin"] != m["pin"]
            || report["flightTable"] != m["flightTable"]
            || report["machineTools"] != m["tools"]
            || report["machineBuild"] != m["build"]
            || report["machineSourceReceipt"] != m["sourceReceipt"]
            || report.get("machineRevision") != m["source"].get("revision")
            || report.get("machineUncommitted") != m["source"].get("uncommitted")
            || package["lock"] != s["packages"]["bun.lock"]
            || package["manifest"] != s["packages"]["package.json"]
            || !sha(&package["indexer"])
            || package["versions"]["pagefind"] != "1.6.0"
            || report["federal"] != s["federal"]
            || !sha(&report["worker"])
            || !sha(&report["pages"]["home"])
            || !sha(&report["pages"]["quote"])
        {
            return Err(
                "built pages differ from the selected engines, source, tools or federal data",
            );
        }
        for (key, n) in [
            ("assets", if illustrated { 132 } else { 58 }),
            ("browser", 60),
            ("places", 894),
        ] {
            if report[key]["count"] != n || !sha(&report[key]["sha256"]) {
                return Err("incomplete public site file inventory");
            }
        }
        if illustrated {
            let mut expected = self.level.clone();
            expected["images"] = self.images();
            for key in ["pages", "assets", "places"] {
                if expected[key] == report[key] {
                    return Err("illustrated report reused the level map");
                }
                expected[key] = report[key].clone();
            }
            if &expected != report {
                return Err("the two maps used different programs, tools or public inputs");
            }
        } else if report.get("images") != Some(&Value::Null) {
            return Err("level map reported aerial coverage");
        }
        Ok(())
    }

    fn images(&self) -> Value {
        json!({"count":1464,"sha256":self.selected["aerial"]})
    }

    pub(in crate::e2e) fn output(&mut self, name: &str, raw: &[u8]) -> Check {
        match name {
            "level-smoke" | "illustrated-smoke" => return browser(raw),
            "level-build" => return build(raw, 0),
            "illustrated-build" => return build(raw, 1464),
            _ => {}
        }
        let report: Value = from_strict_json(raw).map_err(|_| "invalid build response")?;
        match name {
            "inputs" => {
                inputs(&report)?;
                self.selected = report;
            }
            "recover" => {
                machine(&report, &self.selected)?;
                self.machine = report;
            }
            "level-proof" => {
                self.proof(&report, false)?;
                self.level = report;
            }
            "pictures" if report == json!({"images":self.images()}) => {}
            "illustrated-proof" => self.proof(&report, true)?,
            "tests"
                if report["revision"] == self.selected["revision"]
                    && report["fail"] == 0
                    && report["skip"] == 1
                    && report["pass"].as_u64().is_some_and(|n| n >= 396)
                    && sha(&report["log_sha256"]) => {}
            _ => return Err("wrong aerial selection, source or test coverage"),
        }
        Ok(())
    }
}
