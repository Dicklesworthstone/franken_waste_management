#!/usr/bin/env bash
# BD-013 / GATE-CLAIM-01 real-binary CLI E2E: exercises `fwaste claim show <id>`, `fwaste claim why <id>`,
# `fwaste claim lineage <id>`, `fwaste claim diff <a> <b>`, and `fwaste claim fuse` with ADR-VER-04 logs.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
source tests/e2e/bd-027/cargo_wait.sh || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-013-cli-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=79
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 "$(fwaste_trace_cargo_seconds)" cargo ${TOOLCHAIN:+$TOOLCHAIN} test -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-cli --test claim_cli -- --nocapture --test-threads 1 2>&1)"
rc=$?
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-013"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc" -ne 0 ] || [ "$n" -ne "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-013-cli: cargo exit $rc, $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-013-cli: claim CLI verbs verified; $n steps logged under $RUN_ID"
