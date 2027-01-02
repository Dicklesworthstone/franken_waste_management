//! Named, read-only inputs for the installed tour. The verbs parse the original
//! file bytes through their normal entry points. No answer is embedded here.
use crate::source_cmd::read_pinned;
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_wire::envelope::{Envelope, NextAction};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::Path;

pub(crate) struct Example {
    pub name: &'static str,
    pub text: &'static str,
}

pub(crate) const PROFILE: Example = Example {
    name: "fwaste:example/e124",
    text: include_str!("../../../tests/e2e/gate-decide-01-m0-arm/e124.json"),
};

pub(crate) const LOADS: Example = Example {
    name: "fwaste:example/loads",
    text: include_str!("../../../tests/e2e/bd-039/loads.json"),
};

pub(crate) const NETWORK: Example = Example {
    name: "fwaste:example/network",
    text: include_str!("../../../tests/e2e/bd-039/network.json"),
};

// The paired synthetic files are built by test_state_cards.py. No capture
// or operator records are shipped with the executable.
pub(crate) const SITES: Example = Example {
    name: "fwaste:example/sites",
    text: include_str!("../../../tests/e2e/bd-043/pilot-index.json"),
};

pub(crate) const STATE_CARDS: Example = Example {
    name: "fwaste:example/state-cards",
    text: include_str!("../../../tests/e2e/bd-043/pilot-cards.json"),
};

pub(crate) fn missing_release(verb: &str, as_of: &str, why: &str) -> Envelope {
    // A local import never grants access or establishes a replacement digest.
    let mut env = Refusal::new(RefCode::Ref253, why).envelope(verb, as_of);
    let next = NextAction::human(why);
    for r in &mut env.refusals {
        r.next = next.clone();
    }
    env.next_actions = vec![next];
    env
}

impl Example {
    pub fn pin(&self) -> String {
        format!("sha256:{:x}", Sha256::digest(self.text.as_bytes()))
    }

    pub fn description(&self) -> Value {
        json!({"name": self.name, "scope": "synthetic", "sha256": self.pin(), "text": self.text})
    }

    /// A local file and a named example both need the caller's exact pin.
    pub fn required(&self, path: &str, pin: &str) -> Result<Vec<u8>, RefCode> {
        if path == self.name {
            (pin == self.pin())
                .then(|| self.text.as_bytes().to_vec())
                .ok_or(RefCode::Ref530)
        } else {
            read_pinned(Path::new(path), pin)
        }
    }
}
