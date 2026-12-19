#!/usr/bin/env bash
# BD-047 / GATE-TWIN-01: F3 regional scarcity ranking on frozen 190-pair denominator with market-block bootstrap,
# KA-WST-87 correlated expansions (REF-910), REF-402/440, and both ADR-VER-08 / KILL-TWIN-CAP failure paths.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-047-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
exec timeout -k 10 1820 python3 -I -B tests/e2e/bd-227/replay.py --bd-047
