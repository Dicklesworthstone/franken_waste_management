//! The ADR-VER-04 log schema (BD-023; GATE-VERIFY-03): what an end-to-end step line must hold. One definition,
//! used by `fwaste-gaterun e2e` (BD-028), by the step runner `tests/e2e/harness.py`'s tests and by any reader of
//! a stored log.
//!
//! A step is one JSON line: run id, step, command, exit code, envelope digest, duration, refusal codes and next
//! actions (plan §50.2). [`check_steps`] checks a log; [`next_action_ok`] one logged next action.

use serde_json::Value;

pub(crate) mod inspect;
mod registered;
pub mod scenarios;
pub use inspect::replay_files;
pub use registered::{ExpectedStep, check_registered, expectations};

/// One logged next action: the command line as one non-empty string, or the envelope's own form, an object with
/// `kind` `cmd` and a non-empty `argv` of strings, or `kind` `human` with an `argv` of strings (empty in practice),
/// and optionally `why` as a string. Both forms are in use: steps that relay an `FMT-ENV-1` envelope log its next
/// actions as the envelope states them.
pub fn next_action_ok(v: &Value) -> bool {
    match v {
        Value::String(s) => !s.is_empty(),
        Value::Object(o) => {
            let argv = o.get("argv").and_then(Value::as_array);
            let known = o
                .keys()
                .all(|k| ["argv", "kind", "why"].contains(&k.as_str()));
            let why = o.get("why").is_none_or(Value::is_string);
            let strings = argv.is_some_and(|a| a.iter().all(Value::is_string));
            known
                && why
                && strings
                && match o.get("kind").and_then(Value::as_str) {
                    Some("cmd") => argv.is_some_and(|a| !a.is_empty()),
                    Some("human") => true,
                    _ => false,
                }
        }
        _ => false,
    }
}

/// ADR-VER-04's check on an `e2e` log: the number of step lines logged under `run_id`.
///
/// A step line is a JSON object, alone on its line or embedded in it, with a `run_id` or a `step`. Every one must
/// carry this run's id (a step under another id is a stale or borrowed log) and be well formed: a non-empty `step`
/// and `command`, an integer `exit_code`, an `envelope_digest` of the form `sha256:<64 hex>`, a non-negative
/// integer `duration_ms`, `refusal_codes` as an array of strings, and `next_actions` as an array of next actions
/// ([`next_action_ok`]). At least one step must be logged. A step's own exit code may be non-zero: a step that
/// expects a refusal exits 4.
pub fn check_steps(log: &str, run_id: &str) -> Result<usize, String> {
    let mut n = 0;
    for (i, line) in log.lines().enumerate() {
        let (Some(a), Some(b)) = (line.find('{'), line.rfind('}')) else {
            continue;
        };
        if b < a {
            continue;
        }
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&line[a..=b]) else {
            continue;
        };
        if !o.contains_key("run_id") && !o.contains_key("step") {
            continue;
        }
        let at = i + 1;
        if o.get("run_id").and_then(Value::as_str) != Some(run_id) {
            // A malformed private log can put arbitrary text in either
            // identifier. Use its position in the signed failure detail.
            return Err(format!(
                "log line {at} is not this run's step (wrong run id)"
            ));
        }
        let text = |k: &str| {
            o.get(k)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
        };
        let strings = |k: &str| {
            o.get(k)
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().all(Value::is_string))
        };
        let digest_ok = o
            .get("envelope_digest")
            .and_then(Value::as_str)
            .and_then(|d| d.strip_prefix("sha256:"))
            .is_some_and(|h| {
                h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            });
        let bad: Vec<&str> = [
            ("step", text("step")),
            ("command", text("command")),
            ("exit_code", o.get("exit_code").is_some_and(|v| v.is_i64())),
            ("envelope_digest", digest_ok),
            (
                "duration_ms",
                o.get("duration_ms").is_some_and(Value::is_u64),
            ),
            ("refusal_codes", strings("refusal_codes")),
            (
                "next_actions",
                o.get("next_actions")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().all(next_action_ok)),
            ),
        ]
        .into_iter()
        .filter(|(_, ok)| !ok)
        .map(|(k, _)| k)
        .collect();
        if !bad.is_empty() {
            return Err(format!(
                "log line {at} lacks a well-formed {}",
                bad.join(", ")
            ));
        }
        n += 1;
    }
    if n == 0 {
        return Err("no ADR-VER-04 step was logged for this run".into());
    }
    Ok(n)
}

/// In a private capture each line includes the separating LF. A live
/// harness may mix diagnostics and JSON, but the exact transcript must
/// contain that final byte too. Never add it back on the reader's behalf.
fn complete_steps(stream: &str, run: &str) -> Result<usize, String> {
    let count = check_steps(stream, run)?;
    if !stream.ends_with('\n') {
        return Err(format!("step {count} is missing the final line feed"));
    }
    Ok(count)
}
