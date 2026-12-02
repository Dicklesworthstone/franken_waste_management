//! `fwaste-gaterun`: run a registered gate on a clean checkout and sign its `GateRecord`; print one `FMT-ENV-1`
//! envelope as canonical JSON. The exit code is the envelope's (0 pass, 2 usage, 4 the gate failed, 5 missing input).

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (env, code) = xtask::gaterun::cli(&args);
    // `Envelope::to_canonical_bytes` checks FMT-ENV-1 first: this never prints an envelope that breaks the contract.
    let mut line = env
        .to_canonical_bytes()
        .expect("every outcome's envelope meets FMT-ENV-1 (tested)");
    line.push(b'\n');
    let _ = std::io::stdout().write_all(&line);
    std::process::exit(code);
}
