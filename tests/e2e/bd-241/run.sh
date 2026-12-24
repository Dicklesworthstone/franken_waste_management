#!/usr/bin/env bash
set -euo pipefail
umask 077
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 10800 python3 -I -B -S tests/e2e/bd-241/replay.py "$@"
