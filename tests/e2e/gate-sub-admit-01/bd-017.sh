#!/usr/bin/env bash
# BD-017 / GATE-SUB-ADMIT-01: fwaste-runtime sole asupersync owner, cx-call-site-reached from fwaste-cli,
# admission retry + lost-ACK tests, native timeout/reap tests, and LabRuntime determinism protocol.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-017-admit-$(date -u +%Y%m%dT%H%M%SZ)}"

exec python3 -I tests/e2e/harness.py step --gate GATE-SUB-ADMIT-01 --bead BD-017 \
  --run-id "$RUN_ID" --step runtime-tests --timeout 3660 -- \
  python3 -I tests/e2e/gate-sub-admit-01/admission.py
