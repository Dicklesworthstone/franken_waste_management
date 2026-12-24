#!/usr/bin/env bash
# e2e:bd-022. The worker creates the signed records and runs the built CLI.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
script=tests/e2e/gate-verify-02/audit.py
if [[ $# == 1 && $1 == --registration ]]; then
  exec timeout -k 10 30 python3 -I -B "$script" --registration
fi
if [[ $# != 0 ]]; then
  echo 'usage: bd-022.sh [--registration]' >&2
  exit 2
fi
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd022-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 1800 cargo test -j 1 --locked \
  -p fwaste-verify --test beads_audit selection::selected_audit_runs_the_registered_steps \
  -- --exact --nocapture --test-threads 1 2>&1) || {
  rc=$?
  printf '%s\n' "$out" | awk '!/^BD022-CAPTURE /' | tail -40 >&2
  printf 'bd-022: cargo exit %s. No audit accepted. Retry all seven checks with a fresh capture directory.\n' "$rc" >&2
  exit 8
}
printf '%s\n' "$out" | timeout -k 10 60 python3 -I -B "$script" --check-native
