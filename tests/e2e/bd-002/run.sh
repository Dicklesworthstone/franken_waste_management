#!/usr/bin/env bash
# BD-002: offline manifest verification and a separate synthetic repeat-vintage regression.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-002-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
step() {
  local name="$1"
  shift
  python3 -I -B "$HERE/../harness.py" step --gate GATE-DATA-01 --bead BD-002 \
    --step "$name" --timeout 1830 -- "$@"
}

# 1. Verify day-1 anchored capture manifest offline (never re-fetches).
step day_one_manifest bash -c 'cd evidence/bootstrap/BD-000 && shasum -a 256 -c MANIFEST.sha256'

# 2. Prove repeat-vintage immutability and backdating rejection in MirrorStore (CAS + fsqlite).
step repeat_vintage_immutability python3 -I -B "$HERE/vintage.py"
