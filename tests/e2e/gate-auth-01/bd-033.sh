#!/usr/bin/env bash
# BD-033 / GATE-AUTH-01: Every registered verb in registries/verbs.toml is classified;
# 0 planted non-Sim effects admit in Shadow/Reality/Replay; all 5 authz refusals (REF-300/301/304/305/306) verified
# in fwaste-core. Only actual CLI invocations emit ADR-VER-04 process records.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-033-$(date -u +%Y%m%dT%H%M%SZ)}"
OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo test -j 1 --locked -p fwaste-core -p fwaste-cli \
    --test gate_auth_01 --test authz_cli --no-fail-fast -- --nocapture --test-threads 1 2>&1)" || {
  printf '%s\n' "$OUT" | tail -40 >&2
  exit 8
}
printf '%s\n' "$OUT" | timeout -k 10 60 python3 -I -B tests/e2e/quote_steps.py BD-033 "$RUN_ID"
