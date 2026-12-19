#!/usr/bin/env bash
# Offline site comparison with local captures. No export or current-capacity claim.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 110 python3 -I -B tests/e2e/decision_replay.py BD-204
