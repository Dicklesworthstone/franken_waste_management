#!/usr/bin/env bash
# BD-003 / GATE-TWIN-09 (M0 arm): release- and theme-level DatasetRights, REF-250 / REF-252,
# Overture Places vs Transportation, Microsoft CDLA-2.0 vs archived ODbL, and store-wide rights lint.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-003-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=6

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_gate_twin_09_rights_and_store_lint \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-003"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-003: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi

timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
  -p fwaste-ingest --test gate_twin_09_m0 || exit 8
echo "bd-003: GATE-TWIN-09 (M0 arm) verified; $n steps logged under $RUN_ID"
