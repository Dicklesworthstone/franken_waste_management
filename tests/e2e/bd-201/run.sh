#!/usr/bin/env bash
# Compare an installed pair on one private snapshot of the full gate history.
set -euo pipefail
umask 077
exec timeout -k 10 3900 python3 -I -B "$(dirname "${BASH_SOURCE[0]}")/review.py" "$@"
