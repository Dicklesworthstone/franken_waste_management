#!/usr/bin/env bash
# BD-018 M0 fixture. The M1 exit gate still requires a registered run.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ $# == 1 && $1 == --registration ]]; then
    exec timeout -k 10 30 python3 -I -B tests/e2e/gate-data-02/check.py --registration
fi
if (( $# )) && [[ $# != 1 || $1 != --registered ]]; then
    echo "usage: bash tests/e2e/gate-data-02/bd-018.sh [--registration|--registered]" >&2
    exit 2
fi
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd018-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"
run_tests() {
  local out
  out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" \
    cargo test -j 1 --locked "$@" 2>&1) || {
      printf '%s\n' "$out" | awk '!/^BD018-OUTPUT /' | tail -55 >&2
      return 8
    }
  printf '%s\n' "$out"
}

# Keep all ledger tests, including the generated histories. Each CLI test
# must also supply its own transcript, even if a test filter matches nothing.
{
  run_tests -p fwaste-ledger --test gate_data_02 -- --nocapture --test-threads 1 || exit 8
  run_tests -p fwaste-cli --test triage_doctor_bd031 --test effect_forecast_replay_cli \
    -- --nocapture --test-threads 1 --exact \
    triage_respects_bitemporal_cuts_inv_p13_over_live_forecast_ledger \
    calibration::replay_corrections_at_two_cuts || exit 8
} | timeout -k 10 "$((2 * $(fwaste_trace_cargo_seconds) + 60))" python3 -I -B tests/e2e/gate-data-02/check.py "$@"
