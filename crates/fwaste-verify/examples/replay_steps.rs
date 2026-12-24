//! Inspect a local ADR-VER-04 run before sending a registration to an independent
//! runner. A public log cannot expose swapped original outputs on its own.
//! Usage: replay_steps e2e:bd-238 RUN_ID CAPTURE_DIRECTORY < steps.jsonl

use fwaste_core::refusal::{RefCode, Refusal};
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

fn main() -> ExitCode {
    match inspect(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(count) => {
            println!("{}", json!({"checked_steps": count, "signed": false}));
            ExitCode::SUCCESS
        }
        Err(why) => {
            let error = Refusal::new(RefCode::Ref531, why);
            println!(
                "{}",
                json!({"exit":error.exit().code(), "refusals":[{"code":error.code.code(),
                       "why":error.cause}], "next_actions":[error.next()]})
            );
            ExitCode::from(error.exit().code())
        }
    }
}
