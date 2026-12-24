//! BD-027. The Node result, ledger card and bundle replay reproduce the
//! public card. The verified receipt report must refer to the trace's root.

use crate::Report;
use fwaste_wire::envelope::{Determinism, Envelope, World};

pub(in crate::e2e) const GOLDEN: &[u8] =
    include_bytes!("../../../tests/golden/thin_trace_card.json");
pub(super) const ROOT: &str = "the_trace_is_bitwise_deterministic";

pub(in crate::e2e) fn is_card(name: &str) -> bool {
    matches!(
        name,
        "card_recomputed_independently"
            | "the_card_matches_the_independently_computed_golden"
            | "the_trace_replays_from_the_bundle_alone"
    )
}

#[derive(Default)]
pub(in crate::e2e) struct Trace {
    head: Option<String>,
}

impl Trace {
    pub(in crate::e2e) fn plain(&mut self, name: &str, output: &[u8]) -> Result<(), &'static str> {
        if name == ROOT {
            let head = std::str::from_utf8(output).map_err(|_| "invalid trace root")?;
            if !crate::is_digest(head) || self.head.is_some() {
                return Err("invalid or repeated trace root");
            }
            self.head = Some(head.to_owned());
        } else if !is_card(name) || output != GOLDEN {
            return Err("expected the original trace card");
        }
        Ok(())
    }

    pub(in crate::e2e) fn response(&self, env: Envelope) -> Result<(), &'static str> {
        if env.world != World::Sim
            || env.determinism != Determinism::Bitwise
            || env.as_of != "2027-01-15T08:00:00Z"
            || env.principal.is_some()
            || env.mandate.is_some()
            || env.plan_digest.is_some()
            || !env.receipts.is_empty()
        {
            return Err("expected a read-only Sim trace at the declared cut");
        }
        match env.verb.as_str() {
            "trace.card" if !env.ok && env.result.is_none() => Ok(()),
            "verify.bundle" => {
                // Manifest covers the journal, receipts and three payloads.
                let report = Report {
                    files: 5,
                    journal_entries: Some(3),
                    head: Some(self.head.clone().ok_or("missing trace root")?),
                    payloads_verified: 3,
                    receipts: 3,
                    ..Report::default()
                };
                if env.result != Some(report.to_json()) {
                    return Err("bundle report differs from the trace root or receipt counts");
                }
                Ok(())
            }
            _ => Err("expected a trace refusal without a card"),
        }
    }
}
