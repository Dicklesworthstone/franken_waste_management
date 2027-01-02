//! BD-039. The offline reader has no Python interpreter or pilot directory.
//! answers.py computes each expected response from the pinned synthetic inputs
//! with exact fractions. Include its commitments so a changed result cannot be
//! made valid by changing the digest in the step log. The installed test
//! separately recalculates the complete file before comparing any CLI output.
use serde_json::{Value, json};

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-039/network.json",
    "tests/e2e/bd-039/survey.json",
    "tests/e2e/bd-039/answers.py",
    "tests/e2e/bd-039/answers.sha256",
    "tests/e2e/bd-039/recount.py",
    "tests/e2e/bd-039/pilot.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tests/e2e/bd-027/cargo_wait.sh",
    "crates/fwaste-core/src/geo.rs",
    "crates/fwaste-core/src/airspace.rs",
    "crates/fwaste-cli/src/geo_cmd.rs",
    "crates/fwaste-cli/src/airspace_cmd.rs",
    "crates/fwaste-cli/tests/installed_diagnostics.rs",
    "crates/fwaste-cli/tests/support/capture.rs",
    "registries/verbs.toml",
    "registries/refusals.toml",
];

const PINS: &str = include_str!("../../../../../tests/e2e/bd-039/answers.sha256");
const CUT: &str = "2026-07-01T00:00:00Z";
const ROADS: &str = "2026-06-30T23:59:59Z";
const EARLY: &str = "2026-06-29T23:59:59Z";
const NODES: [&str; 2] = ["north-landfill", "south-landfill"];
const PRICE: &str = "market paths --origin cell-17";
const SHOW: &str = "geo snapshot show roads-2026-06";
const LIST: &str = "geo snapshot list";
const DRIVE: &str = "geo time --from cell-17 --to";
const CATCH: &str = "market catchment show";

pub(in crate::e2e) struct Answer {
    pub(in crate::e2e) step: Value,
    pub(in crate::e2e) digest: String,
}

fn cmd(argv: &str, why: &str) -> Value {
    let words: Vec<&str> = argv.split_ascii_whitespace().collect();
    json!({"kind":"cmd", "argv":words, "why":why})
}

fn human(why: &str) -> Value {
    json!({"kind":"human", "argv":[], "why":why})
}

fn call(name: &str, kind: &str, pin: &str, file: &str) -> Result<Value, String> {
    let cut = match kind {
        "before-roads" => EARLY,
        "before-pricing" | "before-pricing-preview" | "roads-without-prices" => ROADS,
        _ => CUT,
    };
    let end = format!("--network {file} --pin {pin} --as-of {cut}");
    let air = format!("--survey {file} --pin {pin} --as-of {cut}");
    let plan = if kind.ends_with("-preview") {
        " --plan"
    } else {
        ""
    };
    let verb;
    let mut refusal = None;
    let prices = || {
        vec![cmd(
            &format!("fwaste {PRICE} {end}"),
            "the recorded paths from here, and what each costs",
        )]
    };
    let (command, actions) = match kind {
        "before-roads" | "list" | "roads-without-prices" => {
            verb = "geo.snapshot.list";
            let next = if kind == "before-roads" {
                refusal = Some((5, 253));
                human(
                    "Obtain a reviewed travel snapshot available by the requested cut and its original pin.",
                )
            } else {
                cmd(
                    &format!("fwaste {SHOW} {end}"),
                    "its places and every leg between them",
                )
            };
            (format!("{LIST} {end}"), vec![next])
        }
        "show" => {
            verb = "geo.snapshot.show";
            (format!("{SHOW} {end}"), prices())
        }
        "before-pricing" | "before-pricing-preview" => {
            verb = "market.paths";
            refusal = Some((5, 253));
            (
                format!("{PRICE} {end}{plan}"),
                vec![cmd(
                    &format!("fwaste {LIST} {end}"),
                    "Inspect the road snapshots available at this cut before obtaining a matching path set.",
                )],
            )
        }
        "older-paths" => {
            verb = "market.paths";
            refusal = Some((4, 231));
            (
                format!("{PRICE} {end}"),
                vec![cmd(
                    &format!("fwaste {SHOW} {end}"),
                    "Inspect the snapshot on which the paths must be recomputed.",
                )],
            )
        }
        "pricing-preview" => {
            verb = "market.paths";
            let read = format!(
                "fwaste market paths --network {file} --origin cell-17 --pin {pin} --as-of {cut}"
            );
            (
                format!("{PRICE} {end}{plan}"),
                vec![cmd(
                    &read,
                    "Recheck this pinned network and read the result at the same cut.",
                )],
            )
        }
        "paths" | "read-as-planned" | "closed-direct" | "separate-services" | "return-only" => {
            verb = "market.paths";
            let args = if kind == "read-as-planned" {
                format!("market paths --network {file} --origin cell-17 --pin {pin} --as-of {cut}")
            } else {
                format!("{PRICE} {end}")
            };
            let next = NODES.map(|node| {
                cmd(
                    &format!("fwaste {DRIVE} {node} {end}"),
                    "how long the loaded drive takes",
                )
            });
            (args, next.to_vec())
        }
        "time-north-landfill" | "time-south-landfill" | "loaded-drive" => {
            verb = "geo.time";
            let to = NODES[usize::from(kind == "time-south-landfill")];
            let next = NODES.map(|node| {
                cmd(
                    &format!("fwaste {CATCH} {node} --paths {end}"),
                    "which origins this landfill holds, and why",
                )
            });
            (format!("{DRIVE} {to} {end}"), next.to_vec())
        }
        "bad-distance" | "bad-distance-preview" => {
            verb = "geo.time";
            refusal = Some((4, 254));
            (
                format!("{DRIVE} north-landfill{plan} {end}"),
                vec![human(
                    "Correct the recorded travel inputs, recompute the paths on that snapshot and verify a new export pin.",
                )],
            )
        }
        "catchment-north-landfill"
        | "catchment-south-landfill"
        | "closed-north"
        | "closed-south" => {
            verb = "market.catchment.show";
            let node = NODES[usize::from(kind.contains("south"))];
            (format!("{CATCH} {node} --paths {end}"), prices())
        }
        "mixed" | "mixed-preview" => {
            verb = "market.catchment.show";
            refusal = Some((3, 210));
            (
                format!("{CATCH} north-landfill --paths{plan} {end}"),
                vec![human(
                    "Inspect market paths for this origin. Compare only paths for the same service in a newly pinned export.",
                )],
            )
        }
        "two-datums" => {
            verb = "airspace.auf";
            refusal = Some((3, 114));
            let read = format!(
                "fwaste airspace auf --def gross --pin {pin} --survey {file} --as-of {cut} --plan"
            );
            (
                format!("airspace auf --def gross {air}"),
                vec![cmd(
                    &read,
                    "Inspect the same survey and its visible load links. A blocked plan keeps the original refusal and identifies the evidence to correct.",
                )],
            )
        }
        "gross" | "waste_only" | "net_apparent" => {
            verb = "airspace.auf";
            (
                format!("airspace auf --def {kind} {air}"),
                vec![cmd(
                    &format!("fwaste airspace status --def {kind} --zones {air}"),
                    "the room left, zone by zone, and the tons it takes",
                )],
            )
        }
        "status" => {
            verb = "airspace.status";
            let next = [
                ("gross", "waste mass / (waste volume + cover volume)"),
                ("net_apparent", "mass / surveyed change in volume"),
                ("waste_only", "waste mass / waste volume"),
            ]
            .map(|(def, why)| cmd(&format!("fwaste airspace auf --def {def} {air}"), why));
            (
                format!("airspace status --zones --def net_apparent {air}"),
                next.to_vec(),
            )
        }
        _ => return Err(format!("unknown BD-039 operation {kind}")),
    };
    let (exit, codes) = match refusal {
        Some((exit, code)) => (exit, vec![format!("FWASTE-REF-{code}")]),
        None => (0, vec![]),
    };
    Ok(
        json!({"bead":"BD-039","step":name,"verb":verb,"exit_code":exit,
        "command":format!("fwaste {command}"),"refusal_codes":codes,"next_actions":actions}),
    )
}

fn operation(name: &str) -> &str {
    for prefix in ["network-", "survey-", "alternative-", "worked-again-"] {
        if let Some(kind) = name.strip_prefix(prefix) {
            return kind;
        }
    }
    if let Some(case) = name.strip_prefix("random-")
        && let Some((_, kind)) = case.split_once('-')
    {
        return kind;
    }
    name
}

/// Keep the reviewed file's order. No result or command supplied by an
/// applicant can change which operation, file or repair the reader expects.
pub(in crate::e2e) fn inventory() -> Result<Vec<Answer>, String> {
    let mut input = None;
    let mut rows = Vec::new();
    for line in PINS.lines() {
        let (name, hex) = line.split_once(' ').ok_or("missing BD-039 commitment")?;
        let digest = format!("sha256:{hex}");
        if !crate::is_digest(&digest) {
            return Err(format!("invalid BD-039 commitment for {name}"));
        }
        if name == "input" {
            input = Some(digest);
            continue;
        }
        let pin = input.as_deref().ok_or("missing BD-039 input")?;
        let file = if name.starts_with("survey-") {
            "tests/e2e/bd-039/survey.json"
        } else if name.starts_with("network-") || rows.len() < 6 {
            "tests/e2e/bd-039/network.json"
        } else {
            "case.json"
        };
        let step = call(name, operation(name), pin, file)?;
        rows.push(Answer { step, digest });
    }
    // Six date and remedy commands, two worked files, two refusals,
    // seven rebound paths, 17 constraint checks and 20 survey/network pairs.
    if rows.len() != 6 + 11 + 2 + 7 + 17 + 20 * 11 {
        return Err("incomplete BD-039 diagnostic inventory".into());
    }
    Ok(rows)
}
