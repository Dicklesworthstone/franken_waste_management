//! BD-140a. A dated transcription stays in the runner's isolated home.
//! Only the selected script gets the approved input on stdin. The retained
//! paths and their digests, never their contents, enter the signed manifest.
use super::{INPUT_KIND, RunError, checked_file, digest, from_strict_json, utc_now};
use fwaste_core::RefCode;
use fwaste_core::rights::{DatasetRights, IntendedUse, ServiceRoute, authorize};
use fwaste_core::time::TxTime;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::process::Command;

pub(super) const ID: &str = "e2e:bd-140a";
pub(super) const KNOWN: &str = "FWASTE_MI_KNOWN_FROM";
pub(super) const SHA: &str = "FWASTE_MI_SHA256";
const RIGHTS: &str = "retained/mi.rswl/rights.json";
const CLOCK: &str = fwaste_verify::e2e::scenarios::capacity::OBSERVATION;
const TABLE: &str = "retained/mi.rswl/table4.csv";

fn missing() -> RunError {
    RunError::Holdout(
        RefCode::Ref253,
        "Supply the retained Michigan FY2025 release, UTC observation and rights in the runner home.",
    )
}

fn denied() -> RunError {
    RunError::Holdout(
        RefCode::Ref250,
        "Select reviewed rights for isolated analysis of Michigan FY2025 Table 4.",
    )
}

fn input(home: &Path, path: &str, limit: u64) -> Result<(File, Vec<u8>), RunError> {
    let path = checked_file(home, path)
        .map_err(|_| {
            RunError::Unapproved("Use regular files in the private Michigan directory.".into())
        })?
        .ok_or_else(missing)?;
    let mut file = File::open(path).map_err(|_| missing())?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| missing())?;
    if bytes.is_empty() || bytes.len() as u64 > limit {
        return Err(RunError::Unapproved(
            "Check the size of the selected Michigan input.".into(),
        ));
    }
    Ok((file, bytes))
}

pub(super) struct Release {
    pub files: [(&'static str, String); 3],
    table: File,
    known: String,
    hash: String,
}

pub(super) fn load(home: &Path) -> Result<Release, RunError> {
    // A selected path or a tier label alone never establishes permission.
    let (_, terms) = input(home, RIGHTS, 2 << 20)?;
    let rights: DatasetRights = from_strict_json(&terms).map_err(|_| denied())?;
    if rights.rights_ref != "rights:mi.rswl@FY2025:table4"
        || rights.release != "FY2025:table4"
        || !matches!(rights.theme.as_deref(), None | Some("table4"))
        || authorize(&rights, "mi.rswl", IntendedUse::InternalT3IsolatedLane)
            .map_err(|_| denied())?
            != ServiceRoute::IsolatedT3Lane
    {
        return Err(denied());
    }
    let (_, clock) = input(home, CLOCK, 21)?;
    let known = std::str::from_utf8(&clock)
        .ok()
        .and_then(|s| s.strip_suffix('\n'))
        .filter(|s| {
            TxTime::parse(s).is_ok() && *s >= "2026-03-11T00:00:00Z" && *s <= utc_now().as_str()
        })
        .ok_or(RunError::Holdout(
            RefCode::Ref208,
            "Supply the actual UTC observation time between publication and now.",
        ))?;
    let (mut table, data) = input(home, TABLE, 2 << 20)?;
    table.rewind().map_err(|_| missing())?;
    Ok(Release {
        files: [
            (RIGHTS, digest(INPUT_KIND, &terms)),
            (CLOCK, digest(INPUT_KIND, &clock)),
            (TABLE, digest(INPUT_KIND, &data)),
        ],
        table,
        known: known.to_owned(),
        hash: format!("{:x}", Sha256::digest(&data)),
    })
}

impl Release {
    pub(super) fn select(self, command: &mut Command, inputs: &Value) -> Result<(), RunError> {
        let matches = inputs
            .as_array()
            .is_some_and(|values| self.files.iter().all(|item| values.contains(&json!(item))));
        if !matches {
            return Err(RunError::Unapproved(
                "Restore all three approved Michigan inputs.".into(),
            ));
        }
        // Keep the checked descriptor open. The child hashes the received
        // bytes and the runner reselects the three inputs before signing.
        command
            .stdin(self.table)
            .env(KNOWN, self.known)
            .env(SHA, self.hash);
        Ok(())
    }
}
