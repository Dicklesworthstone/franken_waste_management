#!/usr/bin/env bash
# Real GHGRP baseline, with labelled faults only in a separate restored store.
set -euo pipefail
cd "$(dirname "$0")/../../.." || exit 5
if [[ $# != 0 && ( $# != 3 || ${1:-} != --observation ) ]]; then
  echo 'usage: bash tests/e2e/bd-200/run.sh [--observation DIR SHA256]' >&2
  exit 2
fi
exec timeout -k 10 300 python3 -I -B tests/e2e/bd-001/admission.py \
  "${FWASTE_BD200_WORK:?choose a new private output directory}" \
  --binary "${FWASTE_MIRROR:-fwaste-mirror}" --recovery-drill "$@"
