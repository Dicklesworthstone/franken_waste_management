#!/usr/bin/env bash
# Exercise the real F3 evaluator with the original gate checks and the order/tie regressions.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-227-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
exec timeout -k 10 1840 python3 -I tests/e2e/harness.py step \
  --gate GATE-TWIN-01 --bead BD-227 --step replay-f3 --timeout 1820 -- \
  python3 -I -B tests/e2e/bd-227/replay.py
