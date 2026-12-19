#!/usr/bin/env bash
# FRS evidence at the capture cut, against the actual BD-000 releases. No mirror admission.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 350 python3 -I -B tests/e2e/decision_replay.py BD-001
