//! BD-140a. The original, reordered and recovered reports must reduce to
//! the same verified state facts. No facility rows are needed in a record.
use super::Answer;
use fwaste_core::{RefCode, Refusal, time::TxTime};
use fwaste_wire::{canonical::from_strict_json, envelope::NextAction};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

/// An observation is exactly one UTC second followed by LF.
pub const OBSERVATION: &str = "retained/mi.rswl/known-from.txt";
pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-140a/run.sh",
    "tests/e2e/bd-140a/installed.py",
    "tests/e2e/bd-140a/check.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tools/decision_checks/mi_capacity.py",
    "tools/decision_checks/mirror_wire.py",
    "registries/refusals.toml",
    "bin/fwaste-mirror",
    "retained/mi.rswl/rights.json",
    OBSERVATION,
    "retained/mi.rswl/table4.csv",
];
pub(in crate::e2e) const CLOCK: &str = "<known-from>";
const EARLY: &str = "2026-03-10T23:59:59Z";
const VERB: &str = "mirror.twin-parse-mi";
const COMMAND: &str = "python3 -I -B tests/e2e/bd-140a/installed.py";
// Independently recomputed FY2025 Table 4 projection including LF. The
// complete mirror reply is checked locally before either file hash is omitted.
const SUMMARY: &str = "sha256:1e67013f1319579805948aa2e984be8d716efd94e7278f47a6c0fa9013e7dede";

/// Bind a run to the independently selected observation, both before
/// signing and when reopening a signed record without the private inputs.
pub fn observation_pin(stream: &str, at: &str) -> Result<String, String> {
    let clock = observation(stream)?;
    if TxTime::parse(at).is_err() || clock.as_str() > at {
        return Err("Michigan observation follows signing".into());
    }
    Ok(crate::digest("gate_input", format!("{clock}\n").as_bytes()))
}

pub(in crate::e2e) fn observation(stream: &str) -> Result<String, String> {
    let row: Value = from_strict_json(
        stream
            .lines()
            .next()
            .ok_or("missing state observation")?
            .as_bytes(),
    )
    .map_err(|_| "invalid state observation")?;
    let when = row["command"]
        .as_str()
        .and_then(|s| s.strip_prefix(&format!("{COMMAND} table --known-from ")))
        .filter(|s| TxTime::parse(s).is_ok() && *s > EARLY)
        .ok_or("expected Michigan observation at or after publication")?;
    Ok(when.to_owned())
}

fn controls() -> [(&'static str, Option<Refusal>); 6] {
    [
        ("table", None),
        ("reordered", None),
        ("backdated", Some(Refusal::new(RefCode::Ref208, "mi.rswl cannot be known before its 2026-03-11 release"))),
        ("changed", Some(Refusal::new(RefCode::Ref257, "Michigan Table 4 differs from the reviewed facility rows"))),
        ("stale", Some(Refusal::new(RefCode::Ref231,
            "source mi.rswl last valid 2026-03-11 is 2 days old as of 2026-03-13 (staleness clock 1 days; ADR-TWIN-12)")
            .with_arg("<src>", "mi.rswl")
            .with_evidence("last_valid=2026-03-11, as_of=2026-03-13, age_days=2, max_age_days=1"))),
        ("recover", None),
    ]
}

fn next(refusal: &Refusal) -> NextAction {
    if refusal.code == RefCode::Ref257 {
        NextAction::human(
            "Check the dated state release, headers, units, facility keys and printed totals. Restore the original rows before retrying the same comparison.",
        )
    } else {
        refusal.next()
    }
}

pub(in crate::e2e) fn steps(clock: &str) -> Vec<Value> {
    controls()
        .into_iter()
        .map(|(name, refusal)| {
            let mut step = json!({"bead":"BD-140a", "step":name, "verb":null,
            "command":format!("{COMMAND} {name} --known-from {clock}"),
            "exit_code":0, "refusal_codes":[], "next_actions":[]});
            if let Some(r) = refusal {
                step["verb"] = json!(VERB);
                step["exit_code"] = json!(r.exit().code());
                step["refusal_codes"] = json!([r.code.code()]);
                step["next_actions"] = json!([next(&r)]);
            }
            step
        })
        .collect()
}

pub(in crate::e2e) fn inventory(stream: &str) -> Result<Vec<Answer>, String> {
    let clock = observation(stream)?;
    steps(&clock)
        .into_iter()
        .zip(controls())
        .map(|(step, (name, refusal))| {
            let digest = if let Some(r) = refusal {
                let stamp = if name == "backdated" { EARLY } else { &clock };
                let mut env = r.envelope(VERB, stamp);
                env.refusals[0].next = next(&r);
                env.next_actions = vec![next(&r)];
                let mut bytes = env
                    .to_canonical_bytes()
                    .map_err(|_| "invalid Michigan refusal")?;
                bytes.push(b'\n');
                format!("sha256:{:x}", Sha256::digest(bytes))
            } else {
                SUMMARY.to_owned()
            };
            Ok(Answer { step, digest })
        })
        .collect()
}
