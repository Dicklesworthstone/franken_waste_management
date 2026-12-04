#!/usr/bin/env bash
# BD-025 / GATE-SCOPE-02: the KA-to-module matrix is version-controlled, and one ticket-to-verifier trace runs
# (S2 → S3 → S7 → E124 card → receipt → fwaste-verify).
#
# Two legs, under one run id:
# 1. the matrix: `cargo test -p xtask --test ka_register the_register_carries_the_k5_ka_to_module_matrix` (through
#    rch) holds registries/ka.toml's module and milestone columns equal to Appendix K.5, with planted drift;
# 2. the trace: tests/e2e/bd-027/run.sh (its independent node card check and the thin trace through the real ledger
#    and fwaste-verify).
#
#   bash tests/e2e/gate-scope-02/bd-025.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-025-$(date -u +%Y%m%dT%H%M%SZ)}"
export FWASTE_E2E_RUN_ID="$RUN_ID"

OUT="$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 1800 cargo test -j 1 --locked -p xtask --test ka_register \
  the_register_carries_the_k5_ka_to_module_matrix -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-025"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt 1 ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-025: the matrix leg failed: cargo exit $rc, $n step(s) logged under $RUN_ID" >&2
  exit 8
fi

bash "$ROOT/tests/e2e/bd-027/run.sh"
trace=$?
if [ "$trace" -ne 0 ]; then
  echo "bd-025: the ticket-to-verifier trace failed (tests/e2e/bd-027/run.sh exit $trace)" >&2
  exit 8
fi
echo "bd-025: the K.5 matrix matches the register and the trace ran under $RUN_ID"
