//! Only the step line and digests leave the runner. The evidence lives alongside Git's
//! private checkout metadata, outside the synced source and the published record.

use super::{Registered, RunError, read_input};
use sha2::{Digest as _, Sha256};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::Command;

const CAPTURE: &str = ".git/fwaste-e2e";

pub(super) fn prepare(work: &Path, command: &mut Command) -> Result<(), RunError> {
    let dir = work.join(CAPTURE);
    let mut builder = std::fs::DirBuilder::new();
    let private = builder
        .mode(0o700)
        .create(&dir)
        .and_then(|()| dir.canonicalize())
        .map_err(|e| {
            RunError::Missing(format!("cannot reserve the runner's step directory: {e}"))
        })?;
    command.env("FWASTE_E2E_CAPTURE", private);
    Ok(())
}

pub(super) fn check(
    cmd: &Registered,
    work: &Path,
    log: &[u8],
    preamble: &str,
    run: &str,
) -> Result<usize, String> {
    let stream = log
        .strip_prefix(preamble.as_bytes())
        .ok_or("the registered log header changed")?;
    let text = std::str::from_utf8(stream).map_err(|_| "non-UTF-8 step log")?;
    if cmd.id == super::holdout::ID {
        use fwaste_verify::e2e::scenarios::capacity::{OBSERVATION, observation_pin};
        let pin = observation_pin(text, &super::utc_now())?;
        let approved = format!("input {OBSERVATION} {pin}");
        if !preamble.lines().any(|line| line == approved) {
            return Err("Michigan observation differs from the selected input".into());
        }
    }
    let dir = work.join(CAPTURE);
    let count = fwaste_verify::e2e::check_registered(text, run, &cmd.gate, &cmd.steps, |name| {
        let file = format!("{CAPTURE}/{:x}", Sha256::digest(name.as_bytes()));
        read_input(work, &file).map_err(|_| "missing or unreadable step output".into())
    })?;
    if std::fs::read_dir(dir)
        .map_err(|_| "missing step directory")?
        .count()
        != count
    {
        return Err("the capture directory contains unlogged steps".into());
    }
    Ok(count)
}
