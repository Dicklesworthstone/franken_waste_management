//! Check the same authorized read in both phases. A successful preview
//! names a specific answer. It conveys neither a receipt nor write authority.
use super::{
    Call, Envelope, ExitCode, ReadContext, World, envelope, monitor, repeat_action, usage,
};
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::json;

pub(super) fn applies(call: &Call) -> bool {
    call.verb
        .flags
        .iter()
        .any(|f| crate::grammar::split_flag(f).0 == "--read-pin")
}

pub(super) fn finish(
    call: &Call,
    context: ReadContext<'_>,
    world: World,
    read: Envelope,
) -> Envelope {
    let ReadContext {
        globals,
        as_of,
        mandate,
    } = context;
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
    // Omit the wall-clock envelope timestamp. The explicit reporting cut
    // and transaction-time flags still belong to the request.
    let bytes = to_canonical_bytes(&json!({
        "verb":verb, "args":request.args, "flags":request.flags,
        "world":world, "principal":globals.principal,
        "mandate":mandate.map(|m| &m.id), "as_of":globals.as_of,
        "result":result, "receipts":read.receipts
    }));
    let Ok(bytes) = bytes else {
        return usage(
            verb,
            as_of,
            "Use paths and identifiers in Unicode NFC for a reproducible read.".into(),
            Vec::new(),
        );
    };
    let pin = fwaste_verify::digest("read_result", &bytes);
    if expected.is_some_and(|e| e != pin) {
        let mut env = monitor::mismatch(verb, as_of, "read matching --read-pin");
        let action = repeat_action(
            &request,
            globals,
            globals.as_of.as_deref(),
            true,
            "Review the current answer under the same authority. Check the changed evidence before accepting the new pin.",
        );
        for refusal in &mut env.refusals {
            refusal.next = action.clone();
        }
        env.next_actions = vec![action];
        return env;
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
