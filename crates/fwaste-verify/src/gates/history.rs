//! One verified history for milestone status and bead closure. The caller supplies
//! the directory, so neither consumer can detect an omitted run.
use super::{RECORD, RECORD_KIND, RecordReport, Trust, VerifyError, digest, verify_registered};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

// Class, rung and milestone select one arm of a gate. A KA rerun cannot
// replace a whole-gate run, even if the arm and build agree.
pub(crate) type Row = [String; 4];
pub(crate) type Build = [String; 3];
type Group = (Row, Build, String);

pub(crate) struct Attempt {
    pub dir: String,
    pub result: RecordReport,
}

impl RecordReport {
    pub(crate) fn field(&self, k: &str) -> &str {
        self.body[k].as_str().expect("verified record field")
    }

    pub(crate) fn build(&self) -> Build {
        ["checkout", "closure", "toolchain"].map(|k| self.field(k).to_owned())
    }

    fn group(&self) -> Group {
        let row = ["gate", "class", "rung", "milestone"].map(|k| self.field(k).to_owned());
        (row, self.build(), self.field("command").to_owned())
    }

    pub(crate) fn withheld(&self, latest: &Self) -> Option<&'static str> {
        if self.field("at") != latest.field("at") {
            Some("superseded by a later verified run")
        } else if !self.counts {
            Some("latest result is not a pass")
        } else if !latest.counts {
            Some("another result at this instant is not a pass")
        } else {
            None
        }
    }
}

/// The signed UTC instants have fixed width, down to the second. A non-pass
/// vetoes every pass at the latest instant. The id only stabilizes diagnostics.
pub(crate) fn latest<'a>(runs: impl Iterator<Item = &'a RecordReport>) -> Option<&'a RecordReport> {
    let key = |r: &'a RecordReport| (r.field("at"), !r.counts, &r.record);
    runs.max_by_key(|r| key(r))
}

pub(crate) struct Rejected {
    pub dir: String,
    pub id: Option<String>,
    pub error: VerifyError,
}

#[derive(Default)]
pub(crate) struct History {
    pub groups: BTreeMap<Group, Vec<Attempt>>,
    pub rejected: Vec<Rejected>,
}

impl History {
    pub fn read(dir: &Path, trust: &Trust) -> Result<Self, VerifyError> {
        let unreadable = |e| VerifyError::Usage(format!("{}: {e}", dir.display()));
        let mut dirs = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            if entry.file_type().map_err(unreadable)?.is_dir() {
                dirs.push(entry.path());
            }
        }
        dirs.sort();
        let mut history = Self::default();
        for path in dirs {
            let dir = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // The first read supplies hints and lets us diagnose a rejected citation.
            // Credit only the id and fields returned together by the verifier.
            let bytes = std::fs::read(path.join(RECORD)).ok();
            let hint = bytes
                .as_deref()
                .and_then(|b| serde_json::from_slice::<Value>(b).ok());
            let body = hint.as_ref().map(|v| &v["body"]).unwrap_or(&Value::Null);
            let expected = |k: &str| body[k].as_str().unwrap_or("");
            match verify_registered(&path, expected("gate"), expected("checkout"), trust) {
                Ok(result) => history
                    .groups
                    .entry(result.group())
                    .or_default()
                    .push(Attempt { dir, result }),
                Err(error) => history.rejected.push(Rejected {
                    dir,
                    id: bytes.map(|b| digest(RECORD_KIND, &b)),
                    error,
                }),
            }
        }
        Ok(history)
    }
}
