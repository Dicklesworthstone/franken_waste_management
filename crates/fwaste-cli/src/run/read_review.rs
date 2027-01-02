//! Check the same authorized read in both phases. A successful preview
//! names a specific answer. It conveys neither a receipt nor write authority.
use super::{
    Call, Envelope, ExitCode, ReadContext, World, envelope, monitor, repeat_action, usage,
};
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::json;

pub(super) fn applies(call: &Call) -> bool {
    if call.verb.id == "quote.special" {
        return call.has("--portable") || call.has("--read-pin");
    }
    call.verb
        .flags
        .iter()
        .any(|f| crate::grammar::split_flag(f).0 == "--read-pin")
}

// Every filename in a portable action must resolve from the recipient's
// own working directory. Keep the grant, but never copy it for them.
fn portable_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\', ':', '<', '>'])
        && !name.chars().any(char::is_control)
}

/// A local name can still point at an absent sender's tree. Check the leaf
/// without following links before opening it (a FIFO could block), then
/// read from the inspected handle. Ordinary local reads retain their paths.
pub(super) fn input(path: &str, portable: bool) -> std::io::Result<Vec<u8>> {
    use std::io::{Error, ErrorKind, Read};
    if !portable {
        return std::fs::read(path);
    }
    let invalid = || {
        Error::new(
            ErrorKind::InvalidInput,
            "supply an authorized local copy as a regular file without a symbolic link",
        )
    };
    let leaf = std::fs::symlink_metadata(path)?;
    if !leaf.is_file() {
        return Err(invalid());
    }
    let mut file = std::fs::File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (leaf.dev(), leaf.ino()) != (opened.dev(), opened.ino()) {
            return Err(invalid());
        }
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn quote_inputs(call: &Call, globals: &super::Globals, as_of: &str) -> Option<Envelope> {
    let profile = call.flag("--profile")?;
    if call.has("--portable") && !globals.plan {
        return Some(usage(
            call.verb.id,
            as_of,
            "Use --portable with --plan to prepare a quote for a second reader.".into(),
            Vec::new(),
        ));
    }
    if (profile != super::PROFILE.name && !portable_name(profile))
        || globals
            .mandate
            .as_deref()
            .is_some_and(|p| !portable_name(p))
        || globals
            .principal
            .as_deref()
            .is_some_and(|p| !portable_name(p))
    {
        return Some(usage(
            call.verb.id, as_of,
            "Use local filenames for the profile and grant. Omit paths from the caller and filenames.".into(),
            Vec::new(),
        ));
    }
    None
}

fn pin(
    request: &Call,
    context: ReadContext<'_>,
    world: World,
    cut: Option<&str>,
    read: &Envelope,
) -> Result<String, String> {
    let mut reviewed = json!({
        "verb":request.verb.id, "args":request.args, "flags":request.flags,
        "world":world, "principal":context.globals.principal,
        "mandate":context.mandate.map(|m| &m.id), "as_of":cut,
        "result":read.result, "receipts":read.receipts
    });
    if request.verb.id == "quote.special" {
        // Bind the grant filename and the actual human review instructions
        // as well as the inputs. A second reader can check this offline.
        let action = repeat_action(request, context.globals, cut, false, "Reopen this quote.");
        if action.kind != super::NextActionKind::Cmd {
            return Err(action.why);
        }
        reviewed["argv"] = json!(action.argv);
        reviewed["next_actions"] = json!(read.next_actions);
    }
    let bytes = to_canonical_bytes(&reviewed).map_err(|_| {
        "Use paths and identifiers in Unicode NFC for a reproducible read.".to_owned()
    })?;
    Ok(fwaste_verify::digest("read_result", &bytes))
}

/// Reuse the successful read protocol for a different question about the
/// same runs. The comparison itself must retain its original refusal.
pub(super) fn prefix_action(
    call: &Call,
    context: ReadContext<'_>,
    world: World,
    prefix: serde_json::Value,
) -> super::NextAction {
    let mut request = call.clone();
    request.flags.remove("--read-pin");
    request.flags.insert("--common-prefix", None);
    let read = envelope(call.verb.id, context.as_of, ExitCode::Ok, Some(prefix));
    let cut = context.globals.as_of.as_deref();
    let digest = match pin(&request, context, world, cut, &read) {
        Ok(d) => d,
        Err(why) => return super::NextAction::human(&why),
    };
    request.flags.insert("--read-pin", Some(digest));
    repeat_action(
        &request,
        context.globals,
        cut,
        false,
        "Inspect the last shared root and the first unmatched entry on each side. Reconcile the difference before relying on either suffix.",
    )
}

pub(super) fn finish(
    call: &Call,
    context: ReadContext<'_>,
    world: World,
    mut read: Envelope,
) -> Envelope {
    let ReadContext { globals, as_of, .. } = context;
    let expected = call.flag("--read-pin");
    if !read.ok || (!globals.plan && expected.is_none()) {
        return read;
    }
    let verb = call.verb.id;
    let Some(result) = &read.result else {
        return usage(
            verb,
            as_of,
            "This read did not return a report to review.".into(),
            Vec::new(),
        );
    };
    let mut request = call.clone();
    request.flags.remove("--read-pin");
    request.flags.remove("--portable");
    // A time-dependent quote must carry the effective cut through to
    // the new machine. Journal readers use the explicit record cut.
    let quote = verb == "quote.special";
    let cut = if quote {
        Some(as_of)
    } else {
        globals.as_of.as_deref()
    };
    // The read resolved FWASTE_LEDGER_DIR. Carry that exact path to a
    // process with a different environment. Never look up the default twice.
    if matches!(verb, "effect.status" | "forecast.leaderboard") && !call.has("--run") {
        let Some(run) = result["run"].as_str() else {
            return usage(
                verb,
                as_of,
                "Give the ledger directory explicitly with --run.".into(),
                Vec::new(),
            );
        };
        request.flags.insert("--run", Some(run.to_owned()));
    }
    let pin = match pin(&request, context, world, cut, &read) {
        Ok(digest) => digest,
        Err(why) => return usage(verb, as_of, why, Vec::new()),
    };
    if expected.is_some_and(|e| e != pin) {
        let mut env = monitor::mismatch(verb, as_of, "read matching --read-pin");
        if quote {
            request.flags.insert("--portable", None);
        }
        let action = repeat_action(
            &request,
            globals,
            cut,
            true,
            "Review the current answer under the same authority. Check the changed evidence before accepting the new pin.",
        );
        for refusal in &mut env.refusals {
            refusal.next = action.clone();
        }
        env.next_actions = vec![action];
        return env;
    }
    if quote {
        // Preserve the complete card and human review requirements.
        // The extra command carries no authorization to accept an offer.
        let Some(body) = read
            .result
            .as_mut()
            .and_then(serde_json::Value::as_object_mut)
        else {
            return usage(
                verb,
                as_of,
                "Check the quote card before preparing a portable command.".into(),
                Vec::new(),
            );
        };
        if globals.plan {
            let Some(plan) = body
                .get_mut("plan")
                .filter(|plan| plan["profile_sha256"].is_string())
            else {
                return usage(
                    verb,
                    as_of,
                    "Check the profile digest before preparing a portable command.".into(),
                    Vec::new(),
                );
            };
            plan["read_pin"] = json!(pin);
            request.flags.insert("--read-pin", Some(pin));
            let reopen = repeat_action(
                &request,
                globals,
                cut,
                false,
                "Reopen this quote with the same profile and caller at the reviewed time. Use your authorized local files.",
            );
            read.next_actions.insert(0, reopen);
        } else {
            body.remove("plan");
        }
        return read;
    }
    if !globals.plan {
        return read;
    }
    let mut plan = json!({
        "verbs":[verb],"effects":[],"admissions":[],"commit_supported":false,"ready":true,
        "expected_exit":0,"expected_refusals":[],"read_pin":pin,
        "as_known_at":call.flag("--as-known-at"),
    });
    if verb == "gate.status" {
        // A readable inventory can correctly say the milestone is incomplete.
        for key in [
            "milestone",
            "records_checked",
            "exit_assessment",
            "closable",
            "due_exit_rows",
            "due_exit_rows_with_record",
        ] {
            plan[key] = result[key].clone();
        }
        plan["selection_checked"] = json!(call.has("--selected"));
    }
    request.flags.insert("--read-pin", Some(pin));
    let mut env = envelope(
        verb,
        as_of,
        ExitCode::Ok,
        Some(json!({"kind":"report","plan":plan})),
    );
    env.next_actions.push(repeat_action(
        &request,
        globals,
        globals.as_of.as_deref(),
        false,
        "Recheck authorization and return this report only if it still matches the reviewed read.",
    ));
    env
}
