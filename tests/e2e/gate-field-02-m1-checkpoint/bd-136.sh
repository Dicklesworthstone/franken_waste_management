#!/usr/bin/env bash
# BD-136 / GATE-FIELD-02 (M1 checkpoint): JoinReport, DecisionDataContract, first useful result,
# strict INV-FIELD-4 interval mass bounds (REF-230), REF-444/445/705 boundaries, and KILL-WEDGE-DATA.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-136-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT1="$(timeout -k 10 1800 cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    -p fwaste-ingest --test gate_field_02_bd136 -- --nocapture --test-threads 1 2>&1)"
rc1=$?
OUT2="$(timeout -k 10 1800 cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_bd040b_bd135_bd136 -- --nocapture --test-threads 1 2>&1)"
rc2=$?
OUT="${OUT1}"$'\n'"${OUT2}"
if [ "$rc1" -ne 0 ] || [ "$rc2" -ne 0 ]; then
  printf '%s\n' "$OUT1" | tail -24 >&2
  printf '%s\n' "$OUT2" | tail -24 >&2
  echo "bd-136: cargo exits ($rc1, $rc2) under $FWASTE_E2E_RUN_ID" >&2
  exit 8
fi
printf '%s\n' "$OUT" | python3 -I -B tests/e2e/gate-field-02-m1-checkpoint/check.py
