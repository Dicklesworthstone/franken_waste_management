#!/usr/bin/env bash
# BD-055 / GATE-MAT-03: WasteMaterialBundle binding (REF-513), W0 composition closure to 1.000
# with Other 2.9% and no renormalization (REF-105), and MRF paper-removal conservation oracle.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-055-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=1

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-core --test wastedb_w0 \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-055"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-055: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-055: GATE-MAT-03 verified; $n step logged under $RUN_ID"
