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
source tests/e2e/bd-027/cargo_wait.sh || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-025-$(date -u +%Y%m%dT%H%M%SZ)}"
export FWASTE_E2E_RUN_ID="$RUN_ID"

OUT="$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked -p xtask --test ka_register \
  the_register_carries_the_k5_ka_to_module_matrix -- --nocapture --test-threads 1 2>&1)"
rc=$?
if [ "$rc" -ne 0 ]; then
  printf '%s\n' "$OUT" | grep -v 'BD025-OUTPUT' | tail -40 >&2
  echo "bd-025: the matrix leg failed (cargo exit $rc). Check the worker and rerun the matrix." >&2
  exit 8
fi
printf '%s\n' "$OUT" | timeout -k 10 65 python3 -I -B "$HERE/check.py" || exit 8

bash "$ROOT/tests/e2e/bd-027/run.sh"
trace=$?
if [ "$trace" -ne 0 ]; then
  echo "bd-025: the ticket-to-verifier trace failed (tests/e2e/bd-027/run.sh exit $trace)" >&2
  exit 8
fi
if [ -z "${FWASTE_E2E_CAPTURE:-}" ]; then
  echo "bd-025: the K.5 matrix matches the register and the trace ran under $RUN_ID"
fi
