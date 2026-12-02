//! Exactly-once admission driven through the runtime (ADR-LEDGER-02; ADR-SUB-03's conditions "exactly one durable
//! event through retry" and "exact retry after a lost acknowledgement that followed a commit").
//!
//! [`Runtime::admit`] submits one [`Intent`] (its occurrence id minted once, before the first attempt) until the
//! ledger answers with a receipt or a final error:
//! - `NotCommitted`: nothing reached the journal; the same writer resubmits.
//! - `Crashed`, `Poisoned`, or FWASTE-REF-533 (the commit may or may not be durable): the writer is dropped and
//!   reopened, which recovers the journal, and the same intent is resubmitted. The ledger's identity rule makes that
//!   exactly once: a durable commit comes back as its own receipt, and a lost one is committed now.
//! - Anything else (a refusal by rule, a malformed intent, a hold, the ledger's own I/O) is final and never retried.
//!
//! Between attempts the runtime waits `backoff` on its own timer and honours cancellation. When the attempts run out,
//! the outcome is unknown ([`AdmitError::Exhausted`], exit 9): the effect may have committed, and
//! `fwaste_ledger::journal::status` answers which.

use crate::{Runtime, RuntimeError};
use asupersync::cx::Cx;
use asupersync::time::sleep_cx;
use fwaste_core::refusal::RefCode;
use fwaste_core::time::TxTime;
use fwaste_ledger::{Intent, LedgerError, Receipt, Writer};
use std::time::Duration;

/// How many times to submit, and how long to wait before each resubmission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    pub attempts: u32,
    pub backoff: Duration,
}

/// One submission, as the run log records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attempt {
    Committed,
    /// Nothing was committed; the same writer resubmitted.
    NotCommitted(String),
    /// The writer crashed, was poisoned, or could not tell whether its commit was durable; it was reopened.
    WriterLost(String),
    /// A final error.
    Final(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    pub receipt: Receipt,
    pub attempts: Vec<Attempt>,
}

#[derive(Debug)]
pub enum AdmitError {
    /// A refusal, a malformed intent, a hold or the ledger's own I/O: never retried.
    Final {
        error: LedgerError,
        attempts: Vec<Attempt>,
    },
    /// Every attempt failed transiently. The outcome is unknown until a status lookup (exit 9).
    Exhausted {
        last: LedgerError,
        attempts: Vec<Attempt>,
    },
    /// The writer could not be (re)opened.
    Open {
        error: LedgerError,
        attempts: Vec<Attempt>,
    },
    /// The runtime was cancelled between attempts. The outcome is unknown, as for `Exhausted`.
    Cancelled {
        attempts: Vec<Attempt>,
    },
    /// The retry policy itself is unusable.
    Usage(String),
    Runtime(RuntimeError),
}

/// A ledger writer the runtime may drop and reopen. `open` is called lazily: before the first admission and after a
/// writer is lost.
pub struct LedgerSession<'o> {
    writer: Option<Writer>,
    open: Box<dyn FnMut() -> Result<Writer, LedgerError> + 'o>,
    /// How many writers this session has opened.
    pub opened: u32,
}

impl<'o> LedgerSession<'o> {
    pub fn new(open: impl FnMut() -> Result<Writer, LedgerError> + 'o) -> LedgerSession<'o> {
        LedgerSession {
            writer: None,
            open: Box::new(open),
            opened: 0,
        }
    }

    fn writer(&mut self) -> Result<&mut Writer, LedgerError> {
        if self.writer.is_none() {
            self.writer = Some((self.open)()?);
            self.opened += 1;
        }
        Ok(self.writer.as_mut().expect("opened above"))
    }

    /// Drop the current writer, releasing it before the next is opened.
    fn lose(&mut self) {
        self.writer = None;
    }
}

enum Class {
    SameWriter,
    Reopen,
    Final,
}

fn classify(e: &LedgerError) -> Class {
    match e {
        LedgerError::NotCommitted { .. } => Class::SameWriter,
        LedgerError::Crashed(_) | LedgerError::Poisoned => Class::Reopen,
        LedgerError::Refused(r) if r.code == RefCode::Ref533 => Class::Reopen,
        _ => Class::Final,
    }
}

impl Runtime {
    /// Admit `it` exactly once, retrying transient failures on the runtime's timer (module docs).
    pub fn admit(
        &self,
        session: &mut LedgerSession<'_>,
        it: &Intent<'_>,
        now: &dyn Fn() -> TxTime,
        retry: Retry,
    ) -> Result<Admitted, AdmitError> {
        if retry.attempts == 0 {
            return Err(AdmitError::Usage(
                "a retry policy allows at least one attempt".into(),
            ));
        }
        self.executor.block_on(async {
            let cx = Cx::current().ok_or_else(|| {
                AdmitError::Runtime(RuntimeError::Build("no ambient Cx in block_on".into()))
            })?;
            admit(&cx, session, it, now, retry).await
        })
    }
}

async fn admit(
    cx: &Cx,
    session: &mut LedgerSession<'_>,
    it: &Intent<'_>,
    now: &dyn Fn() -> TxTime,
    retry: Retry,
) -> Result<Admitted, AdmitError> {
    let mut attempts = Vec::new();
    let mut last = None;
    for n in 0..retry.attempts {
        if n > 0 && (cx.checkpoint().is_err() || sleep_cx(cx, retry.backoff).await.is_err()) {
            return Err(AdmitError::Cancelled { attempts });
        }
        let w = match session.writer() {
            Ok(w) => w,
            Err(error) => return Err(AdmitError::Open { error, attempts }),
        };
        match w.admit(it, now()) {
            Ok(receipt) => {
                attempts.push(Attempt::Committed);
                return Ok(Admitted { receipt, attempts });
            }
            Err(e) => match classify(&e) {
                Class::SameWriter => {
                    attempts.push(Attempt::NotCommitted(e.to_string()));
                    last = Some(e);
                }
                Class::Reopen => {
                    attempts.push(Attempt::WriterLost(e.to_string()));
                    session.lose();
                    last = Some(e);
                }
                Class::Final => {
                    attempts.push(Attempt::Final(e.to_string()));
                    return Err(AdmitError::Final { error: e, attempts });
                }
            },
        }
    }
    Err(AdmitError::Exhausted {
        last: last.expect("at least one attempt failed"),
        attempts,
    })
}
