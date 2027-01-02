//! Check the private byte stream before emitting ADR-VER-04 lines to the host.
use fwaste_verify::e2e::{ExpectedStep, check_registered};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{collections::BTreeMap, fmt::Write};

pub(super) struct Visit {
    pub(super) gate: &'static str,
    pub(super) run: String,
    pub(super) lines: Vec<String>,
    pub(super) steps: Vec<ExpectedStep>,
    pub(super) outputs: BTreeMap<String, String>,
}

impl Visit {
    /// The log as the harness writes it: every line ends in a line feed, the last one too.
    fn transcript(&self) -> String {
        self.lines.iter().map(|line| format!("{line}\n")).collect()
    }

    pub(super) fn replay(&self) -> Result<usize, String> {
        // The verifier checks the entire inventory first, then requests each
        // capture in order. A tampered step must never select a reply.
        let mut lines = self.lines.iter();
        check_registered(
            &self.transcript(),
            &self.run,
            self.gate,
            &self.steps,
            |name| {
                let line = lines.next().ok_or("missing log line")?;
                let body = self.outputs.get(name).ok_or("missing reply")?;
                Ok(format!("{line}\n{body}").into_bytes())
            },
        )
    }

    pub(super) fn alter(&mut self, name: &str, field: &str, value: Value) {
        let i = self
            .lines
            .iter()
            .position(|line| serde_json::from_str::<Value>(line).unwrap()["step"] == name)
            .unwrap();
        let mut step: Value = serde_json::from_str(&self.lines[i]).unwrap();
        let body = &self.outputs[name];
        let mut env: Value = serde_json::from_str(body).unwrap();
        let old = if let Some(path) = field.strip_prefix("response") {
            let slot = env.pointer_mut(path).unwrap();
            assert_ne!(*slot, value);
            *slot = value;
            let updated = format!("{env}\n");
            step["envelope_digest"] =
                json!(format!("sha256:{:x}", Sha256::digest(updated.as_bytes())));
            self.outputs.insert(name.to_owned(), updated)
        } else {
            let slot = step.pointer_mut(field).unwrap();
            assert_ne!(*slot, value);
            *slot = value;
            None
        };
        let original = std::mem::replace(&mut self.lines[i], step.to_string());
        let Err(reason) = self.replay() else {
            panic!("accepted {name} {field}");
        };
        if field == "/step" {
            assert!(
                reason.starts_with(&format!("step {} (", i + 1))
                    && reason.contains(") differs from the registered task"),
                "{reason}"
            );
        }
        self.lines[i] = original;
        if let Some(body) = old {
            self.outputs.insert(name.to_owned(), body);
        }
    }

    pub(super) fn relay(&self, marker: &str) {
        // Cargo prints a test name on the first line. Keep it out of the packet.
        let mut relay = String::new();
        for line in &self.lines {
            let row: Value = serde_json::from_str(line).unwrap();
            let name = row["step"].as_str().unwrap();
            write!(relay, "{marker} {name} ").unwrap();
            for byte in self.outputs[name].bytes() {
                write!(relay, "{byte:02x}").unwrap();
            }
            relay.push('\n');
        }
        print!("\n{relay}{}", self.transcript());
    }
}
