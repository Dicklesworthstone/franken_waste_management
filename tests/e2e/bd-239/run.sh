#!/usr/bin/env bash
# e2e:bd-239. Only a full run includes the native custody and occurrence checks.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd239-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"
replay=tests/e2e/bd-239/replay.py
if [[ $# == 1 && $1 == --reference-only ]]; then
  exec timeout -k 10 300 python3 -I -B "$replay" --reference-only
fi
if [[ $# != 0 ]]; then
  echo 'usage: run.sh [--reference-only]' >&2
  exit 2
fi
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked \
  -p fwaste-verify --test paid_stop -- --nocapture --test-threads 1 2>&1) || {
  rc=$?
  printf '%s\n' "$out" | awk '!/^BD239-OUTPUT /' | tail -40 >&2
  printf 'bd-239: cargo exit %s. No custody check accepted. Retry the full run with a fresh capture directory.\n' "$rc" >&2
  exit 8
}
printf '%s\n' "$out" | timeout -k 10 60 python3 -I -B "$replay" --check-native
