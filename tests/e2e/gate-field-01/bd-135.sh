#!/usr/bin/env bash
# BD-135 / GATE-FIELD-01: Read-only field export connectors, static call-graph/source read-only lint
# (INV-FIELD-1, INV-P3), planted write-scoped credential refusal (REF-303), and tenant wall (REF-705).
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-135-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=8
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT1="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-ingest --test gate_field_01_bd135 -- --nocapture --test-threads 1 2>&1)"
rc1=$?
OUT2="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_bd040b_bd135_bd136 -- --nocapture --test-threads 1 2>&1)"
rc2=$?
OUT="${OUT1}"$'\n'"${OUT2}"
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-135"' | sed 's/^[^{]*//' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc1" -ne 0 ] || [ "$rc2" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-135: cargo exits ($rc1, $rc2), $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-135: GATE-FIELD-01 read-only connectors and lint verified; $n steps logged under $RUN_ID"
