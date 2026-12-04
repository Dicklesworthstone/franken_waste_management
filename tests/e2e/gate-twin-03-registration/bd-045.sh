#!/usr/bin/env bash
# BD-045 / GATE-TWIN-03 (registration arm): Top-100 twin life sets registered prospectively in fwaste-ledger
# with an external timestamp anchor before first TX/MI release (late timestamp refused REF-206; offline verified).
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-045-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=3
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-ingest --test gate_twin_03_bd045 -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-045"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-045: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-045: GATE-TWIN-03 Top-100 forecast tape registration verified; $n steps logged under $RUN_ID"
