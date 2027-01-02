//! A selection is the operator's saved output from one
//! `fwaste-verify record --candidate` per due exit. The file selects
//! evidence. Only the authenticated record directory supplies evidence.
use super::{RecordReport, VERB, candidate_digest};
use crate::{VerifyError, envelope_with, is_digest};
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct Selection {
    approved: BTreeMap<String, Envelope>,
}

impl Selection {
    pub fn read(file: &Path) -> Result<Self, VerifyError> {
        let bad = |why: String| VerifyError::Usage(format!("--selected {}: {why}", file.display()));
        let text = std::fs::read_to_string(file).map_err(|e| bad(e.to_string()))?;
        let mut approved = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            let malformed = || {
                bad(format!(
                    "line {} needs a successful fwaste-verify record --candidate reply for a whole gate",
                    i + 1
                ))
            };
            let env = Envelope::<Value>::decode(line.as_bytes()).map_err(|_| malformed())?;
            let report = env.result.as_ref().ok_or_else(malformed)?;
            let gate = report["gate"].as_str().ok_or_else(malformed)?.to_owned();
            if env.verb != VERB
                || !env.ok
                || report["report"] != "gate_record"
                || !super::is_gate_id(&gate)
                || report["command"] != format!("gate:{gate}")
                || !report["record"].as_str().is_some_and(is_digest)
                || !env.plan_digest.as_deref().is_some_and(is_digest)
            {
                return Err(malformed());
            }
            if approved.insert(gate.clone(), env).is_some() {
                return Err(bad(format!(
                    "select one result per gate. {gate} occurs twice"
                )));
            }
        }
        Ok(Self { approved })
    }

    /// Reconstruct the response from the independently authenticated record
    /// and its actual signer. Even a repeat on identical inputs has its own id.
    pub fn mismatch(&self, run: &RecordReport) -> Result<Option<&'static str>, VerifyError> {
        let Some(saved) = self.approved.get(run.field("gate")) else {
            return Ok(Some("no selected reply for this gate"));
        };
        let pin = candidate_digest(&run.body, &run.signer).map_err(VerifyError::Usage)?;
        if saved.plan_digest.as_deref() != Some(pin.as_str()) {
            return Ok(Some("different candidate from the selected plan"));
        }
        let (mut actual, _) = envelope_with(VERB, Ok(run.to_json()), &saved.as_of);
        actual.plan_digest = Some(pin);
        Ok((actual != *saved).then_some("different record from the selected verification"))
    }

    pub fn outside(&self, due: &BTreeSet<&str>) -> Vec<&str> {
        self.approved
            .keys()
            .map(String::as_str)
            .filter(|k| !due.contains(k))
            .collect()
    }

    pub fn summary(&self) -> Value {
        let checks: BTreeMap<_, _> = self
            .approved
            .iter()
            .map(|(gate, reply)| {
                let result = reply.result.as_ref().expect("checked on input");
                (
                    gate,
                    json!({"candidate":reply.plan_digest,"record":result["record"]}),
                )
            })
            .collect();
        json!(checks)
    }
}
