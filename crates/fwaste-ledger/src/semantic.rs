//! Semantic manifests (ADR-LEDGER-07, review A11): semantics are versioned, not only bytes.
//!
//! A derived claim's identity covers the manifest of everything that gave its inputs meaning, so changing only a
//! parser's unit rule changes the identity, and an old receipt still verifies under the manifest it was made with.

use crate::digest::Digest;
use fwaste_wire::canonical::to_canonical_bytes;
use serde::{Deserialize, Serialize};

/// Every versioned rule a derived artifact depends on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticManifest {
    pub schema_version: String,
    pub canonical_encoding: String,
    pub parser: String,
    pub dialect: String,
    pub unit_registry: String,
    pub formula: String,
    pub rule_pack: String,
    pub calendar: String,
    pub timezone: String,
    pub dependency_closure: Digest,
    pub evaluator: String,
}

impl SemanticManifest {
    pub fn digest(&self) -> Digest {
        Digest::of(
            "semantic-manifest",
            1,
            &to_canonical_bytes(self).expect("a manifest has a canonical form"),
        )
    }

    /// The identity of a claim derived from `inputs` under this manifest.
    pub fn derived_id(&self, inputs: &[Digest]) -> Digest {
        let manifest = self.digest();
        let mut parts: Vec<&[u8]> = vec![manifest.bytes()];
        parts.extend(inputs.iter().map(|d| d.bytes().as_slice()));
        Digest::of_parts("derived-claim", 1, &parts)
    }

    /// Whether `id` is the identity of a claim derived from `inputs` under this manifest.
    pub fn verifies(&self, id: &Digest, inputs: &[Digest]) -> bool {
        self.derived_id(inputs) == *id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> SemanticManifest {
        SemanticManifest {
            schema_version: "ticket-v3".into(),
            canonical_encoding: "fwaste-canonical-json-1".into(),
            parser: "tceq-scale-csv 1.4.0".into(),
            dialect: "tceq-2026".into(),
            unit_registry: "units 7".into(),
            formula: "net = gross - tare".into(),
            rule_pack: "subtitle-d 2024".into(),
            calendar: "gregorian".into(),
            timezone: "America/Chicago 2026a".into(),
            dependency_closure: Digest::of("closure", 1, b"Cargo.lock"),
            evaluator: "fwaste 0.1.0".into(),
        }
    }

    #[test]
    fn a_unit_rule_change_alone_changes_the_identity_and_old_receipts_still_verify() {
        let inputs = [Digest::of("effect-payload", 1, b"{\"t\":1}")];
        let old = m();
        let old_id = old.derived_id(&inputs);
        let mut new = m();
        new.unit_registry = "units 8".into();
        assert_ne!(new.derived_id(&inputs), old_id);
        assert!(
            old.verifies(&old_id, &inputs),
            "verified under its own semantics"
        );
        assert!(
            !new.verifies(&old_id, &inputs),
            "not re-read under a new schema silently"
        );
        assert_ne!(old.derived_id(&[]), old_id, "the inputs count too");
    }
}
