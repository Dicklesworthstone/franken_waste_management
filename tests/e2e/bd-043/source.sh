#!/usr/bin/env bash
# Local SWIS dialect replay. The native adapter and KA checks remain in run.sh.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 85 python3 -I -B tests/e2e/decision_replay.py BD-043
