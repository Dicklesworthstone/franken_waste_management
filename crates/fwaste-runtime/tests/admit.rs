//! BD-017: exactly-once admission driven through the runtime (ADR-SUB-03's "exactly one durable event through
//! retry" and "exact retry after a lost acknowledgement that followed a commit"; ADR-LEDGER-02). Faults are the
//! ledger's own one-shot failpoints, armed on the writers the session opens; every check reads the journal back.

use fwaste_core::refusal::RefCode;
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_ledger::journal;
use fwaste_ledger::{
    EffectKey, EffectKind, Fault, Intent, LedgerError, OccurrenceId, PayloadDigest, Requester,
    Stage, Writer,
};
use fwaste_runtime::{AdmitError, Attempt, LedgerSession, Retry, Runtime};
use fwaste_wire::envelope::World;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// 2027-01-15T08:00:00Z.
const T0: i64 = 1_800_000_000;

fn clock() -> TxTime {
    TxTime::from_unix_seconds(T0)
}

/// A scratch ledger directory under `CARGO_TARGET_TMPDIR`, removed when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-runtime-admit")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

const TICKET: &[u8] = br#"{"net_ug":"1000000","ticket":1}"#;

fn intent(occurrence: OccurrenceId, payload: &[u8]) -> Intent<'_> {
    let start = Date::new(2027, 1, 15).unwrap();
    Intent {
        occurrence,
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1",
        payload,
        parents: &[],
        valid: TimeInterval::new(start, Date::new(2027, 1, 16).unwrap()).unwrap(),
        expected: None,
    }
}

fn occ(n: u8) -> OccurrenceId {
    OccurrenceId::from_bytes([n; 16])
}

/// A session over `dir` whose n-th opened writer is armed with `plan[n]`, if any. The writers it opened are counted.
fn session<'a>(dir: &'a Path, plan: Vec<Option<Fault>>) -> LedgerSession<'a> {
    let mut plan = plan.into_iter();
    LedgerSession::new(move || {
        let (mut w, _) = Writer::open(dir, "fwaste-runtime", clock(), 3600)?;
        if let Some(Some(f)) = plan.next() {
            w.arm_fault(f);
        }
        Ok(w)
    })
}

fn retry(attempts: u32) -> Retry {
    Retry {
        attempts,
        backoff: Duration::from_millis(10),
    }
}

/// The journal's records for `occurrence`.
fn records_for(dir: &Path, occurrence: OccurrenceId) -> usize {
    journal::records(dir)
        .unwrap()
        .iter()
        .filter(|(b, _)| b.key().occurrence == occurrence)
        .count()
}

fn key(occurrence: OccurrenceId, payload: &[u8]) -> EffectKey {
    EffectKey {
        occurrence,
        payload: PayloadDigest::of(payload),
    }
}

fn ops() -> Requester<'static> {
    Requester {
        principal: "ops",
        authorized_until: TxTime::from_unix_seconds(T0 + 1_000_000),
    }
}

#[test]
fn a_lost_acknowledgement_after_commit_is_retried_to_the_committed_receipt() {
    let dir = fresh("lost-ack");
    let rt = Runtime::new().unwrap();
    let mut s = session(&dir.0, vec![Some(Fault::Crash(Stage::CommitDurable))]);
    let it = intent(occ(1), TICKET);
    let got = rt.admit(&mut s, &it, &clock, retry(3)).unwrap();
    assert!(
        matches!(
            got.attempts.as_slice(),
            [Attempt::WriterLost(_), Attempt::Committed]
        ),
        "{:?}",
        got.attempts
    );
    assert_eq!(s.opened, 2, "the crashed writer was reopened once");
    // The receipt is the one the first attempt committed before its acknowledgement was lost.
    let committed = journal::status(&dir.0, &key(occ(1), TICKET), &ops(), clock())
        .unwrap()
        .expect("the first attempt's commit is durable");
    assert_eq!(got.receipt, committed);
    assert_eq!(records_for(&dir.0, occ(1)), 1);
    // Resubmitting the admitted intent again returns the same receipt and writes nothing.
    let again = rt.admit(&mut s, &it, &clock, retry(1)).unwrap();
    assert_eq!(
        (again.receipt, again.attempts),
        (committed, vec![Attempt::Committed])
    );
    assert_eq!(journal::records(&dir.0).unwrap().len(), 1);
}

#[test]
fn every_transient_failure_ends_in_exactly_one_durable_event() {
    let rt = Runtime::new().unwrap();
    let mut faults: Vec<Fault> = Stage::ALL.iter().map(|s| Fault::Crash(*s)).collect();
    faults.extend([
        Fault::DiskFull,
        Fault::RenameFails,
        Fault::PayloadSyncFails,
        Fault::CommitSyncFails,
    ]);
    for f in faults {
        let dir = fresh("transient");
        let mut s = session(&dir.0, vec![Some(f)]);
        let got = rt
            .admit(&mut s, &intent(occ(2), TICKET), &clock, retry(3))
            .unwrap_or_else(|e| panic!("{f:?}: {e:?}"));
        assert_eq!(got.attempts.len(), 2, "{f:?}: {:?}", got.attempts);
        assert_eq!(records_for(&dir.0, occ(2)), 1, "{f:?}");
        assert_eq!(journal::records(&dir.0).unwrap().len(), 1, "{f:?}");
        // A definite failure before any commit record keeps the writer; a crash or an unknown commit outcome
        // replaces it.
        let definite = matches!(
            f,
            Fault::DiskFull | Fault::RenameFails | Fault::PayloadSyncFails
        );
        if definite {
            assert!(
                matches!(got.attempts[0], Attempt::NotCommitted(_)),
                "{f:?}: {:?}",
                got.attempts
            );
        } else {
            assert!(
                matches!(got.attempts[0], Attempt::WriterLost(_)),
                "{f:?}: {:?}",
                got.attempts
            );
        }
        assert_eq!(
            s.opened,
            1 + u32::from(!definite),
            "{f:?}: {:?}",
            got.attempts
        );
    }
}

#[test]
fn failures_on_successive_writers_still_end_in_one_event() {
    let dir = fresh("successive");
    let rt = Runtime::new().unwrap();
    // A torn commit record, a crash before any commit, then a commit whose acknowledgement is lost. (A failed commit
    // sync would end the sequence early: the reopened writer finds the record and returns it.)
    let mut s = session(
        &dir.0,
        vec![
            Some(Fault::Crash(Stage::CommitPartial)),
            Some(Fault::Crash(Stage::Validated)),
            Some(Fault::Crash(Stage::CommitDurable)),
        ],
    );
    let t = Instant::now();
    let got = rt
        .admit(
            &mut s,
            &intent(occ(3), TICKET),
            &clock,
            Retry {
                attempts: 4,
                backoff: Duration::from_millis(150),
            },
        )
        .unwrap();
    assert_eq!(got.attempts.len(), 4, "{:?}", got.attempts);
    assert!(
        got.attempts[..3]
            .iter()
            .all(|a| matches!(a, Attempt::WriterLost(_)))
    );
    assert_eq!(s.opened, 4);
    assert_eq!(records_for(&dir.0, occ(3)), 1);
    // Three waits on the runtime's timer.
    assert!(
        t.elapsed() >= Duration::from_millis(450),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn refusals_and_malformed_intents_are_final_and_never_retried() {
    let dir = fresh("final");
    let rt = Runtime::new().unwrap();
    let mut s = session(&dir.0, vec![]);
    rt.admit(&mut s, &intent(occ(4), TICKET), &clock, retry(3))
        .unwrap();
    // The same occurrence with a changed payload is a different intent under a reused id (FWASTE-REF-532).
    let changed: &[u8] = br#"{"net_ug":"2000000","ticket":1}"#;
    match rt.admit(&mut s, &intent(occ(4), changed), &clock, retry(3)) {
        Err(AdmitError::Final { error, attempts }) => {
            assert_eq!(error.code(), Some(RefCode::Ref532), "{error}");
            assert_eq!(attempts.len(), 1, "a refusal is never retried");
        }
        other => panic!("expected a final refusal, got {other:?}"),
    }
    let mut no_cell = intent(occ(5), TICKET);
    no_cell.cell = "";
    assert!(matches!(
        rt.admit(&mut s, &no_cell, &clock, retry(3)),
        Err(AdmitError::Final { error: LedgerError::Usage(_), ref attempts }) if attempts.len() == 1
    ));
    assert!(matches!(
        rt.admit(&mut s, &intent(occ(6), TICKET), &clock, retry(0)),
        Err(AdmitError::Usage(_))
    ));
    assert_eq!(journal::records(&dir.0).unwrap().len(), 1);
    assert_eq!(s.opened, 1);
}

#[test]
fn running_out_of_attempts_is_an_unknown_outcome_that_status_resolves() {
    let dir = fresh("exhausted");
    let rt = Runtime::new().unwrap();
    let mut s = session(&dir.0, vec![Some(Fault::Crash(Stage::CommitDurable))]);
    let it = intent(occ(7), TICKET);
    match rt.admit(&mut s, &it, &clock, retry(1)) {
        Err(AdmitError::Exhausted { last, attempts }) => {
            assert!(
                matches!(last, LedgerError::Crashed(Stage::CommitDurable)),
                "{last}"
            );
            assert!(matches!(attempts.as_slice(), [Attempt::WriterLost(_)]));
        }
        other => panic!("expected an unknown outcome, got {other:?}"),
    }
    // Unknown is not "failed": the commit was durable, and status says so; a later retry returns that receipt.
    let committed = journal::status(&dir.0, &key(occ(7), TICKET), &ops(), clock())
        .unwrap()
        .expect("committed before the crash");
    assert_eq!(
        rt.admit(&mut s, &it, &clock, retry(1)).unwrap().receipt,
        committed
    );
    assert_eq!(records_for(&dir.0, occ(7)), 1);
}
