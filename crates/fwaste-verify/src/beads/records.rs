//! Resolve citations once, then compare them with all verified reruns, including
//! those the author omitted from the close reason.
use super::plans::Pins;
use super::{Check, RECORD_CITE, Standing};
use crate::VerifyError;
use crate::gates::history::{Attempt, Build, History, latest};
use crate::gates::{RecordReport, candidate_digest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(super) struct RecordIndex<'a> {
    // Record id -> (the cited run, the effective run of its command, arm and build).
    verified: BTreeMap<&'a str, (&'a Attempt, &'a RecordReport)>,
    rejected: BTreeMap<&'a str, String>,
}

impl<'a> RecordIndex<'a> {
    pub(super) fn new(history: &'a History) -> Self {
        let mut index = Self::default();
        for group in history.groups.values() {
            let last = latest(group.iter().map(|a| &a.result)).expect("nonempty group");
            for attempt in group {
                let r = &attempt.result;
                index.verified.insert(&r.record, (attempt, last));
            }
        }
        for rejected in &history.rejected {
            if let Some(id) = rejected.id.as_deref() {
                let why = match &rejected.error {
                    VerifyError::Refused(r) => format!("{} ({})", r.cause, r.evidence.join("; ")),
                    VerifyError::Usage(why) => why.clone(),
                };
                index.rejected.insert(id, why);
            }
        }
        index
    }

    pub(super) fn judge(
        &self,
        ids: &[String],
        checks: &Result<Vec<Check>, String>,
        dir: Option<&Path>,
        pins: Option<&Pins>,
    ) -> Standing {
        let checks = match checks {
            Ok(c) => c,
            Err(why) => return Standing::Unsupported { why: why.clone() },
        };
        if let Some(pins) = pins {
            let named: BTreeSet<_> = pins.keys().cloned().collect();
            let required: BTreeSet<_> = checks.iter().map(Check::name).collect();
            if named != required {
                let missing = required.difference(&named).collect::<Vec<_>>();
                let extra = named.difference(&required).collect::<Vec<_>>();
                return Standing::Unsupported {
                    why: format!(
                        "approved plans do not match the required checks. Missing {missing:?}, unexpected {extra:?}"
                    ),
                };
            }
        }
        if ids.is_empty() {
            return Standing::Unsupported {
                why: format!(
                    "no record cited for approved checks {:?}",
                    checks.iter().map(Check::name).collect::<Vec<_>>()
                ),
            };
        }
        let Some(dir) = dir else {
            return Standing::Unsupported {
                why: format!(
                    "cites {RECORD_CITE}{}, but no --records and --trust were given to check it",
                    ids[0]
                ),
            };
        };
        let mut why = Vec::new();
        let mut self_verified = None;
        let mut by_build = BTreeMap::<Build, BTreeMap<String, String>>::new();
        for id in ids.iter().map(String::as_str).collect::<BTreeSet<_>>() {
            let Some(&(attempt, last)) = self.verified.get(id) else {
                why.push(match self.rejected.get(id) {
                    Some(error) => format!("record {id} does not verify: {error}"),
                    None => format!(
                        "cites {RECORD_CITE}{id}, which no record under {} has",
                        dir.display()
                    ),
                });
                continue;
            };
            let r = &attempt.result;
            let ours: Vec<_> = checks
                .iter()
                .filter(|c| c.is_run_by(r))
                .map(Check::name)
                .collect();
            if ours.is_empty() {
                why.push(format!(
                    "record {id} is for {} at {} ({}), not a gate or KA row this bead closes on or its required scenario {:?}",
                    r.field("gate"),
                    r.field("milestone"),
                    r.field("command"),
                    checks.iter().map(Check::name).collect::<Vec<_>>()
                ));
            } else if r.body["result"]["kind"] == "pass_self_verified" {
                self_verified = Some(r.record.clone());
            } else if !r.counts {
                why.push(format!(
                    "record {id} verifies but its result is {}, which does not count",
                    r.body["result"]["kind"]
                ));
            } else if let Some(reason) = r.withheld(last) {
                why.push(format!(
                    "{} record {id} is withheld ({reason}). Latest record {} at {} has result {}",
                    ours.join(", "),
                    last.record,
                    last.field("at"),
                    last.body["result"]["kind"]
                ));
            } else {
                let candidate = match pins
                    .map(|_| candidate_digest(&r.body, &r.signer))
                    .transpose()
                {
                    Ok(c) => c,
                    Err(e) => {
                        why.push(format!("record {id} has no verifiable candidate: {e}"));
                        continue;
                    }
                };
                for check in ours {
                    if let (Some(pins), Some(actual)) = (pins, &candidate)
                        && &pins[&check] != actual
                    {
                        why.push(format!("{check} record {id} differs from the approved plan. Expected {}, verified {actual}", pins[&check]));
                        continue;
                    }
                    if pins.is_some()
                        && let Err(reason) = r.check_selected_log(&dir.join(&attempt.dir))
                    {
                        why.push(format!("{check} record {id}: {reason}"));
                        continue;
                    }
                    let found = by_build.entry(r.build()).or_default();
                    found.entry(check).or_insert_with(|| r.record.clone());
                }
            }
        }
        for ([checkout, closure, toolchain], found) in by_build {
            let missing: Vec<_> = checks
                .iter()
                .map(Check::name)
                .filter(|n| !found.contains_key(n))
                .collect();
            if missing.is_empty() {
                return Standing::Record {
                    checkout,
                    closure,
                    toolchain,
                    records: found.into_iter().collect(),
                };
            }
            why.push(format!(
                "at checkout {checkout}, closure {closure}, toolchain {toolchain}, no passing record is cited for {}",
                missing.join(", ")
            ));
        }
        match self_verified {
            Some(record) => Standing::PassSelfVerified { record },
            None => Standing::Unsupported {
                why: why.join("; "),
            },
        }
    }

    /// Bootstrap bundles predate the runner. The latest rerun of a required
    /// check takes precedence, including a failure tied with a pass.
    pub(super) fn failed_rerun(&self, checks: &[Check]) -> Option<String> {
        checks.iter().find_map(|c| {
            let runs = self.verified.values().map(|&(attempt, _)| &attempt.result);
            let last = latest(runs.filter(|r| c.is_run_by(r)))?;
            (!last.counts).then(|| {
                format!(
                    "the runner's latest record of {} ({} at {}) is {}, not a pass",
                    c.name(),
                    last.record,
                    last.field("at"),
                    last.body["result"]["kind"]
                        .as_str()
                        .expect("verified result")
                )
            })
        })
    }
}
