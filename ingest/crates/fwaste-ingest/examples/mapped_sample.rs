//! Private pipe used by tools/operator_sample/compare_readers.py.
//! Never pass an operator identifier, a CSV path or a grant on the command line.
use fwaste_ingest::field::join_report::mapped::{MAX_BYTES, reconcile};
use fwaste_ingest::refusals::{IngestError, IngestRefusal, codes};
use serde_json::json;
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut input = Vec::new();
    let invalid = || IngestRefusal::new(codes::REF_QUARANTINED, "invalid mapped sample request");
    let parsed = if std::env::args_os().len() == 1
        && io::stdin()
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut input)
            .is_ok()
    {
        reconcile(&input)
    } else {
        Err(invalid().into())
    };
    let (code, reply) = match parsed {
        Ok(value) => (0, value),
        Err(error) => {
            let refusal = match error {
                IngestError::Refused(r) => r,
                _ => invalid(),
            };
            (
                refusal.exit().code(),
                json!({"status": "refused", "refusal": refusal.to_wire()}),
            )
        }
    };
    let mut out = io::stdout().lock();
    if serde_json::to_writer(&mut out, &reply).is_err() || out.write_all(b"\n").is_err() {
        return ExitCode::from(8);
    }
    ExitCode::from(code)
}
