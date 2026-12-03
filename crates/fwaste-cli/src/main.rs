//! `fwaste`: print one `FMT-ENV-1` envelope as canonical JSON and exit with its code.

use fwaste_core::time::TxTime;
use std::io::Write;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let rt = match fwaste_runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("fwaste: failed to initialize runtime: {e}");
            return ExitCode::from(8);
        }
    };
    let env = match rt.run_checked(|| fwaste_cli::run(&argv, TxTime::from_unix_seconds(now))) {
        Ok(env) => env,
        Err(e) => {
            eprintln!("fwaste: runtime execution failed: {e}");
            return ExitCode::from(8);
        }
    };
    match env.to_canonical_bytes() {
        Ok(mut bytes) => {
            bytes.push(b'\n');
            let mut out = std::io::stdout().lock();
            if out.write_all(&bytes).and_then(|()| out.flush()).is_err() {
                return ExitCode::from(1);
            }
            ExitCode::from(env.exit.code())
        }
        Err(e) => {
            eprintln!(
                "fwaste: the envelope for `{}` failed its own check: {e:?}",
                env.verb
            );
            ExitCode::from(1)
        }
    }
}
