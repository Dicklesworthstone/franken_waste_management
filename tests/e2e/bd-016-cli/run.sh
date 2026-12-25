#!/usr/bin/env bash
# BD-016 real-binary CLI E2E: exercises `fwaste forecast register` (--plan -> --commit + --mandate),
# `fwaste forecast score`, and `fwaste forecast leaderboard` end to end with ADR-VER-04 logs.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-016-cli-$(date -u +%Y%m%dT%H%M%SZ)}"
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo ${TOOLCHAIN:+$TOOLCHAIN} test -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-cli --test effect_forecast_replay_cli forecast_register_score_and_leaderboard_end_to_end \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
if [ "$rc" -ne 0 ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-016-cli: cargo exit $rc under $RUN_ID" >&2
  exit 8
fi
printf '%s\n' "$OUT" | FWASTE_E2E_RUN_ID="$RUN_ID" timeout -k 10 60 \
  python3 -I -B tests/e2e/bd-016/logs.py --lifecycle-only
