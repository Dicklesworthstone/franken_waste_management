//! A scenario pass used as closure evidence must carry the signed header
//! from an approved run. The record stores a set of hashes. Recompute the
//! ordered input manifest so that paths, content and registration all agree.

use super::{LOG, LOG_KIND, RecordReport, digest, is_digest, json, to_canonical_bytes};
use crate::e2e::scenarios::by_command;
use std::collections::BTreeSet;
use std::path::Path;

impl RecordReport {
    /// Only called after authentication. Keep failed attempts in the history
    /// even if their logs ended before the first step.
    pub(crate) fn check_selected_log(&self, dir: &Path) -> Result<(), String> {
        let Some(scenario) = by_command(self.field("command")).filter(|_| self.counts) else {
            return Ok(());
        };
        if self.field("gate") != scenario.gate || self.field("milestone") != scenario.milestone {
            return Err(format!(
                "{} needs {} at {}",
                scenario.command, scenario.gate, scenario.milestone
            ));
        }
        let bytes = std::fs::read(dir.join(LOG)).map_err(|e| e.to_string())?;
        if digest(LOG_KIND, &bytes) != self.field("log") {
            return Err("the scenario log changed after verification".into());
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| "non-UTF-8 scenario log")?;
        let mut lines = text.split_inclusive('\n');
        let mut read = |label: &str| -> Result<&str, String> {
            lines
                .next()
                .and_then(|line| line.strip_suffix('\n'))
                .and_then(|line| line.strip_prefix(label))
                .and_then(|value| value.strip_prefix(' '))
                .filter(|d| is_digest(d))
                .ok_or_else(|| format!("missing or invalid {label} digest in the selected log"))
        };
        let mut inputs = BTreeSet::new();
        let mut files = Vec::new();
        for path in scenario.inputs {
            let hash = read(&format!("input {path}"))?;
            inputs.insert(hash);
            files.push((path, hash));
        }
        let registration = read("registration")?;
        let manifest = read("manifest")?;
        let raw = to_canonical_bytes(&json!({"files":files,"registration":registration}))
            .map_err(|e| e.to_string())?;
        inputs.insert(manifest);
        if digest("gate_input_manifest", &raw) != manifest || json!(inputs) != self.body["inputs"] {
            return Err(
                "scenario registration and ordered inputs differ from the approved manifest".into(),
            );
        }
        let stream = lines.collect::<String>();
        scenario.check_log(&stream, self.field("checkout"))
    }
}
