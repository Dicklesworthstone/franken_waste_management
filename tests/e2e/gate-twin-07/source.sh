#!/usr/bin/env bash
# Additional local check with the original BD-000 EPA WARC. Keep the native bd-041.sh suite separate.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 85 python3 -I -B tests/e2e/decision_replay.py BD-041
