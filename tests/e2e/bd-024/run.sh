#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 620 python3 -I -B tests/e2e/bd-024/run.py "$@"
