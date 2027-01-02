//! Seed blocks (ADR-GYM-04; §42.6 "fresh, independent blocks drawn by the sealer and never reused for that
//! principal family"; review E34 keyed draws).
//!
//! A block is `(family, index)`. Its seed is `HMAC(key, "fwaste-sealer/seed-block/1" ‖ family ‖ index)`, so the
//! blocks are independent of one another and nothing about the key or another block follows from one block. A
//! draw within a block is `HMAC(seed, "fwaste-sealer/draw/1" ‖ stream key)`: it depends on the stream key alone,
//! never on how many draws came before it.

use crate::hmac::{hmac_sha256, lp};
use crate::{SealerError, hex};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::fmt;

/// The receipt of a drawn block: everything about it that leaves the sealer. The seed itself never does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedBlock {
    /// The principal family whose blocks are never reused.
    pub family: String,
    /// The block's index within its family: 0, 1, 2, … in draw order.
    pub index: u64,
    /// The committed request the block was drawn for (`sha256:<64 hex>`).
    pub request: String,
    /// `sha256:` of the block's seed under the commitment domain.
    pub commitment: String,
}

impl SeedBlock {
    /// `sb-<family>-<index>`.
    pub fn id(&self) -> String {
        format!("sb-{}-{}", self.family, self.index)
    }
}

/// Which random quantity a draw is for (review E34: `StreamKey { source, entity, t, episode }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamKey<'a> {
    pub source: &'a str,
    pub entity: &'a str,
    /// The draw's time on the world clock.
    pub t: i64,
    pub episode: u64,
}

/// A block's seed. It exists only inside the sealer process; its `Debug` shows the commitment, never the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct BlockSeed([u8; 32]);

impl fmt::Debug for BlockSeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BlockSeed({})", self.commitment())
    }
}

impl BlockSeed {
    /// A separate private domain for the persisted mark commitment. Ordinary draws
    /// and the public seed commitment never reveal these bytes.
    pub(crate) fn mark_salt(&self) -> String {
        hex(&hmac_sha256(&self.0, &[b"fwaste-sealer/terminal-marks/1"]))
    }

    /// A separate private domain for persisted world-opening commitments.
    pub(crate) fn world_salt(&self) -> String {
        hex(&hmac_sha256(&self.0, &[b"fwaste-sealer/world-open/1"]))
    }

    pub(crate) fn derive(key: &[u8; 32], family: &str, index: u64) -> BlockSeed {
        BlockSeed(hmac_sha256(
            key,
            &[
                b"fwaste-sealer/seed-block/1",
                &lp(family.as_bytes()),
                &index.to_be_bytes(),
            ],
        ))
    }

    /// The public commitment to this seed.
    pub fn commitment(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"fwaste-sealer/commit/1");
        h.update(self.0);
        format!("sha256:{}", hex(&h.finalize()))
    }

    /// 32 bytes for `k`.
    pub fn draw_bytes(&self, k: &StreamKey) -> [u8; 32] {
        hmac_sha256(
            &self.0,
            &[
                b"fwaste-sealer/draw/1",
                &lp(k.source.as_bytes()),
                &lp(k.entity.as_bytes()),
                &k.t.to_be_bytes(),
                &k.episode.to_be_bytes(),
            ],
        )
    }

    /// A uniform `u64` for `k`.
    pub fn draw(&self, k: &StreamKey) -> u64 {
        let b = self.draw_bytes(k);
        u64::from_be_bytes(b[..8].try_into().expect("8 of 32 bytes"))
    }
}

/// A family name: 1–64 characters of `[a-z0-9-]`, so a block id and a log line need no escaping.
pub fn check_family(family: &str) -> Result<(), SealerError> {
    let ok = (1..=64).contains(&family.len())
        && family
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    if ok {
        Ok(())
    } else {
        Err(SealerError::Usage(format!(
            "family {family:?} is not 1-64 characters of [a-z0-9-]"
        )))
    }
}

/// A request digest: `sha256:` and 64 lowercase hex digits.
pub fn check_request(request: &str) -> Result<(), SealerError> {
    let ok = request.strip_prefix("sha256:").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    });
    if ok {
        Ok(())
    } else {
        Err(SealerError::Usage(format!(
            "request {request:?} is not sha256:<64 lowercase hex>"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_differ_by_family_index_and_key_and_draws_by_every_key_field() {
        let k1 = [1u8; 32];
        let k2 = [2u8; 32];
        let a = BlockSeed::derive(&k1, "fam", 0);
        assert_eq!(a, BlockSeed::derive(&k1, "fam", 0));
        for other in [
            BlockSeed::derive(&k1, "fam", 1),
            BlockSeed::derive(&k1, "fan", 0),
            BlockSeed::derive(&k2, "fam", 0),
        ] {
            assert_ne!(a, other);
            assert_ne!(a.commitment(), other.commitment());
        }
        let base = StreamKey {
            source: "tonnage",
            entity: "acct-1",
            t: 100,
            episode: 0,
        };
        let d = a.draw(&base);
        for k in [
            StreamKey {
                source: "price",
                ..base
            },
            StreamKey {
                entity: "acct-2",
                ..base
            },
            StreamKey { t: 101, ..base },
            StreamKey { episode: 1, ..base },
        ] {
            assert_ne!(a.draw(&k), d, "{k:?}");
        }
        assert!(!format!("{a:?}").contains(&hex(&a.0)));
    }

    #[test]
    fn names_are_checked() {
        assert!(check_family("fl-1-dispatch").is_ok());
        for bad in ["", "Fam", "a b", "a/b", "x".repeat(65).as_str()] {
            assert!(check_family(bad).is_err(), "{bad:?}");
        }
        assert!(check_request(&format!("sha256:{}", "a".repeat(64))).is_ok());
        for bad in [
            "sha256:abc",
            format!("sha256:{}", "A".repeat(64)).as_str(),
            "a".repeat(71).as_str(),
        ] {
            assert!(check_request(bad).is_err(), "{bad:?}");
        }
    }
}
