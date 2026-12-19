#!/usr/bin/env bash
# Local C024 comparison of the captured roles. No assertion of current ownership.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 85 python3 -I -B tests/e2e/decision_replay.py BD-046
