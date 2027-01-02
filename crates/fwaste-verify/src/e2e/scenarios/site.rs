//! Check the BD-240 public build on the runner's original captures. Both maps must
//! load the selected engines and federal data. No checkout, browser or network here.

use crate::is_hex;
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{Determinism, Envelope, World};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

mod tools;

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

// A public cut binds the four files reviewed together in release.ts to one
// illustrated map. Keep earlier captures replayable without accepting a mix.
struct Edition {
    fleet: &'static str,
    rain: &'static str,
    terrain: &'static str,
    aerial: &'static str,
    images: usize,
    places: usize,
    references: usize,
    browser_files: usize,
    extra_checks: &'static [&'static str],
    minimum_tests: u64,
}

// The Daymet cut extends the storm map. The reviewed photos, scripts and
// browser checks are shared with the preceding nClimGrid cut.
const NCLIMGRID: Edition = Edition {
    fleet: "c660d43587880794a55a5b3efdbc49d49e370ef0f4f98f794725f0ef3fed96b0",
    rain: "044060dc85a99932a1ca224842b2dd3377f745d02450660d1bcd2868f3f65e2e",
    terrain: "f6cf34efc699943845ba369573995014bd88ab2948601a0c07bb24ca669dd612",
    aerial: "28c1ad0d26a99e2e1849d2214fdfa7d1a6c54d58a721f48218133e1133e14745",
    images: 1846,
    places: 2297,
    references: 7159,
    browser_files: 64,
    extra_checks: &[
        "the twins' panels stay put as their scenes go live and dress",
        "a twin opened at its chapter stays put as it first runs",
        "a chapter's own page opens at its chapter and keeps its place, and a twin's hint stays where it is seen",
    ],
    minimum_tests: 432,
};

const DAYMET: Edition = Edition {
    fleet: "be0eb987ba74222f673720a01be0754e36f65977043d192549bc936fd5171fb8",
    rain: "27df7fcad29ec3197dda990cc22919864f5dcbda8160a59f6db2aecc317e44dd",
    terrain: "fe6ec7ed0d9233bcf262da20d9288b4eb102e7cf8aa5720c028073bd2b6daf83",
    places: 4386,
    minimum_tests: 434,
    ..NCLIMGRID
};

const EDITIONS: &[Edition] = &[
    Edition {
        fleet: "def388e13ca1c06c6300cb01103dd9c4d4f9fc8b0fd778d5e36dd14917476b76",
        rain: "de9ac3855b614f202037f5457fca1c352b31c3ff44b3d82a2a6e6017100a94b2",
        terrain: "97a85a883b1c0221bb7fd2dddadfca45e5945942f2985f558362c82013b3e190",
        aerial: "de3cdd24b2c2c2aac5aa4d863a1a8940d27a44a6060a83a6e4f253fc22466d08",
        images: 1464,
        places: 894,
        references: 7081,
        browser_files: 60,
        extra_checks: &[],
        minimum_tests: 396,
    },
    NCLIMGRID,
    DAYMET,
    // The next illustrated release kept every Daymet place and its weather,
    // but added 3,478 pairs of photos and ground files and 1,066 tree surveys.
    Edition {
        aerial: "a3a9c407d7eb7e56284850a0c8da75df22ed1b527d831d1f9428152232ced99f",
        images: 9868,
        minimum_tests: 436,
        ..DAYMET
    },
    // The release of January 1 left out 57 landfills that repeat another and added one, moved 141 squares onto their
    // landfill, left out two black photos and drew the ground from the newest lidar.
    Edition {
        fleet: "819618a368a1106b6e9e48e664be6be27bbb2feb5d1422446a3ee0fbe1a8f4c4",
        rain: "35c2ec351af2e595433378755e0e2a6dea9453990e6873fffaee1b125cc03eb1",
        terrain: "0994d146edfbf886c31d219a1b05bc2ff69d0af0f7855f4e0978289400725ba6",
        aerial: "018ebfd2334b986126c17c4daebd7a121dd5968b982eded651e2a6f1dab3f113",
        images: 9767,
        places: 4330,
        references: 7181,
        browser_files: 63,
        minimum_tests: 476,
        ..DAYMET
    },
    // On January 2 the two lidar surveys behind each traced landfill's gain joined the same photos and federal files.
    Edition {
        fleet: "819618a368a1106b6e9e48e664be6be27bbb2feb5d1422446a3ee0fbe1a8f4c4",
        rain: "35c2ec351af2e595433378755e0e2a6dea9453990e6873fffaee1b125cc03eb1",
        terrain: "0994d146edfbf886c31d219a1b05bc2ff69d0af0f7855f4e0978289400725ba6",
        aerial: "a5f88e4cbe9ad627399a873d6eb21e09f3d1866dcf4378553b0e615e1d88f30f",
        images: 10829,
        places: 4330,
        references: 7181,
        browser_files: 62,
        minimum_tests: 487,
        ..DAYMET
    },
];

impl Edition {
    fn matches(&self, selection: &Value) -> bool {
        // Five engine files and 74 plan cards accompany each image set.
        selection["count"] == self.images + 5 + 74
            && selection["aerial"] == self.aerial
            && selection["federal"]
                == json!({
                    "fleet.json.br": self.fleet,
                    "flown.json.br":"925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
                    "rain.bin.br": self.rain,
                    "terrain.bin.br": self.terrain
                })
    }

    fn image_record(&self) -> Value {
        json!({"count":self.images,"sha256":self.aerial})
    }
}

fn build(raw: &[u8], edition: &Edition, illustrated: bool) -> Check {
    let text = checked_text(raw)?;
    let images = if illustrated { edition.images } else { 0 };
    let survey = format!(
        "Verified both engines, {} landfill files and {images} aerial assets against the build inputs.",
        edition.places
    );
    let links = format!(
        "Checked 74 indexed reader entries, {} internal references and the exact Markdown download.",
        edition.references
    );
    let mut lines = text.lines();
    let plan = concat!(
        "Built plan 1.2: 74 entries, 138,742 words, 1099 linked identifiers; ",
        "59 of 252 verbs, 248 refusals."
    );
    if lines.next() != Some(plan)
        || lines.next() != Some(survey.as_str())
        || lines.next() != Some(links.as_str())
        || lines.next().is_some()
    {
        return Err("incomplete build or wrong page, link or site inventory");
    }
    Ok(())
}

// The order depends on browser scheduling. A line for an unrelated test cannot
// replace one of the required jobs, even if the total and timings look right.
const COMMON_CHECKS: [&str; 29] = [
    "the map runs through the years and finds a landfill",
    "every twin plays, pauses and plays again",
    "a landfill picked in any twin is the one in all of them",
    "a twin opens on the first landfill when the one picked lacks what it needs",
    "a landfill that doesn't load says so, and the next one still works",
    "the storm twin runs a year for every change",
    "the space and gas twins answer their controls",
    "the first loads open up close, and the year at the bottom thins as others go on it",
    "the flare and the blower open up close, and twice the gas makes twice the heat",
    "the lidar twin measures what's in the box",
    "the trailer at the working face empties while you watch",
    "a slow scene keeps playing when the reader presses Play",
    "a scene that rests on a slow machine moves again up close",
    "the offer's console prices it",
    "every figure mounts and its controls work",
    "the calculator answers, refuses and names a bad field",
    "an offer survives in the address",
    "a shared quote keeps both strict cents on the live dial",
    "a chapter's address opens the page at the chapter",
    "search and the palette find the plan",
    "nothing overflows at any width",
    "it reads without scripts",
    "the server answers as it should",
    "the compactor rolls a new lane for every answer, and opens up",
    "it works without WebGL",
    "it keeps the still picture when WebGL is drawn in software",
    "labels stay clear of everything at 390 px",
    "labels stay clear of everything at 1000 px",
    "labels stay clear of everything at 1280 px",
];

fn browser(raw: &[u8], edition: &Edition) -> Check {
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
    if seen.len() != COMMON_CHECKS.len() + edition.extra_checks.len()
        || !COMMON_CHECKS
            .iter()
            .chain(edition.extra_checks)
            .all(|name| seen.contains(name))
    {
        return Err("missing map, pricing, text or browser coverage");
    }
    Ok(())
}

#[test]
fn each_edition_needs_its_own_browser_checks_in_any_order() {
    let mut lines: Vec<_> = COMMON_CHECKS
        .iter()
        .chain(EDITIONS[1].extra_checks)
        .map(|name| format!("ok   {name} (1.0 s)\n"))
        .collect();
    let end = "Everything works at http://127.0.0.1:8001\n";
    let old = lines[..COMMON_CHECKS.len()].concat() + end;
    lines.reverse();
    let current = lines.concat() + end;
    assert!(browser(old.as_bytes(), &EDITIONS[0]).is_ok());
    assert!(browser(current.as_bytes(), &EDITIONS[0]).is_err());
    for edition in &EDITIONS[1..] {
        assert!(browser(current.as_bytes(), edition).is_ok());
        assert!(browser(old.as_bytes(), edition).is_err());
        for line in &lines {
            let changed = current.replace(line, "ok   unrelated (1.0 s)\n");
            assert!(browser(changed.as_bytes(), edition).is_err());
        }
    }
}

fn sha(v: &Value) -> bool {
    v.as_str().is_some_and(|s| is_hex(s, 64))
}

fn inputs(v: &Value) -> Result<&'static Edition, &'static str> {
    if !tools::selected(&v["packages"]) {
        return Err("unrecognized website package manifest or lockfile");
    }
    let engines = &v["engines"];
    if !v["revision"].as_str().is_some_and(|s| is_hex(s, 40))
        || !v["decisionRevision"]
            .as_str()
            .is_some_and(|s| is_hex(s, 40))
        || !["kit", "inputs", "aerial"].iter().all(|k| sha(&v[*k]))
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
    {
        return Err("incomplete release selection or engine records");
    }
    EDITIONS
        .iter()
        .find(|edition| edition.matches(v))
        .ok_or("unrecognized public data, aerial selection or release inventory")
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
    edition: Option<&'static Edition>,
    selected: Value,
    machine: Value,
    level: Value,
}

impl Rebuild {
    fn proof(&self, report: &Value, edition: &Edition, illustrated: bool) -> Check {
        let (s, m) = (&self.selected, &self.machine);
        let built = &report["built"];
        if !tools::check(report, &s["packages"]) {
            return Err("incomplete or mismatched compiler settings or website packages");
        }
        if built["decision"] != s["engines"]["decision/engine.wasm"]
            || built["script"] != m["files"]["landfill.js"]
            || built["machine"] != m["files"]["landfill.wasm"]
            || !sha(&built["atlas"])
            || !sha(&built["survey"])
            || report["decisionRevision"] != s["decisionRevision"]
            || report["inputs"] != s["inputs"]
            || report["machinePin"] != m["pin"]
            || report["flightTable"] != m["flightTable"]
            || report["machineTools"] != m["tools"]
            || report["machineBuild"] != m["build"]
            || report["machineSourceReceipt"] != m["sourceReceipt"]
            || report.get("machineRevision") != m["source"].get("revision")
            || report.get("machineUncommitted") != m["source"].get("uncommitted")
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
            ("browser", edition.browser_files),
            ("places", edition.places),
        ] {
            if report[key]["count"] != n || !sha(&report[key]["sha256"]) {
                return Err("incomplete public site file inventory");
            }
        }
        if illustrated {
            let mut expected = self.level.clone();
            expected["images"] = edition.image_record();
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

    pub(in crate::e2e) fn output(&mut self, name: &str, raw: &[u8]) -> Check {
        if name == "inputs" {
            if self.edition.is_some() {
                return Err("repeated release selection");
            }
            let selection = from_strict_json(raw).map_err(|_| "invalid build response")?;
            self.edition = Some(inputs(&selection)?);
            self.selected = selection;
            return Ok(());
        }
        let edition = self.edition.ok_or("missing release selection")?;
        match name {
            "level-smoke" | "illustrated-smoke" => return browser(raw, edition),
            "level-build" => return build(raw, edition, false),
            "illustrated-build" => return build(raw, edition, true),
            _ => {}
        }
        let report: Value = from_strict_json(raw).map_err(|_| "invalid build response")?;
        match name {
            "recover" => {
                machine(&report, &self.selected)?;
                self.machine = report;
            }
            "level-proof" => {
                self.proof(&report, edition, false)?;
                self.level = report;
            }
            "pictures" if report == json!({"images":edition.image_record()}) => {}
            "illustrated-proof" => self.proof(&report, edition, true)?,
            "tests"
                if report["revision"] == self.selected["revision"]
                    && report["fail"] == 0
                    && report["skip"] == 1
                    && report["pass"]
                        .as_u64()
                        .is_some_and(|n| n >= edition.minimum_tests)
                    && sha(&report["log_sha256"]) => {}
            _ => return Err("wrong aerial selection, source or test coverage"),
        }
        Ok(())
    }
}
