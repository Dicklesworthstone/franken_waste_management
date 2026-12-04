#!/usr/bin/env bash
# BD-047 / GATE-TWIN-01: F3 regional scarcity ranking on frozen 190-pair denominator with market-block bootstrap,
# KA-WST-87 correlated expansions (REF-910), REF-402/440, and both ADR-VER-08 / KILL-TWIN-CAP failure paths.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-047-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=4
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-ingest --test gate_twin_01_bd047 -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-047"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-047: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-047: GATE-TWIN-01 F3 regional ranking + KILL-TWIN-CAP verified; $n steps logged under $RUN_ID"
