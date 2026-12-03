#!/usr/bin/env bash
# BD-040 / GATE-TWIN-02 & BD-046: Identity spine (Site/Unit/RegRecord/LegalEntity/Event/Node, grades A/B/C/U,
# INV-TWIN-4 REF-900, review A16 REF-255, boundary REF-231, 1,120/1,125 LMOP-GHGRP Grade-A recall) and
# owner alias table with dated edges (ADR-TWIN-09, C024 CA 46/57 owner identification).
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-040-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=5
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-ingest --test gate_twin_02_bd040 -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"gate":"GATE-TWIN-02"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-040: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-040: GATE-TWIN-02 identity spine + BD-046 owner alias table verified; $n steps logged under $RUN_ID"
