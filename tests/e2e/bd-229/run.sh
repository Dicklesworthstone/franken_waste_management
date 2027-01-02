#!/usr/bin/env bash
# Replay the synthetic market comparisons with the installed native mirror.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ $# == 1 && ( $1 == --registration || $1 == --registered ) ]]; then
  exec timeout -k 10 750 python3 -I -B tests/e2e/bd-229/pair_replay.py "$1"
fi
echo 'usage: run.sh --registration | --registered' >&2
exit 2
