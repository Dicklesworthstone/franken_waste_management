#!/usr/bin/env bash
# BD-005 / GATE-DATA-03: Every ADR-DATA-03 dialect rule has a fixture that fails without it and passes with it.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-005-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=1

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_gate_data_03_04_05_and_capture_report \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-005"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-005: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi

timeout -k 10 1800 cargo test --manifest-path ingest/Cargo.toml -j 1 --locked \
  -p fwaste-ingest --test gate_data_03_dialects || exit 8
echo "bd-005: GATE-DATA-03 (9/9 ADR-DATA-03 dialect rules) verified; $n step logged under $RUN_ID"
