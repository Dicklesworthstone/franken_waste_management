//! Ledger errors and the crash-protocol boundaries faults are injected at.

use crate::digest::Digest;
use fwaste_core::refusal::{RefCode, Refusal};
use std::fmt;

/// A persistence boundary of ADR-LEDGER-06, in the order an admission crosses them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Step 1: the payload is written to a temporary file, not yet synced.
    PayloadWritten,
    /// Step 1: the temporary file is synced, not yet renamed into the CAS.
    PayloadSynced,
    /// Step 1: renamed into place; the directory entry is not yet synced.
    PayloadRenamed,
    /// Step 1 done: the payload and its directory entry are durable.
    PayloadDurable,
    /// Step 2: the lease is held and its fencing token checked.
    LeaseChecked,
    /// Step 3: the committed prefix is read and the transition validated.
    Validated,
    /// Step 4, interrupted: part of the commit record is written (a torn tail).
    CommitPartial,
    /// Step 4: the whole commit record is written, not yet synced.
    CommitWritten,
    /// Step 5: the commit record is durable and the acknowledgement not yet returned (a lost ACK).
    CommitDurable,
}

impl Stage {
    /// Every boundary, in order.
    pub const ALL: [Stage; 9] = [
        Stage::PayloadWritten,
        Stage::PayloadSynced,
        Stage::PayloadRenamed,
        Stage::PayloadDurable,
        Stage::LeaseChecked,
        Stage::Validated,
        Stage::CommitPartial,
        Stage::CommitWritten,
        Stage::CommitDurable,
    ];

    /// Whether the commit record is complete on disk once this boundary is crossed (it may still need a sync).
    pub fn committed(self) -> bool {
        matches!(self, Stage::CommitWritten | Stage::CommitDurable)
    }
}

/// A fault armed on a writer (the crash-protocol tests' failpoints). Faults are one-shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The process dies at this boundary: the call returns [`LedgerError::Crashed`] and the disk stays as it is.
    /// `Crash(Stage::CommitPartial)` writes half the commit record first.
    Crash(Stage),
    /// Writing the payload fails for lack of space (`ENOSPC`), after part of it is written.
    DiskFull,
    /// Renaming the payload into the CAS fails.
    RenameFails,
    /// Syncing the payload fails.
    PayloadSyncFails,
    /// Syncing the commit record fails: it is written, and may or may not be durable.
    CommitSyncFails,
}

#[derive(Debug, Default)]
pub(crate) struct Faults {
    armed: Option<Fault>,
    /// The syncs performed, in order, while recording (the durability-order tests).
    trace: Option<Vec<SyncEvent>>,
}

/// A sync the commit protocol performed. Recorded only by the call that performs it ([`Faults::synced`]), so
/// deleting or reordering a sync changes the trace the tests check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncEvent {
    /// The payload file's data (step 1).
    PayloadFile,
    /// The payload's shard directory, holding its name (step 1).
    PayloadShardDir,
    /// `cas/objects`, holding the shard's name (step 1).
    ObjectsDir,
    /// The commit record (step 5).
    CommitRecord,
    /// The journal, synced by recovery before any record in it is acknowledged.
    Recovery,
}

impl Faults {
    pub(crate) fn record(&mut self, on: bool) {
        self.trace = on.then(Vec::new);
    }

    pub(crate) fn take_trace(&mut self) -> Vec<SyncEvent> {
        self.trace.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Run the sync `f`; once it succeeds, record `e`.
    pub(crate) fn synced(
        &mut self,
        e: SyncEvent,
        f: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        f()?;
        if let Some(t) = &mut self.trace {
            t.push(e);
        }
        Ok(())
    }

    pub(crate) fn arm(&mut self, f: Fault) {
        self.armed = Some(f);
    }

    /// Whether `f` is armed, disarming it.
    pub(crate) fn fires(&mut self, f: Fault) -> bool {
        if self.armed == Some(f) {
            self.armed = None;
            true
        } else {
            false
        }
    }

    pub(crate) fn crash_at(&mut self, s: Stage) -> Result<(), LedgerError> {
        if self.fires(Fault::Crash(s)) {
            Err(LedgerError::Crashed(s))
        } else {
            Ok(())
        }
    }
}

/// Why a ledger call did not return its result.
#[derive(Debug)]
pub enum LedgerError {
    /// A typed refusal with its exit and next action.
    Refused(Refusal),
    /// An I/O failure before any commit record was written: nothing was committed, and the same intent (same
    /// occurrence id) may be retried.
    NotCommitted { stage: Stage, error: String },
    /// An injected crash at `stage`. The writer is dead; reopen the ledger to recover.
    Crashed(Stage),
    /// The writer saw a crash or an unknown commit outcome and must be reopened before it admits again.
    Poisoned,
    /// A legal hold blocks the deletion.
    Held { digest: Digest, holds: Vec<String> },
    /// The call itself is malformed (exit 2).
    Usage(String),
    /// The ledger's own files could not be read or written outside an admission.
    Io(String),
}

impl LedgerError {
    pub fn refused(code: RefCode, cause: impl Into<String>) -> LedgerError {
        LedgerError::Refused(Refusal::new(code, cause))
    }

    /// The refusal, if this is one.
    pub fn refusal(&self) -> Option<&Refusal> {
        match self {
            LedgerError::Refused(r) => Some(r),
            _ => None,
        }
    }

    /// The refusal code, if this is one.
    pub fn code(&self) -> Option<RefCode> {
        self.refusal().map(|r| r.code)
    }
}

impl From<Refusal> for LedgerError {
    fn from(r: Refusal) -> LedgerError {
        LedgerError::Refused(r)
    }
}

pub(crate) fn io(context: impl fmt::Display) -> impl FnOnce(std::io::Error) -> LedgerError {
    move |e| LedgerError::Io(format!("{context}: {e}"))
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LedgerError::Refused(r) => write!(f, "refused: {r}"),
            LedgerError::NotCommitted { stage, error } => {
                write!(f, "not committed ({stage:?}): {error}")
            }
            LedgerError::Crashed(s) => write!(f, "crashed at {s:?}"),
            LedgerError::Poisoned => f.write_str("the writer must be reopened"),
            LedgerError::Held { digest, holds } => write!(f, "{digest} is under hold {holds:?}"),
            LedgerError::Usage(m) => write!(f, "usage: {m}"),
            LedgerError::Io(m) => write!(f, "io: {m}"),
        }
    }
}

impl std::error::Error for LedgerError {}
