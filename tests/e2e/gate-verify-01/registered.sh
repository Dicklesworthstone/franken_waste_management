#!/usr/bin/env bash
# BD-028 runner control. Exercise a success and an expected refusal from a reviewed M0 CLI on PATH.
# The runner owns the expectations and supplies its run id and private capture directory.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
: "${FWASTE_E2E_RUN_ID:?Supply a fresh run id}"
step() {
    python3 -I -B tests/e2e/harness.py step --gate GATE-VERIFY-01 --bead BD-028 \
        --step "$1" --expect "$2" --timeout 120 -- fwaste "${@:3}" --as-of 2026-12-01T00:00:00Z
}
step list 0 robot-docs verb list
step later 2 gym baselines
