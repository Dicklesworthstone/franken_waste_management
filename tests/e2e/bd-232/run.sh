#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 120 python3 -I -B tests/e2e/texas_replay.py BD-232 "$@"
