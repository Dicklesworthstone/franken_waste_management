//! The engine behind franken-waste.com: `web/` builds this example for `wasm32-wasip1` and runs it in the visitor's
//! browser, over arguments, stdin and one in-memory directory. It only dispatches. Every answer comes from the
//! shipped code: the CLI's special-waste card and unit conversion are its own source files, included unchanged,
//! and the ticket month, the refusal registry and the offline verifier are the library crates. The digital twins are
//! the research calculators in `tools/decision_checks`, in Rust.
//!
//! - `transfer` compares a hypothetical trip to a station on one explicit mass and wait basis.
//! - `quote` reads one profile on stdin, as `fwaste quote special --profile` does. `quotes` reads a JSON array of
//!   profiles and prints an array of envelopes, so a page can draw a curve from one call.
//!   `quote --annual-cy <cy>` compares annual and one-date displacement for the same profile.
//! - `units <from> <to>` is `fwaste units convert --from <from> --to <to>`.
//! - `paid-stop [--require-lift]` reads the synthetic BD-239 day. No dispatch or billing.
//! - `month` prints KA-WST-91's 200 synthetic ticket rows. `tickets <as-of>` reads `{"scope", "csv"}` on stdin and
//!   replays that month at a cut.
//! - `refusal <code>` prints one row of the refusal registry.
//! - `verify <args>` is `fwaste-verify <args>`.
//! - `build-inputs` prints the compile-time site input digest when the builder supplied one.
//! - `twin <name>` reads one JSON request on stdin and runs a digital twin: `terrain`, `storm`, `sweep`, `landfill`,
//!   `fleet` or `surveys` (see `site_engine/twin.rs`).
//!
//! It is an example target so that the site adds no crate, dependency or export: `unsafe_code` stays forbidden.

#[path = "site_engine/paid_stop.rs"]
mod paid_stop;
#[allow(dead_code)]
#[path = "../../fwaste-cli/src/special.rs"]
mod special;
#[path = "site_engine/twin.rs"]
mod twin;
#[allow(dead_code)]
#[path = "../../fwaste-cli/src/units.rs"]
mod units;
#[allow(dead_code)]
#[path = "../../fwaste-cli/src/wastedb_cmd.rs"]
mod wastedb_cmd;

use fwaste_core::CoreError;
use fwaste_core::registry::{self, NextDef};
use fwaste_core::stream::quickstart::{
    TicketMonthScope, canonical_ka_wst_91_200_ticket_fixture, read_ticket_month_at,
};
use fwaste_core::time::TxTime;
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::ExitCode as Status;

const QUOTE: &str = "quote.special";
const UNITS: &str = "units.convert";
const TICKETS: &str = "sim.ticket-month";
const USAGE: &str = "usage: site_engine quote [--annual-cy <cy>] | quotes | units <from> <to> | month | tickets <as-of> | \
                     paid-stop [--require-lift] | transfer | refusal <code> | verify <fwaste-verify args> | twin <name> | build-inputs";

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

fn usage(verb: &str, as_of: &str, why: &str) -> Envelope {
    let mut env = envelope(verb, as_of, ExitCode::Usage, None);
    env.next_actions.push(NextAction::human(why));
    env
}

fn quote(profile: &[u8], annual_cy: Option<&str>, as_of: &str) -> Envelope {
    match special::price(profile, annual_cy, as_of) {
        Ok((result, next)) => {
            let mut env = envelope(QUOTE, as_of, ExitCode::Ok, Some(result));
            env.next_actions = next;
            env
        }
        Err(special::CardError::Refused(r)) => special::refusal(&r, as_of),
        Err(special::CardError::Usage(why)) => usage(QUOTE, as_of, &why),
    }
}

fn transfer(input: &[u8], as_of: &str) -> Envelope {
    const VERB: &str = "sim.transfer";
    match fwaste_core::transfer::assess(input) {
        Ok(comparison) => envelope(
            VERB,
            as_of,
            ExitCode::Ok,
            Some(json!({
                "kind":"report", "synthetic":true, "scenario":comparison,
                "cash_saving_usd":null, "action":null
            })),
        ),
        Err(CoreError::Refused(reason)) => reason.envelope(VERB, as_of),
        Err(error) => usage(VERB, as_of, &error.to_string()),
    }
}

fn insertion(input: &[u8], required: bool) -> Envelope {
    const VERB: &str = "sim.paid-stop";
    const START: &str = "2026-12-01T08:00:00Z";
    match paid_stop::compare(input, required) {
        Ok((report, failure)) => {
            let exit = failure.as_ref().map_or(ExitCode::Ok, |r| r.exit);
            let mut env = envelope(VERB, START, exit, Some(report));
            if let Some(r) = failure {
                env.next_actions.push(r.next.clone());
                env.refusals.push(r);
            }
            env
        }
        Err(CoreError::Refused(r)) => r.envelope(VERB, START),
        Err(error) => usage(VERB, START, &error.to_string()),
    }
}

fn convert(from: &str, to: &str, as_of: &str) -> Envelope {
    let out = units::parse_quantity(from)
        .and_then(|q| units::parse_basis(to).and_then(|b| units::convert(&q, b, None)));
    match out {
        Ok(claim) => envelope(UNITS, as_of, ExitCode::Ok, Some(claim)),
        Err(CoreError::Refused(r)) => r.envelope(UNITS, as_of),
        Err(e) => usage(UNITS, as_of, &e.to_string()),
    }
}

fn tickets(input: &[u8], as_of: &str) -> Envelope {
    let read = || -> Result<Value, CoreError> {
        let bad = |why: String| CoreError::Invalid(why);
        let mut v: Value = serde_json::from_slice(input).map_err(|e| bad(e.to_string()))?;
        let scope: TicketMonthScope =
            serde_json::from_value(v["scope"].take()).map_err(|e| bad(e.to_string()))?;
        let csv = v["csv"].as_str().unwrap_or_default();
        let at = TxTime::parse(as_of)?;
        let month = read_ticket_month_at(csv, scope, at)?;
        // FMT-ENV-1 wants a kind on every result; this is the shape `sim.ticket-month` already prints.
        Ok(json!({"kind": "report", "preflight": month}))
    };
    match read() {
        Ok(month) => envelope(TICKETS, as_of, ExitCode::Ok, Some(month)),
        Err(CoreError::Refused(r)) => r.envelope(TICKETS, as_of),
        Err(e) => usage(TICKETS, as_of, &e.to_string()),
    }
}

fn refusal(code: &str) -> Option<Value> {
    let def = registry::lookup(code.parse().ok()?)?;
    let next = match def.next {
        NextDef::Cmd { argv, text } => json!({"kind": "cmd", "argv": argv, "text": text}),
        NextDef::Human { text } => json!({"kind": "human", "text": text}),
    };
    Some(json!({"code": def.code, "exit": def.exit, "condition": def.condition, "next": next}))
}

/// A twin's answer, or `{"error": why}` and exit 2.
fn twins(name: &str, input: &[u8]) -> Option<(Vec<u8>, i32)> {
    let run = match name {
        "terrain" => twin::terrain,
        "storm" => twin::storm,
        "sweep" => twin::sweep,
        "landfill" => twin::landfill,
        "fleet" => twin::fleet,
        "surveys" => twin::surveys,
        _ => return None,
    };
    let answer = serde_json::from_slice(input)
        .map_err(|e| e.to_string())
        .and_then(|v| run(&v));
    match answer {
        Ok(v) => Some((v.to_string().into_bytes(), 0)),
        Err(why) => Some((json!({"error": why}).to_string().into_bytes(), 2)),
    }
}

fn stdin() -> Vec<u8> {
    let mut raw = Vec::new();
    // A failed read leaves an input that no parser accepts.
    let _ = std::io::stdin().lock().read_to_end(&mut raw);
    raw
}

// The builder compares this with its own digest before replacing a working module.
// Never echo an arbitrary environment value from a build into the public response.
fn build_inputs(digest: Option<&str>) -> Option<(Vec<u8>, i32)> {
    let digest = digest?;
    (digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    .then(|| (digest.as_bytes().to_vec(), 0))
}

fn run(args: &[String], as_of: &str) -> Option<(Vec<u8>, i32)> {
    let one = |env: Envelope| {
        let code = i32::from(env.exit.code());
        Some((env.to_canonical_bytes().ok()?, code))
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["build-inputs"] => build_inputs(option_env!("FWASTE_ENGINE_INPUTS_SHA256")),
        ["quote"] => one(quote(&stdin(), None, as_of)),
        ["quote", "--annual-cy", cy] => one(quote(&stdin(), Some(cy), as_of)),
        ["quotes"] => {
            let profiles: Vec<Value> = serde_json::from_slice(&stdin()).ok()?;
            let mut out = b"[".to_vec();
            for (i, p) in profiles.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                out.extend(one(quote(p.to_string().as_bytes(), None, as_of))?.0);
            }
            out.push(b']');
            Some((out, 0))
        }
        ["units", from, to] => one(convert(from, to, as_of)),
        ["month"] => {
            let rows = canonical_ka_wst_91_200_ticket_fixture().ok()?;
            Some((serde_json::to_vec(&rows).ok()?, 0))
        }
        ["tickets", cut] => one(tickets(&stdin(), cut)),
        ["transfer"] => one(transfer(&stdin(), as_of)),
        ["paid-stop"] => one(insertion(&stdin(), false)),
        ["paid-stop", "--require-lift"] => one(insertion(&stdin(), true)),
        ["refusal", code] => Some((refusal(code)?.to_string().into_bytes(), 0)),
        ["twin", name] => twins(name, &stdin()),
        ["verify", rest @ ..] => {
            let rest: Vec<String> = rest.iter().map(ToString::to_string).collect();
            let (env, code) = fwaste_verify::cli(&rest);
            Some((env.to_canonical_bytes().ok()?, code))
        }
        _ => None,
    }
}

fn main() -> Status {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((bytes, code)) = run(&args, &fwaste_verify::utc_now()) else {
        eprintln!("{USAGE}");
        return Status::from(ExitCode::Usage.code());
    };
    if std::io::stdout().lock().write_all(&bytes).is_err() {
        return Status::from(ExitCode::VerificationFailure.code());
    }
    Status::from(u8::try_from(code).unwrap_or(1))
}

#[test]
fn transfer_can_cross_the_wire_for_a_report_and_a_refusal() {
    let at = "2026-12-01T08:00:00Z";
    let mut input = json!({
        "basis":"st", "truck_payload":"10", "truck_usd_hour":"115",
        "direct_min":"45", "direct_gate":"55", "local_min":"20", "handling":"8",
        "trailer_payload":"24", "assumed_haul_usd_hour":"145", "round_trip_min":"120",
        "destination_fee":"38", "intake_left":"10",
        "queue":{"kind":"recorded", "bands":[{"minutes":"60", "arrivals":20}],
            "bays":1, "service_min":"1.5", "arrival_minutes":vec!["59";20]}
    });
    let read = |input: &Value| {
        let env = transfer(&serde_json::to_vec(input).unwrap(), at);
        let bytes = env.to_canonical_bytes().unwrap();
        let decoded = Envelope::<Value>::decode(&bytes).unwrap();
        assert_eq!(decoded.verb, "sim.transfer");
        assert_eq!(decoded.world, World::Sim);
        assert_eq!(decoded.as_of, at);
        assert!(decoded.receipts.is_empty());
        decoded
    };
    let env = read(&input);
    assert!(env.ok);
    let r = env.result.unwrap();
    assert_eq!(r["kind"], "report");
    assert_eq!(r["synthetic"], true);
    assert_eq!(r["scenario"]["day"]["ranking_changes"], true);
    assert_eq!(r.get("action"), Some(&Value::Null));
    assert_eq!(r.get("cash_saving_usd"), Some(&Value::Null));
    input["intake_left"] = json!("9");
    let denied = read(&input);
    assert_eq!(denied.exit.code(), 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-845");
    assert!(denied.result.is_none());
}

#[test]
fn only_a_canonical_compiled_digest_can_identify_the_module() {
    let digest = "0123456789abcdef".repeat(4);
    assert_eq!(
        build_inputs(Some(&digest)),
        Some((digest.clone().into_bytes(), 0))
    );
    assert_eq!(build_inputs(None), None);
    for wrong in [
        digest.to_uppercase(),
        digest[..63].to_string(),
        "x".repeat(64),
        format!("{digest}\n"),
    ] {
        assert_eq!(build_inputs(Some(&wrong)), None);
    }
    assert_eq!(
        run(&["build-inputs".into()], ""),
        build_inputs(option_env!("FWASTE_ENGINE_INPUTS_SHA256"))
    );
    assert_eq!(run(&["build-inputs".into(), digest], ""), None);
}
