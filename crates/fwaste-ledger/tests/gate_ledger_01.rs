//! GATE-LEDGER-01 (BD-015): the six identity cases, a crash at every ADR-LEDGER-06 boundary, I/O faults, stale and
//! duplicate writers, a status query during recovery, the census against inclusion proofs, retention and backups,
//! exact extrema through the journal, bitemporal reads, the journal's golden format, and the INV-LEDGER-1..3 and
//! INV-P13 properties. Every test runs against a real ledger
//! directory; faults are injected at the protocol's boundaries, never by mocking the filesystem. Each test prints
//! one ADR-VER-04 line when its assertions pass.
//!
//! The 10⁶-entry replay is in `gate_ledger_01_lab.rs` (feature `lab`). Not covered: the MCP projection and the
//! offline verifier legs of the wire check (BD-030, BD-021), and a worker commit followed by a parent crash
//! (BD-017).

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_ledger::census::{
    CensusManifest, Exclusion, Fold, Month, Ticket, check_census, verify_inclusion,
};
use fwaste_ledger::journal::{self, JOURNAL, Requester};
use fwaste_ledger::{
    EffectKey, EffectKind, ExpectedState, Fault, Intent, LedgerError, OccurrenceId, Receipt, Stage,
    StateRoot, Writer,
};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{NextActionKind, World};
use fwaste_wire::exact::{Decimal, Exact};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const T0: i64 = 1_800_000_000;

fn at(s: i64) -> TxTime {
    TxTime::from_unix_seconds(T0 + s)
}

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped (AGENTS.md: on a worker the temp directory
/// sits inside the synced project, so tests clean up what they create).
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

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
        .join("gate-ledger-01")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn ticket(n: u64) -> Vec<u8> {
    to_canonical_bytes(&json!({"ticket": n, "net_ug": (n * 1_000_000).to_string()})).unwrap()
}

fn intent(occurrence: OccurrenceId, payload: &[u8]) -> Intent<'_> {
    Intent {
        occurrence,
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1",
        payload,
        parents: &[],
        valid: day("2027-01-15"),
        expected: None,
    }
}

/// The one-day valid-time interval starting on `d`.
fn day(d: &str) -> TimeInterval {
    let start = Date::parse(d).unwrap();
    let next = Date::new(start.year(), start.month(), start.day() + 1)
        .or_else(|_| start.first_of_month_plus(1))
        .unwrap();
    TimeInterval::new(start, next).unwrap()
}

fn occ(n: u8) -> OccurrenceId {
    OccurrenceId::from_bytes([n; 16])
}

fn writer(dir: &Path, holder: &str, t: i64) -> Writer {
    Writer::open(dir, holder, at(t), 3600).unwrap().0
}

fn keys(dir: &Path) -> Vec<EffectKey> {
    journal::records(dir)
        .unwrap()
        .into_iter()
        .map(|(b, _)| b.key())
        .collect()
}

fn current(principal: &str) -> Requester<'_> {
    Requester {
        principal,
        authorized_until: at(1_000_000),
    }
}

/// `e` is the refusal `code` at its registered exit, and it crosses the wire in a checked envelope whose next
/// action is runnable (every placeholder bound).
fn refused(e: LedgerError, code: RefCode) -> Refusal {
    let r = match e {
        LedgerError::Refused(r) => r,
        other => panic!("expected {code}, got {other}"),
    };
    assert_eq!(r.code, code, "{r}");
    assert_eq!(r.exit().code(), code.def().exit, "{code}");
    let env = r.envelope("ledger.admit", "2027-01-01T00:00:00Z");
    env.check()
        .unwrap_or_else(|e| panic!("{code}'s envelope: {e:?}"));
    assert_eq!(env.refusals[0].code, code.code());
    let next = r.next();
    if next.kind == NextActionKind::Cmd {
        assert!(next.argv.iter().all(|a| !a.contains('<')), "{next:?}");
    }
    r
}

fn step(test: &str, started: Instant, artifact: &[u8], codes: &[RefCode]) {
    let line = json!({
        "log": "ADR-VER-04",
        "gate": "GATE-LEDGER-01",
        "bead": "BD-015",
        "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
        "step": test,
        "command": format!("cargo test -p fwaste-ledger --test gate_ledger_01 {test}"),
        "exit_code": 0,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
        "duration_ms": started.elapsed().as_millis() as u64,
        "refusal_codes": codes.iter().map(|c| c.code()).collect::<Vec<_>>(),
        "next_actions": [],
    });
    println!("{line}");
}

#[test]
fn identity_cases_each_have_one_expected_result() {
    let t = Instant::now();
    let dir = fresh("identity");
    let mut w = writer(&dir, "w", 0);

    // 1. Retry after a lost ACK: the commit is durable, the caller never heard; the retry returns it.
    let x = ticket(1);
    w.arm_fault(Fault::Crash(Stage::CommitDurable));
    assert!(matches!(
        w.admit(&intent(occ(1), &x), at(1)),
        Err(LedgerError::Crashed(Stage::CommitDurable))
    ));
    drop(w);
    let mut w = writer(&dir, "w", 2);
    let key_x = EffectKey {
        occurrence: occ(1),
        payload: fwaste_ledger::PayloadDigest::of(&x),
    };
    let seen = journal::status(&dir, &key_x, &current("ops"), at(2))
        .unwrap()
        .expect("committed before the ACK was lost");
    assert_eq!(w.admit(&intent(occ(1), &x), at(3)).unwrap(), seen);
    assert_eq!(keys(&dir), [key_x]);

    // 2. Retry after an unrelated state change: same key, no second entry, ExpectedState ignored for identity.
    let y = ticket(2);
    let planned = ExpectedState(w.head());
    let first = w
        .admit(
            &Intent {
                expected: Some(planned),
                ..intent(occ(2), &y)
            },
            at(4),
        )
        .unwrap();
    w.admit(&intent(occ(3), &ticket(3)), at(5)).unwrap();
    let again = w
        .admit(
            &Intent {
                expected: Some(planned),
                ..intent(occ(2), &y)
            },
            at(6),
        )
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(keys(&dir).len(), 3);
    // A *new* occurrence planned against a stale head is refused (FWASTE-REF-539).
    let stale = w
        .admit(
            &Intent {
                expected: Some(planned),
                ..intent(occ(9), &ticket(9))
            },
            at(6),
        )
        .unwrap_err();
    refused(stale, RefCode::Ref539);

    // 3. Two distinct lifts with identical payloads are two effects.
    let lift = ticket(4);
    let a = w.admit(&intent(occ(4), &lift), at(7)).unwrap();
    let b = w.admit(&intent(occ(5), &lift), at(7)).unwrap();
    assert_ne!(a.seq, b.seq);
    assert_eq!(a.key.payload, b.key.payload);

    // 4. A reused id with a changed payload is a conflict (FWASTE-REF-532), and nothing is written.
    let before = keys(&dir);
    let e = w.admit(&intent(occ(4), &ticket(40)), at(8)).unwrap_err();
    let r532 = refused(e, RefCode::Ref532);
    assert_eq!(keys(&dir), before);
    let conflicting = EffectKey {
        occurrence: a.key.occurrence,
        payload: fwaste_ledger::PayloadDigest::of(&ticket(40)),
    };
    let status_conflict = refused(
        journal::status(&dir, &conflicting, &current("ops"), at(8)).unwrap_err(),
        RefCode::Ref532,
    );
    assert_eq!(
        status_conflict,
        refused(
            journal::status_with_record(&dir, &conflicting, &current("ops"), at(8)).unwrap_err(),
            RefCode::Ref532,
        )
    );
    // Identical payloads must not cause a status read to report the other lift.
    for receipt in [a, b] {
        let (verified, row) =
            journal::status_with_record(&dir, &receipt.key, &current("ops"), at(8))
                .unwrap()
                .unwrap();
        assert_eq!(verified, receipt);
        assert_eq!(row.seq, receipt.seq);
        assert_eq!(row.key(), receipt.key);
        assert_eq!(journal::encode_line(&row).1, receipt.root);
    }
    for denied in [&r532, &status_conflict] {
        assert!(!denied.cause.contains(&a.key.payload.0.to_string()));
        assert!(!denied.cause.contains(&a.root.0.to_string()));
        assert!(denied.evidence.is_empty());
    }

    // 5. Concurrent duplicate submissions. One writer serves a ledger (the lease), so callers on many threads share
    // it; they get one entry and one receipt. A second writer is refused below; fencing and another process's
    // append are exercised in their own tests.
    let dup = ticket(6);
    let shared = Arc::new(Mutex::new(w));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let (w, dup) = (Arc::clone(&shared), dup.clone());
            std::thread::spawn(move || w.lock().unwrap().admit(&intent(occ(6), &dup), at(9)))
        })
        .collect();
    let receipts: Vec<_> = handles
        .into_iter()
        .map(|h| h.join().unwrap().unwrap())
        .collect();
    assert!(receipts.iter().all(|r| *r == receipts[0]));
    assert_eq!(
        keys(&dir).iter().filter(|k| k.occurrence == occ(6)).count(),
        1
    );
    // A second writer while the lease is live is refused (FWASTE-REF-510).
    let e = Writer::open(&dir, "intruder", at(10), 3600).unwrap_err();
    refused(e, RefCode::Ref510);

    // 6. A status lookup after the requester's mandate expired: refused, and the receipt is not disclosed.
    let expired = Requester {
        principal: "agent-7",
        authorized_until: at(5),
    };
    // At the expiry second even a missing ledger and a never-used key
    // must be indistinguishable from a committed effect.
    let missing = dir.join("absent");
    let unseen = EffectKey {
        occurrence: occ(79),
        payload: fwaste_ledger::PayloadDigest::of(&ticket(79)),
    };
    let denied = |run: &Path, key: &EffectKey| {
        refused(
            journal::status(run, key, &expired, at(5)).unwrap_err(),
            RefCode::Ref301,
        )
    };
    let at_expiry = denied(&dir, &receipts[0].key);
    for (path, key) in [
        (dir.as_ref(), &receipts[0].key),
        (dir.as_ref(), &unseen),
        (missing.as_path(), &unseen),
    ] {
        let denied = journal::status_with_record(path, key, &expired, at(5)).unwrap_err();
        assert_eq!(at_expiry, refused(denied, RefCode::Ref301));
    }
    assert_eq!(at_expiry, denied(&dir, &unseen));
    assert_eq!(at_expiry, denied(&missing, &unseen));
    assert!(!missing.exists());
    assert_eq!(
        journal::status(&dir, &receipts[0].key, &expired, at(4)).unwrap(),
        Some(receipts[0])
    );
    let e = journal::status(&dir, &receipts[0].key, &expired, at(11)).unwrap_err();
    let r301 = refused(e, RefCode::Ref301);
    assert!(!r301.cause.contains(&receipts[0].key.to_string()));
    assert!(
        r301.evidence.is_empty(),
        "nothing about the effect leaks: {r301:?}"
    );
    assert_eq!(
        journal::status(&dir, &receipts[0].key, &current("ops"), at(11)).unwrap(),
        Some(receipts[0])
    );
    step(
        "identity_cases_each_have_one_expected_result",
        t,
        r532.cause.as_bytes(),
        &[
            RefCode::Ref539,
            RefCode::Ref532,
            RefCode::Ref510,
            RefCode::Ref301,
        ],
    );
}

#[test]
fn a_crash_at_every_protocol_boundary_loses_and_duplicates_nothing() {
    let t = Instant::now();
    let mut log = String::new();
    for stage in Stage::ALL {
        let dir = fresh(&format!("crash-{stage:?}"));
        let (a, b) = (ticket(1), ticket(2));
        let mut w = writer(&dir, "w", 0);
        let ra = w.admit(&intent(occ(1), &a), at(1)).unwrap();
        w.arm_fault(Fault::Crash(stage));
        assert!(
            matches!(w.admit(&intent(occ(2), &b), at(2)), Err(LedgerError::Crashed(s)) if s == stage),
            "{stage:?}"
        );
        assert!(
            matches!(
                w.admit(&intent(occ(3), &ticket(3)), at(2)),
                Err(LedgerError::Poisoned)
            ),
            "a crashed writer admits nothing more"
        );
        drop(w);

        // A status query during recovery reads the committed prefix and changes nothing.
        let bytes_before = std::fs::read(dir.join(JOURNAL)).unwrap();
        let key_b = EffectKey {
            occurrence: occ(2),
            payload: fwaste_ledger::PayloadDigest::of(&b),
        };
        let during = journal::status(&dir, &key_b, &current("ops"), at(3)).unwrap();
        assert_eq!(during.is_some(), stage.committed(), "{stage:?}");
        let detailed = journal::status_with_record(&dir, &key_b, &current("ops"), at(3)).unwrap();
        assert_eq!(
            detailed.map(|(r, b)| {
                assert_eq!(b.key(), key_b);
                assert_eq!(journal::encode_line(&b).1, r.root);
                r
            }),
            during
        );
        assert_eq!(
            journal::status(&dir, &ra.key, &current("ops"), at(3)).unwrap(),
            Some(ra)
        );
        assert_eq!(std::fs::read(dir.join(JOURNAL)).unwrap(), bytes_before);

        let (mut w, rec) = Writer::open(&dir, "w", at(4), 3600).unwrap();
        assert_eq!(
            rec.truncated_bytes > 0,
            stage == Stage::CommitPartial,
            "{stage:?}: {rec:?}"
        );
        assert_eq!(w.committed(&key_b).is_some(), stage.committed());
        let rb = w.admit(&intent(occ(2), &b), at(5)).unwrap();
        if let Some(d) = during {
            assert_eq!(rb, d, "the retry returns the commit that was durable");
        }
        assert_eq!(keys(&dir), [ra.key, key_b], "{stage:?}");
        let rep = journal::replay(&dir, true).unwrap();
        rep.check().unwrap();
        assert_eq!((rep.entries, rep.payloads_verified), (2, 2));
        assert_eq!(rep.head, w.head());
        log.push_str(&format!("{stage:?}:{} ", rec.truncated_bytes));
    }
    step(
        "a_crash_at_every_protocol_boundary_loses_and_duplicates_nothing",
        t,
        log.as_bytes(),
        &[],
    );
}

#[test]
fn io_faults_commit_nothing_or_report_an_unknown_outcome() {
    let t = Instant::now();
    let dir = fresh("io-faults");
    let mut w = writer(&dir, "w", 0);
    w.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
    for (i, fault) in [Fault::DiskFull, Fault::RenameFails, Fault::PayloadSyncFails]
        .into_iter()
        .enumerate()
    {
        let p = ticket(10 + i as u64);
        let before = std::fs::read(dir.join(JOURNAL)).unwrap();
        w.arm_fault(fault);
        assert!(
            matches!(
                w.admit(&intent(occ(10 + i as u8), &p), at(2)),
                Err(LedgerError::NotCommitted { .. })
            ),
            "{fault:?}"
        );
        assert_eq!(std::fs::read(dir.join(JOURNAL)).unwrap(), before);
        w.admit(&intent(occ(10 + i as u8), &p), at(3))
            .expect("a definite failure is safely retried");
    }

    // A failed sync of the commit record: the outcome is unknown (FWASTE-REF-533, exit 9); the next action is the
    // status lookup with the key bound; the writer must reopen; the retry returns the one commit.
    let p = ticket(20);
    w.arm_fault(Fault::CommitSyncFails);
    let e = w.admit(&intent(occ(20), &p), at(4)).unwrap_err();
    let r533 = refused(e, RefCode::Ref533);
    let key = EffectKey {
        occurrence: occ(20),
        payload: fwaste_ledger::PayloadDigest::of(&p),
    };
    assert_eq!(
        r533.next().argv,
        ["fwaste", "effect", "status", &key.to_string()]
    );
    assert!(matches!(
        w.admit(&intent(occ(21), &ticket(21)), at(4)),
        Err(LedgerError::Poisoned)
    ));
    drop(w);
    let status = journal::status(&dir, &key, &current("ops"), at(5)).unwrap();
    let mut w = writer(&dir, "w", 5);
    let retry = w.admit(&intent(occ(20), &p), at(6)).unwrap();
    assert_eq!(Some(retry), status);
    assert_eq!(keys(&dir).iter().filter(|k| **k == key).count(), 1);

    // A truncated CAS payload is caught on read and on replay (FWASTE-REF-530).
    let obj = w.cas().object_path(&key.payload.0);
    let full = std::fs::read(&obj).unwrap();
    std::fs::write(&obj, &full[..full.len() - 3]).unwrap();
    refused(w.payload(&key).unwrap_err(), RefCode::Ref530);
    let rep = journal::replay(&dir, true).unwrap();
    assert_eq!(rep.payload_failures.len(), 1, "{rep:?}");
    assert_eq!(rep.check().unwrap_err().code, RefCode::Ref530);
    step(
        "io_faults_commit_nothing_or_report_an_unknown_outcome",
        t,
        r533.cause.as_bytes(),
        &[RefCode::Ref533, RefCode::Ref530],
    );
}

#[test]
fn a_stale_fenced_writer_is_rejected_and_its_successor_commits_alone() {
    let t = Instant::now();
    let dir = fresh("fencing");
    let (mut w1, _) = Writer::open(&dir, "w1", at(0), 60).unwrap();
    let ra = w1.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
    refused(
        Writer::open(&dir, "w2", at(30), 60).unwrap_err(),
        RefCode::Ref510,
    );
    // w1's lease lapses (a paused process); w2 takes over with a higher fencing token.
    let (mut w2, _) = Writer::open(&dir, "w2", at(120), 60).unwrap();
    assert_eq!((w1.token(), w2.token()), (1, 2));
    let e = w1.admit(&intent(occ(2), &ticket(2)), at(121)).unwrap_err();
    let r510 = refused(e, RefCode::Ref510);
    assert!(r510.cause.contains("stale fenced writer"), "{r510}");
    refused(w1.gc().unwrap_err(), RefCode::Ref510);
    let rb = w2.admit(&intent(occ(2), &ticket(2)), at(122)).unwrap();
    assert_eq!(keys(&dir), [ra.key, rb.key]);
    let recs = journal::records(&dir).unwrap();
    assert_eq!((recs[0].0.fence, recs[1].0.fence), (1, 2));
    step(
        "a_stale_fenced_writer_is_rejected_and_its_successor_commits_alone",
        t,
        r510.cause.as_bytes(),
        &[RefCode::Ref510],
    );
}

#[test]
fn torn_tails_are_truncated_and_mid_journal_damage_is_refused() {
    let t = Instant::now();
    let dir = fresh("damage");
    let mut w = writer(&dir, "w", 0);
    for i in 1..=3 {
        w.admit(&intent(occ(i), &ticket(i.into())), at(1)).unwrap();
    }
    let head = w.head();
    drop(w);
    let path = dir.join(JOURNAL);
    let good = std::fs::read(&path).unwrap();
    // A torn tail: half a record, no newline.
    let mut torn = good.clone();
    torn.extend_from_slice(&good[..good.len() / 5]);
    std::fs::write(&path, &torn).unwrap();
    let (w, rec) = Writer::open(&dir, "w", at(2), 3600).unwrap();
    assert_eq!(rec.truncated_bytes as usize, good.len() / 5);
    assert_eq!((w.len(), w.head()), (3, head));
    assert_eq!(std::fs::read(&path).unwrap(), good);
    drop(w);
    // Damage inside a committed record: every reader refuses (FWASTE-REF-531); nothing is repaired silently.
    let mut bad = good.clone();
    let second = good.iter().position(|b| *b == b'\n').unwrap() + 40;
    bad[second] = if bad[second] == b'1' { b'2' } else { b'1' };
    std::fs::write(&path, &bad).unwrap();
    let r531 = refused(
        Writer::open(&dir, "w", at(3), 3600).unwrap_err(),
        RefCode::Ref531,
    );
    refused(
        journal::status(
            &dir,
            &EffectKey {
                occurrence: occ(1),
                payload: fwaste_ledger::PayloadDigest::of(&ticket(1)),
            },
            &current("ops"),
            at(3),
        )
        .unwrap_err(),
        RefCode::Ref531,
    );
    let rep = journal::replay(&dir, false).unwrap();
    assert!(!rep.mismatches.is_empty());
    assert_eq!(rep.check().unwrap_err().code, RefCode::Ref531);
    // A historical cut cannot hide a malformed committed chain.
    refused(
        journal::replay_at(&dir, at(0)).unwrap_err(),
        RefCode::Ref531,
    );
    assert_eq!(std::fs::read(&path).unwrap(), bad, "readers never write");
    step(
        "torn_tails_are_truncated_and_mid_journal_damage_is_refused",
        t,
        r531.cause.as_bytes(),
        &[RefCode::Ref531],
    );
}

fn tk(id: &str, date: &str, net: i128, reverses: Option<&str>) -> Ticket {
    Ticket {
        id: id.into(),
        date: Date::parse(date).unwrap(),
        net_ug: net,
        reverses: reverses.map(str::to_string),
    }
}

#[test]
fn the_census_catches_what_inclusion_proofs_pass() {
    let t = Instant::now();
    let dir = fresh("census");
    let mut w = writer(&dir, "w", 0);
    let source = [
        tk("t-001", "2027-01-03", 12_500_000_000, None),
        tk("t-002", "2027-01-17", 9_000_000_000, None),
        tk("t-003", "2027-01-31", 7_250_000_000, None),
        tk("t-004", "2027-01-31", -9_000_000_000, Some("t-002")),
        tk("t-005", "2027-02-01", 4_000_000_000, None),
    ];
    for (i, tkt) in source.iter().enumerate() {
        let p = to_canonical_bytes(tkt).unwrap();
        w.admit(&intent(occ(i as u8 + 1), &p), at(i as i64))
            .unwrap();
    }
    // The population is read back from the journal and the CAS, not from the test's own list.
    let recs = journal::records(&dir).unwrap();
    let population: Vec<Ticket> = recs
        .iter()
        .map(|(b, _)| {
            from_canonical_json(&journal::load_payload(&dir, &b.payload).unwrap()).unwrap()
        })
        .collect();
    assert_eq!(population, source);
    let (jan, feb) = (
        Month {
            year: 2027,
            month: 1,
        },
        Month {
            year: 2027,
            month: 2,
        },
    );
    let range = (0, recs.len() as u64 - 1);
    let manifest = |m: Month| {
        CensusManifest::build("site-7/msw", m, w.head().0, range, &population, vec![]).unwrap()
    };
    let honest = Fold::build(jan, population[..4].to_vec());
    check_census(&honest, Some(&manifest(jan))).unwrap();

    let jan_ = |ix: &[usize]| {
        ix.iter()
            .map(|&i| population[i].clone())
            .collect::<Vec<_>>()
    };
    let mut moved = population[2].clone();
    moved.date = Date::parse("2027-02-01").unwrap();
    let mut swapped = jan_(&[0, 1, 2, 3]);
    swapped[0].net_ug += 1_000_000_000;
    swapped[2].net_ug -= 1_000_000_000;
    let mut repointed = jan_(&[0, 1, 2, 3]);
    repointed[3].reverses = Some("t-001".into());
    // (case, month, the fold's tickets, evidence it must produce, whether that is its only disagreement)
    let tampered: Vec<(&str, Month, Vec<Ticket>, &str, bool)> = vec![
        (
            "omission",
            jan,
            jan_(&[0, 1, 3]),
            "holds 3 tickets, the census 4",
            false,
        ),
        (
            "aliased duplicate",
            jan,
            jan_(&[0, 1, 1, 3]),
            "t-002 appears more than once",
            false,
        ),
        (
            "moved out of January, still in its fold",
            jan,
            vec![
                population[0].clone(),
                population[1].clone(),
                moved.clone(),
                population[3].clone(),
            ],
            "t-003 is dated 2027-02-01 outside 2027-01",
            false,
        ),
        (
            "moved into February",
            feb,
            vec![moved, population[4].clone()],
            "holds 2 tickets, the census 1",
            false,
        ),
        (
            "dropped reversal",
            jan,
            jan_(&[0, 1, 2]),
            "control total reversals: fold 0, census 1",
            false,
        ),
        (
            "masses swapped, total kept",
            jan,
            swapped,
            "ticket contents differ",
            true,
        ),
        (
            "reversal repointed",
            jan,
            repointed,
            "ticket contents differ",
            true,
        ),
    ];
    let mut evidence = String::new();
    let mut check = |name: &str, fold: &Fold, m: &CensusManifest, want: &str, only: bool| {
        let r = check_census(fold, Some(m)).expect_err(name);
        let r = refused(LedgerError::Refused(r), RefCode::Ref509);
        assert_eq!(
            r.next().argv,
            ["fwaste-verify", "census", &m.digest().to_string()]
        );
        assert!(
            r.evidence.iter().any(|e| e.contains(want)),
            "{name}: {:?}",
            r.evidence
        );
        if only {
            assert_eq!(r.evidence.len(), 1, "{name}: {:?}", r.evidence);
        }
        evidence.push_str(&format!("{name}: {:?}\n", r.evidence));
    };
    for (name, month, tickets, want, only) in tampered {
        let fold = Fold::build(month, tickets);
        for (i, tkt) in fold.tickets.iter().enumerate() {
            assert!(
                verify_inclusion(&fold.root, tkt, &fold.prove(i).unwrap()),
                "{name}: every ticket the fold holds still proves inclusion"
            );
        }
        check(name, &fold, &manifest(month), want, only);
    }
    // A fold that carries the honest tickets but publishes the root and totals of a fold with one left out.
    let mut forged = honest.clone();
    let short = Fold::build(jan, jan_(&[0, 1, 3]));
    (forged.root, forged.count, forged.net_ug) = (short.root, short.count, short.net_ug);
    check(
        "forged summary",
        &forged,
        &manifest(jan),
        "its tickets give",
        true,
    );
    // Each control total is checked on its own: a manifest whose total disagrees with keys and contents that match.
    let mut wrong_total = manifest(jan);
    wrong_total
        .control_totals
        .insert("net_ug".into(), "1".into());
    check(
        "control total",
        &honest,
        &wrong_total,
        "control total net_ug",
        true,
    );
    // Metamorphic: the order a fold lists its tickets in changes its root, never the census verdict.
    let mut shuffled = jan_(&[3, 1, 0, 2]);
    let reordered = Fold::build(jan, shuffled.clone());
    assert_ne!(reordered.root, Fold::build(jan, jan_(&[0, 1, 2, 3])).root);
    check_census(&reordered, Some(&manifest(jan))).unwrap();
    shuffled.swap(0, 3);
    let omitted_reordered = Fold::build(jan, shuffled[..3].to_vec());
    check(
        "omission, reordered",
        &omitted_reordered,
        &manifest(jan),
        "the census 4",
        false,
    );
    // A fold with no census at all is not complete, however many proofs it carries.
    refused(
        LedgerError::Refused(check_census(&honest, None).unwrap_err()),
        RefCode::Ref509,
    );
    // An exclusion with a reason is honoured; one without a reason is refused when built and when checked.
    let excl = |reason: &str| {
        vec![Exclusion {
            id: "t-003".into(),
            reason: reason.into(),
        }]
    };
    let m = CensusManifest::build(
        "site-7/msw",
        jan,
        w.head().0,
        range,
        &population,
        excl("weighbridge test load"),
    )
    .unwrap();
    check_census(&Fold::build(jan, jan_(&[0, 1, 3])), Some(&m)).unwrap();
    check(
        "excluded ticket kept",
        &honest,
        &m,
        "t-003 is excluded by the census",
        false,
    );
    let e = CensusManifest::build("site-7/msw", jan, w.head().0, range, &population, excl(" "))
        .unwrap_err();
    refused(LedgerError::Refused(e), RefCode::Ref509);
    let mut blank = m.clone();
    blank.exclusions = excl("");
    check(
        "blank exclusion reason",
        &Fold::build(jan, jan_(&[0, 1, 3])),
        &blank,
        "gives no reason",
        true,
    );
    step(
        "the_census_catches_what_inclusion_proofs_pass",
        t,
        evidence.as_bytes(),
        &[RefCode::Ref509],
    );
}

#[test]
fn retention_holds_gc_and_backups_never_touch_the_journal() {
    let t = Instant::now();
    let dir = fresh("retention");
    let mut w = writer(&dir, "w", 0);
    let rs: Vec<_> = (1..=3)
        .map(|i| w.admit(&intent(occ(i), &ticket(i.into())), at(1)).unwrap())
        .collect();
    let journal_bytes = std::fs::read(dir.join(JOURNAL)).unwrap();
    let d2 = rs[1].key.payload.0;
    w.hold(&d2, "litigation-2027-04", true, at(2)).unwrap();
    assert!(matches!(
        w.expire(&d2, "privacy-officer", "consent withdrawn", at(3)),
        Err(LedgerError::Held { .. })
    ));
    w.hold(&d2, "litigation-2027-04", false, at(4)).unwrap();
    let d1 = rs[0].key.payload.0;
    w.expire(&d1, "privacy-officer", "retention period ended", at(5))
        .unwrap();
    // The reference reads Expired (FWASTE-REF-511, exit 5); the journal is byte-identical (INV-LEDGER-3).
    let r511 = refused(w.payload(&rs[0].key).unwrap_err(), RefCode::Ref511);
    assert!(r511.cause.contains("Expired"));
    assert_eq!(std::fs::read(dir.join(JOURNAL)).unwrap(), journal_bytes);
    let rep = journal::replay(&dir, true).unwrap();
    rep.check().unwrap();
    assert_eq!((rep.payloads_verified, rep.payloads_expired), (2, 1));
    assert_eq!(
        journal::replay_at(&dir, at(5)).unwrap(),
        journal::as_known_at(&dir, at(5)).unwrap()
    );

    // Reachability: an unreferenced object is collected unless held.
    let stray = w.cas().put("effect-payload", b"{\"stray\":1}").unwrap();
    let kept = w.cas().put("effect-payload", b"{\"evidence\":1}").unwrap();
    w.hold(&kept.digest, "regulator-request", true, at(6))
        .unwrap();
    let gc = w.gc().unwrap();
    assert_eq!((gc.removed, gc.kept_held), (1, 1), "{gc:?}");
    assert!(!w.cas().contains(&stray.digest) && w.cas().contains(&kept.digest));
    assert!(w.payload(&rs[2].key).is_ok(), "referenced payloads survive");

    // A backup counts once it replays; the restored copy opens as a ledger with the same head.
    let dest = fresh("retention-backup");
    let b = journal::backup(&dir, &dest).unwrap();
    assert_eq!((b.entries, b.head), (3, w.head()));
    let (restored, _) = Writer::open(&dest, "restore-drill", at(7), 3600).unwrap();
    assert_eq!(restored.head(), w.head());
    refused(
        journal::load_payload(&dest, &journal::records(&dest).unwrap()[0].0.payload).unwrap_err(),
        RefCode::Ref511,
    );
    step(
        "retention_holds_gc_and_backups_never_touch_the_journal",
        t,
        &journal_bytes,
        &[RefCode::Ref511],
    );
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Extremum {
    label: String,
    value: Exact,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Extrema {
    extrema: Vec<Extremum>,
}

const FIXTURE: &str = include_str!("fixtures/wire_extrema.json");

#[test]
fn exact_extrema_round_trip_through_the_journal_and_match_the_js_fixture() {
    let t = Instant::now();
    let one = Decimal::new(1, 0).unwrap();
    let values: [(&str, i128); 5] = [
        ("2^53-1", (1 << 53) - 1),
        ("2^53", 1 << 53),
        ("2^53+1", (1 << 53) + 1),
        ("i128::MIN", i128::MIN),
        ("i128::MAX", i128::MAX),
    ];
    let ex = Extrema {
        extrema: values
            .iter()
            .map(|(l, v)| Extremum {
                label: l.to_string(),
                value: Exact::from_quanta(*v, one, "ug", "net").unwrap(),
            })
            .collect(),
    };
    let bytes = to_canonical_bytes(&ex).unwrap();
    // tests/e2e/gate-ledger-01/bd-015.sh feeds this same file to node's JSON.parse/JSON.stringify and BigInt.
    assert_eq!(
        String::from_utf8(bytes.clone()).unwrap(),
        FIXTURE,
        "the fixture is Rust's canonical encoding"
    );
    let dir = fresh("extrema");
    let mut w = writer(&dir, "w", 0);
    let r = w.admit(&intent(occ(1), &bytes), at(1)).unwrap();
    drop(w);
    let w = writer(&dir, "w", 2);
    let back: Extrema = from_canonical_json(&w.payload(&r.key).unwrap()).unwrap();
    assert_eq!(back, ex);
    for (e, (_, v)) in back.extrema.iter().zip(values) {
        assert_eq!(e.value.quanta(), v);
    }
    step(
        "exact_extrema_round_trip_through_the_journal_and_match_the_js_fixture",
        t,
        &bytes,
        &[],
    );
}

#[derive(Debug, Clone)]
enum Op {
    /// Admit occurrence `occ` with payload variant `variant`.
    Admit { occ: u8, variant: u8 },
    /// Crash at a boundary on the next admission, then reopen.
    CrashNext { stage: usize, occ: u8, variant: u8 },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (0u8..6, 0u8..2).prop_map(|(occ, variant)| Op::Admit { occ, variant }),
        1 => (0usize..Stage::ALL.len(), 0u8..6, 0u8..2)
            .prop_map(|(stage, occ, variant)| Op::CrashNext { stage, occ, variant }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// INV-LEDGER-1 and -2 over generated admission histories with crashes: every acknowledged effect is in the
    /// journal exactly once; a crash commits the in-flight effect exactly when it struck at or after the commit
    /// record's write; the journal holds nothing else; and a replay re-derives the head.
    #[test]
    fn inv_ledger_1_and_2_hold_over_generated_histories(ops in proptest::collection::vec(op(), 1..16)) {
        let dir = fresh("prop");
        let mut w = writer(&dir, "w", 0);
        let mut acked = std::collections::BTreeMap::new();
        let mut crash_committed = std::collections::BTreeSet::new();
        for (i, o) in ops.iter().enumerate() {
            let (o_occ, variant, crash) = match *o {
                Op::Admit { occ, variant } => (occ, variant, None),
                Op::CrashNext { stage, occ, variant } => (occ, variant, Some(Stage::ALL[stage])),
            };
            let p = ticket(u64::from(o_occ) * 10 + u64::from(variant));
            let it = intent(occ(o_occ), &p);
            if let Some(s) = crash {
                w.arm_fault(Fault::Crash(s));
            }
            match w.admit(&it, at(i as i64)) {
                Ok(r) => {
                    let prev = acked.insert(r.key.occurrence, r);
                    prop_assert!(prev.is_none_or(|p| p == r), "an acknowledged receipt changed");
                }
                Err(LedgerError::Refused(r)) => prop_assert_eq!(r.code, RefCode::Ref532),
                Err(LedgerError::Crashed(s)) => {
                    drop(w);
                    w = writer(&dir, "w", i as i64);
                    let key = EffectKey { occurrence: it.occurrence, payload: fwaste_ledger::PayloadDigest::of(&p) };
                    prop_assert_eq!(w.committed(&key).is_some(), s.committed(), "crash at {:?}", s);
                    if s.committed() {
                        crash_committed.insert(it.occurrence);
                    }
                }
                Err(e) => prop_assert!(false, "unexpected {e}"),
            }
        }
        let recs = journal::records(&dir).unwrap();
        let mut in_journal = std::collections::BTreeSet::new();
        for (b, _) in &recs {
            prop_assert!(in_journal.insert(b.occurrence), "an occurrence committed twice");
            prop_assert!(
                acked.contains_key(&b.occurrence) || crash_committed.contains(&b.occurrence),
                "an entry that was neither acknowledged nor committed by a crash after its write"
            );
        }
        for (o, r) in &acked {
            prop_assert!(in_journal.contains(o));
            prop_assert_eq!(recs[r.seq as usize].0.key(), r.key);
            prop_assert_eq!(recs[r.seq as usize].1, r.root);
        }
        let rep = journal::replay(&dir, true).unwrap();
        prop_assert!(rep.check().is_ok(), "{:?}", rep);
        prop_assert_eq!(rep.head, w.head());
    }
}

#[test]
fn planted_invariant_violations_are_caught() {
    let t = Instant::now();
    let dir = fresh("planted");
    let mut w = writer(&dir, "w", 0);
    let rs: Vec<_> = (1..=3)
        .map(|i| w.admit(&intent(occ(i), &ticket(i.into())), at(1)).unwrap())
        .collect();
    drop(w);
    let path = dir.join(JOURNAL);
    let good = std::fs::read(&path).unwrap();
    let lines: Vec<&[u8]> = good.split_inclusive(|b| *b == b'\n').collect();
    // INV-LEDGER-1: an acknowledged effect whose entry is removed. The chain breaks at the next record.
    let removed: Vec<u8> = [lines[0], lines[2]].concat();
    std::fs::write(&path, &removed).unwrap();
    assert_eq!(
        journal::replay(&dir, true)
            .unwrap()
            .check()
            .unwrap_err()
            .code,
        RefCode::Ref531
    );
    // Removing the last entry leaves a chain that replays clean: only the acknowledgement can show the loss, and
    // checking the receipt against the ledger does.
    std::fs::write(&path, [lines[0], lines[1]].concat()).unwrap();
    journal::replay(&dir, true).unwrap().check().unwrap();
    journal::verify_receipt(&dir, &rs[1]).unwrap();
    let lost = refused(
        journal::verify_receipt(&dir, &rs[2]).unwrap_err(),
        RefCode::Ref531,
    );
    assert!(lost.cause.contains("holds 2 record(s)"), "{lost}");
    // A receipt the journal contradicts (another root at its position) is caught too.
    std::fs::write(&path, &good).unwrap();
    let mut forged = rs[2];
    forged.root = rs[1].root;
    refused(
        journal::verify_receipt(&dir, &forged).unwrap_err(),
        RefCode::Ref531,
    );
    // INV-LEDGER-2: a payload altered in place no longer re-hashes.
    std::fs::write(&path, &good).unwrap();
    let w = writer(&dir, "w", 3);
    std::fs::write(w.cas().object_path(&rs[1].key.payload.0), ticket(99)).unwrap();
    assert_eq!(
        journal::replay(&dir, true)
            .unwrap()
            .check()
            .unwrap_err()
            .code,
        RefCode::Ref530
    );
    step(
        "planted_invariant_violations_are_caught",
        t,
        &good,
        &[RefCode::Ref531, RefCode::Ref530],
    );
}

#[test]
fn a_ledger_on_a_network_filesystem_is_refused() {
    let t = Instant::now();
    let mi = "22 1 8:1 / / rw - ext4 /dev/sda1 rw\n30 22 0:40 / /mnt/share rw - nfs4 srv:/x rw\n";
    let r510 = refused(
        journal::qualify_mounts(Path::new("/mnt/share/ledger"), mi).unwrap_err(),
        RefCode::Ref510,
    );
    assert!(r510.cause.contains("nfs4"), "{r510}");
    journal::qualify_mounts(Path::new("/srv/ledger"), mi).unwrap();
    // The test's own ledger directory (on Linux, read from the real mountinfo) is local and qualifies.
    journal::qualify_filesystem(&fresh("qualify")).unwrap();
    step(
        "a_ledger_on_a_network_filesystem_is_refused",
        t,
        mi.as_bytes(),
        &[RefCode::Ref510],
    );
}

#[test]
fn every_acknowledgement_follows_its_syncs_in_protocol_order() {
    use fwaste_ledger::SyncEvent::*;
    let t = Instant::now();
    let dir = fresh("sync-order");
    let mut w = writer(&dir, "w", 0);
    w.record_syncs(true);
    w.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
    let first = w.take_syncs();
    assert_eq!(
        first,
        [PayloadFile, PayloadShardDir, ObjectsDir, CommitRecord]
    );
    // The same bytes under a new occurrence reuse the stored object, and sync it again before the commit names it.
    w.admit(&intent(occ(2), &ticket(1)), at(2)).unwrap();
    assert_eq!(w.take_syncs(), first);
    // A retry of a committed effect touches nothing.
    w.admit(&intent(occ(1), &ticket(1)), at(3)).unwrap();
    assert!(w.take_syncs().is_empty());
    // A crash after the record's write and before its sync: recovery syncs the journal before any retry hears
    // "committed".
    w.arm_fault(Fault::Crash(Stage::CommitWritten));
    assert!(w.admit(&intent(occ(3), &ticket(3)), at(4)).is_err());
    assert_eq!(w.take_syncs(), [PayloadFile, PayloadShardDir, ObjectsDir]);
    drop(w);
    let (w, rec) = Writer::open(&dir, "w", at(5), 3600).unwrap();
    assert_eq!(rec.synced, [Recovery]);
    let key = EffectKey {
        occurrence: occ(3),
        payload: fwaste_ledger::PayloadDigest::of(&ticket(3)),
    };
    assert!(w.committed(&key).is_some());
    step(
        "every_acknowledgement_follows_its_syncs_in_protocol_order",
        t,
        format!("{first:?}").as_bytes(),
        &[],
    );
}

#[test]
fn torn_retention_and_hold_logs_are_cut_before_the_next_append() {
    use fwaste_ledger::retention::{HOLD_LOG, RETENTION_LOG, Retention};
    let t = Instant::now();
    let dir = fresh("torn-logs");
    let mut w = writer(&dir, "w", 0);
    let rs: Vec<_> = (1..=3)
        .map(|i| w.admit(&intent(occ(i), &ticket(i.into())), at(1)).unwrap())
        .collect();
    w.hold(&rs[0].key.payload.0, "audit", true, at(2)).unwrap();
    drop(w);
    // A crash mid-append left half a line in each log.
    const TORN: &[u8] = br#"{"at":1800000003,"digest":"sha256:00"#;
    let torn = |log: &str| {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(dir.join(log))
            .unwrap();
        std::io::Write::write_all(&mut f, TORN).unwrap();
    };
    torn(HOLD_LOG);
    torn(RETENTION_LOG);
    let (mut w, rec) = Writer::open(&dir, "w", at(3), 3600).unwrap();
    assert_eq!(rec.truncated_log_bytes, 2 * TORN.len() as u64, "{rec:?}");
    // The writer appends again, and every log still reads.
    w.hold(&rs[1].key.payload.0, "audit", true, at(4)).unwrap();
    w.expire(
        &rs[2].key.payload.0,
        "privacy-officer",
        "consent withdrawn",
        at(5),
    )
    .unwrap();
    // A torn line written while the writer is open (a failed append) is cut before the next append too.
    torn(HOLD_LOG);
    w.hold(&rs[1].key.payload.0, "audit", false, at(6)).unwrap();
    let r = Retention::load(&dir).unwrap();
    assert!(r.is_held(&rs[0].key.payload.0) && !r.is_held(&rs[1].key.payload.0));
    assert!(r.expired(&rs[2].key.payload.0).is_some());
    journal::replay(&dir, true).unwrap().check().unwrap();
    step(
        "torn_retention_and_hold_logs_are_cut_before_the_next_append",
        t,
        &std::fs::read(dir.join(HOLD_LOG)).unwrap(),
        &[],
    );
}

#[test]
fn readers_create_nothing_and_backups_need_an_empty_destination() {
    let t = Instant::now();
    let root = fresh("readers");
    let missing = root.join("no-such-ledger");
    let usage = |e: LedgerError| assert!(matches!(e, LedgerError::Usage(_)), "{e}");
    usage(journal::replay(&missing, true).unwrap_err());
    usage(journal::records(&missing).unwrap_err());
    usage(
        journal::status(
            &missing,
            &EffectKey {
                occurrence: occ(1),
                payload: fwaste_ledger::PayloadDigest::of(b"{}"),
            },
            &current("ops"),
            at(0),
        )
        .unwrap_err(),
    );
    usage(journal::backup(&missing, &root.join("copy")).unwrap_err());
    assert!(
        !missing.exists(),
        "a reader created the ledger it was asked to read"
    );
    assert!(!root.join("copy").exists());

    let dir = root.join("ledger");
    let mut w = writer(&dir, "w", 0);
    w.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
    let full = root.join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("retention.jsonl"), b"").unwrap();
    usage(journal::backup(&dir, &full).unwrap_err());
    let b = journal::backup(&dir, &root.join("copy")).unwrap();
    assert_eq!((b.entries, b.payloads_verified), (1, 1));
    step(
        "readers_create_nothing_and_backups_need_an_empty_destination",
        t,
        b"readers",
        &[],
    );
}

#[test]
fn fencing_tokens_never_repeat_and_another_writers_append_is_refused() {
    let t = Instant::now();
    let dir = fresh("tokens");
    let (mut w1, _) = Writer::open(&dir, "w1", at(0), 60).unwrap();
    w1.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
    // An operator deletes the lease file to clear a stuck lease: the next writer still takes a token above every
    // token the journal records, so w1 stays fenced out of commits and collection alike.
    std::fs::remove_file(dir.join(journal::LEASE)).unwrap();
    let (mut w2, _) = Writer::open(&dir, "w2", at(2), 60).unwrap();
    assert_eq!((w1.token(), w2.token()), (1, 2));
    refused(
        w1.admit(&intent(occ(2), &ticket(2)), at(3)).unwrap_err(),
        RefCode::Ref510,
    );
    refused(w1.gc().unwrap_err(), RefCode::Ref510);
    // Something outside the lease appends to the journal: the holder refuses to commit or collect on top of it.
    w2.admit(&intent(occ(3), &ticket(3)), at(4)).unwrap();
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join(JOURNAL))
        .unwrap();
    std::io::Write::write_all(&mut f, b"{}\n").unwrap();
    let r510 = refused(
        w2.admit(&intent(occ(4), &ticket(4)), at(5)).unwrap_err(),
        RefCode::Ref510,
    );
    assert!(r510.cause.contains("another writer appended"), "{r510}");
    refused(w2.gc().unwrap_err(), RefCode::Ref510);
    step(
        "fencing_tokens_never_repeat_and_another_writers_append_is_refused",
        t,
        r510.cause.as_bytes(),
        &[RefCode::Ref510],
    );
}

#[test]
fn expired_bytes_and_changed_intents_are_refused_with_nothing_written() {
    let t = Instant::now();
    let dir = fresh("refusals");
    let mut w = writer(&dir, "w", 0);
    let r = w.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
    // The same occurrence and payload with a different cell is a different intent (FWASTE-REF-532).
    let before = std::fs::read(dir.join(JOURNAL)).unwrap();
    let p1 = ticket(1);
    let moved = Intent {
        cell: "cell-2",
        ..intent(occ(1), &p1)
    };
    refused(w.admit(&moved, at(2)).unwrap_err(), RefCode::Ref532);
    // Bytes expired under a retention authority cannot come back under a new occurrence (FWASTE-REF-511), and the
    // CAS does not store them again. The original effect's retry still returns its receipt.
    w.expire(
        &r.key.payload.0,
        "privacy-officer",
        "consent withdrawn",
        at(3),
    )
    .unwrap();
    let r511 = refused(
        w.admit(&intent(occ(2), &ticket(1)), at(4)).unwrap_err(),
        RefCode::Ref511,
    );
    assert!(!w.cas().contains(&r.key.payload.0));
    assert_eq!(w.admit(&intent(occ(1), &ticket(1)), at(5)).unwrap(), r);
    assert_eq!(std::fs::read(dir.join(JOURNAL)).unwrap(), before);
    step(
        "expired_bytes_and_changed_intents_are_refused_with_nothing_written",
        t,
        r511.cause.as_bytes(),
        &[RefCode::Ref532, RefCode::Ref511],
    );
}

const GOLDEN: &[u8] = include_bytes!("fixtures/golden_journal.jsonl");

/// `fixtures/golden_journal.jsonl` was computed by a separate Python implementation of the record format
/// (canonical JSON with sorted keys; SHA-256 over `fwaste\0<kind>\0v1\0` and the bytes), not by this crate. A change
/// to the on-disk format, which the offline verifier (BD-021) reads, fails here. Never regenerate the golden to make
/// a diff pass; a deliberate format change gets a new version and a new golden.
#[test]
fn the_journal_format_matches_its_independently_computed_golden() {
    let t = Instant::now();
    let dir = fresh("golden");
    let mut w = writer(&dir, "golden", 0);
    let payloads = [
        json!({"net_ug": "12500000000", "ticket": "t-001"}),
        json!({"net_ug": "9000000000", "ticket": "t-002"}),
        json!({"net_ug": "-9000000000", "reverses": "t-002", "ticket": "t-004"}),
    ];
    let valid = ["2027-01-03", "2027-01-17", "2027-01-31"];
    let mut keys: Vec<EffectKey> = Vec::new();
    for (i, p) in payloads.iter().enumerate() {
        let bytes = to_canonical_bytes(p).unwrap();
        let parents: Vec<EffectKey> = if i == 2 { vec![keys[1]] } else { vec![] };
        let r = w
            .admit(
                &Intent {
                    cell: "site-7",
                    parents: &parents,
                    valid: day(valid[i]),
                    ..intent(occ(i as u8 + 1), &bytes)
                },
                at(i as i64 + 1),
            )
            .unwrap();
        keys.push(r.key);
    }
    let got = std::fs::read(dir.join(JOURNAL)).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&got),
        String::from_utf8_lossy(GOLDEN)
    );
    // This crate reads the independently written bytes as the same chain.
    let copy = fresh("golden-copy");
    std::fs::write(copy.join(JOURNAL), GOLDEN).unwrap();
    let rep = journal::replay(&copy, false).unwrap();
    rep.check().unwrap();
    assert_eq!((rep.entries, rep.head), (3, w.head()));
    step(
        "the_journal_format_matches_its_independently_computed_golden",
        t,
        GOLDEN,
        &[],
    );
}

#[test]
fn bitemporal_reads_never_see_later_knowledge() {
    let t = Instant::now();
    let dir = fresh("bitemporal");
    let mut w = writer(&dir, "w", 0);
    let on_day = |d: &str, o: u8, p: &[u8], s: i64, w: &mut Writer| {
        w.admit(
            &Intent {
                valid: day(d),
                ..intent(occ(o), p)
            },
            at(s),
        )
    };
    let a = on_day("2027-01-03", 1, &ticket(1), 10, &mut w).unwrap();
    let b = on_day("2027-01-04", 2, &ticket(2), 20, &mut w).unwrap();
    // The clock steps back to 15: the effect is recorded as known at 20, so knowledge never reorders.
    let c = on_day("2027-01-03", 3, &ticket(3), 15, &mut w).unwrap();
    let recs = journal::records(&dir).unwrap();
    let txs: Vec<i64> = recs.iter().map(|(b, _)| b.tx_time - T0).collect();
    assert_eq!(txs, [10, 20, 20]);
    let k = |s: i64| journal::as_known_at(&dir, at(s)).unwrap();
    assert!(k(9).records.is_empty());
    assert_eq!(k(9).head, StateRoot::genesis());
    assert_eq!((k(15).records.len(), k(15).head), (1, a.root));
    assert_eq!((k(20).records.len(), k(20).head), (3, c.root));
    assert_eq!(k(20).records[1].1, b.root);
    // Both axes: what was known at a cut about a valid day.
    let on = |s: i64, d: &str| {
        k(s).valid_on(Date::parse(d).unwrap())
            .map(|b| b.occurrence)
            .collect::<Vec<_>>()
    };
    assert_eq!(on(15, "2027-01-03"), [occ(1)]);
    assert_eq!(on(20, "2027-01-03"), [occ(1), occ(3)]);
    assert_eq!(on(20, "2027-01-04"), [occ(2)]);
    assert!(on(20, "2027-01-05").is_empty());
    // The same key with another valid time is another intent (FWASTE-REF-532).
    refused(
        on_day("2027-01-05", 2, &ticket(2), 21, &mut w).unwrap_err(),
        RefCode::Ref532,
    );
    // Planted: a journal whose transaction time steps back, re-chained so that every root verifies, is refused by
    // the as-known-at read and by recovery.
    drop(w);
    let forged = forge(&dir, &recs, |i, b| {
        if i == 2 {
            b.tx_time = T0 + 5
        }
    });
    let r = refused(
        journal::as_known_at(&dir, at(30)).unwrap_err(),
        RefCode::Ref531,
    );
    assert!(
        r.evidence
            .iter()
            .any(|e| e.contains("before the previous record")),
        "{r:?}"
    );
    refused(
        Writer::open(&dir, "w", at(31), 3600).unwrap_err(),
        RefCode::Ref531,
    );
    // Planted: a re-chained record whose valid time is empty.
    let mut body = sample_body();
    body.valid_end = body.valid_start;
    let (line, _) = journal::encode_line(&body);
    std::fs::write(dir.join(JOURNAL), &line).unwrap();
    let r = refused(
        journal::as_known_at(&dir, at(30)).unwrap_err(),
        RefCode::Ref531,
    );
    assert!(r.evidence.iter().any(|e| e.contains("is empty")), "{r:?}");
    step(
        "bitemporal_reads_never_see_later_knowledge",
        t,
        &forged,
        &[RefCode::Ref532, RefCode::Ref531],
    );
}

#[derive(Debug, Clone)]
enum RetOp {
    Admit(u8),
    Hold(u8, bool),
    Expire(u8),
    Gc,
    Reopen,
}

fn ret_op() -> impl Strategy<Value = RetOp> {
    prop_oneof![
        3 => (0u8..6).prop_map(RetOp::Admit),
        2 => (0u8..6, any::<bool>()).prop_map(|(i, p)| RetOp::Hold(i, p)),
        2 => (0u8..6).prop_map(RetOp::Expire),
        1 => Just(RetOp::Gc),
        1 => Just(RetOp::Reopen),
    ]
}

fn sample_body() -> journal::CommitBody {
    journal::CommitBody {
        seq: 0,
        occurrence: occ(7),
        payload: fwaste_ledger::cas::Cas::address("effect-payload", &ticket(7)),
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1".into(),
        parents: vec![],
        valid_start: Date::parse("2027-01-15").unwrap(),
        valid_end: Date::parse("2027-01-16").unwrap(),
        tx_time: T0,
        fence: 1,
        prior: StateRoot::genesis(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// INV-P13 over generated histories whose clock steps back and forth: a read at any cut holds exactly the
    /// records known by then, as a prefix of the journal with its head, and a later cut only adds to an earlier one.
    #[test]
    fn inv_p13_no_read_sees_later_knowledge(steps in proptest::collection::vec((-4i64..=6, 1u8..=27), 1..12)) {
        let dir = fresh("p13");
        let mut w = writer(&dir, "w", 0);
        let mut clock = 100i64;
        for (i, (dt, d)) in steps.iter().enumerate() {
            clock += dt;
            let p = ticket(i as u64);
            let it = Intent { valid: day(&format!("2027-03-{d:02}")), ..intent(occ(i as u8), &p) };
            w.admit(&it, at(clock)).unwrap();
        }
        let recs = journal::records(&dir).unwrap();
        let txs: Vec<i64> = recs.iter().map(|(b, _)| b.tx_time).collect();
        prop_assert!(txs.windows(2).all(|p| p[0] <= p[1]), "transaction time stepped back: {:?}", txs);
        let mut prev: Option<journal::KnownAt> = None;
        for cut in (40..=180).step_by(2) {
            let k = journal::as_known_at(&dir, at(cut)).unwrap();
            let n = txs.iter().filter(|t| **t <= T0 + cut).count();
            prop_assert_eq!(&k.records[..], &recs[..n]);
            prop_assert!(k.records.iter().all(|(b, _)| b.tx_time <= T0 + cut));
            prop_assert_eq!(k.head, if n == 0 { StateRoot::genesis() } else { recs[n - 1].1 });
            if let Some(p) = &prev {
                prop_assert_eq!(&k.records[..p.records.len()], &p.records[..]);
            }
            prev = Some(k);
        }
        // Planted: one record re-chained with a transaction time before its predecessor's.
        if recs.len() >= 2 {
            drop(w);
            let i = 1 + steps.len() % (recs.len() - 1);
            let back = recs[i - 1].0.tx_time - 1;
            forge(&dir, &recs, |j, b| if j == i { b.tx_time = back });
            let e = journal::as_known_at(&dir, at(180)).unwrap_err();
            prop_assert!(matches!(&e, LedgerError::Refused(r) if r.code == RefCode::Ref531), "{}", e);
        }
    }

    /// INV-LEDGER-3 over generated retention histories: holds, expiries, collections and reopenings never change a
    /// byte of the journal (admissions only append); every acknowledged commitment still verifies; a committed
    /// payload is present exactly when it was not expired, whatever was collected; a held payload cannot be
    /// expired. Planted at the end: deleting the last commitment is caught by its receipt.
    #[test]
    fn inv_ledger_3_retention_never_touches_a_commitment(ops in proptest::collection::vec(ret_op(), 1..20)) {
        let dir = fresh("inv3");
        let mut w = writer(&dir, "w", 0);
        let digest = |i: u8| fwaste_ledger::PayloadDigest::of(&ticket(i.into())).0;
        let mut receipts: BTreeMap<u8, Receipt> = BTreeMap::new();
        let mut held: BTreeSet<u8> = BTreeSet::new();
        let mut expired: BTreeSet<u8> = BTreeSet::new();
        for (n, o) in ops.iter().enumerate() {
            let before = std::fs::read(dir.join(JOURNAL)).unwrap();
            let now = at(n as i64 + 1);
            match *o {
                RetOp::Admit(i) => match w.admit(&intent(occ(i), &ticket(i.into())), now) {
                    Ok(r) => {
                        receipts.insert(i, r);
                    }
                    Err(LedgerError::Refused(r)) => prop_assert!(
                        r.code == RefCode::Ref511 && expired.contains(&i) && !receipts.contains_key(&i),
                        "{r}"
                    ),
                    Err(e) => prop_assert!(false, "{e}"),
                },
                RetOp::Hold(i, placed) => {
                    w.hold(&digest(i), "litigation", placed, now).unwrap();
                    if placed {
                        held.insert(i);
                    } else {
                        held.remove(&i);
                    }
                }
                RetOp::Expire(i) => match w.expire(&digest(i), "privacy-officer", "consent withdrawn", now) {
                    Ok(()) => {
                        prop_assert!(!held.contains(&i), "a held payload was expired");
                        expired.insert(i);
                    }
                    Err(LedgerError::Held { .. }) => prop_assert!(held.contains(&i)),
                    Err(e) => prop_assert!(false, "{e}"),
                },
                RetOp::Gc => {
                    w.gc().unwrap();
                }
                RetOp::Reopen => {
                    drop(w);
                    w = writer(&dir, "w", n as i64 + 1);
                }
            }
            let after = std::fs::read(dir.join(JOURNAL)).unwrap();
            prop_assert!(after.starts_with(&before), "the journal was rewritten, not appended to");
            if !matches!(o, RetOp::Admit(_)) {
                prop_assert!(after == before, "{:?} changed the journal", o);
            }
            for (i, r) in &receipts {
                prop_assert!(journal::verify_receipt(&dir, r).is_ok(), "commitment {} lost", i);
                prop_assert_eq!(w.cas().contains(&r.key.payload.0), !expired.contains(i), "payload {}", i);
            }
            let rep = journal::replay(&dir, true).unwrap();
            prop_assert!(rep.check().is_ok(), "{:?}", rep);
        }
        if let Some(r) = receipts.values().max_by_key(|r| r.seq) {
            drop(w);
            let bytes = std::fs::read(dir.join(JOURNAL)).unwrap();
            let keep = bytes[..bytes.len() - 1].iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1);
            std::fs::write(dir.join(JOURNAL), &bytes[..keep]).unwrap();
            prop_assert!(journal::verify_receipt(&dir, r).is_err(), "a deleted commitment went unnoticed");
        }
    }
}

#[test]
fn airspace_consumed_without_a_ledger_entry_is_refused() {
    let t = Instant::now();
    let dir = fresh("airspace");
    let mut w = writer(&dir, "w", 0);
    let debit = |o: u8, cell: &'static str, kind: EffectKind, w: &mut Writer| {
        let p = ticket(u64::from(o));
        w.admit(
            &Intent {
                kind,
                cell,
                ..intent(occ(o), &p)
            },
            at(i64::from(o)),
        )
        .unwrap()
        .key
    };
    let a = debit(1, "cell-4", EffectKind::AirspaceDebit, &mut w);
    let b = debit(2, "cell-4", EffectKind::AirspaceDebit, &mut w);
    let other_cell = debit(3, "cell-5", EffectKind::AirspaceDebit, &mut w);
    let not_a_debit = debit(4, "cell-4", EffectKind::CustodyMove, &mut w);
    journal::check_airspace_debits(&dir, "cell-4", &[a, b]).unwrap();
    // A placement the survey saw with no entry, one debited to another cell, and one recorded as a custody move are
    // each airspace consumed with no ledger entry for this cell.
    let unrecorded = EffectKey {
        occurrence: occ(9),
        payload: fwaste_ledger::PayloadDigest::of(&ticket(9)),
    };
    let r111 = refused(
        journal::check_airspace_debits(
            &dir,
            "cell-4",
            &[a, unrecorded, other_cell, not_a_debit, b],
        )
        .unwrap_err(),
        RefCode::Ref111,
    );
    assert_eq!(
        r111.evidence,
        [unrecorded, other_cell, not_a_debit].map(|k| k.to_string())
    );
    assert_eq!(r111.next().argv, ["fwaste", "airspace", "status"]);
    // One debit covers one consumption: the same placement listed twice is refused the second time.
    let twice = refused(
        journal::check_airspace_debits(&dir, "cell-4", &[a, b, a]).unwrap_err(),
        RefCode::Ref111,
    );
    assert_eq!(twice.evidence.len(), 1);
    assert!(
        twice.evidence[0].starts_with(&a.to_string()) && twice.evidence[0].contains("listed again")
    );
    step(
        "airspace_consumed_without_a_ledger_entry_is_refused",
        t,
        r111.cause.as_bytes(),
        &[RefCode::Ref111],
    );
}

/// `body` framed as a journal line with the root it really hashes to: what a forger who re-chains would write.
fn rechained(body: &[u8]) -> Vec<u8> {
    let root = fwaste_ledger::Digest::of("state-root", 1, body);
    [
        b"{\"body\":".as_slice(),
        body,
        format!(",\"root\":\"{root}\"}}").as_bytes(),
    ]
    .concat()
}

/// Rewrites the journal at `dir` from `recs` after `change`, re-chaining every root so that each one verifies.
fn forge(
    dir: &Path,
    recs: &[(journal::CommitBody, StateRoot)],
    mut change: impl FnMut(usize, &mut journal::CommitBody),
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut prior = StateRoot::genesis();
    for (i, (body, _)) in recs.iter().enumerate() {
        let mut body = body.clone();
        change(i, &mut body);
        body.prior = prior;
        let (line, root) = journal::encode_line(&body);
        out.extend_from_slice(&line);
        prior = root;
    }
    std::fs::write(dir.join(JOURNAL), &out).unwrap();
    out
}

fn golden_lines() -> Vec<&'static [u8]> {
    GOLDEN
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .collect()
}

fn golden_body(line: &[u8]) -> &[u8] {
    let end = line.len() - (",\"root\":\"".len() + 71 + 2);
    &line[b"{\"body\":".len()..end]
}

/// Known defects in a record's body, each re-chained so that its root verifies: only the decoder's own checks
/// (canonical form, NFC, known and required fields) can refuse them.
fn body_defects(body: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "space after a colon",
            body.replacen("\"seq\":", "\"seq\": ", 1),
        ),
        (
            "duplicate key",
            body.replacen("\"fence\":1,", "\"fence\":1,\"fence\":1,", 1),
        ),
        (
            "float",
            body.replacen(",\"tx_time\":", ".0,\"tx_time\":", 1),
        ),
        (
            "exponent",
            body.replacen("\"fence\":1,", "\"fence\":1e0,", 1),
        ),
        (
            "escaped character",
            body.replacen("site-7", "site\\u002d7", 1),
        ),
        ("not NFC", body.replacen("site-7", "site-e\u{301}7", 1)),
        ("keys out of order", {
            let moved = body.replacen(",\"world\":\"sim\"}", "}", 1);
            moved.replacen("{\"cell\"", "{\"world\":\"sim\",\"cell\"", 1)
        }),
        (
            "unknown field",
            body.replacen("{\"cell\"", "{\"a\":0,\"cell\"", 1),
        ),
        ("missing field", body.replacen("\"fence\":1,", "", 1)),
        ("trailing space", format!("{body} ")),
    ]
}

/// Known defects in a line's framing, not re-chained: none may decode with its stated root.
fn line_defects(text: &str, other_root: &str) -> Vec<(&'static str, String)> {
    let root_at = text.rfind("sha256:").unwrap();
    vec![
        ("torn", text[..text.len() / 2].to_string()),
        ("crlf", format!("{text}\r")),
        (
            "uppercase root hex",
            format!(
                "{}{}",
                &text[..root_at + 7],
                text[root_at + 7..].to_uppercase()
            ),
        ),
        (
            "line keys reordered",
            text.replacen("{\"body\":", "{\"root\":\"x\",\"body\":", 1),
        ),
        ("bom", format!("\u{feff}{text}")),
        (
            "another record's root",
            format!("{}{other_root}\"}}", &text[..root_at]),
        ),
    ]
}

/// Seeds for the fuzz: the golden lines, their re-chained body defects and their line defects.
fn decoder_seed_corpus() -> Vec<Vec<u8>> {
    let lines = golden_lines();
    let mut out: Vec<Vec<u8>> = lines.iter().map(|l| l.to_vec()).collect();
    for (n, line) in lines.iter().enumerate() {
        let text = std::str::from_utf8(line).unwrap();
        let body = std::str::from_utf8(golden_body(line)).unwrap();
        let other = std::str::from_utf8(lines[(n + 1) % lines.len()]).unwrap();
        let other_root = &other[other.rfind("sha256:").unwrap()..other.len() - 2];
        out.extend(
            body_defects(body)
                .into_iter()
                .map(|(_, b)| rechained(b.as_bytes())),
        );
        out.extend(
            line_defects(text, other_root)
                .into_iter()
                .map(|(_, t)| t.into_bytes()),
        );
    }
    out
}

#[test]
fn the_decoder_refuses_every_seeded_defect() {
    let t = Instant::now();
    let lines = golden_lines();
    assert_eq!(lines.len(), 3);
    for (n, line) in lines.iter().enumerate() {
        let (_, s, r) = journal::decode_line(line).unwrap();
        assert_eq!(s, r);
        let body = std::str::from_utf8(golden_body(line)).unwrap();
        // The helper is sound: the golden body, re-chained, is the golden line itself.
        assert_eq!(rechained(body.as_bytes()), line.to_vec());
        for (name, defect) in body_defects(body) {
            assert_ne!(defect, body, "{name}: the defect was not applied");
            let e = journal::decode_line(&rechained(defect.as_bytes()));
            assert!(e.is_err(), "{name} (re-chained) decoded: {defect}");
        }
        let other = std::str::from_utf8(lines[(n + 1) % lines.len()]).unwrap();
        let other_root = &other[other.rfind("sha256:").unwrap()..other.len() - 2];
        let text = std::str::from_utf8(line).unwrap();
        for (name, defect) in line_defects(text, other_root) {
            assert!(
                journal::decode_line(defect.as_bytes()).map_or(true, |(_, s, r)| s != r),
                "{name}: {defect}"
            );
        }
    }
    let corpus = decoder_seed_corpus();
    assert_eq!(corpus.len(), 3 + 3 * (10 + 6));
    step(
        "the_decoder_refuses_every_seeded_defect",
        t,
        &corpus.concat(),
        &[],
    );
}

/// The fixtures `planted_*.jsonl` were written by `fixtures/golden_journal.py`, re-chained so that every root
/// verifies. The Rust reader refuses each for the planted reason, as node does in the e2e script.
#[test]
fn the_independently_planted_journals_are_refused_for_the_planted_reason() {
    let t = Instant::now();
    let cases: [(&[u8], &str); 2] = [
        (
            include_bytes!("fixtures/planted_tx_backwards.jsonl"),
            "line 3: transaction time",
        ),
        (
            include_bytes!("fixtures/planted_empty_valid.jsonl"),
            "line 2: valid time",
        ),
    ];
    for (bytes, want) in cases {
        let dir = fresh("planted-fixture");
        std::fs::write(dir.join(JOURNAL), bytes).unwrap();
        for e in [
            journal::as_known_at(&dir, at(100)).unwrap_err(),
            Writer::open(&dir, "w", at(101), 3600).unwrap_err(),
        ] {
            let r = refused(e, RefCode::Ref531);
            assert!(
                r.evidence.iter().any(|e| e.starts_with(want)),
                "{want}: {r:?}"
            );
        }
        step(
            "the_independently_planted_journals_are_refused_for_the_planted_reason",
            t,
            bytes,
            &[RefCode::Ref531],
        );
    }
}

#[test]
fn the_transaction_clock_never_steps_back_across_a_reopen_or_a_handoff() {
    let t = Instant::now();
    let dir = fresh("clock");
    let (mut w, _) = Writer::open(&dir, "a", at(50), 5).unwrap();
    w.admit(&intent(occ(1), &ticket(1)), at(50)).unwrap();
    drop(w);
    // The same holder reopens with its clock 10 s behind the journal.
    let (mut w, _) = Writer::open(&dir, "a", at(40), 5).unwrap();
    w.admit(&intent(occ(2), &ticket(2)), at(40)).unwrap();
    drop(w);
    // Another holder takes over once that lease lapses (40 + 5), its clock still behind the journal.
    let (mut w, _) = Writer::open(&dir, "b", at(46), 5).unwrap();
    w.admit(&intent(occ(3), &ticket(3)), at(46)).unwrap();
    let txs: Vec<i64> = journal::records(&dir)
        .unwrap()
        .iter()
        .map(|(b, _)| b.tx_time - T0)
        .collect();
    assert_eq!(txs, [50, 50, 50]);
    step(
        "the_transaction_clock_never_steps_back_across_a_reopen_or_a_handoff",
        t,
        &std::fs::read(dir.join(JOURNAL)).unwrap(),
        &[],
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2048, ..ProptestConfig::default() })]

    /// The line decoder never panics, verifies only whole records, and accepts a body only in its canonical form:
    /// any line it decodes with a matching root re-encodes to exactly the same bytes.
    #[test]
    fn the_line_decoder_never_panics_and_accepts_only_canonical_whole_records(
        junk in proptest::collection::vec(any::<u8>(), 0..400),
        seed in any::<prop::sample::Index>(),
        at_byte in any::<prop::sample::Index>(),
        v in any::<u8>(),
    ) {
        // Arbitrary bytes, bare and inside a line's framing so that they reach the body parser.
        let _ = journal::decode_line(&junk);
        let hex: String = junk.iter().chain(std::iter::repeat(&0u8)).take(32).map(|b| format!("{b:02x}")).collect();
        let framed = [b"{\"body\":".as_slice(), &junk, format!(",\"root\":\"sha256:{hex}\"}}").as_bytes()].concat();
        let _ = journal::decode_line(&framed);
        // A seed from the corpus with one byte replaced never verifies.
        let corpus = decoder_seed_corpus();
        let mut mutated = corpus[seed.index(corpus.len())].clone();
        let i = at_byte.index(mutated.len());
        if mutated[i] != v {
            mutated[i] = v;
            prop_assert!(journal::decode_line(&mutated).map_or(true, |(_, s, r)| s != r), "byte {} -> {}", i, v);
        }
        // A golden body with one byte replaced and re-chained is refused, or is canonical.
        let lines = golden_lines();
        let mut body = golden_body(lines[seed.index(lines.len())]).to_vec();
        let j = at_byte.index(body.len());
        body[j] = v;
        let line = rechained(&body);
        if let Ok((b, s, r)) = journal::decode_line(&line) {
            prop_assert_eq!(s, r);
            let (again, _) = journal::encode_line(&b);
            prop_assert_eq!(&again[..again.len() - 1], &line[..], "a non-canonical body was accepted");
        }
        // No proper prefix of a valid line verifies.
        let (whole, root) = journal::encode_line(&sample_body());
        let whole = &whole[..whole.len() - 1];
        let (_, stated, recomputed) = journal::decode_line(whole).unwrap();
        prop_assert_eq!((stated, recomputed), (root, root));
        let cut = at_byte.index(whole.len());
        prop_assert!(journal::decode_line(&whole[..cut]).map_or(true, |(_, s, r)| s != r));
    }
}

const WORKER_ENV: &str = "FWASTE_LEDGER_TEST_WORKER_DIR";
const WORKER_TEST: &str = "a_worker_commit_followed_by_a_parent_crash_yields_one_effect";

/// GATE-LEDGER-01, "worker commit followed by parent crash", with real processes. This test binary, re-run as a
/// child, is the worker: it opens the ledger, commits one effect and dies with its writer and lease still held,
/// before its acknowledgement reaches the parent. The parent restarts knowing only its intent. Its status query
/// finds the commit; a second worker is fenced out (REF-510) while the dead worker's lease is live and takes over
/// once it lapses; the retry returns the dead worker's own receipt, and the journal holds one effect. Supervising
/// the worker process itself is `fwaste-runtime`'s (BD-017); this is the ledger's half of the condition.
#[test]
fn a_worker_commit_followed_by_a_parent_crash_yields_one_effect() {
    if let Ok(root) = std::env::var(WORKER_ENV) {
        let root = PathBuf::from(root);
        let (mut w, _) = Writer::open(&root.join("ledger"), "worker-1", at(1), 60).unwrap();
        let r = w.admit(&intent(occ(1), &ticket(1)), at(1)).unwrap();
        // The acknowledgement the parent never reads, kept only so the test can compare it afterwards.
        std::fs::write(root.join("unread-ack.txt"), format!("{r:?}")).unwrap();
        // Die holding the writer and its lease: no drop, no unlock, no reply.
        std::process::exit(0);
    }
    let t = Instant::now();
    let root = fresh("worker-parent");
    let ledger = root.join("ledger");
    let worker = std::process::Command::new(std::env::current_exe().unwrap())
        .args([WORKER_TEST, "--exact", "--test-threads", "1"])
        .env(WORKER_ENV, root.as_os_str())
        .output()
        .unwrap();
    assert!(
        worker.status.success() && root.join("unread-ack.txt").exists(),
        "the worker did not commit: {}",
        String::from_utf8_lossy(&worker.stderr)
    );
    // The parent crashed before reading the acknowledgement; restarted, it knows only its intent.
    let p = ticket(1);
    let key = EffectKey {
        occurrence: occ(1),
        payload: fwaste_ledger::PayloadDigest::of(&p),
    };
    let found = journal::status(&ledger, &key, &current("ops"), at(2))
        .unwrap()
        .expect("the worker's commit is durable and visible during recovery");
    let r510 = refused(
        Writer::open(&ledger, "worker-2", at(30), 60).unwrap_err(),
        RefCode::Ref510,
    );
    let (mut w2, _) = Writer::open(&ledger, "worker-2", at(62), 60).unwrap();
    let retry = w2.admit(&intent(occ(1), &p), at(63)).unwrap();
    assert_eq!(retry, found);
    let ack = std::fs::read_to_string(root.join("unread-ack.txt")).unwrap();
    assert_eq!(
        ack,
        format!("{retry:?}"),
        "the retry returns the dead worker's receipt"
    );
    assert_eq!(keys(&ledger), [key]);
    let rep = journal::replay(&ledger, true).unwrap();
    rep.check().unwrap();
    assert_eq!((rep.entries, rep.payloads_verified), (1, 1));
    step(WORKER_TEST, t, ack.as_bytes(), &[r510.code]);
}
