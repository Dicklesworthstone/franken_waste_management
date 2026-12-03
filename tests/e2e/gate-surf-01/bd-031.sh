#!/usr/bin/env bash
# BD-031 / GATE-SURF-01 (triage arm): Bare `fwaste` returns deterministic triage in <= 1 s on the M0 fixture
# with bitemporal INV-P13 cut enforcement and unchanged boundary refusal propagation; `fwaste doctor` checks
# install/authz parity, W0 wastedb pins, mirror, sealer config, and runtime obligation-leak detection.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-031-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=18

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked \
    -p fwaste-cli --test triage_doctor_bd031 \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-031"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-031: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-031: GATE-SURF-01 triage + doctor verified; $n steps logged under $RUN_ID"
