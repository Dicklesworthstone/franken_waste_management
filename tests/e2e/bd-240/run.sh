#!/usr/bin/env bash
# Build in a dedicated checkout, never publish. The release inputs stay external.
set -euo pipefail
umask 077
cd "$(dirname "$0")/../../.." || exit 5
exec timeout -k 10 21000 python3 -I -B -S tests/e2e/bd-240/replay.py "$@"
