#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ $# == 1 && ( $1 == --registration || $1 == --registered ) ]]; then
  exec timeout -k 10 110 python3 -I -B tests/e2e/bd-232/cover.py "$1"
fi
exec timeout -k 10 120 python3 -I -B tests/e2e/texas_replay.py BD-232 "$@"
