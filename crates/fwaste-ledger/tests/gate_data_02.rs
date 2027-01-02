//! BD-018 / GATE-DATA-02 test suite: Bitemporal `as-known-at` reads across stores (`INV-P13`, `INV-TWIN-8`).
//!
//! Covers every test class required by BD-018:
//! 1. Unit refusal tests for `FWASTE-REF-207` (shared calibration/validation window or observation path) and
//!    `FWASTE-REF-208` (backdated knowledge path in calibration or append), each checked against `FMT-ENV-1`
//!    schema + `GATE-CLAIM-01` claimcheck with its registered exit code (3) and next action.
//! 2. Boundary context refusal test for `FWASTE-REF-206` (forecast registered after resolution data existed
//!    propagates unchanged with its exact next action).
//! 3. `proptest!` shrinking property test for `INV-P13`: across generated multi-vintage timelines + ledger
//!    commits + forecast registrations/resolutions, planting arbitrary later revisions (`known_from > cut`)
//!    changes NO snapshot digest, forecast view, or calibration result computed as known at `cut`, while a
//!    planted look-ahead leak into calibration IS ALWAYS CAUGHT (`FWASTE-REF-208`).
//! 4. Persistence, determinism, fault injection (torn-tail crash recovery, byte-tamper `FWASTE-REF-530`), and
//!    `INV-TWIN-8` (non-admitted revisions never read as zero or replace admitted values).
//! 5. Emits structured ADR-VER-04 JSON logs for `GATE-DATA-02` / `BD-018`.

#[path = "gate_data_02/writers.rs"]
mod writers;

use fwaste_core::refusal::RefCode;
use fwaste_core::time::{Date, TxTime};
use fwaste_ledger::bitemporal::{
    BitemporalCut, CalibrationResult, CalibrationSpec, ObservationRevision, RevisionStore,
    SeriesKey, Window, calibrate_as_known_at, calibrate_observations, read_across_stores,
    refusal_envelope, register_prospective_at_cut,
};
use fwaste_ledger::forecast_registry::{
    Distribution, ForecastRecord, Outcome, Purpose, QuantilePoint, ResolutionRecord, ScoringRule,
    Vintage, VintageRule, resolve,
};
use fwaste_ledger::journal::Writer;
use fwaste_ledger::{OccurrenceId, StateRoot};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-bd018")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn log_step(
    step: &str,
    command: &str,
    exit_code: u8,
    envelope_bytes: &[u8],
    elapsed_ms: u64,
    refusal_codes: &[&str],
    next_actions: Vec<serde_json::Value>,
) {
    if std::env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        use std::fmt::Write as _;
        let mut bytes = String::new();
        for byte in envelope_bytes {
            write!(bytes, "{byte:02x}").unwrap();
        }
        println!("\nBD018-OUTPUT {step} {bytes}");
    }
    println!(
        "\n{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-DATA-02",
            "bead": "BD-018",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": command,
            "exit_code": exit_code,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(envelope_bytes)),
            "duration_ms": elapsed_ms,
            "refusal_codes": refusal_codes,
            "next_actions": next_actions,
        })
    );
}

fn digest_hex(tag: u8) -> String {
    format!("sha256:{tag:02x}{}", "0".repeat(62))
}

fn sample_series() -> SeriesKey {
    SeriesKey::new("epa.ghgrp", "site:tx-001", "tonnage.msw.monthly").unwrap()
}

fn sample_rev(
    month: u8,
    known_ts: i64,
    vintage: u32,
    tons: i128,
    admitted: bool,
) -> ObservationRevision {
    let valid_from = Date::new(2027, month, 1).unwrap();
    let valid_end = valid_from.first_of_month_plus(1).unwrap();
    ObservationRevision {
        series: sample_series(),
        valid_from,
        valid_end,
        published_at: TxTime::from_unix_seconds(known_ts - 60),
        known_from: TxTime::from_unix_seconds(known_ts),
        vintage,
        value: Decimal::new(tons, 0).unwrap(),
        unit: "t".into(),
        basis: "as_received".into(),
        snapshot_digest: digest_hex((month.wrapping_mul(17)) ^ (vintage as u8)),
        admitted,
    }
}

fn sample_forecast(start_month: u8, center: i128) -> ForecastRecord {
    let start = Date::new(2027, start_month, 1).unwrap();
    let end = start.first_of_month_plus(1).unwrap();
    let q = |l: &str, v: i128| QuantilePoint {
        level: Decimal::parse(l).unwrap(),
        value: Decimal::new(v, 0).unwrap(),
    };
    ForecastRecord {
        estimand: "tonnage.msw.monthly".into(),
        subject: "site:tx-001".into(),
        horizon_start: start,
        horizon_end: end,
        cut: StateRoot::genesis().0.to_string(),
        dist: Distribution::Quantiles {
            points: vec![
                q("0.1", center - 50),
                q("0.5", center),
                q("0.9", center + 50),
            ],
        },
        rule: ScoringRule::Crps,
        resolution_source: "scale-tickets".into(),
        publication_by: end.first_of_month_plus(1).unwrap(),
        target_vintage: VintageRule::FirstRelease,
        model: "m0-bitemporal-model".into(),
        baseline: "seasonal-naive".into(),
        purpose: Purpose::Prospective,
    }
}

#[test]
fn bd_018_refusals_207_208_and_boundary_206_match_registry_and_schema() {
    let d = fresh("refusals");
    let ledger_dir = d.0.join("ledger");
    let rev_dir = d.0.join("revs");
    let t0 = TxTime::parse("2027-01-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let as_of = "2027-06-01T00:00:00Z";
    let t_cut = TxTime::parse(as_of).unwrap().unix_seconds();

    let (mut w, _) = Writer::open(
        &ledger_dir,
        "bd018-ref",
        TxTime::from_unix_seconds(t0),
        3600,
    )
    .unwrap();
    let (mut store, _) = RevisionStore::open(&rev_dir).unwrap();
    store
        .append(sample_rev(1, t_cut - 10_000, 1, 1000, true))
        .unwrap();
    store
        .append(sample_rev(2, t_cut - 9_000, 1, 1200, true))
        .unwrap();

    // 1. FWASTE-REF-207 (exit 3): overlapping calibration & validation windows -> "split windows".
    let started = Instant::now();
    let cal_win = Window::new(
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 3, 1).unwrap(),
    )
    .unwrap();
    let val_overlap = Window::new(
        Date::new(2027, 2, 1).unwrap(),
        Date::new(2027, 4, 1).unwrap(),
    )
    .unwrap();
    let err207 = calibrate_as_known_at(
        &ledger_dir,
        &store,
        BitemporalCut::new(TxTime::from_unix_seconds(t_cut)),
        &sample_series(),
        cal_win,
        val_overlap,
    )
    .unwrap_err();
    assert_eq!(err207.code(), Some(RefCode::Ref207));
    let ref207 = err207.refusal().unwrap();
    let env207 = refusal_envelope(ref207, "replay", as_of);
    assert_eq!(env207.exit.code(), 3);
    assert_eq!(env207.refusals[0].code, "FWASTE-REF-207");
    assert!(env207.refusals[0].next.why.contains("split windows"));
    let env207_bytes = to_canonical_bytes(&env207).unwrap();
    let env207_val: serde_json::Value = serde_json::from_slice(&env207_bytes).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &env207_val),
        Vec::<String>::new()
    );
    assert_eq!(
        claimcheck::check_envelope(&env207_bytes).unwrap(),
        Vec::new()
    );
    log_step(
        "ref-207-overlap-window",
        "bitemporal::calibrate_as_known_at (overlapping windows)",
        env207.exit.code(),
        &env207_bytes,
        started.elapsed().as_millis() as u64,
        &["FWASTE-REF-207"],
        vec![json!(env207.refusals[0].next)],
    );

    // 1b. FWASTE-REF-207 also fires if disjoint windows are handed a shared observation cell.
    let dis_cal = Window::new(
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 2, 1).unwrap(),
    )
    .unwrap();
    let dis_val = Window::new(
        Date::new(2027, 2, 1).unwrap(),
        Date::new(2027, 3, 1).unwrap(),
    )
    .unwrap();
    let shared_obs = sample_rev(1, t_cut - 10_000, 1, 1000, true);
    let series = sample_series();
    let dis_spec = CalibrationSpec {
        cut: BitemporalCut::new(TxTime::from_unix_seconds(t_cut)),
        ledger_head: StateRoot::genesis(),
        snapshot_digest: fwaste_ledger::Digest::of("test", 1, b"s"),
        series: &series,
        cal_window: dis_cal,
        val_window: dis_val,
    };
    let err207_shared = calibrate_observations(
        &dis_spec,
        std::slice::from_ref(&shared_obs),
        std::slice::from_ref(&shared_obs),
    )
    .unwrap_err();
    assert_eq!(err207_shared.code(), Some(RefCode::Ref207));

    // 1c. FWASTE-REF-207 also fires if a validation observation sits inside cal_window on a month
    //     absent from cal_obs (no direct cal_obs/val_obs collision, only cal_window leakage!).
    let started_1c = Instant::now();
    let cal_wide = Window::new(
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 3, 1).unwrap(),
    )
    .unwrap();
    let val_after = Window::new(
        Date::new(2027, 3, 1).unwrap(),
        Date::new(2027, 4, 1).unwrap(),
    )
    .unwrap();
    let wide_spec = CalibrationSpec {
        cut: BitemporalCut::new(TxTime::from_unix_seconds(t_cut)),
        ledger_head: StateRoot::genesis(),
        snapshot_digest: fwaste_ledger::Digest::of("test", 1, b"w"),
        series: &series,
        cal_window: cal_wide,
        val_window: val_after,
    };
    let cal_m1 = sample_rev(1, t_cut - 10_000, 1, 1000, true);
    let sneaky_val_m2 = sample_rev(2, t_cut - 9_000, 1, 1200, true); // inside cal_wide, absent from cal_obs!
    let err207_val_in_cal =
        calibrate_observations(&wide_spec, std::slice::from_ref(&cal_m1), &[sneaky_val_m2])
            .unwrap_err();
    assert_eq!(err207_val_in_cal.code(), Some(RefCode::Ref207));
    let env207_leak = refusal_envelope(err207_val_in_cal.refusal().unwrap(), "replay", as_of);
    let env207_leak_bytes = to_canonical_bytes(&env207_leak).unwrap();
    assert_eq!(
        claimcheck::check_envelope(&env207_leak_bytes).unwrap(),
        Vec::new()
    );
    log_step(
        "ref-207-val-obs-inside-cal-window",
        "bitemporal::calibrate_observations (validation observation inside calibration window)",
        env207_leak.exit.code(),
        &env207_leak_bytes,
        started_1c.elapsed().as_millis() as u64,
        &["FWASTE-REF-207"],
        vec![json!(env207_leak.refusals[0].next)],
    );

    // 1d. Partially overlapping calibration intervals on the same series must be rejected (no double-counting).
    let mut half_a = sample_rev(1, t_cut - 10_000, 1, 500, true);
    half_a.valid_from = Date::new(2027, 1, 1).unwrap();
    half_a.valid_end = Date::new(2027, 1, 20).unwrap();
    let mut half_b = sample_rev(1, t_cut - 9_500, 1, 500, true);
    half_b.valid_from = Date::new(2027, 1, 10).unwrap();
    half_b.valid_end = Date::new(2027, 2, 1).unwrap();
    let err_overlap_cal = calibrate_observations(&wide_spec, &[half_a, half_b], &[]).unwrap_err();
    assert_eq!(err_overlap_cal.code(), None); // Usage error

    // 1e. Out-of-window validation observation must be rejected cleanly too.
    let mut out_val = sample_rev(5, t_cut - 8_000, 1, 1300, true);
    out_val.valid_from = Date::new(2027, 5, 1).unwrap();
    out_val.valid_end = Date::new(2027, 6, 1).unwrap();
    assert!(calibrate_observations(&wide_spec, &[cal_m1], &[out_val]).is_err());

    // 2. FWASTE-REF-208 (exit 3): planted backdated knowledge path (`known_from > cut`) in calibration.
    let started = Instant::now();
    let future_obs = sample_rev(1, t_cut + 3_600, 2, 9999, true);
    let err208 = calibrate_observations(&dis_spec, &[future_obs], &[]).unwrap_err();
    assert_eq!(err208.code(), Some(RefCode::Ref208));
    let ref208 = err208.refusal().unwrap();
    let env208 = refusal_envelope(ref208, "replay", as_of);
    assert_eq!(env208.exit.code(), 3);
    assert_eq!(env208.refusals[0].code, "FWASTE-REF-208");
    assert!(
        env208.refusals[0]
            .next
            .why
            .contains("replay as known at the cut")
    );
    let env208_bytes = to_canonical_bytes(&env208).unwrap();
    let env208_val: serde_json::Value = serde_json::from_slice(&env208_bytes).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &env208_val),
        Vec::<String>::new()
    );
    assert_eq!(
        claimcheck::check_envelope(&env208_bytes).unwrap(),
        Vec::new()
    );
    log_step(
        "ref-208-backdated-calibration",
        "bitemporal::calibrate_observations (planted known_from > cut)",
        env208.exit.code(),
        &env208_bytes,
        started.elapsed().as_millis() as u64,
        &["FWASTE-REF-208"],
        vec![json!(env208.refusals[0].next)],
    );

    // 2b. Appending a revision whose known_from moves backward for an existing cell is also REF-208!
    let backdated_append = sample_rev(1, t_cut - 20_000, 2, 999, true);
    let err208_append = store.append(backdated_append).unwrap_err();
    assert_eq!(err208_append.code(), Some(RefCode::Ref208));

    // 3. Boundary context refusal FWASTE-REF-206: prospective forecast registered AFTER horizon start
    //    must propagate FWASTE-REF-206 unchanged with its next action!
    let started = Instant::now();
    let late_rec = sample_forecast(2, 1000); // horizon_start = 2027-02-01
    let late_cut = BitemporalCut::parse("2027-02-15T00:00:00Z").unwrap();
    let err206 = register_prospective_at_cut(
        &mut w,
        OccurrenceId::from_bytes([9; 16]),
        World::Sim,
        &late_rec,
        late_cut,
    )
    .unwrap_err();
    assert_eq!(err206.code(), Some(RefCode::Ref206));
    let ref206 = err206.refusal().unwrap();
    let env206 = refusal_envelope(ref206, "forecast.register", "2027-02-15T00:00:00Z");
    assert_eq!(env206.exit.code(), 3);
    assert_eq!(env206.refusals[0].code, "FWASTE-REF-206");
    assert!(
        env206.refusals[0]
            .next
            .why
            .contains("re-register with a future horizon")
    );
    let env206_bytes = to_canonical_bytes(&env206).unwrap();
    log_step(
        "ref-206-boundary-propagation",
        "bitemporal::register_prospective_at_cut (after horizon_start)",
        env206.exit.code(),
        &env206_bytes,
        started.elapsed().as_millis() as u64,
        &["FWASTE-REF-206"],
        vec![json!(env206.refusals[0].next)],
    );
}

#[test]
fn bd_018_persistence_torn_tail_recovery_tamper_detection_and_inv_twin_8() {
    let d = fresh("faults");
    let rev_dir = d.0.join("revs");
    let t1 = TxTime::parse("2027-02-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let t2 = TxTime::parse("2027-03-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let t3 = TxTime::parse("2027-04-05T00:00:00Z")
        .unwrap()
        .unix_seconds();

    let (mut store, torn0) = RevisionStore::open(&rev_dir).unwrap();
    assert_eq!(torn0, 0);
    store.append(sample_rev(1, t1, 1, 1000, true)).unwrap();
    // INV-TWIN-8: a non-admitted fetch (admitted = false) with value 0 must NEVER overwrite or read as 0!
    store.append(sample_rev(1, t2, 2, 0, false)).unwrap();
    store.append(sample_rev(2, t2, 1, 0, false)).unwrap();
    assert_eq!(
        store.as_known_at(TxTime::from_unix_seconds(t3)).len(),
        1,
        "month 2 non-admitted revision must never appear as zero or present"
    );
    assert_eq!(
        store
            .as_known_at(TxTime::from_unix_seconds(t3))
            .values()
            .next()
            .unwrap()
            .value,
        Decimal::new(1000, 0).unwrap(),
        "non-admitted revision must never clobber admitted vintage 1"
    );

    // Fault injection: append a torn partial JSON tail without '\n' (simulating crash mid-append).
    let mut f = OpenOptions::new().append(true).open(store.path()).unwrap();
    f.write_all(br#"{"digest":"sha256:abc","rev":{"partial":"#)
        .unwrap();
    f.sync_all().unwrap();
    drop(f);

    let (reopened, torn_bytes) = RevisionStore::open(&rev_dir).unwrap();
    assert!(torn_bytes > 0, "torn tail must be detected and recovered");
    assert_eq!(reopened.total_revisions(), 3);
    assert_eq!(
        reopened.as_known_at(TxTime::from_unix_seconds(t3)),
        store.as_known_at(TxTime::from_unix_seconds(t3))
    );

    // Constructor & round-trip checks: invalid dates / published > known / bad digest rejected.
    let mut bad_rev = sample_rev(3, t3, 1, 500, true);
    bad_rev.valid_end = bad_rev.valid_from;
    assert!(bad_rev.validate().is_err());
    let mut bad_pub = sample_rev(3, t3, 1, 500, true);
    bad_pub.published_at = TxTime::from_unix_seconds(t3 + 10);
    assert!(bad_pub.validate().is_err());
    let mut bad_dig = sample_rev(3, t3, 1, 500, true);
    bad_dig.snapshot_digest = "sha256:SHORT".into();
    assert!(bad_dig.validate().is_err());

    // Embedded blank line inside the committed log must fail closed with FWASTE-REF-530 (never silently skipped).
    let blank_dir = d.0.join("revs-blank");
    let (mut bstore, _) = RevisionStore::open(&blank_dir).unwrap();
    bstore.append(sample_rev(1, t1, 1, 1000, true)).unwrap();
    let mut bf = OpenOptions::new().append(true).open(bstore.path()).unwrap();
    bf.write_all(b"\n").unwrap();
    bf.sync_all().unwrap();
    drop(bf);
    let err_blank = RevisionStore::open(&blank_dir).unwrap_err();
    assert_eq!(err_blank.code(), Some(RefCode::Ref530));

    // Tamper committed line on disk -> FWASTE-REF-530 (exit 8)!
    let bytes = fs::read(reopened.path()).unwrap();
    let tampered = String::from_utf8(bytes)
        .unwrap()
        .replacen("\"1000\"", "\"9999\"", 1);
    fs::write(reopened.path(), tampered.as_bytes()).unwrap();
    let err_tamper = RevisionStore::open(&rev_dir).unwrap_err();
    assert_eq!(err_tamper.code(), Some(RefCode::Ref530));

    let env_tamper = refusal_envelope(
        err_tamper.refusal().unwrap(),
        "replay",
        "2027-04-05T00:00:00Z",
    );
    let raw = to_canonical_bytes(&env_tamper).unwrap();
    log_step(
        "fault-torn-tail-and-tamper-ref-530",
        "bitemporal::RevisionStore::open (torn tail recovery + tampered commit REF-530)",
        env_tamper.exit.code(),
        &raw,
        0,
        &["FWASTE-REF-530"],
        vec![json!(env_tamper.refusals[0].next)],
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// INV-P13 / GATE-DATA-02 property test with shrinking:
    /// For any generated initial observations across months 1..=3, any planted later revisions (`known_from > cut`)
    /// with arbitrary rewritten tonnages, and any planted later ledger commits + forecast resolutions (`tx_time > cut`),
    /// EVERY cross-store snapshot and calibration computed as known at `cut` is BITWISE IDENTICAL before and after,
    /// AND injecting a post-cut revision into calibration is ALWAYS caught with `FWASTE-REF-208`.
    #[test]
    fn inv_p13_planted_later_revisions_never_change_earlier_cut(
        v1_m1 in 100i128..10_000,
        v1_m2 in 100i128..10_000,
        v1_m3 in 100i128..10_000,
        v2_m1 in 100i128..25_000,
        v2_m2 in 100i128..25_000,
        v2_m3 in 100i128..25_000,
        v1_val_m4 in 100i128..10_000,
        delta_after_cut_secs in 60i64..86_400 * 30,
    ) {
        let d = fresh("prop-inv-p13");
        let ledger_dir = d.0.join("ledger");
        let rev_dir = d.0.join("revs");

        let t0 = TxTime::parse("2027-01-05T00:00:00Z").unwrap().unix_seconds();
        let cut_ts = TxTime::parse("2027-05-01T00:00:00Z").unwrap().unix_seconds();
        let cut = BitemporalCut::new(TxTime::from_unix_seconds(cut_ts));

        let (mut w, _) = Writer::open(&ledger_dir, "prop", TxTime::from_unix_seconds(t0), 3600).unwrap();
        let reg1 = register_prospective_at_cut(
            &mut w,
            OccurrenceId::from_bytes([1; 16]),
            World::Sim,
            &sample_forecast(6, v1_m1),
            BitemporalCut::new(TxTime::from_unix_seconds(t0 + 120)),
        ).unwrap();

        let (mut store, _) = RevisionStore::open(&rev_dir).unwrap();
        store.append(sample_rev(1, cut_ts - 30_000, 1, v1_m1, true)).unwrap();
        store.append(sample_rev(2, cut_ts - 20_000, 1, v1_m2, true)).unwrap();
        store.append(sample_rev(3, cut_ts - 10_000, 1, v1_m3, true)).unwrap();
        store.append(sample_rev(4, cut_ts - 5_000, 1, v1_val_m4, true)).unwrap();

        let cal_win = Window::new(Date::new(2027, 1, 1).unwrap(), Date::new(2027, 4, 1).unwrap()).unwrap();
        let val_win = Window::new(Date::new(2027, 4, 1).unwrap(), Date::new(2027, 5, 1).unwrap()).unwrap();

        // Snapshot & calibration BEFORE planting later revisions and later ledger commits.
        let snap_before = read_across_stores(&ledger_dir, &store, cut).unwrap();
        let cal_before = calibrate_as_known_at(&ledger_dir, &store, cut, &sample_series(), cal_win, val_win).unwrap();
        let bytes_before = to_canonical_bytes(&cal_before).unwrap();

        // Serialization round-trip must be byte-identical.
        let decoded: CalibrationResult = from_canonical_json(&bytes_before).unwrap();
        prop_assert_eq!(to_canonical_bytes(&decoded).unwrap(), bytes_before.clone());

        // Plant later revisions (vintage 2) AND a later forecast registration & resolution AFTER cut!
        let later_ts = cut_ts + delta_after_cut_secs;
        let planted_m1 = sample_rev(1, later_ts, 2, v2_m1, true);
        store.append(planted_m1.clone()).unwrap();
        store.append(sample_rev(2, later_ts + 60, 2, v2_m2, true)).unwrap();
        store.append(sample_rev(3, later_ts + 120, 2, v2_m3, true)).unwrap();
        let _reg2 = register_prospective_at_cut(
            &mut w,
            OccurrenceId::from_bytes([2; 16]),
            World::Sim,
            &sample_forecast(7, v2_m1),
            BitemporalCut::new(TxTime::from_unix_seconds(later_ts + 180)),
        ).unwrap();
        let res = ResolutionRecord {
            forecast: reg1.forecast.to_string(),
            vintage: Vintage::FirstRelease,
            outcome: Outcome::Value { value: Decimal::new(v2_m2, 0).unwrap() },
            published: later_ts + 200,
            retrieved: later_ts + 240,
        };
        resolve(
            &mut w,
            OccurrenceId::from_bytes([3; 16]),
            World::Sim,
            &res,
            TxTime::from_unix_seconds(later_ts + 300),
        ).unwrap();

        // Snapshot & calibration AFTER planting later revisions MUST be bitwise identical at `cut`!
        let snap_after = read_across_stores(&ledger_dir, &store, cut).unwrap();
        let cal_after = calibrate_as_known_at(&ledger_dir, &store, cut, &sample_series(), cal_win, val_win).unwrap();
        let bytes_after = to_canonical_bytes(&cal_after).unwrap();

        prop_assert_eq!(snap_before.snapshot_digest, snap_after.snapshot_digest);
        prop_assert_eq!(snap_before.ledger_head, snap_after.ledger_head);
        prop_assert_eq!(snap_before.forecasts.len(), snap_after.forecasts.len());
        prop_assert_eq!(bytes_before, bytes_after);

        // Meanwhile, reading at `later_ts + 400` DOES see the new revisions and resolutions!
        let after_cut = BitemporalCut::new(TxTime::from_unix_seconds(later_ts + 400));
        let snap_later = read_across_stores(&ledger_dir, &store, after_cut).unwrap();
        prop_assert_eq!(snap_later.forecasts.len(), 2);
        prop_assert_ne!(snap_later.snapshot_digest, snap_before.snapshot_digest);

        // Planted violation: smuggling the post-cut revision into calibration at `cut` MUST fail with REF-208!
        let series = sample_series();
        let leak_spec = CalibrationSpec {
            cut,
            ledger_head: snap_before.ledger_head,
            snapshot_digest: snap_before.snapshot_digest,
            series: &series,
            cal_window: cal_win,
            val_window: val_win,
        };
        let leak = calibrate_observations(&leak_spec, &[planted_m1], &[]);
        prop_assert_eq!(leak.unwrap_err().code(), Some(RefCode::Ref208));
    }
}

#[test]
fn a_backdated_revision_is_refused_for_any_cell_and_an_earlier_cut_never_changes() {
    let d = fresh("backdated-any-cell");
    let ledger_dir = d.0.join("ledger");
    let rev_dir = d.0.join("revs");
    let t0 = TxTime::parse("2027-01-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let cut_ts = TxTime::parse("2027-05-01T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let cut = BitemporalCut::new(TxTime::from_unix_seconds(cut_ts));
    let (_w, _) =
        Writer::open(&ledger_dir, "backdate", TxTime::from_unix_seconds(t0), 3600).unwrap();
    let (mut store, _) = RevisionStore::open(&rev_dir).unwrap();
    store
        .append(sample_rev(1, cut_ts - 30_000, 1, 1000, true))
        .unwrap();
    store
        .append(sample_rev(2, cut_ts - 20_000, 1, 1100, true))
        .unwrap();
    store
        .append(sample_rev(4, cut_ts - 10_000, 1, 1300, true))
        .unwrap();
    let cal_win = Window::new(
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 4, 1).unwrap(),
    )
    .unwrap();
    let val_win = Window::new(
        Date::new(2027, 4, 1).unwrap(),
        Date::new(2027, 5, 1).unwrap(),
    )
    .unwrap();
    let series = sample_series();
    let before =
        calibrate_as_known_at(&ledger_dir, &store, cut, &series, cal_win, val_win).unwrap();
    assert_eq!(before.sample_count, 2);
    let snap_before = read_across_stores(&ledger_dir, &store, cut).unwrap();

    // Knowledge moves past the cut: a second vintage of month 1, known an hour after it.
    store
        .append(sample_rev(1, cut_ts + 3600, 2, 5000, true))
        .unwrap();
    let frontier = store.frontier().unwrap();
    assert_eq!(frontier.unix_seconds(), cut_ts + 3600);
    let bytes = fs::metadata(store.path()).unwrap().len();

    // Month 3 was never observed. A revision of it known before the cut would enter the calibration at the cut.
    let err = store
        .append(sample_rev(3, cut_ts - 5_000, 1, 9000, true))
        .unwrap_err();
    assert_eq!(err.code(), Some(RefCode::Ref208), "{err:?}");
    // Another series: it would change the snapshot digest that every calibration at the cut carries.
    let mut other = sample_rev(1, cut_ts - 5_000, 1, 7, true);
    other.series = SeriesKey::new("epa.ghgrp", "site:tx-002", "tonnage.msw.monthly").unwrap();
    assert_eq!(
        store.append(other.clone()).unwrap_err().code(),
        Some(RefCode::Ref208)
    );
    // After the cut but before the frontier is still before what is committed.
    let between = sample_rev(3, cut_ts + 60, 1, 9000, true);
    assert_eq!(
        store.append(between).unwrap_err().code(),
        Some(RefCode::Ref208)
    );
    assert_eq!(fs::metadata(store.path()).unwrap().len(), bytes);

    // Reopened, the store rebuilds its frontier from the file and still refuses.
    let (mut reopened, torn) = RevisionStore::open(&rev_dir).unwrap();
    assert_eq!((torn, reopened.frontier()), (0, Some(frontier)));
    assert_eq!(
        reopened.append(other).unwrap_err().code(),
        Some(RefCode::Ref208)
    );
    // At the frontier a revision is accepted, so one snapshot's revisions can share their known_from.
    reopened
        .append(sample_rev(3, cut_ts + 3600, 1, 9000, true))
        .unwrap();
    assert_eq!(reopened.total_revisions(), 5);

    // The cut before the frontier reads exactly as it did.
    let after =
        calibrate_as_known_at(&ledger_dir, &reopened, cut, &series, cal_win, val_win).unwrap();
    assert_eq!(
        to_canonical_bytes(&after).unwrap(),
        to_canonical_bytes(&before).unwrap()
    );
    let snap_after = read_across_stores(&ledger_dir, &reopened, cut).unwrap();
    assert_eq!(snap_after.snapshot_digest, snap_before.snapshot_digest);
}

#[test]
fn gate_data_02_m0_fixture_harness_end_to_end() {
    let started = Instant::now();
    let d = fresh("m0-fixture");
    let ledger_dir = d.0.join("ledger");
    let rev_dir = d.0.join("revs");

    let t0 = TxTime::parse("2027-01-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let cut1 = BitemporalCut::parse("2027-04-15T00:00:00Z").unwrap();
    let cut2 = BitemporalCut::parse("2027-06-15T00:00:00Z").unwrap();

    let (mut w, _) = Writer::open(
        &ledger_dir,
        "m0-fixture",
        TxTime::from_unix_seconds(t0),
        3600,
    )
    .unwrap();
    let _ = register_prospective_at_cut(
        &mut w,
        OccurrenceId::from_bytes([11; 16]),
        World::Sim,
        &sample_forecast(5, 1100),
        BitemporalCut::new(TxTime::from_unix_seconds(t0 + 60)),
    )
    .unwrap();

    let (mut store, _) = RevisionStore::open(&rev_dir).unwrap();
    let t_v1 = TxTime::parse("2027-04-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    store.append(sample_rev(1, t_v1, 1, 1000, true)).unwrap();
    store
        .append(sample_rev(2, t_v1 + 60, 1, 1100, true))
        .unwrap();
    store
        .append(sample_rev(3, t_v1 + 120, 1, 1200, true))
        .unwrap();

    let cal_win = Window::new(
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 4, 1).unwrap(),
    )
    .unwrap();
    let val_win = Window::new(
        Date::new(2027, 4, 1).unwrap(),
        Date::new(2027, 5, 1).unwrap(),
    )
    .unwrap();

    let r1_before = calibrate_as_known_at(
        &ledger_dir,
        &store,
        cut1,
        &sample_series(),
        cal_win,
        val_win,
    )
    .unwrap();
    assert_eq!(r1_before.sample_count, 3);
    assert_eq!(
        r1_before.exact_mean.as_ref().unwrap().amount().to_string(),
        "1100"
    );
    assert_eq!(r1_before.total.amount().to_string(), "3300");

    // Plant a later EPA/SWIS revision in May 2027 that doubles January tonnage (1000 -> 2000)!
    let t_v2 = TxTime::parse("2027-05-20T00:00:00Z")
        .unwrap()
        .unix_seconds();
    store.append(sample_rev(1, t_v2, 2, 2000, true)).unwrap();

    // At cut1 (April 15), the calibration is BITWISE UNCHANGED!
    let r1_after = calibrate_as_known_at(
        &ledger_dir,
        &store,
        cut1,
        &sample_series(),
        cal_win,
        val_win,
    )
    .unwrap();
    assert_eq!(
        to_canonical_bytes(&r1_before).unwrap(),
        to_canonical_bytes(&r1_after).unwrap(),
        "GATE-DATA-02: planted later revision altered earlier cut!"
    );

    // At cut2 (June 15), the revised vintage IS seen: (2000 + 1100 + 1200) / 3 = 4300/3 (certified enclosure!).
    let r2 = calibrate_as_known_at(
        &ledger_dir,
        &store,
        cut2,
        &sample_series(),
        cal_win,
        val_win,
    )
    .unwrap();
    assert_eq!(r2.total.amount().to_string(), "4300");
    assert!(r2.exact_mean.is_none());
    assert_eq!(r2.mean_lo.amount().to_string(), "1433.333333333333");
    assert_eq!(r2.mean_hi.amount().to_string(), "1433.333333333334");

    let bytes = to_canonical_bytes(&r1_after).unwrap();
    log_step(
        "gate-data-02-m0-fixture",
        "bitemporal::calibrate_as_known_at (cut1 unchanged after May revision; cut2 reflects revision)",
        0,
        &bytes,
        started.elapsed().as_millis() as u64,
        &[],
        Vec::new(),
    );
}
