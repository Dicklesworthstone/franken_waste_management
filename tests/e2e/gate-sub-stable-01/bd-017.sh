#!/usr/bin/env bash
# BD-017 / GATE-SUB-STABLE-01: main builds on stable; one asupersync package id per closure (main=0.7.0, ingest=0.6.2).
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-017-stable-$(date -u +%Y%m%dT%H%M%SZ)}"

run_step() {
  python3 -I tests/e2e/harness.py step --gate GATE-SUB-STABLE-01 --bead BD-017 \
    --run-id "$RUN_ID" --step "$1" --timeout "$2" -- \
    python3 -I tests/e2e/gate-sub-stable-01/stable.py "$1"
}
run_step metadata 900
run_step build 3660
