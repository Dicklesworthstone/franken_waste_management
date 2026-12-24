//! BD-241. Only the private runner sees the two editions. Check the original captures
//! against each other without putting a release, reader id or private path in the inventory.
use crate::is_hex;
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{Determinism, Envelope, World};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-241/replay.py",
    "tests/e2e/bd-241/rehearse.py",
    "tests/e2e/bd-241/audit.py",
    "tests/e2e/bd-231/capacity_audit.py",
    "tests/e2e/bd-231/capacity_browser.py",
    "tests/e2e/bd-231/capacity_parity.py",
    "tests/e2e/bd-231/capacity_trucks.py",
    "tests/e2e/bd-231/intake_sources.py",
    "tests/e2e/bd-231/truck_ledger.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tools/decision_checks/atlas_reader.py",
    "tools/decision_checks/atlas_release.py",
    "tools/decision_checks/e124.py",
    "tools/week1_capture/payload.py",
    super::REFUSALS,
];

const VIEWS: [&str; 16] = [
    "airspace",
    "capacity",
    "dispatch",
    "facilities",
    "georgia",
    "hourly",
    "intake",
    "lidar",
    "massachusetts",
    "methane",
    "national",
    "plumes",
    "relief",
    "storm",
    "terrain",
    "weather",
];
const ORDER: [&str; 10] = [
    "rebuild",
    "CANDIDATE",
    "switch",
    "CURRENT",
    "reject-confirmation",
    "changed-link",
    "changed-input",
    "old-on-new",
    "new-on-old",
    "restore",
];

fn refusal(name: &str) -> Option<(u16, &'static str, &'static str)> {
    Some(match name {
        "reject-confirmation" => (
            530,
            "receipt differs from the tested release",
            "Check the promotion receipts and the previous default before confirming this installation.",
        ),
        "changed-link" => (
            531,
            "receipt does not describe this installation",
            "Find the unmodified CURRENT receipt for this checkout.",
        ),
        "changed-input" => (
            530,
            "unrecognized capture bytes for intake.json",
            "Restore the pinned artifact and check its SHA-256 before retrying.",
        ),
        "old-on-new" | "new-on-old" => (
            531,
            "reader did not verify this edition",
            "Withhold this view. Check the approved full reader commit, Python version, saved release digest and CURRENT receipt against the separate installation record. Keep both editions.",
        ),
        _ => return None,
    })
}

pub(super) fn steps() -> Vec<Value> {
    ORDER.into_iter().map(|name| {
        let browser = matches!(name, "CANDIDATE" | "CURRENT");
        let command = if browser {
            format!("uv run --offline --no-project --python 3.11 --with playwright==1.66.1 python -I -B tests/e2e/bd-241/audit.py {name}")
        } else {
            format!("python3 -I -B -S tests/e2e/bd-241/rehearse.py {name}")
        };
        let mut row = json!({
            "bead":"BD-241", "step":name, "verb":(!browser).then_some("atlas.rehearsal"),
            "command":command, "exit_code":0, "refusal_codes":[], "next_actions":[],
        });
        if let Some((code, _, remedy)) = refusal(name) {
            row["exit_code"] = json!(8);
            row["refusal_codes"] = json!([format!("FWASTE-REF-{code}")]);
            row["next_actions"] = json!([{"kind":"human", "argv":[], "why":remedy}]);
        }
        row
    }).collect()
}

type Check = Result<(), &'static str>;

#[derive(Default)]
pub(in crate::e2e) struct Recovery {
    cut: Option<String>,
    pins: Value,
    candidate: Option<Value>,
}

fn digest(value: &Value) -> bool {
    value.as_str().is_some_and(|s| is_hex(s, 64))
}

fn check_rebuild(pins: &Value) -> Check {
    let views = &pins["views"];
    let selection = pins["selections"]
        .as_array()
        .ok_or("missing tab selections")?;
    if pins["kind"] != "report"
        || pins.as_object().map(|o| o.len()) != Some(8)
        || views.as_object().map(|o| o.len()) != Some(VIEWS.len())
        || selection.len() != 3
        || !pins["OLD_READER"].as_str().is_some_and(|s| is_hex(s, 40))
        || !pins["NEW_READER"].as_str().is_some_and(|s| is_hex(s, 40))
        || pins["OLD_READER"] == pins["NEW_READER"]
    {
        return Err("expected two different reader revisions, three selections and 16 studies");
    }
    let mut seen = BTreeSet::new();
    for hash in ["BASE", "OLD_RELEASE", "NEW_RELEASE"]
        .iter()
        .map(|key| &pins[*key])
        .chain(selection)
        .chain(VIEWS.iter().map(|key| &views[*key]))
    {
        if !digest(hash) || !seen.insert(hash.as_str()) {
            return Err("missing or repeated study, release or selection digest");
        }
    }
    Ok(())
}

impl Recovery {
    pub(in crate::e2e) fn response(&mut self, name: &str, env: Envelope) -> Check {
        if env.world != World::Replay
            || env.determinism != Determinism::Bitwise
            || env.principal.is_some()
            || env.mandate.is_some()
            || env.plan_digest.is_some()
            || !env.receipts.is_empty()
            || self.cut.as_ref().is_some_and(|cut| *cut != env.as_of)
        {
            return Err("expected a private replay at one observation cut");
        }
        if let Some((_, cause, _)) = refusal(name) {
            let [r] = env.refusals.as_slice() else {
                return Err("expected one atlas refusal");
            };
            if env.result.is_some()
                || r.cause != cause
                || !r.evidence.is_empty()
                || r.retry != "after_correction"
            {
                return Err("wrong failure or a view returned after a failed check");
            }
            return Ok(());
        }
        let result = env.result.ok_or("missing atlas report")?;
        let p = &self.pins;
        match name {
            "rebuild" => {
                check_rebuild(&result)?;
                self.cut = Some(env.as_of);
                self.pins = result;
            }
            "switch" => {
                if result
                    != json!({"kind":"report", "release":p["NEW_RELEASE"], "confirmed":p["OLD_RELEASE"]})
                {
                    return Err("candidate selection changed the confirmed edition");
                }
            }
            "restore" => {
                let snapshot = |i: usize, side: &str| {
                    json!({
                        "edition":"SNAPSHOT", "release":p[format!("{side}_RELEASE")],
                        "reader":p[format!("{side}_READER")], "selection":p["selections"][i],
                    })
                };
                if result
                    != json!({
                        "kind":"report", "current":p["OLD_RELEASE"], "retained":p["NEW_RELEASE"],
                        "export_authorized":false, "views":p["views"],
                        "snapshots":[snapshot(1, "OLD"), snapshot(2, "NEW")],
                    })
                {
                    return Err(
                        "rollback did not preserve both reader, selection and study bindings",
                    );
                }
            }
            _ => return Err("unexpected atlas response"),
        }
        Ok(())
    }

    pub(in crate::e2e) fn audit(&mut self, name: &str, bytes: &[u8]) -> Check {
        let mut report: Value = from_strict_json(bytes).map_err(|_| "invalid capacity report")?;
        if !report.is_object()
            || report["edition"] != name
            || report["release"] != self.pins["NEW_RELEASE"]
        {
            return Err("capacity report names a different edition or release");
        }
        if name == "CURRENT" {
            report["edition"] = json!("CANDIDATE");
            if self.candidate.as_ref() != Some(&report) {
                return Err("the selected capacity results differ from the tested candidate");
            }
        } else if name == "CANDIDATE" {
            check_capacity(&report, &self.pins["views"])?;
            self.candidate = Some(report);
        } else {
            return Err("unexpected capacity report");
        }
        Ok(())
    }
}

fn check_capacity(report: &Value, views: &Value) -> Check {
    let (source, browser) = (&report["source"], &report["browser"]);
    let pins = json!({"capacity":views["capacity"], "intake":views["intake"]});
    if report.as_object().map(|o| o.len()) != Some(6)
        || [report, source, browser]
            .iter()
            .any(|r| r["decision_grade"] != false || r["export_authorized"] != false)
        || source["study_pins"] != pins
        || browser["study_pins"] != pins
        || source["embedded_studies_checked"] != true
        || browser["full"] != true
        || browser["page_errors"] != 0
        || browser["external_requests"] != 0
    {
        return Err("incomplete, mismatched or nonprivate capacity report");
    }
    let (review, runs, trips) = (&browser["capacity"], &browser["intake"], &source["trucks"]);
    let desk = &runs["trucks"];
    // All 1-, 2- and 3-item lists from 52 candidates. Three modes per setting.
    // Chrome checks 50 km, the source covers all four radii.
    let schedules = 1746 * 3;
    let plans = 3 * (916 + 830 * 3);
    let timing = 5 * 26 * 3;
    if review["reporters"] != 98 + 93
        || review["lists"] != json!({"1":52,"2":52*51/2,"3":52*51*50/6})
        || [&source["counts"], runs]
            .iter()
            .any(|row| row["settings"] != 192 || row["mode_cases"] != 192 * schedules)
        || source["counts"]["plans"] != 4 * plans
        || runs["counts"]["plans"] != plans
        || desk["national_schedules"] != schedules
        || desk["timing_cases"] != timing
        || trips["national"]["schedules"] != schedules
        || trips["national"]["days"] != 30 * schedules
        || trips["closures"]["schedules"] != 2 * timing
        || trips["closures"]["days"] != 60 * timing
    {
        return Err("incomplete capacity, routing or truck coverage");
    }
    for (left, right, key) in [
        (source, runs, "sweep_sha256"),
        (trips, desk, "fleet_rows_sha256"),
        (trips, desk, "timing_sha256"),
    ] {
        if !digest(&left[key]) || left[key] != right[key] {
            return Err("the source and browser calculations disagree");
        }
    }
    Ok(())
}
