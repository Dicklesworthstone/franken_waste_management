#!/usr/bin/env bash
# Run the whole investigation on one worker. Only the runner selects a registration.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
if [[ $# == 1 && "$1" == --registration ]]; then
  exec timeout -k 10 45 python3 -I -B tests/e2e/bd-038/twin.py --registration
fi
[[ $# == 0 ]] || { echo 'usage: bash tests/e2e/bd-038/run.sh [--registration]' >&2; exit 2; }
source tests/e2e/bd-027/cargo_wait.sh
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-038-$(date -u +%Y%m%dT%H%M%SZ)}"
out=$(RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID timeout -k 10 "$(fwaste_trace_cargo_seconds)" \
  cargo test -j 1 --locked -p fwaste-cli --test installed_twin -- --exact investigate_and_reopen \
    --nocapture --test-threads 1 2>&1) || {
    printf '%s\n' "$out" | awk '!/^BD038-OUTPUT /' | tail -40 >&2
    echo "bd-038: check the first failed pilot step above and rerun under $FWASTE_E2E_RUN_ID" >&2
    exit 8
}
printf '%s\n' "$out" | timeout -k 10 120 python3 -I -B tests/e2e/bd-038/twin.py --relay
