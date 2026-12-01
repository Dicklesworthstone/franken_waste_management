//! The three identities of an effect (ADR-LEDGER-01, review A09).
//!
//! - [`OccurrenceId`]: assigned before any effect and stable across retries. A new real occurrence with an identical
//!   payload (two scheduled lifts, two equal recurring charges) gets a new id.
//! - [`PayloadDigest`]: over the canonical payload. Reusing an occurrence id with a different digest is a conflict
//!   (FWASTE-REF-532).
//! - [`ExpectedState`]: used only for admission. It never enters the identity, so a retry after an unrelated state
//!   change cannot mint a second key.

use crate::digest::{Digest, parse_hex};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The occurrence an effect belongs to: 128 bits, written as 32 lowercase hex digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OccurrenceId([u8; 16]);

static MINTED: AtomicU64 = AtomicU64::new(0);

impl OccurrenceId {
    pub const fn from_bytes(b: [u8; 16]) -> OccurrenceId {
        OccurrenceId(b)
    }

    /// A fresh id, unique within and across processes on one host: the first 128 bits of a digest over the
    /// process id, the wall clock in nanoseconds and a process-wide counter. Mint it once, before the first
    /// attempt, and reuse it on every retry.
    pub fn mint() -> OccurrenceId {
        let n = MINTED.fetch_add(1, Ordering::Relaxed);
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let d = Digest::of_parts(
            "occurrence-mint",
            1,
            &[
                &std::process::id().to_be_bytes(),
                &t.to_be_bytes(),
                &n.to_be_bytes(),
            ],
        );
        let mut b = [0u8; 16];
        b.copy_from_slice(&d.bytes()[..16]);
        OccurrenceId(b)
    }

    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn parse(s: &str) -> Result<OccurrenceId, String> {
        Ok(OccurrenceId(parse_hex(s)?))
    }
}

impl fmt::Display for OccurrenceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.hex())
    }
}

impl fmt::Debug for OccurrenceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OccurrenceId({})", self.hex())
    }
}

impl Serialize for OccurrenceId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for OccurrenceId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<OccurrenceId, D::Error> {
        OccurrenceId::parse(&String::deserialize(d)?).map_err(de::Error::custom)
    }
}

/// The digest of an effect's canonical payload (its CAS address).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PayloadDigest(pub Digest);

/// The CAS kind effect payloads are stored under.
pub const PAYLOAD_KIND: &str = "effect-payload";

impl PayloadDigest {
    pub fn of(payload: &[u8]) -> PayloadDigest {
        PayloadDigest(Digest::of(PAYLOAD_KIND, 1, payload))
    }
}

/// The root of the journal's hash chain after a commit: each commit's root covers its body, which names the prior
/// root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StateRoot(pub Digest);

impl StateRoot {
    /// The root of an empty journal.
    pub fn genesis() -> StateRoot {
        StateRoot(Digest::of("state-root", 1, b"genesis"))
    }
}

/// The state an admission was planned against. Admission only: never part of an effect's identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExpectedState(pub StateRoot);

/// An effect's identity: its occurrence and its payload digest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectKey {
    pub occurrence: OccurrenceId,
    pub payload: PayloadDigest,
}

impl EffectKey {
    /// Parse `<occurrence hex>:sha256:<hex>`.
    pub fn parse(s: &str) -> Result<EffectKey, String> {
        let (occ, digest) = s
            .split_once(':')
            .ok_or_else(|| format!("{s:?} is not <occurrence>:<digest>"))?;
        Ok(EffectKey {
            occurrence: OccurrenceId::parse(occ)?,
            payload: PayloadDigest(Digest::parse(digest)?),
        })
    }
}

impl fmt::Display for EffectKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.occurrence, self.payload.0)
    }
}

impl fmt::Debug for EffectKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EffectKey({self})")
    }
}

impl Serialize for EffectKey {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for EffectKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<EffectKey, D::Error> {
        EffectKey::parse(&String::deserialize(d)?).map_err(de::Error::custom)
    }
}

/// What an effect does (§13.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    CustodyMove,
    EstimatedMovement,
    Transformation,
    AirspaceDebit,
    SurveyEpoch,
    Admission,
    ServiceEvent,
    Invoice,
    Payment,
    ContractEvent,
    LiabilityAccrual,
    ScoreReceipt,
    IngestSnapshot,
    ForecastRegistration,
    Resolution,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minted_ids_differ_and_keys_round_trip_through_text() {
        let ids: std::collections::BTreeSet<_> = (0..1000).map(|_| OccurrenceId::mint()).collect();
        assert_eq!(ids.len(), 1000);
        let key = EffectKey {
            occurrence: OccurrenceId::mint(),
            payload: PayloadDigest::of(b"{}"),
        };
        assert_eq!(EffectKey::parse(&key.to_string()), Ok(key));
        let json = serde_json::to_string(&key).unwrap();
        assert_eq!(serde_json::from_str::<EffectKey>(&json).unwrap(), key);
        assert!(EffectKey::parse("abc").is_err());
        assert!(OccurrenceId::parse("0123").is_err());
    }
}
