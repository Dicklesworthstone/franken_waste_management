#!/usr/bin/env bash
# e2e:bd-238. Verify the two consumers against the same rational profiles.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd238-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')}"
replay=tests/e2e/bd-238/replay.py
if [[ $# != 0 && ( $# != 1 || $1 != --wasm ) ]]; then
  echo 'usage: run.sh [--wasm]' >&2
  exit 2
fi

# A clean runner checkout has no ignored binaries. The browser-only diagnostic
# never initiates a remote build. Keep build output off the signed step stream.
check_engine() {
  timeout -k 10 60 bun tests/e2e/bd-238/wasm.ts --check
}
if ! pin=$(check_engine 2>&1); then
  if [[ $# == 1 ]]; then
    printf '%s\nRun (cd web && bun run wasm) before --wasm.\n' "$pin" >&2
    exit 8
  fi
  build=$(cd web && FWASTE_WASM_TOOLCHAIN=nightly-2026-08-31 timeout -k 10 2100 bun run wasm 2>&1) || {
    printf '%s\n' "$build" | tail -45 >&2
    exit 8
  }
  pin=$(check_engine) || exit 8
fi
[[ $pin =~ ^[0-9a-f]{64}$ ]] || exit 8
export FWASTE_E2E_QUOTE_ENGINE_SHA256="$pin"
if [[ $# == 1 ]]; then
  exec timeout -k 10 600 python3 -I -B "$replay" --wasm
fi
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 1800 cargo test -j 1 --locked \
  -p fwaste-cli --test quote_boundary -- --nocapture --test-threads 1 2>&1) || {
  printf '%s\n' "$out" | awk '!/^BD238-OUTPUT /' | tail -45 >&2
  exit 8
}
printf '%s\n' "$out" | timeout -k 10 600 python3 -I -B "$replay" --both
