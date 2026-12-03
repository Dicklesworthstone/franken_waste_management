#!/usr/bin/env bash
# BD-006 / GATE-DATA-05: Restore drill replays to identical committed prefix; authorized payload expiry leaves
# explicit Expired (REF-511, never cache hit); expired retention lease refused (REF-511); circular validation
# refused (REF-251); capture report lists captured, unavailable, and alternate sources.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-006-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=9

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_gate_data_03_04_05_and_capture_report \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-006"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-006: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi

timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
  -p fwaste-ingest --test gate_data_05_restore || exit 8
echo "bd-006: GATE-DATA-05 verified; $n steps logged under $RUN_ID"
