#!/usr/bin/env bash
# e2e:bd-238. Verify the two consumers against the same rational profiles.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd238-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"
replay=tests/e2e/bd-238/replay.py
if [[ $# == 1 && $1 == --wasm ]]; then
  exec timeout -k 10 600 python3 -I -B "$replay" --wasm
fi
if [[ $# != 0 ]]; then
  echo 'usage: run.sh [--wasm]' >&2
  exit 2
fi
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 1800 cargo test -j 1 --locked \
  -p fwaste-cli --test quote_boundary -- --nocapture --test-threads 1 2>&1) || {
  printf '%s\n' "$out" | tail -45 >&2
  exit 8
}
printf '%s\n' "$out" | timeout -k 10 600 python3 -I -B "$replay" --both
