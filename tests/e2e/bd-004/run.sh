#!/usr/bin/env bash
# BD-004. Run the storage properties, the original WARC exercise and the mixed release.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-004-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
if ! output=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" \
    cargo test --manifest-path ingest/Cargo.toml -j 1 --locked -p fwaste-ingest -p fwaste-mirror \
    --test bd_004_sentinels --test bd_001_mirror --test mirror_cli \
    -- --show-output --color never --test-threads 1 2>&1); then
  printf '%s\n' "$output" | awk '!/^BD[0-9]+-OUTPUT /' | tail -60 >&2
  echo "bd-004: inspect the failed sentinel or mirror response and repeat the run" >&2
  exit 8
fi
printf '%s\n' "$output" | timeout -k 10 60 python3 -I -B tests/e2e/bd-004/challenge.py "$FWASTE_E2E_RUN_ID"
printf '%s\n' "$output" | timeout -k 10 60 python3 -I -B tests/e2e/bd-004/batch.py \
  --check "$FWASTE_E2E_RUN_ID" --cargo
