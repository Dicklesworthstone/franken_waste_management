#!/usr/bin/env bash
# Reproduce the P02 source tasks only. No economic inputs or native queue assumed.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 85 python3 -I -B tests/e2e/decision_replay.py BD-044
