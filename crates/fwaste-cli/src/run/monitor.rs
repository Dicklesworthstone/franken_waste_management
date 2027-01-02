//! Bind a monitored claim to the reviewed files and the exact ledger prefix.

use super::{
    AuthzRefusal, AuthzRequest, Call, Envelope, ExitCode, NextAction, ReadContext, RefCode,
    Refusal, TxTime, World, authorize_call, authz_codes, claim_cmd, claim_outcome, classify_verb,
    context_action, envelope, from_strict_json, ledger_failure, recovery::positional_path,
    resolve_run_dir, usage,
};
use fwaste_ledger::forecast_registry::known_at_with_root;
use fwaste_ledger::forecast_score::Monitor;
use sha2::{Digest as _, Sha256};
use std::path::Path;

/// Check both grants before opening even the first file.
pub(super) fn authorize_read(
    mut auth: AuthzRequest<'_>,
    verb: &'static str,
) -> Result<(), AuthzRefusal> {
    auth.verb = verb;
    auth.action_class = classify_verb(auth.verb, false).ok_or_else(|| {
        AuthzRefusal::new(
            authz_codes::REF_WORLD_DISALLOWS,
            format!("{verb} is unclassified by authz"),
        )
    })?;
    authorize_call(&auth)
}

pub(super) fn mismatch(verb: &str, as_of: &str, input: &str) -> Envelope {
    let mut env = Refusal::new(
        RefCode::Ref530,
        format!("The {input} differs from the reviewed evidence."),
    )
    .envelope(verb, as_of);
    let next = NextAction::human(&format!(
        "Restore the reviewed {input}. Do not adopt a replacement digest without reviewing the new evidence."
    ));
    for refusal in &mut env.refusals {
        refusal.next = next.clone();
    }
    env.next_actions = vec![next];
    env
}

pub(super) fn load(call: &Call, as_of: &str) -> Result<(Monitor, String), Box<Envelope>> {
    let id = call.verb.id;
    let file = call.flag("--monitor").expect("monitor reader has a file");
    let bytes = std::fs::read(file).map_err(|e| {
        let mut env = envelope(id, as_of, ExitCode::MissingInput, None);
        env.next_actions.push(NextAction::human(&format!(
            "the monitor file {file:?} could not be read ({e}); name a JSON file holding the declared monitor"
        )));
        Box::new(env)
    })?;
    let pin = format!("sha256:{:x}", Sha256::digest(&bytes));
    if call.flag("--monitor-pin").is_some_and(|want| want != pin) {
        return Err(Box::new(mismatch(
            id,
            as_of,
            "monitor file matching --monitor-pin",
        )));
    }
    let monitor = from_strict_json(&bytes).map_err(|e| {
        Box::new(usage(
            id, as_of,
            format!("--monitor {file:?} is not a monitor ({e}); it names model, baseline, vintage, min_pairs and threshold"),
            Vec::new(),
        ))
    })?;
    Ok((monitor, pin))
}

pub(super) fn read_claim(
    store: &claim_cmd::RawStore,
    request: &mut Call,
    world: World,
    context: ReadContext<'_>,
    cut: TxTime,
) -> Envelope {
    let as_of = context.as_of;
    let verb = request.verb.id;
    let run = match resolve_run_dir(request, as_of) {
        Ok(path) => path,
        Err(env) => return *env,
    };
    let (monitor, pin) = match load(request, as_of) {
        Ok(loaded) => loaded,
        Err(env) => return *env,
    };
    let (root, views) = match known_at_with_root(Path::new(&run), cut) {
        Ok(state) => state,
        Err(e) => return ledger_failure(verb, as_of, e),
    };
    let root = root.0.to_string();
    if request
        .flag("--ledger-root")
        .is_some_and(|want| want != root)
    {
        return mismatch(verb, as_of, "ledger prefix matching --ledger-root");
    }
    let (claim, basis) = match store.registered_claim(request, world, &monitor, &views) {
        Ok(selected) => selected,
        Err(e) => return claim_outcome(verb, as_of, Err(e)),
    };
    let review = match monitor.review_basis_in(Path::new(&run), views, &basis) {
        Ok(r) => r,
        Err(e) => return ledger_failure(verb, as_of, e),
    };
    request.flags.insert("--run", Some(run.clone()));
    request.flags.insert("--monitor-pin", Some(pin.clone()));
    request.flags.insert("--ledger-root", Some(root.clone()));
    let mut env = claim_outcome(
        verb,
        as_of,
        store.monitored(request, &claim, &monitor, &review),
    );
    if env.ok
        && let (Some(key), Some(file)) = (claim.forecast(), request.flag("--monitor"))
    {
        env.next_actions.push(context_action(
            context.globals,
            &["forecast", "monitor", &positional_path(&run)],
            &[
                ("--monitor", file),
                ("--forecast", key.as_str()),
                ("--as-known-at", as_of),
                ("--monitor-pin", &pin),
                ("--ledger-root", &root),
            ],
            "Inspect the matched scoring basis, pairs, losses and breach history at this cut.",
        ));
    }
    env
}
