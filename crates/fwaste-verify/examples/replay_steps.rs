//! Inspect a local ADR-VER-04 run before sending a registration to an independent
//! runner. A public log cannot expose swapped original outputs on its own.
//! Usage: replay_steps e2e:bd-238 RUN_ID CAPTURE_DIRECTORY < steps.jsonl

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_wire::envelope::NextAction;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

fn inspect(args: &[String]) -> Result<usize, String> {
    let [command, run, dir] = args else {
        return Err("supply e2e:<name>, the run id, the capture directory and stdin".into());
    };
    let dir = Path::new(dir);
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("supply the original capture directory".into());
    }
    let mut stream = String::new();
    io::stdin()
        .read_to_string(&mut stream)
        .map_err(|_| "cannot read the run's step log")?;
    let count = fwaste_verify::e2e::scenarios::replay(command, run, &stream, |name| {
        let file = dir.join(format!("{:x}", Sha256::digest(name.as_bytes())));
        if !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(format!("missing or substituted capture for {name}"));
        }
        fs::read(file).map_err(|_| format!("unreadable capture for {name}"))
    })?;
    let found = fs::read_dir(dir)
        .and_then(|mut files| files.try_fold(0, |n, entry| entry.map(|_| n + 1)))
        .map_err(|_| "cannot inventory the original capture directory")?;
    if found != count {
        return Err("unexpected extra captures".into());
    }
    Ok(count)
}

fn rejection(error: &Refusal) -> serde_json::Value {
    // The two inputs here are a step log and a set of original responses.
    // Neither is a journal that replay.diff could open.
    let remedy = NextAction::human(
        "Check the scenario name and run ID against the original step log and capture directory. \
         Keep the originals. If a response is missing, rerun the complete scenario in a fresh private directory.",
    );
    json!({"exit":error.exit().code(), "refusals":[{"code":error.code.code(),
           "why":error.cause}], "next_actions":[remedy]})
}

fn main() -> ExitCode {
    match inspect(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(count) => {
            println!("{}", json!({"checked_steps": count, "signed": false}));
            ExitCode::SUCCESS
        }
        Err(why) => {
            let error = Refusal::new(RefCode::Ref531, why);
            println!("{}", rejection(&error));
            ExitCode::from(error.exit().code())
        }
    }
}

#[test]
fn an_incomplete_capture_needs_the_original_run() {
    let why = fwaste_verify::e2e::scenarios::replay("e2e:bd-241", "test", "", |_| {
        panic!("a missing log must fail before opening a capture")
    })
    .unwrap_err();
    let refused = rejection(&Refusal::new(RefCode::Ref531, why));
    assert_eq!(refused["exit"], 8);
    assert_eq!(refused["refusals"][0]["code"], "FWASTE-REF-531");
    let next: NextAction = serde_json::from_value(refused["next_actions"][0].clone()).unwrap();
    next.check().unwrap();
    assert!(next.argv.is_empty());
    assert!(next.why.contains("original step log") && next.why.contains("fresh private directory"));
}
