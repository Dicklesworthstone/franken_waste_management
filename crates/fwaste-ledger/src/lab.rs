//! The seeded Analog journal (GATE-LEDGER-01: "a 10⁶-entry seeded Analog journal replays bitwise"). `lab` only.
//!
//! Every payload and occurrence id is a pure function of `(seed, i)`, so two generations of one seed write
//! byte-identical journals, and a replay can regenerate each payload's address without its bytes. Generation
//! writes in bulk: one sync at the end, and payloads are named by address but not stored (10⁶ CAS files would
//! measure the filesystem, not the ledger). The CAS path is exercised by the crash and identity tests instead.

use crate::digest::Digest;
use crate::error::LedgerError;
use crate::identity::{EffectKind, OccurrenceId, StateRoot};
use crate::journal::{Intent, Writer};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::World;
use serde::Serialize;
use std::path::Path;

/// SplitMix64 (Steele, Lea and Flood 2014): small, fast and fully determined by its seed.
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> SplitMix64 {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[derive(Serialize)]
struct AnalogTicket {
    ticket: u64,
    site: String,
    day: u64,
    /// Net mass in micrograms, a canonical decimal string (up to 40 t).
    net_ug: String,
}

/// The `i`-th Analog ticket payload of `seed`, as canonical JSON.
pub fn analog_payload(seed: u64, i: u64) -> Vec<u8> {
    let mut r = SplitMix64::new(seed ^ i.wrapping_mul(0xD1B5_4A32_D192_ED03));
    let t = AnalogTicket {
        ticket: i,
        site: format!("site-{:02}", r.next_u64() % 40),
        day: r.next_u64() % 3650,
        net_ug: (r.next_u64() % 40_000_000_000_000).to_string(),
    };
    to_canonical_bytes(&t).expect("an Analog ticket has a canonical form")
}

/// The valid time of the `i`-th Analog ticket: one day in 2027, fixed by the seed.
pub fn analog_valid(seed: u64, i: u64) -> TimeInterval {
    let mut r = SplitMix64::new(seed ^ i.rotate_left(17));
    let (m, d) = (1 + (r.next_u64() % 12) as u8, 1 + (r.next_u64() % 27) as u8);
    let day = |d| Date::new(2027, m, d).expect("days 1 to 28 exist in every month");
    TimeInterval::new(day(d), day(d + 1)).expect("one day")
}

/// The `i`-th occurrence id of `seed`.
pub fn analog_occurrence(seed: u64, i: u64) -> OccurrenceId {
    let d = Digest::of_parts(
        "analog-occurrence",
        1,
        &[&seed.to_be_bytes(), &i.to_be_bytes()],
    );
    let mut b = [0u8; 16];
    b.copy_from_slice(&d.bytes()[..16]);
    OccurrenceId::from_bytes(b)
}

/// Write `n` Analog custody moves for `seed` into a fresh ledger at `ledger`; returns the head.
pub fn write_analog(
    ledger: &Path,
    seed: u64,
    n: u64,
    now: TxTime,
) -> Result<StateRoot, LedgerError> {
    let (mut w, _) = Writer::open(ledger, "analog-generator", now, 86_400)?;
    w.set_durable(false);
    w.set_store_payloads(false);
    for i in 0..n {
        let payload = analog_payload(seed, i);
        w.admit(
            &Intent {
                occurrence: analog_occurrence(seed, i),
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "analog-cell-0",
                payload: &payload,
                parents: &[],
                valid: analog_valid(seed, i),
                expected: None,
            },
            now,
        )?;
    }
    w.sync()?;
    Ok(w.head())
}
