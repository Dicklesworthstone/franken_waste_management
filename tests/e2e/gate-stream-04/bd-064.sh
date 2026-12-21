#!/usr/bin/env bash
# Local GATE-STREAM-04 replay. The private directory contains only synthetic evidence.
set -euo pipefail
umask 077
cd "$(dirname "${BASH_SOURCE[0]}")/../../.." || exit 2
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-064-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
exec timeout -k 10 500 python3 -I -B tests/e2e/gate-stream-04/check.py "$@"
