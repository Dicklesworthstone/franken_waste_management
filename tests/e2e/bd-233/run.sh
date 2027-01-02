#!/usr/bin/env bash
set -euo pipefail
if [[ $# == 1 && $1 == --synthetic ]]; then
  exec timeout -k 10 1100 python3 -I -B tests/e2e/bd-233/replay.py "$1"
fi
echo 'usage: run.sh --synthetic' >&2
exit 2
