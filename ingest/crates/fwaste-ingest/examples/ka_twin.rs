//! Read one selected KA without giving the arithmetic process the expected answer.
use fwaste_ingest::compile::known_answers::{Request, evaluate};
use fwaste_ingest::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use serde_json::{Value, json};
use std::io::{self, Read};
use std::process::ExitCode;

fn run() -> IngestResult<(Value, u8)> {
    const MAX: u64 = 2 * 1024 * 1024;
    let mut bytes = Vec::new();
    io::stdin()
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| IngestError::Io("cannot read fixture".into()))?;
    let invalid = || IngestRefusal::new(codes::REF_QUARANTINED, "invalid or oversized KA input");
    if bytes.len() as u64 > MAX || std::env::args_os().len() != 1 {
        return Err(invalid().into());
    }
    let input: Request = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    let id = input.id.clone();
    let rev = input.revision;
    let answer = evaluate(input)?;
    let mut result =
        json!({"id":id,"revision":rev,"values":answer.values,"refusals":[],"next_actions":[]});
    let mut code = 0;
    if let Some(r) = answer.refusal {
        code = r.exit().code();
        result["refusals"] = json!([r.to_wire()]);
        result["next_actions"] = json!([r.next()]);
    }
    Ok((result, code))
}

fn main() -> ExitCode {
    let (reply, code) = run().unwrap_or_else(|error| {
        let r = match error {
            IngestError::Refused(r) => r,
            _ => IngestRefusal::new(codes::REF_QUARANTINED, "invalid KA input or arithmetic"),
        };
        (
            json!({"refusals":[r.to_wire()],"next_actions":[r.next()]}),
            r.exit().code(),
        )
    });
    println!("{reply}");
    ExitCode::from(code)
}
