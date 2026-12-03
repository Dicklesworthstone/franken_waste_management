//! BD-017 / ADR-SUB-03 condition 6: `LabRuntime` determinism protocol tests.
//!
//! Proves:
//! 1. Same seed -> bitwise identical `trace_fingerprint`, step count, virtual time, and ordered task transcript.
//! 2. Multiple distinct seeds -> zero invariant/temporal failures and exact balance conservation (`1_000`) under
//!    every explored interleaving.
//! 3. Planted obligation leak -> detected by `asupersync`'s `obligation_leak` oracle (oracle is genuinely active).

use fwaste_runtime::{check_lab_detects_planted_obligation_leak, run_lab_protocol};

#[test]
fn lab_runtime_same_seed_is_bitwise_deterministic() {
    let r1 = run_lab_protocol(42, 4, 5);
    let r2 = run_lab_protocol(42, 4, 5);

    assert!(r1.quiescent, "lab runtime must reach quiescence");
    assert!(
        r1.invariant_violations.is_empty(),
        "invariant violations: {:?}",
        r1.invariant_violations
    );
    assert!(
        r1.temporal_invariant_failures.is_empty(),
        "temporal failures: {:?}",
        r1.temporal_invariant_failures
    );
    assert_eq!(r1.final_balance, 1_000, "net conservation must hold");
    assert_eq!(r1.transcript.len(), 4 * 5 * 2);

    // Exact determinism across independent runs with the same seed.
    assert_eq!(r1, r2);
    assert_eq!(r1.trace_fingerprint, r2.trace_fingerprint);
    assert_eq!(r1.steps_total, r2.steps_total);
    assert_eq!(r1.transcript, r2.transcript);
}

#[test]
fn lab_runtime_preserves_invariants_across_distinct_seeds() {
    for seed in [1u64, 7, 99, 2026, 987_654] {
        let r = run_lab_protocol(seed, 5, 4);
        assert!(r.quiescent, "seed {seed} must reach quiescence");
        assert!(
            r.invariant_violations.is_empty(),
            "seed {seed} violations: {:?}",
            r.invariant_violations
        );
        assert_eq!(
            r.final_balance, 1_000,
            "seed {seed} violated balance conservation"
        );
        assert_eq!(r.transcript.len(), 5 * 4 * 2);
    }
}

#[test]
fn lab_runtime_oracle_catches_planted_obligation_leak() {
    assert!(
        check_lab_detects_planted_obligation_leak(7),
        "LabRuntime obligation_leak oracle must catch a deliberately leaked obligation"
    );
}
