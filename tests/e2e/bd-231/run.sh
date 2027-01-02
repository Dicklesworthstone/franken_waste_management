#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ $# == 1 && ( $1 == --registration || $1 == --registered ) ]]; then
  exec timeout -k 10 110 python3 -I -B tests/e2e/bd-231/replay.py "$1"
fi
if [[ $# != 0 ]]; then
  echo 'usage: run.sh [--registration | --registered]' >&2
  exit 2
fi
exec timeout -k 10 85 python3 -I -B tests/e2e/decision_replay.py BD-231
