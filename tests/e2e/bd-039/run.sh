#!/usr/bin/env bash
# e2e:bd-039. The seven airspace, geo and market commands against exact fractions, on worked and random files.
# FWASTE names a built fwaste binary (default: target/debug/fwaste).
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-039-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
binary="${FWASTE:-target/debug/fwaste}"
[[ -x "$binary" ]] || { echo "bd-039: no fwaste binary at $binary; build one or name it in FWASTE" >&2; exit 5; }
exec timeout -k 10 600 python3 -I -B tests/e2e/bd-039/recount.py --binary "$binary" "$@"
