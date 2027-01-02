//! Binding a run to the runner's independently selected step inventory. Checking the line schema
//! alone cannot tell whether a script lost its last step or substituted a different successful command.

use super::complete_steps;
use super::scenarios::{
    atlas::Recovery, bootstrap, calibration, capacity, diagnostics, f3, forecast, install, mirror,
    outage, paid_stop::PaidStop, quotes::QuotePairs, regional, site, source, texas, trace, twin,
};
use fwaste_core::registry;
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{ExitCode, NextAction};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// All invariant step fields, plus the verb of a single FMT-ENV-1 response. A null verb is for
/// successful tools with plain stdout. The script cannot select the output type at run time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedStep {
    name: String,
    fields: Value,
    verb: Option<String>,
    /// Explicitly expect a malformed request with a remedy, no refusal and no effects.
    usage_error: bool,
}

/// Parse the ordered steps supplied by the runner, before starting the approved program.
pub fn expectations(value: &Value) -> Result<Vec<ExpectedStep>, String> {
    let rows = value
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("expected a nonempty array")?;
    let mut names = BTreeSet::new();
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let step =
                ExpectedStep::parse(row).map_err(|why| format!("step {}: {why}", index + 1))?;
            if !names.insert(step.name.clone()) {
                return Err(format!("step {} repeats a name", index + 1));
            }
            Ok(step)
        })
        .collect()
}

impl ExpectedStep {
    /// Identify the expected operation without quoting the submitted log,
    /// a private step name, the command line or the recipient's files.
    fn position(&self, index: usize) -> String {
        let bead = self.fields["bead"].as_str().expect("validated bead");
        let code = self.fields["exit_code"].as_u64().expect("validated exit");
        let mut label = format!("step {} ({bead}, exit {code}", index + 1);
        if let Some(cause) = self.fields["refusal_codes"][0].as_str() {
            label.push_str(", ");
            label.push_str(cause);
        }
        label.push(')');
        label
    }

    /// Show exactly the expectations that will be compared with the log and capture.
    /// A plain tool's explicit null verb is part of its registration too.
    pub fn to_json(&self) -> Value {
        let mut row = self.fields.clone();
        row["verb"] = serde_json::json!(self.verb);
        if self.usage_error {
            row["usage_error"] = Value::Bool(true);
        }
        row
    }

    /// A task-specific invocation may include prerequisite steps, but a list
    /// consisting entirely of another task's steps cannot test the named task.
    pub fn check_task(command: &str, steps: &[Self]) -> Result<(), String> {
        if let Some(id) = command.strip_prefix("e2e:bd-")
            && let Some(suffix) = id.split('-').next().filter(|s| task_number(s))
        {
            let bead = format!("BD-{suffix}");
            if !steps.iter().any(|step| step.fields["bead"] == bead) {
                return Err(format!("{command} has no registered step for {bead}"));
            }
        }
        Ok(())
    }

    fn parse(row: &Value) -> Result<Self, String> {
        let mut fields = row.as_object().ok_or("step must be an object")?.clone();
        let usage_error = match fields.remove("usage_error") {
            None => false,
            Some(Value::Bool(true)) => true,
            _ => return Err("omit usage_error or explicitly set it to true".into()),
        };
        let verb = match fields.remove("verb") {
            Some(Value::Null) => None,
            Some(Value::String(s)) if !s.trim().is_empty() && !s.chars().any(char::is_control) => {
                Some(s)
            }
            _ => return Err("provide a verb or explicit null for plain output".into()),
        };
        let keys: BTreeSet<_> = fields.keys().map(String::as_str).collect();
        if keys
            != BTreeSet::from([
                "bead",
                "step",
                "command",
                "exit_code",
                "refusal_codes",
                "next_actions",
            ])
        {
            return Err("missing or unexpected registration fields".into());
        }
        let text = |key: &str| {
            fields
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
                .ok_or_else(|| format!("provide a nonblank {key}"))
        };
        let name = text("step")?.to_owned();
        let bead = text("bead")?.strip_prefix("BD-").unwrap_or("");
        if !task_number(bead) {
            return Err("provide a BD task id".into());
        }
        text("command")?;
        let code = fields
            .get("exit_code")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .and_then(ExitCode::from_code)
            .ok_or("provide a project exit code")?;
        let codes = fields
            .get("refusal_codes")
            .and_then(Value::as_array)
            .ok_or("missing refusal_codes")?;
        let next: Vec<NextAction> = serde_json::from_value(
            fields
                .get("next_actions")
                .ok_or("missing next_actions")?
                .clone(),
        )
        .map_err(|_| "provide typed next actions")?;
        if next.iter().any(|a| {
            a.check().is_err()
                || a.argv
                    .iter()
                    .any(|arg| arg.is_empty() || arg.contains('\0'))
        }) {
            return Err("resolve every recovery action before registration".into());
        }
        if usage_error {
            if verb.is_none() || code != ExitCode::Usage || !codes.is_empty() || next.is_empty() {
                return Err(
                    "usage_error needs a verb, exit 2, no refusal codes and a remedy".into(),
                );
            }
        } else if verb.is_none() && (code != ExitCode::Ok || !next.is_empty())
            || (code == ExitCode::Ok) != codes.is_empty()
            || !codes.is_empty() && next.is_empty()
        {
            return Err(
                "require success without refusals or an expected typed refusal and action".into(),
            );
        }
        for refusal in codes {
            let digits = refusal
                .as_str()
                .and_then(|s| s.strip_prefix("FWASTE-REF-"))
                .unwrap_or("");
            if digits.len() != 3
                || !digits.bytes().all(|b| b.is_ascii_digit())
                || digits
                    .parse()
                    .ok()
                    .and_then(registry::lookup)
                    .is_none_or(|r| r.exit != code.code())
            {
                return Err("unknown refusal or wrong exit".into());
            }
        }
        Ok(ExpectedStep {
            name,
            fields: Value::Object(fields),
            verb,
            usage_error,
        })
    }
}

pub(super) fn task_number(s: &str) -> bool {
    s.len() >= 3
        && s.as_bytes()[..3].iter().all(u8::is_ascii_digit)
        && s.as_bytes()[3..].iter().all(u8::is_ascii_lowercase)
}

/// Resolve only reviewed clock parameters. All appearances must agree
/// with the same UTC second, including each recovery.
pub(super) fn bind_clock<'a>(
    steps: &'a [ExpectedStep],
    stream: &str,
) -> Result<Cow<'a, [ExpectedStep]>, String> {
    if steps.first().is_some_and(|s| s.fields["bead"] == "BD-140a") {
        if steps != expectations(&Value::Array(capacity::steps(capacity::CLOCK)))? {
            return Err("unreviewed Michigan controls".into());
        }
        let clock = capacity::observation(stream)?;
        let bound = expectations(&Value::Array(capacity::steps(&clock)))?;
        return Ok(Cow::Owned(bound));
    }
    if !steps
        .first()
        .is_some_and(|s| s.fields["bead"] == "BD-203" && s.name == "bare-triage")
    {
        return Ok(Cow::Borrowed(steps));
    }
    let prefix = expectations(&install::orientation(install::CLOCK))?;
    let rest = steps
        .strip_prefix(prefix.as_slice())
        .ok_or("unreviewed bare triage commands")?;
    let row: Value = from_strict_json(stream.lines().next().ok_or("no triage")?.as_bytes())
        .map_err(|_| "malformed first installation step")?;
    let cut = row["next_actions"][0]["argv"][2]
        .as_str()
        .ok_or("missing triage time")?;
    fwaste_wire::envelope::check_as_of(cut).map_err(|_| "invalid triage time")?;
    if row["duration_ms"].as_u64().is_none_or(|ms| ms > 1000) {
        return Err("bare triage exceeded the one-second budget".into());
    }
    let mut bound = expectations(&install::orientation(cut))?;
    bound.extend_from_slice(rest);
    Ok(Cow::Owned(bound))
}

/// Check the complete registered stream before a PASS. Each private capture is the exact line the
/// harness wrote, a line feed, and the child's original stdout. Diagnostics never echo those bytes.
pub fn check_registered(
    stream: &str,
    run: &str,
    gate: &str,
    steps: &[ExpectedStep],
    mut read_capture: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<usize, String> {
    let steps = bind_clock(steps, stream)?;
    let lines = checked_lines(stream, run, gate, &steps, &[])?;
    let mut outputs = Outputs::default();
    for (i, (expected, (line, digest))) in steps.iter().zip(lines).enumerate() {
        let at = |why: &str| format!("{}: {why}", expected.position(i));
        let captured = read_capture(&expected.name).map_err(|why| at(&why))?;
        let output = captured
            .strip_prefix(line.as_bytes())
            .and_then(|s| s.strip_prefix(b"\n"))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| at("step log differs from its capture or has no payload"))?;
        if digest != format!("sha256:{:x}", Sha256::digest(output)) {
            return Err(format!(
                "step {} envelope_digest does not match stdout",
                i + 1
            ));
        }
        expected
            .check_output(output, &mut outputs)
            .map_err(|why| format!("step {}: {why}", i + 1))?;
    }
    Ok(steps.len())
}

/// The runner checks each original output before signing. A reader of its
/// signed log can repeat the inventory check without the private captures.
pub(super) fn checked_lines<'a>(
    stream: &'a str,
    run: &str,
    gate: &str,
    steps: &[ExpectedStep],
    public_inventory: &[ExpectedStep],
) -> Result<Vec<(&'a str, Value)>, String> {
    if run.trim().is_empty() || gate.trim().is_empty() || steps.is_empty() {
        return Err("missing run, gate or registered steps".into());
    }
    let count = complete_steps(stream, run)?;
    if count != steps.len() {
        // A deletion in the middle changes the count too. Locate the
        // first displaced row before any private capture is opened.
        let mut actual = stream.split_terminator('\n');
        let first = steps.iter().enumerate().find(|(_, expected)| {
            let row = actual
                .next()
                .and_then(|line| from_strict_json::<Value>(line.as_bytes()).ok());
            row.as_ref().and_then(|v| v["step"].as_str()) != Some(expected.name.as_str())
        });
        let reason = first.map_or_else(
            || format!("unexpected output at step {}", steps.len() + 1),
            |(i, expected)| {
                let mut why = format!("missing or out of order at {}", expected.position(i));
                // Only the compiled inventory can supply a public remedy. A
                // runner registration and all submitted rows can be private.
                if let Some(public) = public_inventory.get(i) {
                    why.push_str(" — expected ");
                    why.push_str(&public.name);
                }
                why
            },
        );
        return Err(format!(
            "expected {} registered steps, got {count}: {reason}",
            steps.len()
        ));
    }
    // The complete synthetic handoff is deterministic, including each
    // mirror prefix and the two original files read on the second worker.
    let handoff = if steps.iter().any(|step| step.fields["bead"] == "BD-037") {
        source::inventory()?
    } else {
        Vec::new()
    };
    let committed = if steps.iter().any(|step| step.fields["bead"] == "BD-039") {
        Some(("BD-039 pilot", diagnostics::inventory()?))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-140a") {
        Some(("BD-140a state table", capacity::inventory(stream)?))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-227") {
        Some(("BD-227 F3", f3::inventory()?))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-228") {
        Some(("BD-228 regional review", regional::inventory()))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-229") {
        Some(("BD-229 market draw", f3::pair_inventory()))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-230") {
        Some(("BD-230 bootstrap", bootstrap::inventory()?))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-231") {
        Some(("BD-231 comparison", texas::inventory(false)))
    } else if steps.iter().any(|step| step.fields["bead"] == "BD-232") {
        Some(("BD-232 cover", texas::inventory(true)))
    } else {
        None
    };
    if let Some((label, answers)) = &committed
        && answers.len() != count
    {
        return Err(format!("expected all {label} responses"));
    }
    let drill = steps.iter().any(|step| step.fields["bead"] == "BD-200");
    let mut replies = outage::REPLIES.lines();
    if drill
        && (count != replies.clone().count()
            || steps != expectations(&Value::Array(outage::steps()))?)
    {
        return Err("expected the complete two-release BD-200 drill".into());
    }
    let mut actual = stream.split_terminator('\n');
    let mut lines = Vec::with_capacity(count);
    for (i, expected) in steps.iter().enumerate() {
        let line = actual.next().ok_or("missing registered step")?;
        let mut row: Value = from_strict_json(line.as_bytes())
            .map_err(|_| format!("malformed step line {}", i + 1))?;
        let obj = row.as_object_mut().ok_or("expected a step object")?;
        if obj.remove("log").as_ref().and_then(Value::as_str) != Some("ADR-VER-04")
            || obj.remove("gate").as_ref().and_then(Value::as_str) != Some(gate)
            || obj.remove("run_id").as_ref().and_then(Value::as_str) != Some(run)
            || obj.remove("duration_ms").is_none_or(|v| !v.is_u64())
        {
            return Err(format!(
                "step {} has the wrong log, gate, run or duration",
                i + 1
            ));
        }
        let digest = obj
            .remove("envelope_digest")
            .ok_or("missing envelope_digest")?;
        if row != expected.fields {
            return Err(format!(
                "{} differs from the registered task, order, command, status or recovery",
                expected.position(i)
            ));
        }
        if row["bead"] == "BD-001" && expected.name == "admit" && digest != mirror::INVENTORY {
            return Err(format!(
                "step {} differs from the admitted December inventory",
                i + 1
            ));
        }
        // The public card is available even when only a signed log survives.
        if row["bead"] == "BD-027"
            && trace::is_card(&expected.name)
            && digest != format!("sha256:{:x}", Sha256::digest(trace::GOLDEN))
        {
            return Err(format!(
                "step {} differs from the reviewed trace card",
                i + 1
            ));
        }
        if row["bead"] == "BD-037" {
            let spec = expected.to_json();
            if !handoff
                .iter()
                .any(|item| item.step == spec && digest == item.digest)
            {
                return Err(format!(
                    "step {} ({}) differs from the dated source handoff",
                    i + 1,
                    expected.name
                ));
            }
        }
        if let Some((label, answers)) = &committed
            && (answers[i].step != expected.to_json() || digest != answers[i].digest)
        {
            return Err(format!(
                "step {} ({}) disagrees with the independent {label} calculation",
                i + 1,
                expected.name
            ));
        }
        if drill {
            let (name, pin) = replies
                .next()
                .and_then(|line| line.split_once(' '))
                .ok_or("missing BD-200 reply")?;
            if name != expected.name || digest != format!("sha256:{pin}") {
                return Err(format!(
                    "step {} ({name}) differs from the retained releases",
                    i + 1
                ));
            }
        }
        lines.push((line, digest));
    }
    if actual.next().is_some() {
        return Err("unexpected output after the registered steps".into());
    }
    Ok(lines)
}

#[derive(Default)]
struct Outputs {
    atlas: Recovery,
    forecast: forecast::Review,
    install: install::Tour,
    twin: twin::Visit,
    site: site::Rebuild,
    quotes: QuotePairs,
    paid: PaidStop,
    trace: trace::Trace,
}

impl ExpectedStep {
    fn check_output(&self, output: &[u8], outputs: &mut Outputs) -> Result<(), &'static str> {
        let Some(verb) = self.verb.as_deref() else {
            if self.fields["bead"] == "BD-001" {
                return mirror::receipt(&self.name, output);
            }
            if self.fields["bead"] == "BD-200" && self.name == "drill" {
                // checked_lines pins the complete plain receipt, including
                // both prefixes, the filing keys and the original archive.
                return Ok(());
            }
            if self.fields["bead"] == "BD-018" {
                return calibration::fixture(&self.name, output);
            }
            if self.fields["bead"] == "BD-202" {
                return outputs.forecast.observation(&self.name, output);
            }
            if self.fields["bead"] == "BD-038" {
                return outputs.twin.observation(&self.name, output);
            }
            if self.fields["bead"] == "BD-240" {
                return outputs.site.output(&self.name, output);
            }
            if self.fields["bead"] == "BD-241" {
                return outputs.atlas.audit(&self.name, output);
            }
            if self.fields["bead"] == "BD-239" && self.name == "custody" {
                return outputs.paid.custody(output);
            }
            if self.fields["bead"] == "BD-027" {
                return outputs.trace.plain(&self.name, output);
            }
            // A refusal wrapped in an apparently successful pipe is still a refusal.
            let text = std::str::from_utf8(output).map_err(|_| "expected textual output")?;
            if text.trim().is_empty()
                || text.contains("FMT-ENV-1")
                || text.lines().any(|line| {
                    line.trim_start().starts_with('{')
                        && !from_strict_json::<Value>(line.as_bytes())
                            .is_ok_and(|v| v.get("fmt").is_none() && v.get("refusals").is_none())
                })
            {
                return Err(
                    "expected plain output from a successful tool, not a response envelope",
                );
            }
            return Ok(());
        };
        let env = crate::presentation::checked_envelope(output)
            .map_err(|_| "invalid FMT-ENV-1 response")?;
        if self.usage_error {
            // Only these exact mirror diagnostics may carry a report. Their
            // complete response digests are also checked by checked_lines.
            let diagnostic = match (self.fields["bead"].as_str(), verb) {
                (Some("BD-037"), "mirror.export-catalog") if self.name == "refuse-overwrite" => {
                    Some(serde_json::json!({"kind":"report","error":source::OCCUPIED}))
                }
                (Some("BD-227"), "mirror.twin-f3-eval") => f3::usage(&self.name),
                _ => None,
            };
            if env.result != diagnostic || env.plan_digest.is_some() || !env.receipts.is_empty() {
                return Err("a usage error cannot supply a result, plan digest or receipt");
            }
        }
        let codes: Vec<_> = env.refusals.iter().map(|r| &r.code).collect();
        if env.verb != verb
            || self.fields["exit_code"] != env.exit.code()
            || self.fields["refusal_codes"] != serde_json::json!(codes)
            || self.fields["next_actions"] != serde_json::json!(env.next_actions)
        {
            return Err("captured verb, status or recovery differs from the registered result");
        }
        match (self.fields["bead"].as_str(), verb) {
            (Some("BD-001"), _) => mirror::response(&self.name, env)?,
            (Some("BD-018"), _) => calibration::response(&self.name, env)?,
            (Some("BD-038"), _) => outputs.twin.response(&self.name, env)?,
            (Some("BD-016" | "BD-202"), _) => outputs.forecast.check(&self.name, env)?,
            (Some("BD-240"), "site.rebuild" | "quote.special") => site::response(&self.name, env)?,
            (Some("BD-241"), "atlas.rehearsal") => outputs.atlas.response(&self.name, env)?,
            (Some("BD-238"), "quote.special") => outputs.quotes.check(&self.name, env)?,
            (Some("BD-203"), _) => outputs.install.response(&self.name, env)?,
            (Some("BD-239"), "reference.paid-stop") => {
                outputs.paid.report(&self.name, output, env)?
            }
            (Some("BD-027"), _) => outputs.trace.response(env)?,
            _ => {}
        }
        Ok(())
    }
}

#[test]
fn missing_step_does_not_echo_private_registration_or_input() {
    use serde_json::json;
    let action = |name: &str| {
        json!({"bead":"BD-012","step":name,"command":"private-command",
        "verb":null,"exit_code":0,"refusal_codes":[],"next_actions":[]})
    };
    let steps = expectations(&json!([action("first"), action("private-name")])).unwrap();
    let line = json!({"log":"ADR-VER-04","run_id":"r","gate":"GATE-CORE-01","bead":"BD-012",
        "command":"submitted-command","step":"first","exit_code":0,"duration_ms":1,
        "envelope_digest":format!("sha256:{}", "a".repeat(64)),"refusal_codes":[],"next_actions":[]});
    let why = check_registered(&format!("{line}\n"), "r", "GATE-CORE-01", &steps, |_| {
        panic!("a missing row must fail before reading captures")
    })
    .unwrap_err();
    assert!(
        why.contains("missing or out of order at step 2 (BD-012, exit 0)"),
        "{why}"
    );
    assert!(!why.contains("private") && !why.contains("submitted"));
}
