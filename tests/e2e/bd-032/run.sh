#!/usr/bin/env bash
# BD-032: `fwaste robot-docs tour`, `nouns`, `units`, `refusals`, and `study` end-to-end verification,
# executing every embedded example and drill against the real `fwaste` binary with ADR-VER-04 JSON logs.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-032-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=15

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo test -j 1 --locked \
    -p fwaste-cli --test robot_docs_bd032 \
    -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-032"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-032: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-032: all five robot-docs topics and embedded commands verified; $n steps logged under $RUN_ID"
