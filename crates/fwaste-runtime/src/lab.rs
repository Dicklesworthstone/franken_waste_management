//! `LabRuntime` determinism protocol (`BD-017`; ADR-SUB-03 condition 6, `GATE-SUB-ADMIT-01`).
//!
//! Uses `asupersync::lab::LabRuntime` with explicit `LabConfig` seeds and virtual time (no wall-clock dependency)
//! to prove:
//! 1. Identical seed -> bitwise identical `trace_fingerprint`, step count, virtual time, oracle results, and ordered
//!    domain transcript across independent runs.
//! 2. Distinct seeds -> alternative valid schedules that preserve domain invariants (e.g. exact mass/token
//!    conservation across cooperating tasks) with zero invariant or oracle violations.
//! 3. Planted obligation leak -> detected by `LabRuntime`'s `obligation_leak` oracle (proving the oracle is active).

use asupersync::cx::Cx;
use asupersync::lab::config::LabConfig;
use asupersync::lab::runtime::LabRuntime;
use asupersync::record::ObligationKind;
use asupersync::record::region::RegionState;
use asupersync::types::{Budget, Outcome};
use std::sync::{Arc, Mutex};

/// Summary of one deterministic `LabRuntime` protocol execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabProtocolReport {
    pub seed: u64,
    pub quiescent: bool,
    pub steps_total: u64,
    pub now_nanos: u64,
    pub trace_len: usize,
    pub trace_fingerprint: u64,
    pub invariant_violations: Vec<String>,
    pub temporal_invariant_failures: Vec<String>,
    pub transcript: Vec<String>,
    pub final_balance: i64,
}

/// Run a multi-task virtual-time protocol under `asupersync::lab::LabRuntime` with `seed`.
///
/// Spawns `task_count` cooperating tasks inside a single root region; each task checks its ambient `Cx`, performs
/// `rounds` deterministic steps updating a shared ledger balance (+delta then -delta so net conservation = 0),
/// and appends its `(task_id, round)` step to `transcript`.
pub fn run_lab_protocol(seed: u64, task_count: usize, rounds: usize) -> LabProtocolReport {
    let mut lab = LabRuntime::new(LabConfig::new(seed));
    let root = lab.state.create_root_region(Budget::INFINITE);

    let transcript: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let balance: Arc<Mutex<i64>> = Arc::new(Mutex::new(1_000));

    for tid in 0..task_count {
        let log = Arc::clone(&transcript);
        let bal = Arc::clone(&balance);
        let delta = ((tid as i64) + 1) * 10;
        let (task_id, _handle) = lab
            .state
            .create_task(root, Budget::INFINITE, async move {
                for r in 0..rounds {
                    if let Some(cx) = Cx::current() {
                        let _ = cx.checkpoint();
                    }
                    {
                        let mut b = bal.lock().expect("balance lock");
                        *b += delta;
                    }
                    {
                        let mut l = log.lock().expect("log lock");
                        l.push(format!("t{tid}:r{r}:credit"));
                    }
                    asupersync::runtime::yield_now().await;
                    {
                        let mut b = bal.lock().expect("balance lock");
                        *b -= delta;
                    }
                    {
                        let mut l = log.lock().expect("log lock");
                        l.push(format!("t{tid}:r{r}:debit"));
                    }
                    asupersync::runtime::yield_now().await;
                }
            })
            .expect("create lab task");
        lab.scheduler.lock().schedule(task_id, 0);
    }

    let report = lab.run_until_quiescent_with_report();
    let final_transcript = transcript.lock().expect("log lock").clone();
    let final_balance = *balance.lock().expect("balance lock");

    LabProtocolReport {
        seed: report.seed,
        quiescent: report.quiescent,
        steps_total: report.steps_total,
        now_nanos: report.now_nanos,
        trace_len: report.trace_len,
        trace_fingerprint: report.trace_fingerprint,
        invariant_violations: report.invariant_violations,
        temporal_invariant_failures: report.temporal_invariant_failures,
        transcript: final_transcript,
        final_balance,
    }
}

/// Planted negative check: deliberately leak an obligation in a closed `LabRuntime` region and confirm
/// `asupersync`'s `obligation_leak` oracle reports `passed == false`.
pub fn check_lab_detects_planted_obligation_leak(seed: u64) -> bool {
    let mut lab = LabRuntime::new(LabConfig::new(seed).panic_on_leak(false));
    let region = lab.state.create_root_region(Budget::INFINITE);
    let (task, _handle) = lab
        .state
        .create_task(region, Budget::INFINITE, async {})
        .expect("create lab task");
    lab.state
        .create_obligation(
            ObligationKind::SendPermit,
            task,
            region,
            Some("planted leak probe".to_string()),
        )
        .expect("create obligation");
    lab.state
        .update_task(task, |record| record.complete(Outcome::Ok(())))
        .expect("complete task");
    lab.state
        .region(region)
        .expect("region exists")
        .set_state(RegionState::Closed);

    let report = lab.report();
    let leak_entry = report
        .oracle_report
        .entry("obligation_leak")
        .expect("obligation_leak oracle must be registered");
    !leak_entry.passed
}
