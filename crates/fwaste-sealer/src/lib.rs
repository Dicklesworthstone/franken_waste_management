//! `fwaste-sealer` (BD-020; ADR-GYM-04; GATE-SEAL-01): the sealed side of the gym. It runs as its own binary under
//! its own OS user, and the agent account can read none of what it holds (FWASTE-REF-604).
//!
//! - [`store`]: the sealed store. A directory of mode 0700 holding a 32-byte evaluator key (0600) drawn from the OS
//!   and the draw log. The sealer refuses to open a store other accounts can read.
//! - [`seeds`]: seed blocks. The sealer draws a block when a `ConfirmationRequest` is committed; the agent never
//!   chooses it. A retry of the same request gets the same block, and a block index is never reused within a
//!   principal family. A block's seed is HMAC-SHA-256 of the key, so draws are keyed by a [`seeds::StreamKey`] and
//!   never depend on call order (review E34). Each block's receipt carries a commitment to its seed, and
//!   [`store::SealedStore::replay`] re-derives the seed and checks it against that commitment (positive replay).
//! - [`truth`]: sealed truth. A [`truth::TruthParcel`] holds a parcel's exact dry mass by component, water and
//!   degradable carbon; splits, merges and removals conserve every component exactly, and a breach is FWASTE-REF-119
//!   (INV-STREAM-2). [`store::SealedStore::put_truth`] seals a world's parcels in the store and returns the digest a
//!   receipt commits to; [`store::SealedStore::truth`] reads them back against it.
//! - [`marks`]: one immutable terminal table per drawn block. Only its public commitment leaves the store.
//! - [`observe`]: deterministic, keyed observation operators projecting sealed [`truth::TruthParcel`]s into
//!   agent-visible synthetic observations with explicit units, bases, uncertainty bounds and `NoClaimFlags::NONE`.
//! - [`world`]: deterministic world opening from a drawn block, sealing initial truth and optional mark bindings
//!   inside the store and emitting a verifiable public receipt bundle outside it.
//! - [`witness`]: the denied-read witness, run from the agent account. Every read of the store, of an item that
//!   exists or of one that does not, must be denied by the operating system in the same way.
//!
//! Still open on BD-020 are the sealer's OS user (an install step) and the GATE-SEAL-01 run under
//! `fwaste-gaterun` (BD-028).

pub mod hmac;
pub mod marks;
pub mod observe;
pub mod seeds;
pub mod store;
pub mod truth;
pub mod witness;
pub mod world;

use fwaste_core::refusal::Refusal;
use std::fmt;
use std::path::PathBuf;

/// Why a sealer call did not return its result.
#[derive(Debug)]
pub enum SealerError {
    /// FWASTE-REF-604: the caller's account cannot read the sealed store.
    Refused(Refusal),
    /// The store, or its key, can be read by other accounts. The sealer will not use it (exit 8).
    Exposed {
        path: PathBuf,
        mode: u32,
    },
    /// No store at this path (exit 5).
    Missing(PathBuf),
    /// The store's contents fail their own checks: a short key, an unreadable log line, a commitment that does not
    /// match the key (exit 8).
    Corrupt(String),
    /// A request already drawn under another family (exit 3).
    Conflict(String),
    /// The call itself is malformed (exit 2).
    Usage(String),
    Io(String),
}

impl SealerError {
    /// The process exit code (§12).
    pub fn exit(&self) -> u8 {
        match self {
            SealerError::Refused(r) => r.exit().code(),
            SealerError::Exposed { .. } | SealerError::Corrupt(_) => 8,
            SealerError::Missing(_) => 5,
            SealerError::Conflict(_) => 3,
            SealerError::Usage(_) => 2,
            SealerError::Io(_) => 1,
        }
    }
}

impl fmt::Display for SealerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SealerError::Refused(r) => write!(f, "refused: {r}"),
            SealerError::Exposed { path, mode } => write!(
                f,
                "{} has mode {mode:o}: other accounts could read sealed material",
                path.display()
            ),
            SealerError::Missing(p) => write!(f, "no sealed store at {}", p.display()),
            SealerError::Corrupt(m) => write!(f, "sealed store fails its checks: {m}"),
            SealerError::Conflict(m) => write!(f, "conflict: {m}"),
            SealerError::Usage(m) => write!(f, "usage: {m}"),
            SealerError::Io(m) => write!(f, "i/o: {m}"),
        }
    }
}

impl std::error::Error for SealerError {}

/// Lowercase hex.
pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
