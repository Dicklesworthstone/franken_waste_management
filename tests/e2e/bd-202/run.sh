#!/usr/bin/env bash
# A real lost reply, two concurrent deliveries and dated Sim evidence.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
check=tests/e2e/bd-202/check.py
if [[ $# == 1 && "$1" == --registration ]]; then
  exec timeout -k 10 45 python3 -I -B "$check" --registration
fi
mode=()
test_name=lost_reply_and_earlier_forecast
bead=bd202
if [[ $# == 1 && "$1" == --registry ]]; then
  mode=(--registry)
  test_name=registry_comparison
  bead=bd016
elif [[ $# != 0 ]]; then
  echo 'usage: bash tests/e2e/bd-202/run.sh [--registration|--registry]' >&2
  exit 2
fi
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-$bead-$(date -u +%Y%m%dT%H%M%SZ)}"
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" \
  cargo test -j 1 --locked -p fwaste-cli --test recover_forecast -- --exact "$test_name" --nocapture --test-threads 1 2>&1) || {
    printf '%s\n' "$out" | awk '!/^BD(016|202)-OUTPUT /' | tail -60 >&2
    echo "$bead: check the failed receipt or historical comparison above and retry with a fresh run" >&2
    exit 8
}
printf '%s\n' "$out" | timeout -k 10 90 python3 -I -B "$check" "${mode[@]}" --relay "$FWASTE_E2E_RUN_ID"
