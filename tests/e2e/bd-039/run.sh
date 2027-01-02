#!/usr/bin/env bash
# e2e:bd-039. The seven airspace, geo and market commands against exact fractions, on worked and random files.
# FWASTE names a built fwaste binary (default: target/debug/fwaste).
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-039-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
if [[ $# == 1 && "$1" == --registration ]]; then
  exec timeout -k 10 45 python3 -I -B tests/e2e/bd-039/pilot.py --registration
fi
if [[ ${1:-} == --registered ]]; then
  [[ $# == 1 ]] || { echo "bd-039: the registered pilot has fixed inputs and seed 39" >&2; exit 2; }
  source tests/e2e/bd-027/cargo_wait.sh
  unset FWASTE
  cargo_command=(cargo)
  if [[ -n "${FWASTE_CARGO_TOOLCHAIN:-}" ]]; then
    [[ "$FWASTE_CARGO_TOOLCHAIN" =~ ^[+][A-Za-z0-9_.-]+$ ]] || exit 2
    cargo_command+=("$FWASTE_CARGO_TOOLCHAIN")
  fi
  if ! transcript=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" \
      "${cargo_command[@]}" test -j 1 --locked -p fwaste-cli --test installed_diagnostics \
      seven_installed_diagnostics -- --exact --show-output --test-threads 1 --color never 2>&1); then
    printf '%s\n' "$transcript" | awk '!/^BD039-OUTPUT /' | tail -40 >&2
    echo "bd-039: check the first failed diagnostic above and rerun under $FWASTE_E2E_RUN_ID" >&2
    exit 8
  fi
  printf '%s\n' "$transcript" | timeout -k 10 120 python3 -I -B tests/e2e/bd-039/pilot.py --relay
  exit 0
fi
binary="${FWASTE:-target/debug/fwaste}"
[[ -x "$binary" ]] || { echo "bd-039: no fwaste binary at $binary; build one or name it in FWASTE" >&2; exit 5; }
exec timeout -k 10 600 python3 -I -B tests/e2e/bd-039/recount.py --binary "$binary" "$@"
