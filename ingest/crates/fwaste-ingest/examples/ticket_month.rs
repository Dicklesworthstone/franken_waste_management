//! Local simulation runner for the BD-064 fixture. No tenant or service access.
//! Supply a UTC cut argument and one JSON object with scope and CSV on stdin.
use fwaste_core::stream::quickstart::{MAX_TICKET_CSV_BYTES, TicketMonthScope};
use fwaste_core::time::TxTime;
use fwaste_ingest::field::join_report::ticket_month::synthetic_tickets;
use fwaste_ingest::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, World};
use fwaste_wire::noclaim::NoClaimFlags;
use serde::Deserialize;
use serde_json::json;
use std::io::{self, Read, Write};
use std::process::ExitCode as Status;

const VERB: &str = "sim.ticket-month";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    scope: TicketMonthScope,
    csv: String,
}

fn run(as_of: &str, instant: TxTime) -> IngestResult<Envelope> {
    const MAX: u64 = (2 * MAX_TICKET_CSV_BYTES) as u64;
    let invalid = || IngestRefusal::new(codes::REF_QUARANTINED, "invalid ticket replay request");
    let mut raw = Vec::new();
    io::stdin()
        .take(MAX + 1)
        .read_to_end(&mut raw)
        .map_err(|_| invalid())?;
    if raw.len() as u64 > MAX {
        return Err(invalid().into());
    }
    let input: Input = serde_json::from_slice(&raw).map_err(|_| invalid())?;
    let result = synthetic_tickets(input.csv.as_bytes(), input.scope, instant)?;
    let digest = result.digest()?;
    Ok(Envelope {
        fmt: FmtEnv1,
        ok: true,
        exit: ExitCode::Ok,
        verb: VERB.into(),
        world: World::Sim,
        mandate: None,
        principal: None,
        plan_digest: None,
        as_of: as_of.into(),
        determinism: Determinism::Bitwise,
        result: Some(json!({"kind":"report","preflight":result,"preflight_digest":digest})),
        refusals: Vec::new(),
        next_actions: Vec::new(),
        receipts: Vec::new(),
        no_claim: NoClaimFlags::NONE,
    })
}

fn main() -> Status {
    let mut args = std::env::args_os().skip(1);
    let Some((as_of, instant)) = args
        .next()
        .and_then(|v| v.into_string().ok())
        .and_then(|v| TxTime::parse(&v).ok().map(|t| (v, t)))
        .filter(|_| args.next().is_none())
    else {
        eprintln!("usage: ticket_month YYYY-MM-DDTHH:MM:SSZ < simulation.json");
        return Status::from(ExitCode::Usage.code());
    };
    let envelope = run(&as_of, instant).unwrap_or_else(|error| {
        let refusal = match error {
            IngestError::Refused(r) => r,
            _ => IngestRefusal::new(codes::REF_QUARANTINED, "invalid ticket simulation"),
        };
        refusal.envelope(VERB, &as_of)
    });
    let Ok(mut bytes) = envelope.to_canonical_bytes() else {
        eprintln!("invalid evidence envelope");
        return Status::from(ExitCode::VerificationFailure.code());
    };
    bytes.push(b'\n');
    if io::stdout().lock().write_all(&bytes).is_err() {
        return Status::from(ExitCode::VerificationFailure.code());
    }
    Status::from(envelope.exit.code())
}
