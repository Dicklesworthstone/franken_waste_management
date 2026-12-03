#!/usr/bin/env bash
# BD-018 / GATE-DATA-02: Bitemporal as-known-at reads across stores (INV-P13, REF-206/207/208).
# Runs the GATE-DATA-02 harness (unit refusals, proptest shrinking INV-P13, fault recovery, M0 fixture)
# plus live `fwaste` CLI bitemporal cut tests with ADR-VER-04 JSON logs.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-018-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=6

OUT1="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-ledger --test gate_data_02 \
    -- --nocapture --test-threads 1 2>&1)"
rc1=$?
OUT2="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-cli --test triage_doctor_bd031 \
    triage_respects_bitemporal_cuts_inv_p13_over_live_forecast_ledger \
    -- --nocapture --test-threads 1 2>&1)"
rc2=$?
OUT="${OUT1}"$'\n'"${OUT2}"
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-018"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc1" -ne 0 ] || [ "$rc2" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-018: cargo exits ($rc1, $rc2), $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-018: GATE-DATA-02 bitemporal reads verified; $n steps logged under $RUN_ID"
