//! BD-045 (`GATE-TWIN-03` M1.5 registration arm) integration test suite:
//! Top-100 twin life sets registered prospectively in a real `fwaste-ledger` journal with an external
//! `AnchorRef` timestamp strictly BEFORE the first TX or MI release after M0; late registration or late
//! anchor timestamp fails (`FWASTE-REF-206`), tampered manifest fails offline verification (`FWASTE-REF-530`),
//! boundary `FWASTE-REF-408` propagates unchanged, and `INV-P4` holds under shrinking `proptest!`.

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::TaskValue;
use fwaste_ingest::compile::cumulative::QuantityInterval;
use fwaste_ingest::compile::forecast_tape::{
    ForecastTapeCandidate, ForecastTapeManifest, GATE_TWIN_03_TOP_N, register_forecast_tape_n,
    register_gate_twin_03_top_100, verify_forecast_tape_offline,
};
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_ledger::forecast_registry::AnchorRef;
use fwaste_ledger::journal::Writer;
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::claimcheck;
use fwaste_wire::exact::Decimal;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::fs;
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
        .join("fwaste-bd045")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn dec(s: &str) -> Decimal {
    Decimal::parse(s).unwrap()
}

struct StepLog<'a> {
    step: &'a str,
    command: &'a str,
    exit_code: u8,
    envelope_bytes: &'a [u8],
    elapsed_ms: u64,
    refusal_codes: &'a [&'a str],
    next_actions: Vec<serde_json::Value>,
}

fn log_step(s: StepLog<'_>) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-TWIN-03",
            "bead": "BD-045",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": s.step,
            "command": s.command,
            "exit_code": s.exit_code,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(s.envelope_bytes)),
            "duration_ms": s.elapsed_ms,
            "refusal_codes": s.refusal_codes,
            "next_actions": s.next_actions,
        })
    );
}

fn assert_refusal_envelope(
    refusal: &IngestRefusal,
    expected_code: u16,
    expected_exit: u8,
    verb: &str,
    as_of: &str,
) -> Vec<u8> {
    assert_eq!(refusal.code, expected_code);
    let env = refusal.envelope(verb, as_of);
    assert_eq!(env.exit.code(), expected_exit);
    assert_eq!(
        env.refusals[0].code,
        format!("FWASTE-REF-{expected_code:03}")
    );
    let raw = to_canonical_bytes(&env).unwrap();
    let val: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(validate(&envelope_schema(), &val), Vec::<String>::new());
    assert_eq!(claimcheck::check_envelope(&raw).unwrap(), Vec::new());
    raw
}

fn sample_candidates(count: usize) -> Vec<ForecastTapeCandidate> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let state = if i % 2 == 0 { "TX" } else { "MI" };
        let res_src = if state == "TX" {
            "tx.tceq_as187"
        } else {
            "mi.egle_solid_waste"
        };
        let lo = 5 + (i % 25) as i128;
        let hi = lo + 4;
        out.push(ForecastTapeCandidate {
            site_id: format!("site:{state}-{:03}", i + 1),
            state: state.into(),
            annual_tons_st: Decimal::new(2_500_000 - (i as i128) * 10_000, 0).unwrap(),
            life_years: QuantityInterval::new(
                Decimal::new(lo, 0).unwrap(),
                Decimal::new(hi, 0).unwrap(),
                "yr",
                "interval_life",
            )
            .unwrap(),
            resolution_source: res_src.into(),
        });
    }
    out
}

#[test]
fn gate_twin_03_top_100_registration_external_anchor_late_refusal_and_offline_verify() {
    let d = fresh("top100");
    let ledger_dir = d.0.join("ledger");
    let first_release = Date::new(2027, 4, 15).unwrap(); // first TX/MI release after M0
    let t_reg = TxTime::parse("2027-03-01T12:00:00Z").unwrap();
    let t_anchor = TxTime::parse("2027-03-01T12:05:00Z")
        .unwrap()
        .unix_seconds();

    let (mut w, _) = Writer::open(&ledger_dir, "bd045-tape", t_reg, 3600).unwrap();
    let candidates = sample_candidates(115); // > 100 so Top-100 deterministic selection is exercised

    let started = Instant::now();
    let anchor = AnchorRef {
        scheme: "rfc3161-tsa".into(),
        reference: "tsa:2027-03-01:serial-991827".into(),
        at: t_anchor,
    };
    let manifest = register_gate_twin_03_top_100(
        &mut w,
        "tape:m1_5:top100:2027q1",
        &candidates,
        first_release,
        t_reg,
        anchor,
    )
    .unwrap();

    assert_eq!(manifest.registered_count, GATE_TWIN_03_TOP_N as u64);
    assert_eq!(manifest.entries.len(), 100);
    // Highest-volume site ranks #1
    assert_eq!(manifest.entries[0].site_id, "site:TX-001");
    assert_eq!(manifest.entries[0].rank, 1);
    assert_eq!(manifest.entries[99].rank, 100);

    // Offline verification against the ledger journal succeeds!
    verify_forecast_tape_offline(&ledger_dir, &manifest, GATE_TWIN_03_TOP_N).unwrap();

    // Canonical JSON round-trip byte-identical
    let raw = to_canonical_bytes(&manifest).unwrap();
    let decoded: ForecastTapeManifest = from_canonical_json(&raw).unwrap();
    assert_eq!(to_canonical_bytes(&decoded).unwrap(), raw);

    // Tampering with one manifest entry MUST fail offline verification with FWASTE-REF-530!
    let mut tampered = manifest;
    tampered.entries[0].life_hi_yr = dec("999");
    assert_eq!(
        verify_forecast_tape_offline(&ledger_dir, &tampered, GATE_TWIN_03_TOP_N)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        codes::REF_CAS_MISMATCH
    );

    log_step(StepLog {
        step: "gate-twin-03-top100-registered-and-verified",
        command: "forecast_tape::register_gate_twin_03_top_100 + verify_forecast_tape_offline (100 sets)",
        exit_code: 0,
        envelope_bytes: &raw,
        elapsed_ms: started.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });

    // Planted late external anchor timestamp (AFTER first TX/MI release) MUST fail with FWASTE-REF-206!
    let started_late = Instant::now();
    let late_anchor = AnchorRef {
        scheme: "rfc3161-tsa".into(),
        reference: "tsa:late".into(),
        at: TxTime::parse("2027-04-16T00:00:00Z")
            .unwrap()
            .unix_seconds(),
    };
    let err206 = register_gate_twin_03_top_100(
        &mut w,
        "tape:late-anchor",
        &candidates,
        first_release,
        t_reg,
        late_anchor,
    )
    .unwrap_err();
    let ref206 = err206.refusal().unwrap();
    let raw206 = assert_refusal_envelope(
        ref206,
        codes::REF_PROSPECTIVE_TOO_LATE,
        3,
        "twin.forecast",
        "2027-04-16T00:00:00Z",
    );
    log_step(StepLog {
        step: "gate-twin-03-late-anchor-refused-206",
        command: "forecast_tape::register_gate_twin_03_top_100 (anchor after first release -> REF-206)",
        exit_code: 3,
        envelope_bytes: &raw206,
        elapsed_ms: started_late.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-206"],
        next_actions: vec![serde_json::to_value(ref206.next()).unwrap()],
    });

    // Boundary context refusal FWASTE-REF-408 propagates unchanged!
    let heur = TaskValue::ProcurementPriority { score: dec("75.0") };
    let ref408 = heur.as_dollar_voi().unwrap_err().refusal().unwrap().clone();
    let raw408 = assert_refusal_envelope(
        &ref408,
        codes::REF_PROCUREMENT_HEURISTIC_VOI,
        3,
        "evidence.price",
        "2027-03-01T12:00:00Z",
    );
    log_step(StepLog {
        step: "ref-408-boundary-propagation",
        command: "compile::TaskValue::as_dollar_voi (ProcurementPriority -> REF-408)",
        exit_code: 3,
        envelope_bytes: &raw408,
        elapsed_ms: 0,
        refusal_codes: &["FWASTE-REF-408"],
        next_actions: vec![serde_json::to_value(ref408.next()).unwrap()],
    });
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// INV-P4 property test with shrinking: ANY external anchor timestamp on or after `first_release`
    /// is ALWAYS caught with `FWASTE-REF-206`, while timestamps strictly before `first_release` succeed
    /// and verify offline against the ledger journal!
    #[test]
    fn inv_p4_external_anchor_timestamp_gate(
        anchor_offset_secs in -86_400i64 * 10..86_400 * 10,
    ) {
        let d = fresh("prop-p4");
        let ledger_dir = d.0.join("ledger");
        let first_release = Date::new(2027, 4, 15).unwrap();
        let release_secs = first_release.days_since_epoch() * 86_400;
        let t_reg = TxTime::from_unix_seconds(release_secs - 86_400 * 15);
        let anchor_at = release_secs + anchor_offset_secs;

        let (mut w, _) = Writer::open(&ledger_dir, "prop-tape", t_reg, 3600).unwrap();
        let cands = sample_candidates(3);
        let anchor = AnchorRef {
            scheme: "git-signed-tag".into(),
            reference: "refs/tags/anchor-prop".into(),
            at: anchor_at,
        };
        let res = register_forecast_tape_n(&mut w, "tape:prop", &cands, 3, first_release, t_reg, anchor);
        if anchor_offset_secs >= 0 {
            prop_assert_eq!(res.unwrap_err().refusal().unwrap().code, codes::REF_PROSPECTIVE_TOO_LATE);
        } else {
            let manifest = res.unwrap();
            prop_assert!(verify_forecast_tape_offline(&ledger_dir, &manifest, 3).is_ok());
        }
    }
}
