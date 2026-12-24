//! Named, read-only inputs for the installed tour. Both verbs parse the original
//! file bytes through their normal entry points. No answer is embedded here.
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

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

impl Example {
    pub fn pin(&self) -> String {
        format!("sha256:{:x}", Sha256::digest(self.text.as_bytes()))
    }

    pub fn description(&self) -> Value {
        json!({"name": self.name, "scope": "synthetic", "sha256": self.pin(), "text": self.text})
    }
}
