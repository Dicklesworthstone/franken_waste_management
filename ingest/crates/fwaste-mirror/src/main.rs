//! `fwaste-mirror` binary entry point (ADR-DATA-01, §12).

#![forbid(unsafe_code)]

use std::io::{self, Write};
use std::process::ExitCode as ProcessExit;

fn main() -> ProcessExit {
    let args: Result<Vec<_>, _> = std::env::args_os()
        .skip(1)
        .map(|v| v.into_string())
        .collect();
    let (_, env) = match args {
        Ok(args) => fwaste_mirror::dispatch(&args),
        Err(_) => fwaste_mirror::invalid_arguments(),
    };
    let (exit, bytes) = fwaste_mirror::encode_envelope(&env);
    let mut out = io::stdout().lock();
    let _ = out.write_all(&bytes);
    let _ = out.write_all(b"\n");
    ProcessExit::from(exit.code())
}
