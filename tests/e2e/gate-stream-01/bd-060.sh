#!/usr/bin/env bash
# §57.20 directly exercises the stream types, currently housed in core.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.." || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-060-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
if out="$(timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked -p fwaste-core --test gate_stream_01 \
           -- --nocapture --test-threads 1 2>&1)"; then
    printf '%s\n' "$out" | python3 -I -B tests/e2e/gate-stream-01/check.py
else
    rc=$?
    printf '%s\n' "$out" | tail -50 >&2
    echo "BD-060 cargo exit $rc. Inspect the last step and its next actions above." >&2
    exit "$rc"
fi
