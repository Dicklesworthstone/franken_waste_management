#!/usr/bin/env bash
# BD-005 / GATE-DATA-03. Exercise all nine rules and the state activity adapter.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
here=tests/e2e/gate-data-03
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-005-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
seconds=$(fwaste_trace_cargo_seconds)
tests=(cargo test --manifest-path ingest/Cargo.toml -j 1 --locked)
timeout -k 10 "$seconds" "${tests[@]}" -p fwaste-ingest --test gate_data_03_dialects >&2 || exit 8
if ! output=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$seconds" "${tests[@]}" \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_bd_005_swis_dialects \
    -- --exact --show-output --test-threads 1 --color never 2>&1) ||
   ! printf '%s\n' "$output" | timeout -k 10 60 python3 -I -B "$here/check.py" "$FWASTE_E2E_RUN_ID"; then
  printf '%s\n' "$output" | tail -40 >&2
  echo 'bd-005: inspect the failing rule or SWIS step and retry the full dialect run' >&2
  exit 8
fi
