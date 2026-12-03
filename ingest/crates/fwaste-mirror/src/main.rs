//! `fwaste-mirror` binary entry point (ADR-DATA-01, §12).

#![forbid(unsafe_code)]

use std::io::{self, Write};
use std::process::ExitCode as ProcessExit;

fn main() -> ProcessExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (exit, env) = fwaste_mirror::dispatch(&args);
    let bytes = fwaste_mirror::encode_envelope(&env);
    let mut out = io::stdout().lock();
    let _ = out.write_all(&bytes);
    let _ = out.write_all(b"\n");
    ProcessExit::from(exit.code())
}
