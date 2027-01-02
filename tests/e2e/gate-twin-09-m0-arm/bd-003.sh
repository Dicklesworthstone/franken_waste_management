#!/usr/bin/env bash
# BD-003 / GATE-TWIN-09 M0. Compare source-specific permissions at two cuts.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
here=tests/e2e/gate-twin-09-m0-arm
if [[ $# == 1 && $1 == --registration ]]; then
  exec timeout -k 10 30 python3 -I -B "$here/check.py" --registration
fi
[[ $# == 0 ]] || { echo 'usage: bash tests/e2e/gate-twin-09-m0-arm/bd-003.sh [--registration]' >&2; exit 2; }
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-003-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
seconds=$(fwaste_trace_cargo_seconds)
tests=(cargo test --manifest-path ingest/Cargo.toml -j 1 --locked)
timeout -k 10 "$seconds" "${tests[@]}" -p fwaste-ingest --lib --test gate_twin_09_m0 >&2 || exit 8
if ! output=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$seconds" "${tests[@]}" \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_gate_twin_09_rights_and_store_lint \
    -- --exact --show-output --test-threads 1 --color never 2>&1) ||
   ! printf '%s\n' "$output" | timeout -k 10 60 python3 -I -B "$here/challenge.py" "$FWASTE_E2E_RUN_ID" ||
   ! printf '%s\n' "$output" | timeout -k 10 60 python3 -I -B "$here/check.py" --check "$FWASTE_E2E_RUN_ID"; then
  printf '%s\n' "$output" | awk '!/^BD003-OUTPUT /' | tail -40 >&2
  printf '%s\n' "$output" | timeout -k 10 30 python3 -I -B "$here/check.py" --diagnose || true
  echo "bd-003: inspect the failing release or lint step and retry the full M0 run" >&2
  exit 8
fi
