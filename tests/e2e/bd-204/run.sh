#!/usr/bin/env bash
# Offline site comparison with local captures. Use --installed for the pinned agent replay.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ ${1:-} == --installed ]]; then
    shift
    exec timeout -k 10 21600 python3 -I -B tests/e2e/bd-204/decision.py "$@"
fi
if (( $# )); then
    echo 'use no arguments for the frozen study, or --installed --help for an installed reader' >&2
    exit 2
fi
exec timeout -k 10 285 python3 -I -B tests/e2e/decision_replay.py BD-204
