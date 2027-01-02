#!/usr/bin/env bash
# One clean installation and the existing ticket, ledger and receipt trace.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
if [[ $# == 1 && "$1" == --registration ]]; then
  exec timeout -k 10 45 python3 -I -B tests/e2e/bd-203/tour.py --registration
fi
[[ $# == 0 ]] || { echo 'usage: bash tests/e2e/bd-203/run.sh [--registration]' >&2; exit 2; }
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-203-$(date -u +%Y%m%dT%H%M%SZ)}"
golden=crates/fwaste-verify/tests/golden/thin_trace_card.json
card=$(timeout -k 10 30 node tests/e2e/bd-027/card_check.js check "$golden" "$FWASTE_E2E_RUN_ID")
out=$(FWASTE_E2E_CARD_STEP="$card" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID,FWASTE_E2E_CARD_STEP \
  timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked \
  -p fwaste-cli -p fwaste-verify --test installed_quote --test thin_trace \
  -- --nocapture --test-threads 1 2>&1) || {
    printf '%s\n' "$out" | awk '!/^BD(027|203)-OUTPUT /' | tail -40 >&2
    echo "bd-203: check the failed installation or ledger step above and retry under $FWASTE_E2E_RUN_ID" >&2
    exit 8
}
printf '%s\n' "$out" | timeout -k 10 120 python3 -I -B tests/e2e/bd-203/relay.py "$FWASTE_E2E_RUN_ID" "$card"
