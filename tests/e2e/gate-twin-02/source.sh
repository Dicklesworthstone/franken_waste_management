#!/usr/bin/env bash
# Source parity on the two T1 captures. Record the diagnostic even when the target fails.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
run="${FWASTE_E2E_RUN_ID:-bd-040-source-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
# Keep the native replay and final target check on the same release.
set --
target=(--check-target)
seconds=35
if [[ -n "${FWASTE_BD040_PAGES:-}" ]]; then
    : "${FWASTE_BD040_WORK:?choose a new private work directory}"
    set -- --pages "$FWASTE_BD040_PAGES"
    target+=(--from-mirror "${FWASTE_BD040_STORE:?choose a reconciled private mirror}"
             "$@" --mirror-binary "${FWASTE_MIRROR:-fwaste-mirror}" --as-known-at 2026-12-01T05:46:24Z)
    seconds=120
fi
step() {
    local name="$1"
    shift
    timeout -k 10 "$((seconds + 15))" python3 -I -B tests/e2e/harness.py step --gate GATE-TWIN-02 --bead BD-040 \
        --run-id "$run" --step "$name" --timeout "$seconds" -- \
        python3 -I -B tools/week1_capture/lmop.py "$@"
}
if [[ -n "${FWASTE_BD040_WORK:-}" ]]; then
    FWASTE_E2E_RUN_ID="$run" timeout -k 10 300 python3 -I -B tests/e2e/gate-twin-02/native.py \
        "$FWASTE_BD040_WORK" --store "${FWASTE_BD040_STORE:?choose a reconciled private mirror}" \
        --binary "${FWASTE_MIRROR:-fwaste-mirror}" "$@"
else
    step program-ids
fi
step unique-target "${target[@]}"
