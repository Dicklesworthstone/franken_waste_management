#!/usr/bin/env bash
set -euo pipefail
if [[ $# == 1 && ( $1 == --registration || $1 == --registered ) ]]; then
  exec timeout -k 10 650 python3 -I -B tests/e2e/bd-228/replay.py "$1"
fi
echo 'usage: run.sh --registration | --registered' >&2
exit 2
