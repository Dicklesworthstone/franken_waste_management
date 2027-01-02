#!/usr/bin/env bash
# Use an installed pair outside the checkout. No package manager or network access.
set -euo pipefail
umask 077
exec timeout -k 10 43200 python3 -I -B "$(dirname "${BASH_SOURCE[0]}")/transfer.py" "$@"
