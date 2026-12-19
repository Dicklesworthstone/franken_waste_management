#!/usr/bin/env bash
# Exercise the real F3 evaluator with the original gate checks and the order/tie regressions.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-227-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
exec timeout -k 10 1840 python3 -I tests/e2e/harness.py step \
  --gate GATE-TWIN-01 --bead BD-227 --step replay-f3 --timeout 1820 -- \
  timeout -k 10 1800 cargo ${FWASTE_CARGO_TOOLCHAIN:+$FWASTE_CARGO_TOOLCHAIN} test \
  --manifest-path ingest/Cargo.toml -j 1 --locked --config 'profile.test.debug=false' \
  -p fwaste-ingest --test gate_twin_01_bd047 -- --test-threads 1
