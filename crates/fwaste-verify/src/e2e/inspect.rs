//! Read the runner's private captures without running anything from the log.
//! A log pin binds an unregistered transcript to the sender's bytes. Only a
//! reviewed command supplies independent expectations for the actual results.

use super::scenarios;
use crate::{VerifyError, base_envelope, envelope_with, is_digest, presentation};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(crate) const VERB: &str = "verify.steps";

fn read_capture(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    // No path component in the transcript is a filename.
    let file = dir.join(format!("{:x}", Sha256::digest(name.as_bytes())));
    if !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("missing or substituted capture".into());
    }
    fs::read(file).map_err(|_| "unreadable capture".into())
}

fn inventory(dir: &Path, count: usize) -> Result<usize, String> {
    let found = fs::read_dir(dir)
        .and_then(|mut files| files.try_fold(0usize, |n, entry| entry.map(|_| n + 1)))
        .map_err(|_| "cannot inventory the original capture directory")?;
    if found != count {
        return Err("unexpected extra captures".into());
    }
    Ok(count)
}

/// Check the complete reviewed scenario and exact set of captured responses.
/// This diagnostic neither approves a registration nor signs a record.
pub fn replay_files(command: &str, run: &str, stream: &str, dir: &Path) -> Result<usize, String> {
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("supply the original capture directory".into());
    }
    let count = scenarios::replay(command, run, stream, |name| {
        read_capture(dir, name).map_err(|e| format!("{e} for {name}"))
    })?;
    inventory(dir, count)
}

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
}

fn pinned(stream: &str, run: &str, dir: &Path) -> Result<usize, String> {
    // check_steps accepts a mixed diagnostic stream. Here every byte must
    // belong to an original step and every line must have exactly one copy.
    super::check_steps(stream, run).map_err(|_| "invalid ADR-VER-04 log or a foreign run")?;
    let mut names = BTreeSet::new();
    let mut identity = None;
    for (i, line) in stream.split_terminator('\n').enumerate() {
        let problem = |why: &str| format!("step {}: {why}", i + 1);
        let value: Value =
            from_strict_json(line.as_bytes()).map_err(|_| problem("malformed log line"))?;
        let text = |k: &str| value[k].as_str().unwrap_or("");
        let gate = text("gate");
        let bead = text("bead");
        let name = text("step");
        if value.as_object().is_none_or(|o| o.len() != 11)
            || text("log") != "ADR-VER-04"
            || text("run_id") != run
            || !gate.strip_prefix("GATE-").is_some_and(identifier)
            || !bead
                .strip_prefix("BD-")
                .is_some_and(super::registered::task_number)
            || name.trim().is_empty()
            || name.chars().any(char::is_control)
            || !names.insert(name.to_owned())
            || text("command").trim().is_empty()
            || text("command").chars().any(char::is_control)
            || !value["duration_ms"].is_u64()
            || !is_digest(text("envelope_digest"))
        {
            return Err(problem("expected one complete, uniquely named step"));
        }
        let pair = (gate.to_owned(), bead.to_owned());
        if identity.as_ref().is_some_and(|p| p != &pair) {
            return Err(problem("different gate or bead"));
        }
        identity = Some(pair);
        if scenarios::REVIEWED.iter().any(|s| s.task == bead) {
            return Err(problem("use --scenario for a reviewed task"));
        }
        let bytes = read_capture(dir, name).map_err(|e| problem(&e))?;
        let out = bytes
            .strip_prefix(line.as_bytes())
            .and_then(|b| b.strip_prefix(b"\n"))
            .filter(|b| !b.is_empty() && sha(b) == text("envelope_digest"))
            .ok_or_else(|| problem("log line or stdout differs from its capture"))?;
        let env =
            presentation::checked_envelope(out).map_err(|_| problem("invalid FMT-ENV-1 output"))?;
        let codes: Vec<_> = env.refusals.iter().map(|r| &r.code).collect();
        if value["exit_code"] != env.exit.code()
            || value["refusal_codes"] != json!(codes)
            || value["next_actions"] != json!(env.next_actions)
        {
            return Err(problem("status or recovery differs from stdout"));
        }
    }
    inventory(dir, names.len())
}

fn refused(at: &str, code: RefCode, why: &str) -> (Envelope, i32) {
    let mut env = Refusal::new(code, why).envelope(VERB, at);
    let next = NextAction::human(
        "Keep the originals. Check the run, scenario or separate log pin, then obtain the complete original log and capture directory.",
    );
    for r in &mut env.refusals {
        r.next = next.clone();
    }
    env.next_actions = vec![next];
    let exit = i32::from(env.exit.code());
    (env, exit)
}

pub(crate) fn inspect(path: &str, flags: &BTreeMap<&str, &str>, at: &str) -> (Envelope, i32) {
    let usage = |why: &str| envelope_with(VERB, Err(&VerifyError::Usage(why.to_owned())), at);
    let (Some(&run), Some(&captures)) = (flags.get("--run-id"), flags.get("--captures")) else {
        return usage("Supply --run-id and --captures, with --scenario or --log-pin.");
    };
    let command = flags.get("--scenario").copied();
    let pin = flags.get("--log-pin").copied();
    if path.is_empty()
        || captures.is_empty()
        || !identifier(run)
        || (command.is_none() && pin.is_none())
        || command.is_some_and(|id| scenarios::by_command(id).is_none())
        || pin.is_some_and(|p| !is_digest(p))
    {
        return usage(
            "Supply the original log, capture directory and run id. Name a reviewed --scenario or supply a separate sha256: log pin for an unreviewed envelope log.",
        );
    }
    let log = Path::new(path);
    let dir = Path::new(captures);
    let meta = [log.symlink_metadata(), dir.symlink_metadata()];
    if meta[0].as_ref().is_ok_and(|m| !m.is_file())
        || meta[1].as_ref().is_ok_and(|m| !m.is_dir())
        || meta.iter().any(|m| {
            m.as_ref()
                .is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
        })
    {
        return refused(
            at,
            RefCode::Ref530,
            "Expected a regular step log and a plain capture directory.",
        );
    }
    if meta.iter().any(Result::is_err) {
        let mut env = base_envelope(VERB, at, ExitCode::MissingInput, None);
        env.next_actions.push(NextAction::human(
            "Import both the original log and the private capture directory before retrying.",
        ));
        return (env, i32::from(ExitCode::MissingInput.code()));
    }
    let Ok(stream) = fs::read_to_string(log) else {
        return refused(
            at,
            RefCode::Ref530,
            "Cannot read the original step log as UTF-8.",
        );
    };
    let digest = sha(stream.as_bytes());
    if pin.is_some_and(|p| p != digest) {
        return refused(
            at,
            RefCode::Ref530,
            "The step log differs from its supplied pin.",
        );
    }
    let checked = match command {
        Some(c) => super::check_steps(&stream, run)
            .map_err(|_| "invalid ADR-VER-04 log or a foreign run".to_string())
            .and_then(|_| replay_files(c, run, &stream, dir)),
        None => pinned(&stream, run, dir),
    };
    let count = match checked {
        Ok(n) => n,
        Err(why) => return refused(at, RefCode::Ref531, &why),
    };
    let scope = if command.is_some() {
        "Checked the reviewed scenario inventory and original outputs. No runner signature or approval checked."
    } else {
        "Checked the supplied log pin, frames, status and recovery. No command inventory, business result or origin checked."
    };
    let result = json!({"kind":"report","run_id":run,"checked_steps":count,"log_digest":digest,
        "scenario":command,"scenario_checked":command.is_some(),"log_pin_checked":pin.is_some(),
        "attestation_checked":false,"scope":scope});
    envelope_with(VERB, Ok(result), at)
}
