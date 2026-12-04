#!/usr/bin/env bash
# BD-044 / GATE-TWIN-06: Contradiction work queue (all 9 P02 TX/CA negative-remaining sites + 70 lb/cy rate
# in top 20; review R07 low-volume high-liability outranks high-volume no-decision reversal; REF-408; INV-P4/TWIN-7).
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-044-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=3
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT1="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-ingest --test gate_twin_06_bd044 -- --nocapture --test-threads 1 2>&1)"
rc1=$?
OUT2="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_wp05_m1_tasks_mi_tape_f3 -- --nocapture --test-threads 1 2>&1)"
rc2=$?
OUT="${OUT1}"$'\n'"${OUT2}"
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-044"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc1" -ne 0 ] || [ "$rc2" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-044: cargo exits ($rc1, $rc2), $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-044: GATE-TWIN-06 contradiction work queue verified; $n steps logged under $RUN_ID"
