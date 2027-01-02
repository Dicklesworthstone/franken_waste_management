//! Dispatch. A call goes through, in order:
//! 1. the global flags (`--json`, `--plan`, `--as-of`, `--commit`, `--world`, `--principal`, `--mandate`) and the
//!    verb its words name ([`grammar`]);
//! 2. `ADR-AUTH-01` verb classification (`fwaste_core::authz::classify_verb`) and fail-closed world capability
//!    enforcement (`INV-P3`, `FWASTE-REF-300`);
//! 3. the milestone check: a verb registered for a later milestone is FWASTE-REF-535;
//! 4. the build check: a registered verb this build does not implement is a usage error that names the verbs it
//!    does implement (they are listed in [`BUILT`]);
//! 5. its args and flags, Charter mandate loading & full authorization (`FWASTE-REF-301/304/305/306`), then the verb
//!    itself.
//!
//! Every outcome is one `FMT-ENV-1` envelope (ADR-SURF-02 rule 9); its `exit` is the process exit code.

mod monitor;
mod read_review;
mod recovery;
pub(crate) use recovery::{ReadContext, context_action, option as push_option, repeat_action};
pub(crate) mod w0;

use crate::claim_cmd::{self, ClaimCmdError};
use crate::docs;
use crate::effect_cmd::{self, DiffError};
use crate::examples::PROFILE;
use crate::export::{self, ExportError};
use crate::forecast::{self, Shown};
use crate::grammar::{self, Call, Globals, ParseError};
use crate::schema;
use crate::special;
use crate::triage;
use crate::units;
use crate::verbs::{MILESTONE, VERBS, VerbDef};
use crate::wastedb_cmd;
use fwaste_core::CoreError;
use fwaste_core::authz::{
    ActionClass, AuthorityBasis, AuthzRefusal, AuthzRequest, Mandate, authorize, classify_verb,
    codes as authz_codes,
};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::registry::{NextDef, REFUSALS};
use fwaste_core::time::TxTime;
use fwaste_ledger::forecast_registry::ResolutionRecord;
use fwaste_ledger::journal;
use fwaste_ledger::{EffectKey, LedgerError, OccurrenceId};
use fwaste_verify::VerifyError;
use fwaste_wire::canonical::{diagnostic_text, from_strict_json, to_canonical_value};
use fwaste_wire::envelope::{
    Determinism, Envelope, ExitCode, FmtEnv1, NextAction, NextActionKind, World, check_as_of,
};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::Path;

/// The verbs this build implements, by id.
pub const BUILT: [&str; 59] = [
    "airspace.auf",
    "airspace.status",
    "claim.diff",
    "claim.fuse",
    "claim.lineage",
    "claim.show",
    "claim.why",
    "doctor",
    "effect.status",
    "forecast.leaderboard",
    "forecast.monitor",
    "forecast.register",
    "forecast.score",
    "forecast.show",
    "gate.status",
    "geo.snapshot.list",
    "geo.snapshot.show",
    "geo.time",
    "market.catchment.show",
    "market.paths",
    "owner.show",
    "quote.special",
    "receipt.export",
    "replay",
    "replay.diff",
    "robot-docs",
    "robot-docs.nouns",
    "robot-docs.refusals",
    "robot-docs.schema",
    "robot-docs.study",
    "robot-docs.tour",
    "robot-docs.units",
    "robot-docs.verb.list",
    "set.show",
    "site.search",
    "site.show",
    "source.drift",
    "source.rights",
    "source.sentinel",
    "source.snapshots",
    "source.status",
    "triage",
    "twin.bench",
    "twin.bench.plan",
    "twin.card.export",
    "twin.conflict.show",
    "twin.contradictions",
    "twin.forecast.register",
    "twin.link.review",
    "twin.link.stats",
    "twin.tasks",
    "units.convert",
    "wastedb.bundle.check",
    "wastedb.links",
    "wastedb.pack",
    "wastedb.parity",
    "wastedb.query",
    "wastedb.sidecar-share",
    "wastedb.upstream-diff",
];

const LIST: [&str; 4] = ["fwaste", "robot-docs", "verb", "list"];

pub(crate) fn envelope(verb: &str, as_of: &str, exit: ExitCode, result: Option<Value>) -> Envelope {
    Envelope {
        fmt: FmtEnv1,
        ok: exit == ExitCode::Ok,
        exit,
        verb: verb.to_string(),
        world: World::Sim,
        mandate: None,
        principal: None,
        plan_digest: None,
        as_of: as_of.to_string(),
        determinism: Determinism::Bitwise,
        result,
        refusals: Vec::new(),
        next_actions: Vec::new(),
        receipts: Vec::new(),
        no_claim: NoClaimFlags::NONE,
    }
}

pub(crate) fn usage(verb: &str, as_of: &str, why: String, next: Vec<NextAction>) -> Envelope {
    let mut e = envelope(verb, as_of, ExitCode::Usage, None);
    e.next_actions
        .push(NextAction::human(&diagnostic_text(why)));
    e.next_actions.extend(next);
    e
}

fn list_action(why: &str) -> NextAction {
    NextAction::cmd(&LIST, why)
}

fn parse_world(raw: Option<&str>) -> Result<World, String> {
    match raw {
        None | Some("sim") => Ok(World::Sim),
        Some("replay") => Ok(World::Replay),
        Some("shadow") => Ok(World::Shadow),
        Some("reality") => Ok(World::Reality),
        Some(other) => Err(format!(
            "--world takes one of sim, replay, shadow, reality, not {other:?}"
        )),
    }
}

fn stamp(
    mut env: Envelope,
    world: World,
    principal: Option<&str>,
    mandate: Option<&str>,
) -> Envelope {
    env.world = world;
    if env.principal.is_none() {
        env.principal = principal.map(str::to_string);
    }
    if env.mandate.is_none() {
        env.mandate = mandate.map(str::to_string);
    }
    say_what_is_missing(&mut env);
    env
}

/// The registry fixes the command a refusal points at, and some of those commands come with a later milestone (REF-301
/// names `mandate show`, M1). The command stays, and the line after it says that this build has no such command.
fn say_what_is_missing(env: &mut Envelope) {
    let actions = std::mem::take(&mut env.next_actions);
    for next in actions {
        let missing = missing_verb(&next);
        env.next_actions.push(next);
        if let Some(verb) = missing {
            env.next_actions.push(NextAction::human(&format!(
                "`fwaste {}` comes with {} and this build does not run it yet: work from the refusal's cause",
                verb.words.join(" "),
                verb.milestone
            )));
        }
    }
}

/// The registered verb a next action names, if this build does not run it.
fn missing_verb(next: &NextAction) -> Option<&'static VerbDef> {
    let (program, rest) = next.argv.split_first()?;
    if next.kind != NextActionKind::Cmd || program != "fwaste" {
        return None;
    }
    let (verb, _) = grammar::resolve(rest).ok()?;
    (!BUILT.contains(&verb.id)).then_some(verb)
}

pub(crate) fn is_sha256_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn load_mandate(
    path: &str,
    verb: &str,
    world: World,
    as_of: &str,
    principal: Option<&str>,
    portable: bool,
) -> Result<Mandate, Box<Envelope>> {
    let bytes = match read_review::input(path, portable) {
        Ok(b) => b,
        Err(e) => {
            let mut env = envelope(verb, as_of, ExitCode::MissingInput, None);
            let why = diagnostic_text(format!(
                "Could not read the mandate file {path:?} ({e}). Pass a valid JSON Charter mandate."
            ));
            env.next_actions.push(NextAction::human(&why));
            return Err(Box::new(stamp(env, world, principal, None)));
        }
    };
    from_strict_json(&bytes).map_err(|e| {
        Box::new(stamp(
            usage(
                verb,
                as_of,
                format!("--mandate {path:?} is not a valid Charter mandate JSON ({e})"),
                Vec::new(),
            ),
            world,
            principal,
            None,
        ))
    })
}

/// The call that `--help`, `-h` or a leading `help` stands for, so that none of the line's own words run: a verb's
/// schema and example, or the tour when it names no verb. Words that name a group or nothing registered go on alone,
/// and the answer to them lists what may follow.
fn help_page(rest: Vec<String>) -> Vec<String> {
    let asks = |w: &String| w == "--help" || w == "-h";
    let leads = rest.first().is_some_and(|w| w == "help");
    if !leads && !rest.iter().any(asks) {
        return rest;
    }
    let words: Vec<String> = rest
        .into_iter()
        .skip(usize::from(leads))
        .take_while(|w| !w.starts_with('-'))
        .collect();
    let page: &[&str] = match grammar::resolve(&words) {
        _ if words.is_empty() => &["tour"],
        Ok((verb, _)) => &["schema", "--verb", verb.id],
        Err(_) => return words,
    };
    std::iter::once("robot-docs")
        .chain(page.iter().copied())
        .map(str::to_string)
        .collect()
}

/// Apply the same rules to a bound call and to a proposed correction. Public
/// previews need no grant in a world that permits them. An attached grant
/// always constrains the caller, including on a preview or a public read.
fn authorize_call(req: &AuthzRequest<'_>) -> Result<(), AuthzRefusal> {
    if !req.action_class.permitted_in_world(req.world)
        || req.mandate.is_some()
        || matches!(
            req.action_class,
            ActionClass::SimCommit | ActionClass::Admin { .. } | ActionClass::ForecastRegister
        )
    {
        authorize(req)?;
    }
    Ok(())
}

fn clock_text(now: TxTime) -> String {
    now.to_rfc3339()
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
}

/// Decode the complete invocation before dispatch. Replacing an undecodable
/// byte could point at a different path or identify a different principal.
pub fn run_os(argv: impl Iterator<Item = std::ffi::OsString>, now: TxTime) -> Envelope {
    let args = argv
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>();
    match args {
        Ok(words) => run(&words, now),
        Err(_) => usage(
            "fwaste",
            &clock_text(now),
            "Pass every argument as valid UTF-8. Check the original path and caller before retrying.".into(),
            Vec::new(),
        ),
    }
}

/// Run one `fwaste` call (`argv` without the program name) at `now`.
pub fn run(argv: &[String], now: TxTime) -> Envelope {
    let now_text = clock_text(now);
    let (globals, rest) = match grammar::split_globals(argv) {
        Ok(x) => x,
        Err(e) => {
            // A malformed caller cannot be reconstructed as an anonymous one.
            let scoped = argv.iter().any(|arg| {
                matches!(
                    arg.split('=').next(),
                    Some("--world" | "--principal" | "--mandate")
                )
            });
            let next = if scoped {
                Vec::new()
            } else {
                vec![list_action("the registered verbs")]
            };
            return usage("fwaste", &now_text, e.message(None), next);
        }
    };
    let rest = help_page(rest);
    let world = match parse_world(globals.world.as_deref()) {
        Ok(w) => w,
        Err(why) => {
            return usage("fwaste", &now_text, why, Vec::new());
        }
    };
    // Every operation stamps the caller on its response. Validate the exact
    // identity before any effects, without choosing another spelling for it.
    let principal_opt = match globals.principal.as_deref() {
        Some(p) if p.trim().is_empty() || to_canonical_value(p).is_err() => {
            return stamp(
                usage(
                    "fwaste",
                    &now_text,
                    "Supply a nonempty --principal in Unicode NFC. Use the exact identity on the mandate if one applies.".to_string(),
                    Vec::new(),
                ),
                world,
                None,
                None,
            );
        }
        other => other,
    };
    let mandate_arg = globals.mandate.as_deref();
    let as_of = match &globals.as_of {
        Some(cut) if check_as_of(cut).is_err() => {
            return stamp(
                usage(
                    "fwaste",
                    &now_text,
                    format!("--as-of takes an instant written YYYY-MM-DDTHH:MM:SSZ, not {cut:?}"),
                    Vec::new(),
                ),
                world,
                principal_opt,
                None,
            );
        }
        Some(cut) => cut.clone(),
        None => now_text,
    };
    if globals.plan && globals.commit.is_some() {
        return stamp(
            usage(
                "fwaste",
                &as_of,
                "give --plan or --commit, not both".to_string(),
                Vec::new(),
            ),
            world,
            principal_opt,
            None,
        );
    }
    let (verb, used) = match grammar::resolve(&rest) {
        Ok(x) => x,
        Err(e) => {
            let env = stamp(unresolved(&rest, &e, &as_of), world, principal_opt, None);
            return recovery::early_actions(env, &globals, now.unix_seconds());
        }
    };

    // ADR-AUTH-01/02 (GATE-AUTH-01): classify every registered verb and enforce world boundaries before execution.
    let mut action_class = match classify_verb(verb.id, globals.commit.is_some()) {
        Some(cls) => cls,
        None => {
            return AuthzRefusal::new(
                authz_codes::REF_WORLD_DISALLOWS,
                format!("verb {:?} is unclassified by authz (fail-closed)", verb.id),
            )
            .envelope_with_context(
                verb.id,
                world,
                &as_of,
                None,
                principal_opt.map(str::to_string),
            );
        }
    };
    if let ActionClass::Admin { digest } = &mut action_class
        && let Some(commit_digest) = &globals.commit
    {
        *digest = commit_digest.clone();
    }
    // Authority is read at the real clock. `--as-of` cuts what a read sees in transaction time; it never moves the
    // instant a mandate is checked against, so an expired mandate cannot be backdated into force.
    let effective_now_secs = now.unix_seconds();
    let effective_principal = principal_opt.unwrap_or("local-agent");

    // Enforce world capability boundary immediately (INV-P3: 0 non-Sim effects admit in Shadow/Reality/Replay,
    // even for verbs registered for later milestones).
    if !action_class.permitted_in_world(world) {
        let err = authorize(&AuthzRequest {
            verb: verb.id,
            world,
            action_class,
            principal: effective_principal,
            mandate: None,
            authority_basis: AuthorityBasis::CharterMandate,
            prepared_by: None,
            requested_exposure: None,
            now_secs: effective_now_secs,
            receipt_world_for_reality_guard: None,
        })
        .expect_err("disallowed world action class must refuse");
        return err.envelope_with_context(
            verb.id,
            world,
            &as_of,
            None,
            principal_opt.map(str::to_string),
        );
    }

    let rank = |m: &str| grammar::milestone_rank(m).unwrap_or(usize::MAX);
    if rank(verb.milestone) > rank(MILESTONE) {
        let unavailable = stamp(
            Refusal::new(
                RefCode::Ref535,
                format!(
                    "`{}` is registered for {}; this build is at {MILESTONE}",
                    grammar::synopsis(verb),
                    verb.milestone
                ),
            )
            .with_arg("<m>", MILESTONE)
            .envelope(verb.id, &as_of),
            world,
            principal_opt,
            None,
        );
        return recovery::early_actions(unavailable, &globals, effective_now_secs);
    }
    if !BUILT.contains(&verb.id) {
        let env = stamp(not_built(verb, &as_of), world, principal_opt, None);
        return recovery::early_actions(env, &globals, effective_now_secs);
    }
    let call = match grammar::bind(verb, &rest[used..]) {
        Ok(c) => c,
        Err(e) => {
            return stamp(
                usage(verb.id, &as_of, e.message(Some(verb)), Vec::new()),
                world,
                principal_opt,
                None,
            );
        }
    };

    let portable_quote = verb.id == "quote.special" && read_review::applies(&call);
    if portable_quote && let Some(problem) = read_review::quote_inputs(&call, &globals, &as_of) {
        return stamp(problem, world, principal_opt, None);
    }
    // A plain link comparison is public. Saving a local assignment is a
    // governed Sim evidence request, never a change to the identity spine.
    let save_review = crate::link_cmd::saving(&call);
    let replay_review =
        verb.id == "twin.link.stats" && (call.has("--review") || call.has("--review-pin"));
    if (save_review && world != World::Sim)
        || (replay_review && !matches!(world, World::Sim | World::Replay))
    {
        return AuthzRefusal::new(
            authz_codes::REF_WORLD_DISALLOWS,
            "Save a link scenario only in Sim. Read it in Sim or Replay. Omit the review flags for the original comparison.",
        )
        .envelope_with_context(verb.id, world, &as_of, None, principal_opt.map(str::to_string));
    }

    // Load optional Charter mandate and run full authorization for governed actions or whenever a mandate is attached.
    let loaded_mandate = match mandate_arg {
        Some(path) => {
            match load_mandate(path, verb.id, world, &as_of, principal_opt, portable_quote) {
                Ok(m) => Some(m),
                Err(env) => return *env,
            }
        }
        None => None,
    };
    let mandate_id = loaded_mandate.as_ref().map(|m| m.id.as_str());
    let auth = AuthzRequest {
        verb: verb.id,
        world,
        action_class: action_class.clone(),
        principal: effective_principal,
        mandate: loaded_mandate.as_ref(),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: None,
        requested_exposure: None,
        now_secs: effective_now_secs,
        receipt_world_for_reality_guard: None,
    };
    let permission = if save_review {
        authorize(&auth).map(|_| ())
    } else {
        authorize_call(&auth)
    };
    let allowed = permission.and_then(|()| {
        if verb.id == "claim.show" && call.has("--monitor") {
            monitor::authorize_read(auth, "forecast.monitor")?;
        } else if verb.id == "replay" && call.has("--calibrate") {
            monitor::authorize_read(auth, "forecast.show")?;
        }
        Ok(())
    });
    if let Err(refusal) = allowed {
        return refusal.envelope_with_context(
            verb.id,
            world,
            &as_of,
            mandate_id.map(str::to_string),
            principal_opt.map(str::to_string),
        );
    }

    let caller = forecast::Caller {
        world,
        principal: effective_principal,
        mandate: loaded_mandate.as_ref(),
    };
    let context = ReadContext {
        globals: &globals,
        mandate: loaded_mandate.as_ref(),
        as_of: &as_of,
    };
    if verb.id == "forecast.score" && globals.as_of.is_some() {
        let next = resolve_run_dir(&call, &as_of)
            .ok()
            .map(|run| context.show_action(&run, Some(&as_of), None))
            .into_iter()
            .collect();
        return stamp(
            usage(
                verb.id,
                &as_of,
                "forecast score previews or commits a new resolution against the current ledger. For a historical score use forecast show <run> --as-known-at <t>.".to_owned(),
                next,
            ),
            world,
            principal_opt,
            mandate_id,
        );
    }

    if let Some(commit_digest) = &globals.commit {
        if !is_sha256_digest(commit_digest)
            && matches!(
                action_class,
                ActionClass::SimCommit | ActionClass::ForecastRegister
            )
        {
            return stamp(
                usage(
                    verb.id,
                    &as_of,
                    format!(
                        "--commit takes a plan digest formatted sha256:<64 lowercase hex>, not {commit_digest:?}"
                    ),
                    Vec::new(),
                ),
                world,
                principal_opt,
                mandate_id,
            );
        }
        if matches!(verb.id, "forecast.register" | "twin.forecast.register") {
            let out = forecast_register(
                &call,
                &globals,
                caller,
                now,
                &as_of,
                RegisterMode::Commit(commit_digest),
            );
            return stamp(out, world, principal_opt, mandate_id);
        }
        if verb.id == "forecast.score" {
            let out = forecast_score(&call, &globals, caller, now, &as_of, Some(commit_digest));
            return stamp(out, world, principal_opt, mandate_id);
        }
        if matches!(action_class, ActionClass::SimCommit) {
            let mut env = stamp(
                usage(
                    verb.id,
                    &as_of,
                    format!(
                        "`{}` passed Sim authorization with mandate {:?}, but this M0 build has no ledger commit \
                         actuator for it yet; drop --commit or use --plan",
                        verb.id,
                        mandate_id.unwrap_or("")
                    ),
                    Vec::new(),
                ),
                world,
                principal_opt,
                mandate_id,
            );
            env.plan_digest = Some(commit_digest.clone());
            return env;
        }
        return stamp(
            usage(
                verb.id,
                &as_of,
                format!(
                    "`{}` changes no ledger state and has no plan to commit; drop --commit",
                    verb.id
                ),
                Vec::new(),
            ),
            world,
            principal_opt,
            mandate_id,
        );
    }
    if verb.id == "receipt.export" {
        let out = receipt_export(&call, &globals, loaded_mandate.as_ref(), &as_of);
        return stamp(out, world, principal_opt, mandate_id);
    }
    if verb.id == "units.convert" {
        // Only a W0-originated refusal should offer reference-pack recovery.
        let out = units_convert(&call, context);
        return stamp(out, world, principal_opt, mandate_id);
    }
    if let Some(mut out) = evidence_read(&call, context, world) {
        w0::bind_recovery(&mut out, context, false);
        return stamp(out, world, principal_opt, mandate_id);
    }
    if matches!(verb.id, "airspace.auf" | "airspace.status") {
        let out = crate::airspace_cmd::read(&call, &globals, loaded_mandate.as_ref(), &as_of);
        return stamp(out, world, principal_opt, mandate_id);
    }
    if matches!(
        verb.id,
        "geo.snapshot.list"
            | "geo.snapshot.show"
            | "geo.time"
            | "market.paths"
            | "market.catchment.show"
    ) {
        let out = crate::geo_cmd::read(&call, context);
        return stamp(out, world, principal_opt, mandate_id);
    }
    let reference = verb.id == "wastedb.bundle.check" && call.has("--reference");
    let material_output = verb.id == "wastedb.pack" && call.has("--out");
    if verb.id == "wastedb.query" && call.flags.keys().any(|&name| name != "--closure") {
        let out = w0::lookup::run(&call, context);
        return stamp(out, world, principal_opt, mandate_id);
    }
    if verb.id == "wastedb.upstream-diff" && call.has("--source-inputs") && !call.has("--against") {
        return stamp(usage(verb.id, &as_of,
            "--source-inputs requires --against with the original W0 source directory, including its companion".into(),
            vec![]), world, principal_opt, mandate_id);
    }
    if verb.id == "wastedb.bundle.check" && call.has("--out") && !reference {
        return stamp(usage(verb.id, &as_of,
            "--out extracts a verified W0 reference into a new directory and requires --reference".into(),
            vec![w0::action(context)]), world, principal_opt, mandate_id);
    }
    // Plain replay has a syntax-only preview. An explicit review of a
    // monitor or supplied observations must reach the real read below.
    let calibration = verb.id == "replay"
        && ["--calibrate", "--calibration-pin", "--ledger-root"]
            .iter()
            .any(|f| call.has(f));
    let review_read = (globals.plan || call.has("--read-pin")) && read_review::applies(&call);
    if globals.plan
        && !matches!(verb.id, "quote.special" | "forecast.monitor")
        && !review_read
        && !calibration
        && !reference
        && !material_output
    {
        if matches!(verb.id, "forecast.register" | "twin.forecast.register") {
            let out = forecast_register(&call, &globals, caller, now, &as_of, RegisterMode::Plan);
            return stamp(out, world, principal_opt, mandate_id);
        }
        if verb.id == "forecast.score" {
            let out = forecast_score(&call, &globals, caller, now, &as_of, None);
            return stamp(out, world, principal_opt, mandate_id);
        }
        let plan = json!({"kind": "report", "plan": {"verbs": [verb.id], "effects": [], "admissions": []}});
        return stamp(
            envelope(verb.id, &as_of, ExitCode::Ok, Some(plan)),
            world,
            principal_opt,
            mandate_id,
        );
    }
    if let Some(out) = w0::matdb::run(&call, context) {
        return stamp(out, world, principal_opt, mandate_id);
    }
    let mut out = match verb.id {
        "triage" => triage::triage(world, loaded_mandate.as_ref(), &globals, &as_of),
        "doctor" => {
            let env = triage::doctor(world, &as_of);
            // A missing installation receives a reference check in bind_recovery.
            if env.refusals.is_empty() {
                context.finish(env)
            } else {
                env
            }
        }
        "robot-docs" => robot_docs_index(&call, &as_of),
        "robot-docs.tour" => envelope(call.verb.id, &as_of, ExitCode::Ok, Some(docs::tour())),
        "robot-docs.nouns" => envelope(call.verb.id, &as_of, ExitCode::Ok, Some(docs::nouns())),
        "robot-docs.study" => envelope(call.verb.id, &as_of, ExitCode::Ok, Some(docs::study())),
        "robot-docs.verb.list" => verb_list(&call, &as_of),
        "robot-docs.refusals" => refusals(&call, &as_of),
        "robot-docs.schema" => robot_docs_schema(&call, &as_of),
        "replay" => replay(&call, &globals, &as_of),
        "replay.diff" => replay_diff_cmd(&call, context, world),
        "effect.status" => effect_status_cmd(
            &call,
            effective_principal,
            loaded_mandate.as_ref(),
            now,
            &as_of,
        ),
        "forecast.show" => forecast_show(&call, context),
        "forecast.monitor" => forecast_monitor(&call, context, world),
        "forecast.register" | "twin.forecast.register" => forecast_register(
            &call,
            &globals,
            caller,
            now,
            &as_of,
            RegisterMode::RequirePlanOrCommit,
        ),
        "forecast.score" => forecast_score(&call, &globals, caller, now, &as_of, None),
        "forecast.leaderboard" => forecast_leaderboard(&call, context),
        "gate.status" => gate_status(&call, &as_of),
        // Hash the profile bytes in both phases, even when a different
        // file with the same prices would produce an identical card.
        "quote.special" => quote_special(&call, &as_of, globals.plan || review_read),
        "robot-docs.units" => envelope(call.verb.id, &as_of, ExitCode::Ok, Some(units::docs())),
        "wastedb.pack" => wastedb_result(call.verb.id, &as_of, wastedb_cmd::pack()),
        "wastedb.parity" => wastedb_result(call.verb.id, &as_of, wastedb_cmd::parity()),
        "wastedb.bundle.check" if reference => wastedb_result(
            call.verb.id,
            &as_of,
            w0::reference(call.flag("--out"), globals.plan),
        ),
        "wastedb.bundle.check" => wastedb_result(call.verb.id, &as_of, wastedb_cmd::bundle_check()),
        "wastedb.sidecar-share" => {
            wastedb_result(call.verb.id, &as_of, wastedb_cmd::sidecar_share())
        }
        "wastedb.links" => wastedb_result(call.verb.id, &as_of, wastedb_cmd::links()),
        "wastedb.query" => wastedb_result(
            call.verb.id,
            &as_of,
            wastedb_cmd::query(call.has("--closure")),
        ),
        "wastedb.upstream-diff" => {
            wastedb_result(call.verb.id, &as_of, wastedb_cmd::upstream_diff())
        }
        other => unreachable!("{other} is in BUILT without a handler"),
    };
    if context_flags(&globals).next().is_some()
        && matches!(verb.id, "robot-docs" | "robot-docs.schema" | "gate.status")
    {
        out = context.finish(out);
    }
    w0::bind_recovery(&mut out, context, reference);
    if review_read {
        out = read_review::finish(&call, context, world, out);
    }
    stamp(out, world, principal_opt, mandate_id)
}

/// Preview the same pinned evidence that the read will use. Keep refusal
/// witnesses and recovery intact. A successful preview is neither a copy
/// of the report nor a grant to skip checks on a subsequent invocation.
fn evidence_read(call: &Call, context: ReadContext<'_>, world: World) -> Option<Envelope> {
    let ReadContext { globals, as_of, .. } = context;
    let verb = call.verb.id;
    let read = match verb {
        "claim.show" | "claim.why" | "claim.lineage" | "claim.diff" | "claim.fuse" => {
            // Claims resolve an optional store and pin. They also bind their own recovery.
            return Some(claim_read(call, context, world));
        }
        "site.search"
        | "site.show"
        | "set.show"
        | "owner.show"
        | "twin.bench"
        | "twin.bench.plan"
        | "twin.card.export"
        | "twin.conflict.show"
        | "twin.contradictions"
        | "twin.link.review"
        | "twin.link.stats"
        | "twin.tasks" => crate::site_cmd::read(call, context),
        "source.status" | "source.snapshots" | "source.drift" | "source.rights"
        | "source.sentinel" => crate::source_cmd::read(call, as_of),
        _ => return None,
    };
    if read.ok && crate::link_cmd::saving(call) {
        return Some(crate::link_cmd::follow(call, context, read));
    }
    if !globals.plan || !read.ok {
        return Some(context.finish(read));
    }
    if verb == "twin.card.export" {
        // A different valid card can appear at the same path between preview and write.
        let mut env = context.finish(read);
        let pin = env
            .result
            .as_ref()
            .and_then(|r| r["plan"]["out_pin"].as_str())
            .expect("a successful export preview records the destination");
        let mut request = call.clone();
        request.flags.insert("--out-pin", Some(pin.to_owned()));
        env.next_actions.push(repeat_action(
            &request, globals, Some(as_of), false,
            "Write this redacted card if the inputs and destination still match the preview. Compare the digest before sharing.",
        ));
        return Some(env);
    }
    Some(evidence_plan(call, globals, as_of))
}

fn evidence_plan(call: &Call, globals: &Globals, as_of: &str) -> Envelope {
    let verb = call.verb.id;
    let mut plan = json!({"verbs":[verb],"effects":[],"admissions":[],"commit_supported":false,
        "pin":call.flag("--pin"),"ready":true,"expected_exit":0,"expected_refusals":[]});
    if let Some(pin) = call.flag("--cards-pin") {
        plan["cards_pin"] = json!(pin);
    }
    if let Some(pin) = call.flag("--review-pin") {
        plan["review_pin"] = json!(pin);
    }
    if verb == "claim.show" && call.has("--monitor") {
        plan["verbs"] = json!([verb, "forecast.monitor"]);
        plan["monitor_pin"] = json!(call.flag("--monitor-pin"));
        plan["ledger_root"] = json!(call.flag("--ledger-root"));
    }
    let mut env = envelope(
        verb,
        as_of,
        ExitCode::Ok,
        Some(json!({"kind":"report","plan":plan})),
    );
    env.next_actions.push(repeat_action(
        call,
        globals,
        Some(as_of),
        false,
        if verb == "units.convert" && !call.has("--density") {
            "Convert the stated quantity on the checked basis."
        } else {
            "Recheck the pins and read the same evidence at this cut."
        },
    ));
    env
}

/// The review and its follow-up use a transaction cut, not the global
/// observation date. With no explicit monitor cut, the root still pins HEAD.
fn ledger_read_plan(
    call: &Call,
    globals: &Globals,
    as_of: &str,
    root: &str,
    pin: &str,
) -> Envelope {
    let mut request = call.clone();
    let mut plan = json!({
        "verbs": [call.verb.id], "effects": [], "admissions": [],
        "ready": true, "commit_supported": false, "expected_exit": 0,
        "expected_refusals": [], "as_known_at": call.flag("--as-known-at"),
        "ledger_root": root,
    });
    let flag = if call.verb.id == "replay" {
        plan["verbs"] = json!(["replay", "forecast.show"]);
        plan["calibration_pin"] = json!(pin);
        plan["observation_source"] = json!("caller_supplied");
        plan["admission_verified"] = json!(false);
        "--calibration-pin"
    } else {
        plan["monitor_pin"] = json!(pin);
        "--monitor-pin"
    };
    request.flags.insert(flag, Some(pin.to_owned()));
    request.flags.insert("--ledger-root", Some(root.to_owned()));
    let mut env = envelope(
        call.verb.id,
        as_of,
        ExitCode::Ok,
        Some(json!({"kind":"report", "plan":plan})),
    );
    env.next_actions.push(repeat_action(
        &request,
        globals,
        None,
        false,
        "Recheck the reviewed input and journal prefix, then read the result at the same cut.",
    ));
    env
}

fn wastedb_result(
    verb: &str,
    as_of: &str,
    res: Result<Value, fwaste_core::wastedb::WastedbRefusal>,
) -> Envelope {
    match res {
        Ok(val) => envelope(verb, as_of, ExitCode::Ok, Some(val)),
        Err(refusal) => refusal.envelope(verb, as_of),
    }
}

/// A verb of this milestone that has no handler yet.
fn not_built(verb: &VerbDef, as_of: &str) -> Envelope {
    usage(
        verb.id,
        as_of,
        format!(
            "`{}` is registered for {} (plan §{}) and this build does not implement it yet",
            grammar::synopsis(verb),
            verb.milestone,
            verb.section
        ),
        vec![list_action(
            "the verbs this build implements are marked built",
        )],
    )
}

fn unresolved(rest: &[String], e: &ParseError, as_of: &str) -> Envelope {
    let (words, next) = match e {
        ParseError::UnknownWord {
            after,
            did_you_mean: Some(s),
            ..
        } => {
            // Only the word the parser rejected. An id or path can spell it too.
            let mut argv = vec!["fwaste"];
            argv.extend(rest.iter().map(String::as_str));
            argv[1 + after.len()] = s;
            (
                after.clone(),
                vec![NextAction::cmd(&argv, &format!("did you mean `{s}`?"))],
            )
        }
        ParseError::UnknownWord { after, .. } => (after.clone(), Vec::new()),
        ParseError::Incomplete { words, .. } => (words.clone(), Vec::new()),
        _ => (Vec::new(), Vec::new()),
    };
    let verb = if words.is_empty() {
        "fwaste".to_string()
    } else {
        words.join(".")
    };
    let mut next = next;
    next.push(list_action("the registered verbs"));
    usage(&verb, as_of, e.message(None), next)
}

fn verb_json(v: &VerbDef) -> Value {
    json!({
        "id": v.id,
        "command": grammar::synopsis(v),
        "milestone": v.milestone,
        "section": v.section,
        "built": BUILT.contains(&v.id),
    })
}

/// `fwaste robot-docs verb list [--milestone <m>]`: the verbs registered by milestone `m` (default: this build's).
fn verb_list(call: &Call, as_of: &str) -> Envelope {
    let m = call.flag("--milestone").unwrap_or(MILESTONE);
    let Some(limit) = grammar::milestone_rank(m) else {
        return usage(
            call.verb.id,
            as_of,
            format!(
                "--milestone takes one of {}, not {m:?}",
                grammar::MILESTONES.join(", ")
            ),
            Vec::new(),
        );
    };
    let verbs: Vec<Value> = VERBS
        .iter()
        .filter(|v| grammar::milestone_rank(v.milestone).is_some_and(|r| r <= limit))
        .map(verb_json)
        .collect();
    let result = json!({
        "kind": "report",
        "milestone": m,
        "build_milestone": MILESTONE,
        "registered": verbs.len(),
        "built": verbs.iter().filter(|v| v["built"] == true).count(),
        "verbs": verbs,
    });
    envelope(call.verb.id, as_of, ExitCode::Ok, Some(result))
}

fn ledger_failure(verb: &str, as_of: &str, e: LedgerError) -> Envelope {
    match e {
        LedgerError::Refused(r) => r.envelope(verb, as_of),
        LedgerError::Usage(why) => usage(verb, as_of, why, Vec::new()),
        other => {
            let mut env = envelope(verb, as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&format!(
                "the run could not be read ({other}); check the path names a ledger directory"
            )));
            env
        }
    }
}

/// The transaction-time cut of a ledger read: `--as-known-at <t>` (INV-P13), or none for every commit. A ledger read
/// takes no `--as-of`, so one flag means the cut wherever a ledger is read.
fn known_at_cut(
    call: &Call,
    globals: &Globals,
    as_of: &str,
) -> Result<Option<TxTime>, Box<Envelope>> {
    let id = call.verb.id;
    if globals.as_of.is_some() {
        return Err(Box::new(usage(
            id,
            as_of,
            format!(
                "`{}` cuts transaction time with --as-known-at <t>; it takes no --as-of",
                grammar::synopsis(call.verb)
            ),
            Vec::new(),
        )));
    }
    match call.flag("--as-known-at") {
        None => Ok(None),
        Some(t) => TxTime::parse(t).map(Some).map_err(|_| {
            Box::new(usage(
                id,
                as_of,
                format!("--as-known-at takes an instant written YYYY-MM-DDTHH:MM:SSZ, not {t:?}"),
                Vec::new(),
            ))
        }),
    }
}

fn context_flags(g: &Globals) -> impl Iterator<Item = (&'static str, &str)> {
    [
        ("--world", g.world.as_deref()),
        ("--principal", g.principal.as_deref()),
        ("--mandate", g.mandate.as_deref()),
    ]
    .into_iter()
    .filter_map(|(flag, value)| Some((flag, value?)))
}

/// `fwaste forecast show <run> [--forecast <key>] [--as-known-at <t>]` ([`forecast::show`]).
fn forecast_show(call: &Call, context: ReadContext<'_>) -> Envelope {
    let ReadContext { globals, as_of, .. } = context;
    let cut = match known_at_cut(call, globals, as_of) {
        Ok(c) => c.unwrap_or(forecast::HEAD),
        Err(env) => return *env,
    };
    let only = match forecast_key(call, context) {
        Ok(k) => k,
        Err(env) => return *env,
    };
    forecast_result(
        call,
        context,
        forecast::show(Path::new(&call.args[0]), cut, only.as_ref()),
    )
}

fn forecast_key(call: &Call, context: ReadContext<'_>) -> Result<Option<EffectKey>, Box<Envelope>> {
    call.flag("--forecast")
        .map(EffectKey::parse)
        .transpose()
        .map_err(|e| {
            Box::new(usage(
                call.verb.id,
                context.as_of,
                format!("--forecast takes a registration key, <occurrence>:sha256:<hex>: {e}"),
                vec![context.show_action(&call.args[0], call.flag("--as-known-at"), None)],
            ))
        })
}

fn forecast_result(
    call: &Call,
    context: ReadContext<'_>,
    result: Result<Shown, LedgerError>,
) -> Envelope {
    let id = call.verb.id;
    let as_of = context.as_of;
    match result {
        Err(e) => ledger_failure(id, as_of, e),
        Ok(Shown::Report(r)) => envelope(id, as_of, ExitCode::Ok, Some(r)),
        Ok(Shown::NoSuchForecast(k)) => {
            let mut env = envelope(id, as_of, ExitCode::MissingInput, None);
            let mut next = context.show_action(&call.args[0], call.flag("--as-known-at"), None);
            if next.kind == NextActionKind::Cmd {
                next.why = format!("No forecast {k} at this cut. List the forecasts visible then.");
            }
            env.next_actions.push(next);
            env
        }
    }
}

/// `fwaste gate status [--milestone <m>] [--records <dir> --trust <file>]` (plan §50.4): the read-only view of the
/// gate register and of the records that count for it ([`fwaste_verify::gates::gates_view`], BD-008). Without
/// records it lists the register or one milestone's rows. With `--selected`, verify the exact approved replies
/// against all supplied runs, including later failures.
fn gate_status(call: &Call, as_of: &str) -> Envelope {
    use fwaste_verify::gates::{Trust, gates_envelope};
    let id = call.verb.id;
    let register = || {
        vec![NextAction::cmd(
            &["fwaste", "gate", "status"],
            "the gate register without records",
        )]
    };
    let trust = match (call.flag("--records"), call.flag("--trust")) {
        (None, None) => None,
        (Some(dir), Some(file)) => {
            match std::fs::read(file)
                .map_err(|e| e.to_string())
                .and_then(|b| Trust::parse(&b))
            {
                Ok(t) => Some((Path::new(dir), t)),
                Err(e) => return usage(id, as_of, format!("--trust {file}: {e}"), register()),
            }
        }
        _ => {
            return usage(
                id,
                as_of,
                "--records <dir> and --trust <file> go together: records are checked against the trust file"
                    .into(),
                register(),
            );
        }
    };
    match gates_envelope(
        id,
        as_of,
        call.flag("--milestone"),
        trust.as_ref().map(|(d, t)| (*d, t)),
        call.flag("--selected").map(Path::new),
    ) {
        Ok(env) => env,
        Err(VerifyError::Refused(r)) => r.envelope(id, as_of),
        Err(VerifyError::Usage(why)) => usage(id, as_of, why, register()),
    }
}

/// `fwaste forecast monitor <run> --monitor <file> [--forecast <key>] [--as-known-at <t>]`.
/// A monitored claim can also pin the input file and ledger prefix for this view.
fn forecast_monitor(call: &Call, context: ReadContext<'_>, world: World) -> Envelope {
    let ReadContext { globals, as_of, .. } = context;
    let cut = match known_at_cut(call, globals, as_of) {
        Ok(c) => c.unwrap_or(forecast::HEAD),
        Err(env) => return *env,
    };
    let key = match forecast_key(call, context) {
        Ok(k) => k,
        Err(env) => return *env,
    };
    let (m, pin) = match monitor::load(call, as_of) {
        Ok(loaded) => loaded,
        Err(env) => return *env,
    };
    let run = Path::new(&call.args[0]);
    let report = match key {
        Some(key) => forecast::monitor_for(run, cut, &m, key, world),
        None => forecast::monitor(run, cut, &m).map(Shown::Report),
    };
    let mut env = forecast_result(call, context, report);
    if env.ok
        && let Some(result) = &mut env.result
    {
        let Some(root) = result["ledger_root"].as_str() else {
            return monitor::mismatch(call.verb.id, as_of, "monitor ledger prefix");
        };
        if call.flag("--ledger-root").is_some_and(|want| root != want) {
            return monitor::mismatch(call.verb.id, as_of, "ledger prefix matching --ledger-root");
        }
        if globals.plan {
            return ledger_read_plan(call, globals, as_of, root, &pin);
        }
        result["monitor_pin"] = json!(pin);
        env.next_actions.push(context.show_action(
            &call.args[0],
            call.flag("--as-known-at"),
            call.flag("--forecast"),
        ));
    }
    env
}

struct CalibrationRead {
    pin: String,
    result: fwaste_ledger::bitemporal::CalibrationResult,
}

fn calibration_bytes(path: &str) -> Result<Vec<u8>, LedgerError> {
    use std::io::Read;
    const LIMIT: u64 = 8 * 1024 * 1024;
    let input = std::fs::File::open(path)
        .map_err(|e| LedgerError::Io(format!("calibration input {path:?}: {e}")))?;
    let mut bytes = Vec::new();
    input
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| LedgerError::Io(format!("calibration input {path:?}: {e}")))?;
    if bytes.len() as u64 > LIMIT {
        return Err(LedgerError::Usage(
            "--calibrate takes one JSON request of at most 8 MiB".into(),
        ));
    }
    Ok(bytes)
}

fn parse_calibration(
    path: &str,
    bytes: &[u8],
) -> Result<fwaste_ledger::bitemporal::CalibrationRequest, LedgerError> {
    from_strict_json(bytes).map_err(|e| {
        // Give the reader a stable repair, without quoting an observation's
        // value in a transcript. Keep ordinary syntax diagnostics precise.
        if e.detail.starts_with("duplicate key ") {
            return LedgerError::Usage("Use each JSON key once in the calibration request.".into());
        }
        if from_strict_json::<Value>(bytes).is_ok_and(|input| {
            input["observations"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["value"].is_number()))
        }) {
            return LedgerError::Usage("Write each calibration value as a decimal string.".into());
        }
        LedgerError::Usage(format!("invalid calibration input {path:?}: {e}"))
    })
}

/// Use the same bytes for the pin and the request, and the same journal
/// prefix for the calibration and its records. Never open a writer.
fn replay_at(
    call: &Call,
    as_of: &str,
    run: &Path,
    cut: TxTime,
) -> Result<(journal::KnownAt, Option<CalibrationRead>), Box<Envelope>> {
    use fwaste_ledger::bitemporal::{BitemporalCut, replay_calibration};
    let id = call.verb.id;
    let failure = |e| Box::new(ledger_failure(id, as_of, e));
    let Some(path) = call.flag("--calibrate") else {
        return journal::replay_at(run, cut)
            .map(|prefix| (prefix, None))
            .map_err(failure);
    };
    let bytes = calibration_bytes(path).map_err(failure)?;
    let pin = format!("sha256:{:x}", Sha256::digest(&bytes));
    if call
        .flag("--calibration-pin")
        .is_some_and(|want| want != pin)
    {
        return Err(Box::new(monitor::mismatch(
            id,
            as_of,
            "calibration file matching --calibration-pin",
        )));
    }
    let request = parse_calibration(path, &bytes).map_err(failure)?;
    let (prefix, result) =
        replay_calibration(run, BitemporalCut::new(cut), request).map_err(failure)?;
    if call
        .flag("--ledger-root")
        .is_some_and(|want| want != prefix.head.0.to_string())
    {
        return Err(Box::new(monitor::mismatch(
            id,
            as_of,
            "ledger prefix matching --ledger-root",
        )));
    }
    Ok((prefix, Some(CalibrationRead { pin, result })))
}

/// The series describes the aggregate. Keep the amounts inside that one
/// claim, distinct from the journal and from the caller's admission flags.
fn calibration_claim(c: &fwaste_ledger::bitemporal::CalibrationResult) -> Value {
    use fwaste_core::claim::{Estimation, KnowledgeStatus};

    json!({
        "cut": c.cut.to_rfc3339(),
        "ledger_head": c.ledger_head,
        "snapshot_digest": c.snapshot_digest,
        "source": c.series.source,
        "entity": c.series.entity,
        "measurand": c.series.measurand,
        "basis": {"unit":c.total.unit(), "quantity":c.total.basis()},
        "evidence": {"class":"derived", "derivation":"calibration.visible_total_and_mean"},
        "knowledge": KnowledgeStatus::observed(Estimation::Estimated),
        "calibration_window": c.calibration_window,
        "validation_window": c.validation_window,
        "sample_count": c.sample_count,
        "total": c.total,
        "mean_lo": c.mean_lo,
        "mean_hi": c.mean_hi,
        "exact_mean": c.exact_mean,
    })
}

/// `fwaste replay <run> [--as-known-at <t>] [--calibrate <file>]`: re-derive every committed root of the ledger at `<run>` and re-hash
/// every stored payload (INV-LEDGER-2), or, with `--as-known-at`, list what the ledger held at that cut (INV-P13).
fn replay(call: &Call, globals: &Globals, as_of: &str) -> Envelope {
    let id = call.verb.id;
    let cut = match known_at_cut(call, globals, as_of) {
        Ok(c) => c,
        Err(env) => return *env,
    };
    let run = Path::new(&call.args[0]);
    let calibration = call.flag("--calibrate");
    if calibration.is_none() && (call.has("--calibration-pin") || call.has("--ledger-root")) {
        return usage(
            id,
            as_of,
            "replay uses --calibration-pin and --ledger-root only with --calibrate and --as-known-at".into(),
            Vec::new(),
        );
    }
    if calibration.is_some() && cut.is_none() {
        return usage(
            id,
            as_of,
            "--calibrate requires an explicit --as-known-at <t>".into(),
            Vec::new(),
        );
    }
    match (cut, call.flag("--as-known-at")) {
        (Some(cut), Some(t)) => match replay_at(call, as_of, run, cut) {
            Err(env) => *env,
            Ok((k, calibration)) => {
                if globals.plan
                    && let Some(input) = &calibration
                {
                    return ledger_read_plan(
                        call,
                        globals,
                        as_of,
                        &k.head.0.to_string(),
                        &input.pin,
                    );
                }
                let records: Vec<Value> = k
                    .records
                    .iter()
                    .map(|(b, root)| {
                        json!({
                            "seq": b.seq,
                            "occurrence": b.occurrence.hex(),
                            "kind": b.kind,
                            "world": b.world,
                            "cell": b.cell,
                            "valid_start": b.valid_start.to_string(),
                            "valid_end": b.valid_end.to_string(),
                            "tx_time": TxTime::from_unix_seconds(b.tx_time).to_rfc3339(),
                            "root": root.0.to_string(),
                        })
                    })
                    .collect();
                let mut result = json!({
                    "kind": "report",
                    "run": call.args[0],
                    "as_known_at": t,
                    "entries": records.len(),
                    "head": k.head.0.to_string(),
                    "records": records,
                });
                if let Some(calibration) = calibration {
                    result["calibration"] = calibration_claim(&calibration.result);
                    result["observation_source"] = json!("caller_supplied");
                    result["admission_verified"] = json!(false);
                }
                envelope(id, as_of, ExitCode::Ok, Some(result))
            }
        },
        _ => match journal::replay(run, true) {
            Err(e) => ledger_failure(id, as_of, e),
            Ok(report) => match report.check() {
                Err(r) => r.envelope(id, as_of),
                Ok(()) => {
                    let result = json!({
                        "kind": "report",
                        "run": call.args[0],
                        "determinism": "bitwise",
                        "entries": report.entries,
                        "head": report.head.0.to_string(),
                        "torn_tail_bytes": report.torn_tail_bytes,
                        "payloads_verified": report.payloads_verified,
                        "payloads_expired": report.payloads_expired,
                    });
                    envelope(id, as_of, ExitCode::Ok, Some(result))
                }
            },
        },
    }
}

/// `fwaste robot-docs refusals`: every registered refusal code with its exit, condition and next action. A command
/// next action also says which verb it names and whether this build runs that verb.
fn refusals(call: &Call, as_of: &str) -> Envelope {
    let codes: Vec<Value> = REFUSALS
        .iter()
        .map(|r| {
            let next = match r.next {
                NextDef::Human { text } => json!({"kind": "human", "text": text}),
                NextDef::Cmd { argv, text } => {
                    let verb = match argv.split_first() {
                        Some((&"fwaste", rest)) => {
                            let rest: Vec<String> = rest.iter().map(|a| a.to_string()).collect();
                            grammar::resolve(&rest).ok().map(|(v, _)| v)
                        }
                        _ => None,
                    };
                    let built = verb.filter(|v| BUILT.contains(&v.id));
                    json!({
                        "kind": "cmd",
                        "argv": argv,
                        "text": text,
                        "verb": verb.map(|v| v.id),
                        "built": built.is_some(),
                        "template": built.map(|v| recovery::template(r.code, v, argv)),
                    })
                }
            };
            json!({
                "code": format!("FWASTE-REF-{:03}", r.code),
                "exit": r.exit,
                "part": r.part,
                "condition": r.condition,
                "next": next,
            })
        })
        .collect();
    let built = codes.iter().filter(|c| c["next"]["built"] == true).count();
    let human = codes
        .iter()
        .filter(|c| c["next"]["kind"] == "human")
        .count();
    let result = json!({
        "kind": "report",
        "registered": codes.len(),
        "cmd_next_actions": codes.iter().filter(|c| c["next"]["kind"] == "cmd").count(),
        "human_next_actions": human,
        "human_limit": codes.len() / 4,
        "within_human_limit": human <= codes.len() / 4,
        // Preserve the original field for clients. Only executing a real incident earns gate credit.
        "runnable_next_actions": built,
        "runnable_next_actions_scope": "Registered command actions whose verb has a handler. Bind each <input> in next.template. This count does not measure successful recoveries.",
        "refusals": codes,
    });
    envelope(call.verb.id, as_of, ExitCode::Ok, Some(result))
}

/// `fwaste receipt export <run> --out <dir>` (IW-10): write the ledger at `<run>` as a portable bundle, check it with
/// the offline verifier, and point the auditor at `fwaste-verify bundle <dir>`.
fn receipt_export(
    call: &Call,
    globals: &Globals,
    grant: Option<&Mandate>,
    as_of: &str,
) -> Envelope {
    let id = call.verb.id;
    let run = call.args[0].as_str();
    let out = call.flag("--out").expect("--out is a required flag");
    if let Some(cut) = globals.as_of.as_deref() {
        let next = if grant.is_some_and(|g| !g.allowed_verbs.iter().any(|v| v == "replay")) {
            NextAction::human(
                "Ask the charter owner for replay access to inspect the historical cut.",
            )
        } else {
            context_action(
                globals,
                &["replay", run],
                &[("--as-known-at", cut)],
                "Read the journal at this cut without exporting later receipts.",
            )
        };
        return usage(id, as_of,
            "receipt export covers the entire committed prefix and cannot take --as-of. Use replay --as-known-at for a historical read.".into(),
            vec![next],
        );
    }
    if globals.plan {
        let report = match export::preview(Path::new(run), Path::new(out)) {
            Ok(report) => report,
            Err(e) => return ledger_failure(id, as_of, e),
        };
        let result = json!({
            "kind": "report",
            "plan": {
                "verbs": [id], "effects": [], "admissions": [], "commit_supported": false,
                "run": run, "destination": out, "written": false,
                "head": report.head.0.to_string(), "journal_entries": report.entries,
                "receipts": report.entries, "torn_tail_bytes": report.torn_tail_bytes,
                "payloads_verified": report.payloads_verified, "payloads_expired": report.payloads_expired,
            },
        });
        let mut env = envelope(id, as_of, ExitCode::Ok, Some(result));
        env.next_actions.push(repeat_action(
            call, globals, None, false,
            "Write and verify the current prefix after checking the destination again. A later commit can change the head. Compare the returned head before sharing.",
        ));
        return env;
    }
    match export::export_pinned(Path::new(run), Path::new(out)) {
        Ok((report, pin)) => {
            let mut result = report.to_json();
            result["run"] = json!(call.args[0]);
            result["bundle"] = json!(out);
            result["portable_check"] = json!(NextAction::cmd(
                &["fwaste-verify", "bundle", ".", "--receipt-pin", &pin],
                "From inside the received directory, check all receipts against the sender's reviewed manifest. Obtain this pin separately from the bundle.",
            ));
            result["manifest_digest"] = json!(pin);
            let mut env = envelope(id, as_of, ExitCode::Ok, Some(result));
            env.next_actions.push(recovery::bundle_check(out));
            env
        }
        Err(ExportError::Ledger(e)) => ledger_failure(id, as_of, e),
        Err(ExportError::Verify(VerifyError::Refused(r))) => r.envelope(id, as_of),
        Err(ExportError::Verify(VerifyError::Usage(why)) | ExportError::Io(why)) => {
            let mut env = envelope(id, as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&format!(
                "the bundle at {out} could not be written or read back ({why})"
            )));
            env
        }
    }
}

/// Evaluate the conversion even for a preview. Bind the next read to
/// the very bundle that supplied the density and its uncertainty.
fn units_convert(call: &Call, context: ReadContext<'_>) -> Envelope {
    let as_of = context.as_of;
    let id = call.verb.id;
    let from = call.flag("--from").expect("--from is a required flag");
    let to = call.flag("--to").expect("--to is a required flag");
    let density = call.flag("--density");
    let pin = call.flag("--pin");
    if pin.is_some() && density.is_none() {
        return usage(id, as_of, "--pin requires --density".into(), vec![]);
    }
    if let Err(why) = w0::check_pin(pin) {
        return usage(id, as_of, why.into(), vec![]);
    }
    let operands =
        units::parse_quantity(from).and_then(|q| units::parse_basis(to).map(|basis| (q, basis)));
    let mut request = call.clone();
    let out = match (operands, density) {
        (Err(e), _) => Err(units::ConvertError::Core(e)),
        (Ok((q, basis)), Some(claim)) if q.unit.needs_density(basis.0) => {
            let bundle = match w0::load_for_read(id, context, pin) {
                Ok(bundle) => bundle,
                Err(env) => return *env,
            };
            let result = units::convert_via_wastedb_density(&q, basis, claim, &bundle);
            request.flags.insert("--pin", Some(bundle.bundle_digest));
            result
        }
        (Ok((q, basis)), _) => {
            units::convert(&q, basis, density).map_err(units::ConvertError::Core)
        }
    };
    let env = match out {
        Ok(_) if context.globals.plan => return evidence_plan(&request, context.globals, as_of),
        Ok(claim) => envelope(id, as_of, ExitCode::Ok, Some(claim)),
        Err(units::ConvertError::Core(CoreError::Refused(r))) => r.envelope(id, as_of),
        // A core qualifier error and a rejected W0 row can share a refusal
        // code. Only the latter should direct the caller to the pack.
        Err(units::ConvertError::Wastedb(r)) => {
            let mut env = r.envelope(id, as_of);
            w0::bind_recovery(&mut env, context, false);
            return env;
        }
        Err(units::ConvertError::Core(e)) => usage(
            id,
            as_of,
            e.to_string(),
            vec![NextAction::cmd(
                &["fwaste", "robot-docs", "units"],
                "the units, qualifiers and examples",
            )],
        ),
    };
    if context_flags(context.globals).next().is_some() {
        context.finish(env)
    } else {
        env
    }
}

/// `fwaste quote special --profile <file>` (§4.3 J2; BD-084a): the E124 special-waste card in closed form, from a
/// profile file. `--site` names a site whose AUF set and λ are read from the twin at M1 (BD-084); at M0 the profile
/// carries them.
fn quote_special(call: &Call, as_of: &str, plan: bool) -> Envelope {
    let id = call.verb.id;
    if call.has("--site") {
        return usage(
            id,
            as_of,
            "--site reads a site's AUF set and λ from the twin, which arrives at M1 (BD-084); at M0 put \
             auf_st_per_cy and displaced_contribution_per_cy in the profile file"
                .to_string(),
            Vec::new(),
        );
    }
    let path = call
        .flag("--profile")
        .expect("--profile is a required flag");
    let example = path == PROFILE.name;
    let input = if example {
        Ok(PROFILE.text.as_bytes().to_vec())
    } else {
        read_review::input(path, read_review::applies(call))
    };
    let bytes = match input {
        Ok(b) => b,
        Err(e) => {
            let mut env = envelope(id, as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&format!(
                "the profile file {path} could not be read ({e})"
            )));
            return env;
        }
    };
    match special::price(&bytes, call.flag("--annual-cy"), as_of) {
        Ok((mut result, next)) => {
            if example {
                result["example"] =
                    json!({"scope": "synthetic", "name": path, "profile_sha256": PROFILE.pin()});
            }
            if plan {
                // Preparation has the same evidence requirements and set-valued
                // verdict as the card. No effect or commit token exists at M0.
                result["plan"] = json!({
                    "verbs": [id], "effects": [], "admissions": [], "commit_supported": false,
                    "profile_sha256": format!("sha256:{:x}", Sha256::digest(&bytes)),
                });
            }
            let mut env = envelope(id, as_of, ExitCode::Ok, Some(result));
            env.next_actions = next;
            env
        }
        Err(special::CardError::Refused(r)) => special::refusal(&r, as_of),
        Err(special::CardError::Usage(why)) => usage(id, as_of, why, Vec::new()),
    }
}

/// The worlds a run can be in (§12). This M0 build executes only in `Sim` while enforcing `ADR-AUTH-01`
/// world boundaries on `--world replay|shadow|reality`.
const WORLDS: [World; 4] = [World::Sim, World::Replay, World::Shadow, World::Reality];

/// `fwaste robot-docs`: where an agent starts (BET-5). The worlds, the grammar, the verbs registered by this build's
/// milestone grouped by their first word, every `robot-docs` topic and whether this build has it, and the refusal
/// count. Everything is read from the registries; nothing here is maintained by hand.
fn robot_docs_index(call: &Call, as_of: &str) -> Envelope {
    let limit = grammar::milestone_rank(MILESTONE).expect("the build milestone is registered");
    let here: Vec<&VerbDef> = VERBS
        .iter()
        .filter(|v| grammar::milestone_rank(v.milestone).is_some_and(|r| r <= limit))
        .collect();
    let worlds: Vec<Value> = WORLDS
        .iter()
        .map(|w| json!({"world": w, "in_this_build": *w == World::Sim, "authz_enforced": true}))
        .collect();
    let mut groups: std::collections::BTreeMap<&str, (usize, usize)> =
        std::collections::BTreeMap::new();
    for v in &here {
        let g = groups
            .entry(v.words.first().copied().unwrap_or("fwaste"))
            .or_default();
        g.0 += 1;
        if BUILT.contains(&v.id) {
            g.1 += 1;
        }
    }
    let groups: Vec<Value> = groups
        .into_iter()
        .map(|(g, (registered, built))| json!({"group": g, "registered": registered, "built": built}))
        .collect();
    let topics: Vec<Value> = here
        .iter()
        .filter(|v| v.words.first() == Some(&"robot-docs"))
        .map(|v| verb_json(v))
        .collect();
    let globals: Vec<String> = grammar::GLOBAL_FLAGS
        .iter()
        .map(|(name, valued)| match (*name, *valued) {
            ("--as-of", true) => "--as-of <cut>".to_string(),
            ("--commit", true) => "--commit <plan_digest>".to_string(),
            ("--world", true) => "--world <sim|replay|shadow|reality>".to_string(),
            ("--principal", true) => "--principal <id>".to_string(),
            ("--mandate", true) => "--mandate <file>".to_string(),
            (n, true) => format!("{n} <value>"),
            (n, false) => n.to_string(),
        })
        .collect();
    let result = json!({
        "kind": "report",
        "build_milestone": MILESTONE,
        "worlds": worlds,
        "grammar": "fwaste <words> [args] [flags]; bare `fwaste` is triage",
        "global_flags": globals,
        "verbs": {
            "registered": here.len(),
            "built": here.iter().filter(|v| BUILT.contains(&v.id)).count(),
            "groups": groups,
        },
        "topics": topics,
        "refusals": {"registered": REFUSALS.len()},
    });
    let mut env = envelope(call.verb.id, as_of, ExitCode::Ok, Some(result));
    env.next_actions.push(list_action(
        "every verb registered by this build's milestone, and which are built",
    ));
    env.next_actions.push(NextAction::cmd(
        &["fwaste", "robot-docs", "refusals"],
        "every refusal code, its exit and its next action",
    ));
    env.next_actions.push(NextAction::cmd(
        &["fwaste", "robot-docs", "units"],
        "the units, qualifiers and examples quantities are written with",
    ));
    env.next_actions.push(NextAction::cmd(
        &["fwaste", "robot-docs", "schema"],
        "the input schema and an example call of every verb here, and the envelope's schema",
    ));
    env
}

/// `fwaste robot-docs schema [--verb <id>] [--milestone <m>]` (GATE-SURF-01's schema arm): the `FMT-ENV-1` schema,
/// and the input schema and an example call ([`schema`]) of one verb, or of every verb registered by milestone `m`
/// (default: this build's).
fn robot_docs_schema(call: &Call, as_of: &str) -> Envelope {
    let verbs: Vec<&VerbDef> = match (call.flag("--verb"), call.flag("--milestone")) {
        (Some(_), Some(_)) => {
            return usage(
                call.verb.id,
                as_of,
                "give --verb <id> for one verb or --milestone <m> for a milestone's, not both"
                    .into(),
                Vec::new(),
            );
        }
        (Some(id), None) => match grammar::by_id(id) {
            Some(v) => vec![v],
            None => {
                let ids: Vec<&str> = VERBS.iter().map(|v| v.id).collect();
                let mut next: Vec<NextAction> = grammar::suggest(id, &ids)
                    .map(|s| {
                        NextAction::cmd(
                            &["fwaste", "robot-docs", "schema", "--verb", s],
                            &format!("did you mean `{s}`?"),
                        )
                    })
                    .into_iter()
                    .collect();
                next.push(list_action("the registered verb ids"));
                return usage(
                    call.verb.id,
                    as_of,
                    format!("--verb takes a registered verb id such as quote.special, not {id:?}"),
                    next,
                );
            }
        },
        (None, m) => {
            let m = m.unwrap_or(MILESTONE);
            let Some(limit) = grammar::milestone_rank(m) else {
                return usage(
                    call.verb.id,
                    as_of,
                    format!(
                        "--milestone takes one of {}, not {m:?}",
                        grammar::MILESTONES.join(", ")
                    ),
                    Vec::new(),
                );
            };
            VERBS
                .iter()
                .filter(|v| grammar::milestone_rank(v.milestone).is_some_and(|r| r <= limit))
                .collect()
        }
    };
    let entries: Vec<Value> = verbs
        .iter()
        .map(|v| schema::entry(v, BUILT.contains(&v.id)))
        .collect();
    let result = json!({
        "kind": "report",
        "dialect": fwaste_wire::schema::DIALECT,
        "build_milestone": MILESTONE,
        "envelope": fwaste_wire::schema::envelope_schema(),
        "verbs": entries,
    });
    envelope(call.verb.id, as_of, ExitCode::Ok, Some(result))
}

fn resolve_run_dir(call: &Call, as_of: &str) -> Result<String, Box<Envelope>> {
    if let Some(dir) = call.flag("--run") {
        return Ok(dir.to_string());
    }
    if let Ok(dir) = std::env::var("FWASTE_LEDGER_DIR")
        && !dir.trim().is_empty()
    {
        return Ok(dir);
    }
    Err(Box::new(usage(
        call.verb.id,
        as_of,
        format!(
            "`{}` needs a ledger directory: pass --run <dir> (or set FWASTE_LEDGER_DIR)",
            grammar::synopsis(call.verb)
        ),
        Vec::new(),
    )))
}

fn resolve_claim_store(call: &Call, as_of: &str) -> Result<String, Box<Envelope>> {
    if let Some(file) = call.flag("--store") {
        return Ok(file.to_string());
    }
    if let Ok(file) = std::env::var("FWASTE_CLAIM_STORE")
        && !file.trim().is_empty()
    {
        return Ok(file);
    }
    Err(Box::new(usage(
        call.verb.id,
        as_of,
        format!(
            "`{}` needs a claim store JSON file: pass --store <file> (or set FWASTE_CLAIM_STORE)",
            grammar::synopsis(call.verb)
        ),
        Vec::new(),
    )))
}

/// `fwaste effect status <key> [--run <dir>]` (plan §13.4; `FWASTE-REF-533` next action; `franken-stack.lock`
/// consumer command).
fn effect_status_cmd(
    call: &Call,
    principal: &str,
    mandate: Option<&Mandate>,
    now: TxTime,
    as_of: &str,
) -> Envelope {
    let id = call.verb.id;
    let key = match EffectKey::parse(&call.args[0]) {
        Ok(k) => k,
        Err(e) => {
            return usage(
                id,
                as_of,
                format!("key must be <32-hex>:sha256:<64-hex> ({e})"),
                Vec::new(),
            );
        }
    };
    let run = match resolve_run_dir(call, as_of) {
        Ok(d) => d,
        Err(env) => return *env,
    };
    // A plain read was authorized for this invocation. Journal expiry is
    // exclusive and the dispatcher and ledger use the same whole second.
    let authorized_until = TxTime::from_unix_seconds(mandate.map_or_else(
        || now.unix_seconds().saturating_add(1),
        |m| m.expires_at_secs,
    ));
    match effect_cmd::effect_status(Path::new(&run), &key, principal, authorized_until, now) {
        Ok(rep) => {
            let mut env = envelope(id, as_of, ExitCode::Ok, Some(rep.result));
            if let Some(k) = rep.receipt_key {
                env.receipts.push(format!("cas:{k}"));
            }
            env
        }
        Err(e) => ledger_failure(id, as_of, e),
    }
}

/// `fwaste replay diff --a <dir> --b <dir> [--as-known-at <t>] [--common-prefix]` (plan §13.4).
fn replay_diff_cmd(call: &Call, context: ReadContext<'_>, world: World) -> Envelope {
    let ReadContext { globals, as_of, .. } = context;
    let id = call.verb.id;
    let cut = match known_at_cut(call, globals, as_of) {
        Ok(c) => c,
        Err(env) => return *env,
    };
    let (Some(a), Some(b)) = (call.flag("--a"), call.flag("--b")) else {
        return usage(
            id,
            as_of,
            "pass both --a <dir> and --b <dir> to compare two ledgers or exported receipt bundles"
                .into(),
            Vec::new(),
        );
    };
    let pair = match effect_cmd::Comparison::read(
        Path::new(a),
        Path::new(b),
        cut,
        call.flag("--as-known-at"),
    ) {
        Ok(pair) => pair,
        Err(DiffError::Refused(r) | DiffError::Verify(VerifyError::Refused(r))) => {
            return r.envelope(id, as_of);
        }
        Err(DiffError::Ledger(e)) => return ledger_failure(id, as_of, e),
        Err(DiffError::Verify(VerifyError::Usage(why))) => {
            return usage(id, as_of, why, Vec::new());
        }
    };
    if call.has("--common-prefix") {
        return envelope(id, as_of, ExitCode::Ok, Some(pair.prefix()));
    }
    match pair.require_match() {
        Ok(r) => envelope(id, as_of, ExitCode::Ok, Some(r)),
        Err(r) => {
            let mut env = r.envelope(id, as_of);
            let action = read_review::prefix_action(call, context, world, pair.prefix());
            for refusal in &mut env.refusals {
                refusal.next = action.clone();
            }
            env.next_actions = vec![action];
            env
        }
    }
}

fn claim_outcome(verb: &str, as_of: &str, res: Result<Value, ClaimCmdError>) -> Envelope {
    match res {
        Ok(val) => envelope(verb, as_of, ExitCode::Ok, Some(val)),
        Err(ClaimCmdError::Refused(r)) => r.envelope(verb, as_of),
        Err(ClaimCmdError::PointRefused(pr)) => {
            let mut env = pr.refusal.envelope(verb, as_of);
            env.result = Some(json!({
                "kind": "report",
                "set": pr.set,
                "combined": pr.combined,
            }));
            env
        }
        Err(ClaimCmdError::MissingInput(why)) => {
            let mut env = envelope(verb, as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&why));
            env
        }
        Err(ClaimCmdError::Usage(why)) => usage(verb, as_of, why, Vec::new()),
    }
}

fn claim_read(call: &Call, context: ReadContext<'_>, world: World) -> Envelope {
    let ReadContext {
        globals,
        mandate,
        as_of,
    } = context;
    let verb = call.verb.id;
    if verb == "claim.show" {
        if !call.has("--monitor")
            && ["--run", "--monitor-pin", "--ledger-root", "--widened"]
                .iter()
                .any(|flag| call.has(flag))
        {
            return usage(
                verb,
                as_of,
                "Use --monitor <file> with the ledger and any wider estimate.".into(),
                vec![],
            );
        }
        if call.has("--monitor") && call.has("--read-absence") {
            return usage(
                verb,
                as_of,
                "A monitor applies to a forecast value. Inspect an absence separately.".into(),
                vec![],
            );
        }
    }
    let path = match resolve_claim_store(call, as_of) {
        Ok(s) => s,
        Err(env) => return *env,
    };
    let Ok(cut) = TxTime::parse(as_of) else {
        return usage(
            verb,
            as_of,
            "invalid claim observation cut".into(),
            Vec::new(),
        );
    };
    let store = match claim_cmd::open(Path::new(&path), call.flag("--pin"), Some(cut)) {
        Ok(store) => store,
        Err(e) => {
            let mut env = claim_outcome(verb, as_of, Err(e));
            if let Some(r) = env
                .refusals
                .first_mut()
                .filter(|r| r.code == "FWASTE-REF-530")
            {
                r.next = NextAction::human(
                    "Restore the reviewed claim store matching --pin. Do not adopt a replacement digest without reviewing the new evidence.",
                );
                env.next_actions = vec![r.next.clone()];
            }
            return env;
        }
    };
    let pin = store.pin.clone();
    let mut request = call.clone();
    let mut env = if call.has("--monitor") {
        monitor::read_claim(&store, &mut request, world, context, cut)
    } else {
        claim_outcome(verb, as_of, store.query(call))
    };
    if globals.plan && env.ok {
        // The next process may have a different FWASTE_CLAIM_STORE. Name the
        // file and the digest of the very bytes checked by this query.
        request.flags.insert("--store", Some(path));
        request.flags.insert("--pin", Some(pin));
        return evidence_plan(&request, globals, as_of);
    }
    if let Some(r) = env.refusals.first_mut()
        && let Some(action) = recovery::claim_action(call, globals, mandate, as_of, &path, &pin, r)
    {
        r.next = action.clone();
        env.next_actions = vec![action];
    }
    env
}

enum RegisterMode<'a> {
    Plan,
    Commit(&'a str),
    RequirePlanOrCommit,
}

fn parse_optional_occurrence(
    call: &Call,
    as_of: &str,
) -> Result<Option<OccurrenceId>, Box<Envelope>> {
    match call.flag("--occurrence") {
        None => Ok(None),
        Some(raw) => OccurrenceId::parse(raw).map(Some).map_err(|e| {
            Box::new(usage(
                call.verb.id,
                as_of,
                format!("--occurrence takes 32 lowercase hex digits ({e})"),
                Vec::new(),
            ))
        }),
    }
}

/// Carry the validated references needed by a new CLI process. The file is
/// reopened there and reauthorized at its real clock. Never print the grant.
fn forecast_action(
    g: &Globals,
    call: &Call,
    inputs: &[(&str, &str)],
    occurrence: Option<&str>,
    digest: Option<&str>,
) -> NextAction {
    let mut args = Vec::new();
    let why = if let Some(digest) = digest {
        if g.mandate.is_none() {
            return NextAction::human(
                "To persist this score, preview it with --plan, --principal and a valid --mandate.",
            );
        }
        args.extend(["--commit", digest]);
        "Commit the reviewed forecast plan after checking the authority and inputs."
    } else {
        args.push("--plan");
        "Preview the current inputs and review the new digest before committing."
    };
    args.extend_from_slice(call.verb.words);
    let mut inputs = inputs.to_vec();
    if let Some(occurrence) = occurrence {
        inputs.push(("--occurrence", occurrence));
    }
    context_action(g, &args, &inputs, why)
}

fn forecast_failure(
    call: &Call,
    g: &Globals,
    as_of: &str,
    inputs: &[(&str, &str)],
    error: LedgerError,
) -> Envelope {
    let mut out = ledger_failure(call.verb.id, as_of, error);
    if out
        .refusals
        .iter()
        .any(|r| r.code == RefCode::Ref539.code())
    {
        out.next_actions.push(forecast_action(
            g,
            call,
            inputs,
            call.flag("--occurrence"),
            None,
        ));
    }
    out
}

/// `fwaste [--plan | --commit <plan_digest>] --mandate <file> forecast register --run <dir> --record <file>`
/// (plan §11.3; BD-016), and `twin forecast register`, which also takes the federal index the forecast is about
/// ([`forecast::twin_site`]; plan §37.5).
fn forecast_register(
    call: &Call,
    g: &Globals,
    caller: forecast::Caller<'_>,
    now: TxTime,
    as_of: &str,
    mode: RegisterMode<'_>,
) -> Envelope {
    let id = call.verb.id;
    let run = match resolve_run_dir(call, as_of) {
        Ok(d) => d,
        Err(env) => return *env,
    };
    let Some(record_path) = call.flag("--record") else {
        return usage(
            id,
            as_of,
            "pass --record <file> naming a JSON ForecastRecord to register".into(),
            Vec::new(),
        );
    };
    let occ = match parse_optional_occurrence(call, as_of) {
        Ok(o) => o,
        Err(env) => return *env,
    };
    let bytes = match std::fs::read(record_path) {
        Ok(b) => b,
        Err(e) => {
            let mut env = envelope(id, as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&format!(
                "the forecast record file {record_path:?} could not be read ({e})"
            )));
            return env;
        }
    };
    let forecast::RecordInput { record: rec, draws } =
        match forecast::record_input(&bytes, Path::new(&run)) {
            Ok(r) => r,
            Err(LedgerError::Usage(why)) => {
                return usage(
                    id,
                    as_of,
                    format!("--record {record_path:?}: {why}"),
                    Vec::new(),
                );
            }
            Err(e) => return ledger_failure(id, as_of, e),
        };
    let mut again = Vec::new();
    let mut site = None;
    if id == "twin.forecast.register" {
        let (index, path, pin) = match crate::site_cmd::opened(call, as_of) {
            Ok(found) => found,
            Err(env) => return *env,
        };
        match forecast::twin_site_with_draws(&index, pin, &rec, draws.as_deref()) {
            Ok(found) => site = Some(found),
            Err(e) => return ledger_failure(id, as_of, e),
        }
        again.extend([("--index", path), ("--pin", pin)]);
    }
    again.extend([("--run", run.as_str()), ("--record", record_path)]);
    let asked = forecast::Registration {
        verb: id,
        run: Path::new(&run),
        caller,
        rec: &rec,
        occurrence: occ,
    };
    let told = |mut result: Value| {
        if let Some(site) = &site {
            result["site"] = site.clone();
        }
        Some(result)
    };
    match mode {
        RegisterMode::RequirePlanOrCommit => usage(
            id,
            as_of,
            "forecast registration is a ledger effect: preview with --plan, then commit with --commit <plan_digest>"
                .into(),
            vec![forecast_action(g, call, &again, call.flag("--occurrence"), None)],
        ),
        RegisterMode::Plan => match forecast::plan_register(&asked, now) {
            Ok(out) => {
                let mut env = envelope(id, as_of, ExitCode::Ok, told(out.result));
                env.plan_digest = Some(out.plan_digest.clone());
                let occ_hex = out.occurrence.hex();
                env.next_actions.push(forecast_action(
                    g, call, &again, Some(&occ_hex), Some(&out.plan_digest),
                ));
                env
            }
            Err(e) => ledger_failure(id, as_of, e),
        },
        RegisterMode::Commit(digest) => match forecast::commit_register_with_draws(&asked, digest, now, draws.as_deref()) {
            Ok(out) => {
                let mut env = envelope(id, as_of, ExitCode::Ok, told(out.result));
                env.plan_digest = Some(out.plan_digest);
                if let Some(key) = out.receipt_key {
                    env.receipts.push(format!("cas:{key}"));
                    let context = ReadContext { globals: g, mandate: caller.mandate, as_of };
                    env.next_actions.push(context.show_action(&run, None, Some(&key)));
                }
                env
            }
            Err(e) => forecast_failure(call, g, as_of, &again, e),
        },
    }
}

/// `fwaste forecast score --run <dir> --resolution <file> [--occurrence <hex>]` (plan §11.3; BD-016):
/// pure read-only proper scoring preview, or with `--commit <plan_digest> --mandate <file>` persists the resolution.
fn forecast_score(
    call: &Call,
    g: &Globals,
    caller: forecast::Caller<'_>,
    now: TxTime,
    as_of: &str,
    commit_digest: Option<&str>,
) -> Envelope {
    let id = call.verb.id;
    let run = match resolve_run_dir(call, as_of) {
        Ok(d) => d,
        Err(env) => return *env,
    };
    let Some(res_path) = call.flag("--resolution") else {
        return usage(
            id,
            as_of,
            "pass --resolution <file> naming a JSON ResolutionRecord to score".into(),
            Vec::new(),
        );
    };
    let occ = match parse_optional_occurrence(call, as_of) {
        Ok(o) => o,
        Err(env) => return *env,
    };
    let bytes = match std::fs::read(res_path) {
        Ok(b) => b,
        Err(e) => {
            let mut env = envelope(id, as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&format!(
                "the resolution file {res_path:?} could not be read ({e})"
            )));
            return env;
        }
    };
    let res: ResolutionRecord = match from_strict_json(&bytes) {
        Ok(r) => r,
        Err(e) => {
            return usage(
                id,
                as_of,
                format!("--resolution {res_path:?} is not a valid ResolutionRecord JSON ({e:?})"),
                Vec::new(),
            );
        }
    };
    let again = [("--run", run.as_str()), ("--resolution", res_path)];
    let outcome = match commit_digest {
        None => forecast::preview_score(Path::new(&run), caller, &res, occ),
        Some(d) => forecast::commit_score(Path::new(&run), caller, &res, occ, d, now),
    };
    match outcome {
        Ok(out) => {
            let mut env = envelope(id, as_of, ExitCode::Ok, Some(out.result));
            env.plan_digest = Some(out.plan_digest.clone());
            if let Some(key) = out.receipt_key {
                env.receipts.push(format!("cas:{key}"));
                let context = ReadContext {
                    globals: g,
                    mandate: caller.mandate,
                    as_of,
                };
                env.next_actions.push(context.show_action(&run, None, None));
            } else {
                let occ_hex = out.occurrence.hex();
                env.next_actions.push(forecast_action(
                    g,
                    call,
                    &again,
                    Some(&occ_hex),
                    Some(&out.plan_digest),
                ));
            }
            env
        }
        Err(e) => forecast_failure(call, g, as_of, &again, e),
    }
}

/// `fwaste forecast leaderboard --run <dir> [--model <id>] [--vintage <v>] [--as-known-at <t>]` (plan §11.3).
fn forecast_leaderboard(call: &Call, context: ReadContext<'_>) -> Envelope {
    let ReadContext { globals, as_of, .. } = context;
    let id = call.verb.id;
    let cut = match known_at_cut(call, globals, as_of) {
        Ok(c) => c.unwrap_or(forecast::HEAD),
        Err(env) => return *env,
    };
    let run = match resolve_run_dir(call, as_of) {
        Ok(d) => d,
        Err(env) => return *env,
    };
    let vintage = match call
        .flag("--vintage")
        .map(forecast::parse_vintage_filter)
        .transpose()
    {
        Ok(v) => v,
        Err(why) => return usage(id, as_of, why, Vec::new()),
    };
    match forecast::leaderboard(Path::new(&run), cut, call.flag("--model"), vintage.as_ref()) {
        Ok(r) => {
            let mut env = envelope(id, as_of, ExitCode::Ok, Some(r));
            env.next_actions
                .push(context.show_action(&run, call.flag("--as-known-at"), None));
            env
        }
        Err(e) => ledger_failure(id, as_of, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verb_without_a_handler_names_its_section_and_points_at_the_list() {
        let verb = VERBS
            .iter()
            .find(|v| !BUILT.contains(&v.id))
            .expect("later milestones still have verbs to build");
        let env = not_built(verb, "2026-12-22T00:00:00Z");
        assert_eq!((env.verb.as_str(), env.exit), (verb.id, ExitCode::Usage));
        assert!(env.refusals.is_empty());
        let why = env
            .next_actions
            .iter()
            .map(|n| n.why.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(why.contains("does not implement it yet"), "{why}");
        assert!(why.contains(&format!("plan §{}", verb.section)), "{why}");
        assert!(env.next_actions.iter().any(|n| n.argv == LIST));
    }

    #[test]
    fn help_opens_the_page_of_the_command_it_is_asked_about() {
        let now = TxTime::from_unix_seconds(1_800_000_000);
        let ask = |line: &[&str]| run(&line.iter().map(|w| w.to_string()).collect::<Vec<_>>(), now);
        for verb in VERBS.iter().filter(|v| BUILT.contains(&v.id)) {
            let flag = [verb.words, &["--store", "x", "--help"]].concat();
            for line in [
                [verb.words, &["-h"]].concat(),
                flag,
                [&["help"], verb.words].concat(),
            ] {
                let env = ask(&line);
                let page = env.result.unwrap_or_default();
                if verb.words.is_empty() {
                    assert_eq!(env.verb, "robot-docs.tour", "{line:?}");
                } else {
                    assert_eq!(env.verb, "robot-docs.schema", "{line:?}");
                    assert_eq!(page["verbs"][0]["id"], verb.id, "{line:?}");
                }
                assert_eq!(env.exit, ExitCode::Ok, "{line:?}");
            }
        }
        // A group lists what may follow, and a mistyped word is still caught.
        for (line, said) in [
            (["site", "--help"], "add one of: search, show"),
            (["airspce", "--help"], "did you mean `airspace`?"),
        ] {
            let env = ask(&line);
            assert_eq!(env.exit, ExitCode::Usage);
            assert!(
                env.next_actions[0].why.contains(said),
                "{:?}",
                env.next_actions
            );
        }
    }

    #[test]
    fn a_refusal_that_points_at_a_missing_command_says_so_right_after_it() {
        let mut missing = Vec::new();
        for code in RefCode::ALL {
            let raised = Refusal::new(code, "t").envelope("t", "2026-12-22T00:00:00Z");
            let registered = raised.next_actions.clone();
            let shown = stamp(raised, World::Sim, None, None).next_actions;
            assert_eq!(
                shown[0], registered[0],
                "{code}: the registry's command stays"
            );
            let named = code.def().next;
            let words = match named {
                NextDef::Cmd { argv, .. } if argv[0] == "fwaste" => argv[1..].to_vec(),
                _ => Vec::new(),
            };
            let absent = VERBS
                .iter()
                .any(|v| !words.is_empty() && words.starts_with(v.words) && !BUILT.contains(&v.id));
            assert_eq!(
                shown.len(),
                registered.len() + usize::from(absent),
                "{code}: {shown:?}"
            );
            if absent {
                assert_eq!(shown[1].kind, NextActionKind::Human);
                assert!(shown[1].why.contains("does not run it yet"), "{code}");
                missing.push(code.code());
            }
        }
        // Each of these can be met today. When its command is built, it leaves this list.
        for code in [
            "FWASTE-REF-114",
            "FWASTE-REF-254",
            "FWASTE-REF-301",
            "FWASTE-REF-808",
        ] {
            assert!(missing.contains(&code), "{code} not in {missing:?}");
        }
    }
}
