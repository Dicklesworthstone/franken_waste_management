//! Check the real process output and log the same argument vector, bytes and remedies.

#![cfg(test)]

use fwaste_verify::e2e::check_steps;
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::Envelope;
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::process::Output;
use std::time::Instant;

pub fn checked(
    gate: &str,
    bead: &str,
    step: &str,
    args: &[&str],
    run_id: &str,
    started: Instant,
    out: &Output,
) -> (i32, Envelope, Value, String) {
    let result = checked_quiet(gate, bead, step, args, run_id, started, out);
    // Keep libtest's prefix off the first JSON line.
    println!("\n{}", result.3);
    result
}

/// Let tests that also check the private captures emit the log once,
/// after the last response has been verified.
pub fn checked_quiet(
    gate: &str,
    bead: &str,
    step: &str,
    args: &[&str],
    run_id: &str,
    started: Instant,
    out: &Output,
) -> (i32, Envelope, Value, String) {
    let exit = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.lines().count(),
        1,
        "{step}: stdout not one line: {text}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: invalid FMT-ENV-1 ({e:?}): {text}"));
    assert_eq!(exit, i32::from(env.exit.code()), "{step}: exit mismatch");
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &value),
        Vec::<String>::new(),
        "{step}: schema validation failed: {value}"
    );
    assert_eq!(
        claimcheck::check_envelope(out.stdout.trim_ascii_end()).unwrap(),
        Vec::new(),
        "{step}: GATE-CLAIM-01 claimcheck failed: {value}"
    );
    // Quote the actual argv, including file names with spaces, so the log
    // describes the same command a fresh CLI process was given.
    let arguments = args
        .iter()
        .map(|arg| {
            if !arg.is_empty()
                && arg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
            {
                (*arg).to_string()
            } else {
                format!("'{}'", arg.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>();
    let line = json!({
        "log": "ADR-VER-04",
        "gate": gate,
        "bead": bead,
        "run_id": run_id,
        "step": step,
        "command": format!("fwaste {}", arguments.join(" ")),
        "exit_code": exit,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
        "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
        "next_actions": env.next_actions,
    })
    .to_string();
    assert_eq!(check_steps(&line, run_id).unwrap(), 1, "{step}");
    (exit, env, value, line)
}
