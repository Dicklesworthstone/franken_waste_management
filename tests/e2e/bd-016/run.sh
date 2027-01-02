#!/usr/bin/env bash
# e2e:bd-016. Real ledger and CLI, including the authorized next actions.
# This checks the readers. GATE-FCST-01 still requires prospective world-quarters.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ $# == 1 && "$1" == --registration ]]; then
  exec timeout -k 10 45 python3 -I -B tests/e2e/bd-202/check.py --registry --registration
fi
if [[ $# == 1 && "$1" == --registered ]]; then
  exec bash tests/e2e/bd-202/run.sh --registry
fi
[[ $# == 0 ]] || { echo 'usage: bash tests/e2e/bd-016/run.sh [--registration|--registered]' >&2; exit 2; }
source tests/e2e/bd-027/cargo_wait.sh || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd016-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked \
  --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
  -p fwaste-cli --test effect_forecast_replay_cli forecast_ -- --nocapture --test-threads 1 2>&1) || {
  printf '%s\n' "$out" | tail -45 >&2
  exit 8
}
printf '%s\n' "$out" | timeout -k 10 60 python3 -I -B tests/e2e/bd-016/logs.py
