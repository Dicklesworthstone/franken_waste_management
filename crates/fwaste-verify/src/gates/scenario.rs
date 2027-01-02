//! A reviewed scenario pass must carry the signed header, even when the
//! recipient has no approval pin yet. The record stores a set of hashes.
//! Recompute the ordered manifest to check paths, content and registration.

use super::{RecordReport, digest, is_digest, json, to_canonical_bytes};
use crate::e2e::scenarios::{by_command, capacity, texas};
use std::collections::BTreeSet;

impl RecordReport {
    /// Only called after authentication. Keep failed attempts in the history
    /// even if their logs ended before the first step.
    pub(super) fn check_registered_log(&self, bytes: &[u8]) -> Result<(), String> {
        let command = self.field("command");
        if !self.counts || !command.starts_with("e2e:") {
            return Ok(());
        }
        crate::plan::scenarios::require_inventory(command)?;
        // A private diagnostic has no public step inventory, but its last
        // step still needs the same terminator the runner requires.
        if !bytes.ends_with(b"\n") {
            return Err("the E2E log is missing the final line feed".into());
        }
        let mut stream = std::str::from_utf8(bytes).map_err(|_| "non-UTF-8 scenario log")?;
        let Some(scenario) = by_command(command) else {
            return Ok(());
        };
        if self.field("gate") != scenario.gate || self.field("milestone") != scenario.milestone {
            return Err(format!(
                "{} needs {} at {}",
                scenario.command, scenario.gate, scenario.milestone
            ));
        }
        let mut read = |label: &str| -> Result<&str, String> {
            let invalid = || format!("missing or invalid {label} digest in the selected log");
            let (line, rest) = stream.split_once('\n').ok_or_else(invalid)?;
            stream = rest;
            line.strip_prefix(label)
                .and_then(|value| value.strip_prefix(' '))
                .filter(|d| is_digest(d))
                .ok_or_else(invalid)
        };
        let mut inputs = BTreeSet::new();
        let mut files = Vec::new();
        for path in scenario.inputs {
            let hash = read(&format!("input {path}"))?;
            texas::check_input(command, path, hash)?;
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
        if scenario.task == "BD-140a" {
            let pin = capacity::observation_pin(stream, self.field("at"))?;
            if !files
                .iter()
                .any(|(name, hash)| **name == capacity::OBSERVATION && *hash == pin.as_str())
            {
                return Err("Michigan observation differs from the selected input".into());
            }
        }
        scenario.check_log(stream, self.field("checkout"))
    }
}
