#!/usr/bin/env bash
# Both W0 entry points run the same real pack and composition tests.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.." || exit 5
case "$# ${1:-}" in
  "0 ") bead=BD-050 ;;
  '1 --closure') bead=BD-055 ;;
  *) echo "Usage: $0 [--closure]" >&2; exit 2 ;;
esac
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-$bead-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
source tests/e2e/bd-027/cargo_wait.sh
if out="$(timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked -p fwaste-core --test wastedb_w0 \
           -- --nocapture --test-threads 1 2>&1)"; then
    printf '%s\n' "$out" | python3 -I -B tests/e2e/bd-050/check.py "$bead" --cargo
else
    rc=$?
    printf '%s\n' "$out" | tail -50 >&2
    echo "$bead cargo exit $rc. Inspect the last step and its next actions above." >&2
    exit "$rc"
fi
