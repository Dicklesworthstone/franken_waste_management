#!/usr/bin/env bash
# BD-031 / GATE-SURF-01, plan §57.13: run the CLI suite against the real binary, then count per milestone which
# registered verbs are built, which really worked (exit 0 or 4) and which refused. Exit 8 if a built verb never
# worked or a later verb did not refuse. Needs Python 3.11 or newer.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-031-census-$(date -u +%Y%m%dT%H%M%SZ)}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/fwaste-census.XXXXXX")" || exit 5

FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked --no-fail-fast \
    -p fwaste-cli -- --nocapture 2>&1 | tee "$WORK/suite.log" | grep '"log":"ADR-VER-04"'
rc=${PIPESTATUS[0]}
if [ "$rc" -ne 0 ]; then
  grep -E '^test .* FAILED|panicked at|^error' "$WORK/suite.log" | head -40 >&2
  echo "census: cargo exit $rc; the whole log is $WORK/suite.log" >&2
  exit 8
fi
python3 -I -B "$HERE/census.py" "$WORK/suite.log"
