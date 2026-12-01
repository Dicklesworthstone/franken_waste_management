//! GATE-LEDGER-01, first condition: "a 10⁶-entry seeded Analog journal replays bitwise" (feature `lab`).
//!
//! The journal is written in bulk (one sync at the end, payloads named by address but not stored; see
//! `fwaste_ledger::lab`). The replay re-derives every one of the 10⁶ roots from the bytes on disk and checks each
//! record's payload address against the payload regenerated from the seed. Determinism of generation itself is
//! shown on 10⁴ entries written twice, byte for byte.

use fwaste_core::time::TxTime;
use fwaste_ledger::Digest;
use fwaste_ledger::identity::PAYLOAD_KIND;
use fwaste_ledger::journal::{self, JOURNAL};
use fwaste_ledger::lab::{analog_occurrence, analog_payload, write_analog};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const SEED: u64 = 0x5EED_F00D_2027;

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
        .join("gate-ledger-01-lab")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn step(test: &str, started: Instant, artifact: &[u8]) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-LEDGER-01",
            "bead": "BD-015",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": test,
            "command": format!("cargo test -p fwaste-ledger --features lab --test gate_ledger_01_lab {test}"),
            "exit_code": 0,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
            "duration_ms": started.elapsed().as_millis() as u64,
            "refusal_codes": [],
            "next_actions": [],
        })
    );
}

#[test]
fn generation_is_deterministic_byte_for_byte() {
    let t = Instant::now();
    let now = TxTime::from_unix_seconds(1_800_000_000);
    let (a, b) = (fresh("det-a"), fresh("det-b"));
    let ha = write_analog(&a, SEED, 10_000, now).unwrap();
    let hb = write_analog(&b, SEED, 10_000, now).unwrap();
    assert_eq!(ha, hb);
    let (ja, jb) = (
        std::fs::read(a.join(JOURNAL)).unwrap(),
        std::fs::read(b.join(JOURNAL)).unwrap(),
    );
    assert_eq!(ja, jb);
    let other = fresh("det-other");
    assert_ne!(
        write_analog(&other, SEED + 1, 10_000, now).unwrap(),
        ha,
        "the seed matters"
    );
    step("generation_is_deterministic_byte_for_byte", t, &ja);
}

#[test]
fn a_million_entry_analog_journal_replays_bitwise() {
    let t = Instant::now();
    const N: u64 = 1_000_000;
    let dir = fresh("million");
    let now = TxTime::from_unix_seconds(1_800_000_000);
    let head = write_analog(&dir, SEED, N, now).unwrap();
    let written = t.elapsed();
    let rep = journal::replay(&dir, false).unwrap();
    rep.check().unwrap();
    assert_eq!((rep.entries, rep.head, rep.torn_tail_bytes), (N, head, 0));
    // Each record names the address of the payload the seed generates for its position and occurrence.
    let mut checked = 0u64;
    let s = journal::scan(&dir.join(JOURNAL), |b, _| {
        let want = Digest::of(PAYLOAD_KIND, 1, &analog_payload(SEED, b.seq));
        if b.payload.digest != want || b.occurrence != analog_occurrence(SEED, b.seq) {
            return Err(format!("seq {} does not match the seed", b.seq));
        }
        checked += 1;
        Ok(())
    })
    .unwrap();
    assert!(
        s.mismatches.is_empty(),
        "{:?}",
        &s.mismatches[..s.mismatches.len().min(5)]
    );
    assert_eq!(checked, N);
    let summary = json!({
        "entries": N,
        "head": head.0.to_string(),
        "journal_bytes": std::fs::metadata(dir.join(JOURNAL)).unwrap().len(),
        "write_ms": written.as_millis() as u64,
        "replay_and_check_ms": (t.elapsed() - written).as_millis() as u64,
    });
    println!("{summary}");
    step(
        "a_million_entry_analog_journal_replays_bitwise",
        t,
        summary.to_string().as_bytes(),
    );
    // The journal is ~500 MB: `dir` is removed when it drops, on failure as well as success.
}
