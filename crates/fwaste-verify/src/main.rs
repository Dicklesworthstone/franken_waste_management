//! `fwaste-verify`: verify offline and print one `FMT-ENV-1` envelope as canonical JSON. The exit code is the
//! envelope's (0 verified, 2 usage, 3 refused wording, 8 verification failure).
//!
//! - `fwaste-verify envelope <file>`: check one saved FMT-ENV-1 response, including its claim fields and refusals.
//! - `fwaste-verify steps <log> --run-id <id> --captures <dir> --scenario <e2e:name>`: replay original outputs.
//!   For a transcript outside the reviewed scenarios, use a separately supplied `--log-pin <digest>` instead.
//! - `fwaste-verify wording <file>`: check draft text for the eight guarded claims and suggest a rewrite.
//! - `fwaste-verify bundle <path> [--receipt-pin <digest>] [--as-of <YYYY-MM-DDTHH:MM:SSZ>]`: a bundle's manifest, journal, CAS and receipts.
//! - `fwaste-verify record <dir> --gate <id> --checkout <commit> --trust <file> [--candidate <digest>] [--as-of <t>]`: a gate runner's
//!   signed `GateRecord` (ADR-VER-02).
//! - `fwaste-verify beads audit <issues.jsonl> [--root <dir>] [--records <dir> --trust <file> [--plans <file>]]`: every closed bead
//!   cites a gate record or its bootstrap bundle, and the evidence checks (ADR-VER-05; GATE-VERIFY-02).
//! - `fwaste-verify gates [--milestone <m>] [--records <dir> --trust <file> [--selected <jsonl>]]`:
//!   inspect the register or verify all selected exit records for one milestone (BD-008, BD-022).
//! - `fwaste-verify plan check [--plan <file>]`: the plan's own registries, offline (GATE-REG-01; BD-008).

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (env, code) = fwaste_verify::cli(&args);
    // `Envelope::to_canonical_bytes` checks FMT-ENV-1 first: this never prints an envelope that breaks the contract.
    let mut line = env
        .to_canonical_bytes()
        .expect("every outcome's envelope meets FMT-ENV-1 (unit-tested)");
    line.push(b'\n');
    let _ = std::io::stdout().write_all(&line);
    std::process::exit(code);
}
