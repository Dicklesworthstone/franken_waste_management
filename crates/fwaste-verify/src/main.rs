//! `fwaste-verify bundle <path> [--as-of <YYYY-MM-DDTHH:MM:SSZ>]`: verify a bundle offline and print one
//! `FMT-ENV-1` envelope as canonical JSON. The exit code is the envelope's (0 verified, 2 usage, 8 verification
//! failure).

use fwaste_verify::{VerifyError, envelope, utc_now, verify_bundle};
use std::io::Write;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (outcome, as_of) = match args.as_slice() {
        [verb, path] if verb == "bundle" => (verify_bundle(Path::new(path)), utc_now()),
        [verb, path, flag, t] if verb == "bundle" && flag == "--as-of" => {
            match fwaste_wire::envelope::check_as_of(t) {
                Ok(()) => (verify_bundle(Path::new(path)), t.clone()),
                Err(e) => (
                    Err(VerifyError::Usage(format!("--as-of: {e:?}"))),
                    utc_now(),
                ),
            }
        }
        _ => (
            Err(VerifyError::Usage(
                "usage: fwaste-verify bundle <path> [--as-of <YYYY-MM-DDTHH:MM:SSZ>]".into(),
            )),
            utc_now(),
        ),
    };
    let (env, code) = envelope(&outcome, &as_of);
    // `Envelope::to_canonical_bytes` checks FMT-ENV-1 first: this never prints an envelope that breaks the contract.
    let mut line = env
        .to_canonical_bytes()
        .expect("every outcome's envelope meets FMT-ENV-1 (unit-tested)");
    line.push(b'\n');
    let _ = std::io::stdout().write_all(&line);
    std::process::exit(code);
}
