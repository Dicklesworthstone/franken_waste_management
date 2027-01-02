//! Distinguish Appendix I shorthand from a command a caller can bind, and from a live incident.

use super::{BUILT, Call, Globals, Mandate, NextAction, VerbDef, context_flags, grammar, w0};
use fwaste_wire::canonical::diagnostic_text;
use fwaste_wire::envelope::{Envelope, NextActionKind, WireRefusal};

/// Typos and later verbs stop before authorization. Each suggestion is a
/// separate call. Check its authority at the real clock, even for a listing.
pub(super) fn early_actions(mut env: Envelope, globals: &Globals, now_secs: i64) -> Envelope {
    let scoped = context_flags(globals).next().is_some();
    let milestone = !env.refusals.is_empty();
    if milestone && !scoped {
        // The public, build-wide listing has no caller or mutable evidence.
        return env;
    }
    // Open a regular file once. Never wait for a pipe on a usage error.
    let mandate = globals.mandate.as_deref().and_then(|path| {
        if !std::path::Path::new(path).is_file() {
            return None;
        }
        super::load_mandate(
            path,
            &env.verb,
            env.world,
            &env.as_of,
            globals.principal.as_deref(),
            false,
        )
        .ok()
    });
    let advice = |next: &NextAction, listing: bool| {
        if globals.mandate.is_some() && mandate.is_none() {
            return NextAction::human(
                "Check the supplied Charter mandate file with its issuer before retrying.",
            );
        }
        let Some(call) = bound_target(&next.argv) else {
            return NextAction::human(
                "Check the verb and its required arguments against this build's schema.",
            );
        };
        let target = call.verb;
        let Some(action_class @ (super::ActionClass::Read | super::ActionClass::Prepare)) =
            super::classify_verb(target.id, false)
        else {
            return NextAction::human(
                "Review the spelling and required authority before preparing this operation.",
            );
        };
        if let Err(reason) = super::authorize_call(&super::AuthzRequest {
            verb: target.id,
            world: env.world,
            action_class,
            principal: globals.principal.as_deref().unwrap_or("local-agent"),
            mandate: mandate.as_ref(),
            authority_basis: super::AuthorityBasis::CharterMandate,
            prepared_by: None,
            requested_exposure: None,
            now_secs,
            receipt_world_for_reality_guard: None,
        }) {
            return if reason.code == super::authz_codes::REF_QUARANTINED_POLICY {
                NextAction::human(
                    "Request an independent rerun of the quarantined policy before retrying.",
                )
            } else {
                NextAction::human(&format!(
                    "Ask the Charter issuer to check {} for this principal and world before retrying. {}",
                    target.id, reason.cause
                ))
            };
        }
        let dated = !matches!(target.id, "receipt.export" | "forecast.score")
            && !target.flags.iter().any(|f| f.starts_with("--as-known-at "));
        if !dated && globals.as_of.is_some() {
            return NextAction::human(&format!(
                "Check the time selection for {} before retrying. It cannot take --as-of.",
                target.id
            ));
        }
        let mut argv = caller(globals);
        argv.extend(next.argv.iter().skip(1).cloned());
        let public_help = listing || matches!(target.id, "gate.status" | "robot-docs.verb.list");
        if dated && (scoped || (!public_help && globals.as_of.is_some())) {
            option(&mut argv, "--as-of", &env.as_of);
        }
        // A spelling hint may preview a write. It never authorizes one.
        if !listing && (globals.plan || globals.commit.is_some() || call.has("--out")) {
            argv.push("--plan".into());
        }
        if milestone {
            checked(
                argv,
                &format!(
                    "List the verbs available at {} under the same authority.",
                    super::MILESTONE
                ),
            )
        } else {
            checked(argv, &next.why)
        }
    };
    // Usage puts the fallback list last, even when the typo was in the list command itself.
    if let Some((list, hints)) = env.next_actions.split_last_mut() {
        for hint in hints.iter_mut().filter(|n| n.kind == NextActionKind::Cmd) {
            *hint = advice(hint, false);
        }
        *list = advice(list, true);
        if let [refusal] = env.refusals.as_mut_slice() {
            refusal.next = list.clone();
        }
    }
    env
}

/// A reader supplies the verb and its inputs. Bind the caller and cut once,
/// including on actions embedded in individual review tasks.
#[derive(Clone, Copy)]
pub(crate) struct ReadContext<'a> {
    pub(crate) globals: &'a Globals,
    pub(crate) mandate: Option<&'a Mandate>,
    pub(crate) as_of: &'a str,
}

impl ReadContext<'_> {
    pub(crate) fn denied(self, target: &str) -> Option<NextAction> {
        self.mandate
            .filter(|m| !m.allowed_verbs.iter().any(|v| v == target))
            .map(|_| NextAction::human(&format!(
                "Ask the charter owner for authority to use {target} in the same world before following this read."
            )))
    }

    pub(crate) fn action(self, argv: &[&str], why: &str) -> NextAction {
        let mut next = NextAction::cmd(argv, why);
        self.bind(&mut next);
        next
    }

    /// A forecast is a journal read. Its time axis is --as-known-at, even
    /// when the caller came from a dated triage report.
    pub(crate) fn show_action(self, run: &str, at: Option<&str>, key: Option<&str>) -> NextAction {
        if let Some(denied) = self.denied("forecast.show") {
            return denied;
        }
        let mut argv = caller(self.globals);
        argv.extend(["forecast".into(), "show".into()]);
        argv.push(positional_path(run));
        if let Some(cut) = at {
            option(&mut argv, "--as-known-at", cut);
        }
        if let Some(id) = key {
            option(&mut argv, "--forecast", id);
        }
        checked(
            argv,
            if key.is_some() {
                "Inspect the committed forecast registration and its witness."
            } else {
                "List the forecasts, resolutions and scores visible at this cut."
            },
        )
    }

    pub(super) fn finish(self, mut env: Envelope) -> Envelope {
        for next in env
            .next_actions
            .iter_mut()
            .chain(env.refusals.iter_mut().map(|r| &mut r.next))
        {
            self.bind(next);
        }
        env
    }

    pub(crate) fn bind(self, next: &mut NextAction) {
        if next.kind != NextActionKind::Cmd {
            return;
        }
        // A registry hint such as "source status" without a catalog, or a bare
        // verifier without a bundle, cannot be run on the supplied evidence.
        let Some(verb) = read_target(&next.argv) else {
            *next = NextAction::human(
                "Check the source, its permitted use and its approved pin with the publisher. Supply the missing evidence before retrying.",
            );
            return;
        };
        if let Some(denied) = self.denied(verb.id) {
            *next = denied;
            return;
        }
        let mut argv = caller(self.globals);
        argv.extend(next.argv.drain(1..));
        argv.extend(["--as-of".into(), self.as_of.to_owned()]);
        next.argv = argv;
        if next.check().is_err() {
            *next = NextAction::human(&format!(
                "Reopen {} with the original caller, grant, evidence and cutoff. Use names in Unicode NFC without angle brackets for a printable command.",
                verb.id
            ));
        }
    }
}

/// A path supplied with --run= or --out= may become a positional argument.
pub(super) fn positional_path(path: &str) -> String {
    if path.starts_with('-') {
        format!("./{path}")
    } else {
        path.to_owned()
    }
}

/// The export is complete. An unrepresentable argument must not turn that
/// success into a wire error or suggest repeating the write.
pub(super) fn bundle_check(out: &str) -> NextAction {
    let action = NextAction::cmd(
        &["fwaste-verify", "bundle", &positional_path(out)],
        "an auditor re-checks the bundle offline, without the ledger or a source checkout",
    );
    if action.check().is_ok() {
        action
    } else {
        NextAction::human(
            "The bundle was written. Pass the exact result.bundle path as one argument to fwaste-verify bundle. Prefix a leading dash with ./",
        )
    }
}

/// A value supplied with '=' might itself spell a flag. Never promote that
/// value to a new global option, a help request or a new operation.
pub(crate) fn option(argv: &mut Vec<String>, name: &str, value: &str) {
    if value.starts_with("--") || value == "-h" {
        argv.push(format!("{name}={value}"));
    } else {
        argv.extend([name.to_owned(), value.to_owned()]);
    }
}

fn caller(globals: &Globals) -> Vec<String> {
    let mut argv = vec!["fwaste".into()];
    for (flag, value) in context_flags(globals) {
        option(&mut argv, flag, value);
    }
    argv
}

/// Append named inputs as values, even if they resemble flags. The words
/// are the fixed portion of the command, including any positional arguments.
pub(crate) fn context_action(
    globals: &Globals,
    words: &[&str],
    inputs: &[(&str, &str)],
    why: &str,
) -> NextAction {
    let mut argv = caller(globals);
    argv.extend(words.iter().map(|s| (*s).to_owned()));
    for &(flag, value) in inputs {
        option(&mut argv, flag, value);
    }
    checked(argv, why)
}

/// Switch between a preview and its exact request. Never copy a commit or
/// treat an observation cut as valid for an undated export.
pub(crate) fn repeat_action(
    call: &Call,
    globals: &Globals,
    cut: Option<&str>,
    plan: bool,
    why: &str,
) -> NextAction {
    let mut argv = caller(globals);
    argv.extend(call.verb.words.iter().map(|w| (*w).to_owned()));
    argv.extend_from_slice(&call.args);
    for (&flag, value) in &call.flags {
        match value {
            Some(v) => option(&mut argv, flag, v),
            None => argv.push(flag.to_owned()),
        }
    }
    if let Some(at) = cut {
        option(&mut argv, "--as-of", at);
    }
    if plan {
        argv.push("--plan".into());
    }
    checked(argv, why)
}

fn checked(argv: Vec<String>, why: &str) -> NextAction {
    let next = NextAction {
        kind: NextActionKind::Cmd,
        argv,
        why: why.to_owned(),
    };
    if next.check().is_ok() {
        next
    } else {
        NextAction::human(&diagnostic_text(format!(
            "{why} Keep the same caller, authority, pins and cutoff. Use names in Unicode NFC without angle brackets for a printable command."
        )))
    }
}

fn bound_target(argv: &[String]) -> Option<Call> {
    let (program, rest) = argv.split_first()?;
    if program != "fwaste" || rest.iter().any(|s| s == "-h") {
        return None;
    }
    let (verb, used) = grammar::resolve(rest).ok()?;
    if !BUILT.contains(&verb.id) {
        return None;
    }
    grammar::bind(verb, &rest[used..]).ok()
}

fn read_target(argv: &[String]) -> Option<&'static VerbDef> {
    let call = bound_target(argv)?;
    (!call.has("--out")
        && matches!(
            super::classify_verb(call.verb.id, false),
            Some(super::ActionClass::Read)
        ))
    .then_some(call.verb)
}

/// Reopen the exact store that produced this refusal. Never turn a requested point into
/// a point estimate or drop an attached mandate to make an alternative command run.
pub(super) fn claim_action(
    call: &Call,
    globals: &Globals,
    mandate: Option<&Mandate>,
    as_of: &str,
    path: &str,
    pin: &str,
    refusal: &WireRefusal,
) -> Option<NextAction> {
    let mut args = vec!["--as-of", as_of, "claim"];
    let (target, why) = match refusal.code.as_str() {
        "FWASTE-REF-210" => {
            // When a comparison fails on its second operand, diagnose that operand.
            let id = refusal.next.argv.last()?;
            args.extend(["why", id.as_str(), "--check-fields"]);
            (
                "claim.why",
                "List missing evidence or basis fields without returning a claim value.",
            )
        }
        "FWASTE-REF-201" | "FWASTE-REF-217" | "FWASTE-REF-232" => {
            args.extend(["why", call.args.first()?.as_str()]);
            let why = match refusal.code.as_str() {
                "FWASTE-REF-201" => {
                    "Inspect the evidence class and procure an observation before requiring a Known value."
                }
                "FWASTE-REF-217" => {
                    "Inspect the recorded absence and its applicability reference. Keep an unmatched or unknown row unbounded."
                }
                _ => {
                    "Trace the back-cast evidence before citing this claim. It cannot serve as a measurement."
                }
            };
            ("claim.why", why)
        }
        "FWASTE-REF-214" => {
            let other = call
                .flag("--against")
                .or_else(|| call.args.get(1).map(String::as_str))?;
            args.extend(["diff", call.args.first()?.as_str(), other]);
            (
                "claim.diff",
                "Compare both claims with their shared lineage visible, without assuming independence.",
            )
        }
        "FWASTE-REF-213" | "FWASTE-REF-230" | "FWASTE-REF-904" if call.verb.id == "claim.fuse" => {
            args.push("fuse");
            let union = refusal.code == "FWASTE-REF-213";
            if union {
                args.extend(["--rule", "union"]);
            } else if let Some(rule) = call.flag("--rule") {
                args.extend(["--rule", rule]);
            }
            if let Some(id) = call.flag("--set") {
                args.extend(["--set", id]);
            }
            let why = if union {
                "Inspect the union of these members. Their intersection lacks a jointly valid basis."
            } else {
                "Show the same set and any contradiction, retaining every member without requesting a point."
            };
            ("claim.fuse", why)
        }
        _ => return None,
    };
    if let Some(grant) = mandate
        && !grant.allowed_verbs.iter().any(|verb| verb == target)
    {
        return Some(NextAction::human(&format!(
            "Ask the charter owner for authority to use {target} in the same world. {why}"
        )));
    }
    Some(context_action(
        globals,
        &args,
        &[("--store", path), ("--pin", pin)],
        why,
    ))
}

/// Keep the original spelling in next.argv. Include the dispatcher's required flags and
/// explicit alternatives to environment defaults, so a caller can supply values alone.
pub(super) fn template(code: u16, verb: &VerbDef, argv: &[&str]) -> Vec<String> {
    if matches!(code, 105 | 205 | 513) {
        return std::iter::once("fwaste")
            .chain(w0::REFERENCE.iter().copied())
            .map(str::to_owned)
            .collect();
    }
    let mut cmd = vec!["fwaste".to_owned()];
    if verb.id == "forecast.register" {
        cmd.extend(
            [
                "--principal",
                "<principal>",
                "--mandate",
                "<mandate>",
                "--plan",
            ]
            .map(str::to_owned),
        );
    }
    let (words, tail) = argv[1..].split_at(verb.words.len());
    let supplied = tail.iter().take_while(|s| !s.starts_with("--")).count();
    cmd.extend(
        words
            .iter()
            .chain(&tail[..supplied])
            .copied()
            .map(str::to_owned),
    );
    cmd.extend(
        verb.args
            .iter()
            .skip(supplied)
            .map(|slot| format!("<{slot}>")),
    );
    cmd.extend(tail[supplied..].iter().copied().map(str::to_owned));
    let extra: &[&str] = match verb.id {
        "effect.status" => &["--run"],
        "replay.diff" => &["--a", "--b"],
        "claim.fuse" => &["--store", "--set"],
        "claim.why" | "claim.lineage" => &["--store"],
        "forecast.register" => &["--run", "--record"],
        _ => &[],
    };
    for &flag in verb.required.iter().chain(extra) {
        if !cmd.iter().any(|s| s == flag) {
            cmd.push(flag.to_owned());
            if verb
                .flags
                .iter()
                .any(|f| matches!(grammar::split_flag(f), (k, Some(_)) if k == flag))
            {
                cmd.push(format!("<{}>", flag.trim_start_matches("--")));
            }
        }
    }
    if verb.required.contains(&"--index") || verb.required.contains(&"--catalog") {
        cmd.extend(["--as-of".to_owned(), "<as-of>".to_owned()]);
    }
    if code == 210 {
        cmd.push("--check-fields".into());
    }
    cmd
}
