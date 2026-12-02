//! Dispatch. A call goes through, in order:
//! 1. the global flags and the verb its words name ([`grammar`]);
//! 2. the milestone check: a verb registered for a later milestone is FWASTE-REF-535;
//! 3. the build check: a registered verb this build does not implement is a usage error that names the verbs it
//!    does implement (they are listed in [`BUILT`]);
//! 4. its args and flags, then the verb itself.
//!
//! Every outcome is one `FMT-ENV-1` envelope (ADR-SURF-02 rule 9); its `exit` is the process exit code.

use crate::grammar::{self, Call, Globals, ParseError};
use crate::verbs::{MILESTONE, VERBS, VerbDef};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::TxTime;
use fwaste_ledger::LedgerError;
use fwaste_ledger::journal;
use fwaste_wire::envelope::{
    Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World, check_as_of,
};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::path::Path;

/// The verbs this build implements, by id.
pub const BUILT: [&str; 2] = ["replay", "robot-docs.verb.list"];

const LIST: [&str; 4] = ["fwaste", "robot-docs", "verb", "list"];

fn envelope(verb: &str, as_of: &str, exit: ExitCode, result: Option<Value>) -> Envelope {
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

fn usage(verb: &str, as_of: &str, why: String, next: Vec<NextAction>) -> Envelope {
    let mut e = envelope(verb, as_of, ExitCode::Usage, None);
    e.next_actions.push(NextAction::human(&why));
    e.next_actions.extend(next);
    e
}

fn list_action(why: &str) -> NextAction {
    NextAction::cmd(&LIST, why)
}

/// Run one `fwaste` call (`argv` without the program name) at `now`.
pub fn run(argv: &[String], now: TxTime) -> Envelope {
    let now_text = now
        .to_rfc3339()
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string());
    let (globals, rest) = match grammar::split_globals(argv) {
        Ok(x) => x,
        Err(e) => {
            return usage(
                "fwaste",
                &now_text,
                e.message(None),
                vec![list_action("the registered verbs")],
            );
        }
    };
    let as_of = match &globals.as_of {
        Some(cut) if check_as_of(cut).is_err() => {
            return usage(
                "fwaste",
                &now_text,
                format!("--as-of takes an instant written YYYY-MM-DDTHH:MM:SSZ, not {cut:?}"),
                Vec::new(),
            );
        }
        Some(cut) => cut.clone(),
        None => now_text,
    };
    let (verb, used) = match grammar::resolve(&rest) {
        Ok(x) => x,
        Err(e) => return unresolved(&rest, &e, &as_of),
    };
    let rank = |m: &str| grammar::milestone_rank(m).unwrap_or(usize::MAX);
    if rank(verb.milestone) > rank(MILESTONE) {
        return Refusal::new(
            RefCode::Ref535,
            format!(
                "`{}` is registered for {}; this build is at {MILESTONE}",
                grammar::synopsis(verb),
                verb.milestone
            ),
        )
        .with_arg("<m>", MILESTONE)
        .envelope(verb.id, &as_of);
    }
    if !BUILT.contains(&verb.id) {
        return usage(
            verb.id,
            &as_of,
            format!(
                "`{}` is registered for {} (plan §{}) and this build does not implement it yet",
                grammar::synopsis(verb),
                verb.milestone,
                verb.section
            ),
            vec![list_action(
                "the verbs this build implements are marked built",
            )],
        );
    }
    let call = match grammar::bind(verb, &rest[used..]) {
        Ok(c) => c,
        Err(e) => {
            return usage(verb.id, &as_of, e.message(Some(verb)), Vec::new());
        }
    };
    if globals.commit.is_some() {
        return usage(
            verb.id,
            &as_of,
            format!(
                "`{}` is a read and has no plan to commit; drop --commit",
                verb.id
            ),
            Vec::new(),
        );
    }
    if globals.plan {
        // Every verb built so far is a read: its plan is the verb alone, with no effects and no admissions.
        let plan = json!({"kind": "report", "plan": {"verbs": [verb.id], "effects": [], "admissions": []}});
        return envelope(verb.id, &as_of, ExitCode::Ok, Some(plan));
    }
    match verb.id {
        "robot-docs.verb.list" => verb_list(&call, &as_of),
        "replay" => replay(&call, &globals, &as_of),
        other => unreachable!("{other} is in BUILT without a handler"),
    }
}

fn unresolved(rest: &[String], e: &ParseError, as_of: &str) -> Envelope {
    let (words, next) = match e {
        ParseError::UnknownWord {
            word,
            after,
            did_you_mean: Some(s),
            ..
        } => {
            let mut argv: Vec<String> = vec!["fwaste".into()];
            argv.extend(
                rest.iter()
                    .map(|t| if t == word { s.to_string() } else { t.clone() }),
            );
            let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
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

/// `fwaste replay <run> [--as-known-at <t>]`: re-derive every committed root of the ledger at `<run>` and re-hash
/// every stored payload (INV-LEDGER-2), or, with `--as-known-at`, list what the ledger held at that cut (INV-P13).
fn replay(call: &Call, globals: &Globals, as_of: &str) -> Envelope {
    let id = call.verb.id;
    if globals.as_of.is_some() {
        return usage(
            id,
            as_of,
            "replay cuts transaction time with --as-known-at <t>; it takes no --as-of".into(),
            Vec::new(),
        );
    }
    let run = Path::new(&call.args[0]);
    match call.flag("--as-known-at") {
        Some(t) => {
            let cut = match TxTime::parse(t) {
                Ok(c) => c,
                Err(_) => {
                    return usage(
                        id,
                        as_of,
                        format!(
                            "--as-known-at takes an instant written YYYY-MM-DDTHH:MM:SSZ, not {t:?}"
                        ),
                        Vec::new(),
                    );
                }
            };
            match journal::as_known_at(run, cut) {
                Err(e) => ledger_failure(id, as_of, e),
                Ok(k) => {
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
                    let result = json!({
                        "kind": "report",
                        "run": call.args[0],
                        "as_known_at": t,
                        "entries": records.len(),
                        "head": k.head.0.to_string(),
                        "records": records,
                    });
                    envelope(id, as_of, ExitCode::Ok, Some(result))
                }
            }
        }
        None => match journal::replay(run, true) {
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
